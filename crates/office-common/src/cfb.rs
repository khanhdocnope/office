//! Bộ đọc Compound File Binary (OLE2 / CFB) tối giản, chỉ đọc, không `unsafe`.
//!
//! Dùng chung để:
//! - đọc các luồng trong `.doc` (Word 97–2003: `WordDocument`, `0Table`, `1Table`);
//! - nhận diện gói OOXML bị mã hóa (`EncryptedPackage`, `EncryptionInfo`).

use crate::OfficeError;

const OLE2_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const FREESECT: u32 = 0xFFFF_FFFF;
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const FATSECT: u32 = 0xFFFF_FFFD;
const DIFSECT: u32 = 0xFFFF_FFFC;
const NOSTREAM: u32 = 0xFFFF_FFFF;
const MAX_DIR_ENTRIES: usize = 4096;
const MAX_CHAIN_STEPS: usize = 262_144;

#[derive(Debug, Clone)]
struct DirEntry {
    name: String,
    obj_type: u8,
    start_sector: u32,
    size: u64,
}

/// Container CFB chỉ đọc, mượn trực tiếp dữ liệu tệp trong bộ nhớ.
pub struct Cfb<'a> {
    data: &'a [u8],
    sector_size: usize,
    mini_sector_size: usize,
    mini_cutoff: u64,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    mini_stream: Vec<u8>,
    entries: Vec<DirEntry>,
}

impl<'a> Cfb<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self, OfficeError> {
        if data.len() < 512 || !data.starts_with(&OLE2_MAGIC) {
            return Err(OfficeError::corrupted("không phải tệp OLE2/CFB hợp lệ"));
        }
        let sector_shift = read_u16(data, 0x1E)? as u32;
        let mini_shift = read_u16(data, 0x20)? as u32;
        if !(sector_shift == 9 || sector_shift == 12) || mini_shift != 6 {
            return Err(OfficeError::corrupted("kích thước sector CFB không hợp lệ"));
        }
        let sector_size = 1usize << sector_shift;
        let mini_sector_size = 1usize << mini_shift;
        let num_fat_sectors = read_u32(data, 0x2C)? as usize;
        let first_dir_sector = read_u32(data, 0x30)?;
        let mini_cutoff = read_u32(data, 0x38)? as u64;
        let first_mini_fat_sector = read_u32(data, 0x3C)?;
        let num_mini_fat_sectors = read_u32(data, 0x40)? as usize;
        let mut difat_sector = read_u32(data, 0x44)?;
        let num_difat_sectors = read_u32(data, 0x48)? as usize;

        // Thu thập danh sách sector chứa FAT từ header (109 mục) + DIFAT chain.
        let mut fat_sectors: Vec<u32> = Vec::with_capacity(num_fat_sectors.min(4096));
        for i in 0..109 {
            let s = read_u32(data, 0x4C + i * 4)?;
            if s != FREESECT && s != ENDOFCHAIN {
                fat_sectors.push(s);
            }
        }
        let entries_per_sector = sector_size / 4;
        let mut difat_steps = 0usize;
        while difat_sector != ENDOFCHAIN
            && difat_sector != FREESECT
            && difat_steps < num_difat_sectors.min(1024)
        {
            difat_steps += 1;
            let sec = sector_slice(data, difat_sector, sector_size)?;
            for i in 0..(entries_per_sector.saturating_sub(1)) {
                let s = read_u32(sec, i * 4)?;
                if s != FREESECT && s != ENDOFCHAIN {
                    fat_sectors.push(s);
                }
            }
            difat_sector = read_u32(sec, (entries_per_sector - 1) * 4)?;
        }

        // Xây dựng bảng FAT.
        let mut fat: Vec<u32> =
            Vec::with_capacity(fat_sectors.len().saturating_mul(entries_per_sector));
        for &fs in &fat_sectors {
            if fat.len() > MAX_CHAIN_STEPS {
                return Err(OfficeError::limit("bảng FAT CFB quá lớn"));
            }
            if fs == FATSECT || fs == DIFSECT || fs == FREESECT || fs == ENDOFCHAIN {
                continue;
            }
            let sec = sector_slice(data, fs, sector_size)?;
            for i in 0..entries_per_sector {
                fat.push(read_u32(sec, i * 4)?);
            }
        }

        // Đọc luồng thư mục (Directory).
        let dir_bytes = read_chain(
            data,
            &fat,
            first_dir_sector,
            sector_size,
            MAX_DIR_ENTRIES * 128,
        )?;
        let mut entries: Vec<DirEntry> = Vec::new();
        let entry_count = (dir_bytes.len() / 128).min(MAX_DIR_ENTRIES);
        for i in 0..entry_count {
            let off = i * 128;
            let rec = &dir_bytes[off..off + 128];
            let name_len = read_u16(rec, 0x40)? as usize;
            let obj_type = rec[0x42];
            if obj_type == 0 || !(2..=64).contains(&name_len) {
                continue;
            }
            let name_bytes = &rec[..name_len.saturating_sub(2)];
            let name = decode_utf16le(name_bytes);
            let start_sector = read_u32(rec, 0x74)?;
            let raw_size_lo = read_u32(rec, 0x78)? as u64;
            let size = if sector_size == 4096 {
                let raw_size_hi = read_u32(rec, 0x7C)? as u64;
                (raw_size_hi << 32) | raw_size_lo
            } else {
                raw_size_lo
            };
            entries.push(DirEntry {
                name,
                obj_type,
                start_sector,
                size,
            });
        }

        // Đọc MiniFAT và MiniStream (nếu có).
        let mut mini_fat = Vec::new();
        if num_mini_fat_sectors > 0
            && first_mini_fat_sector != ENDOFCHAIN
            && first_mini_fat_sector != FREESECT
        {
            let max_mf = num_mini_fat_sectors
                .saturating_mul(sector_size)
                .min(4 * 1024 * 1024);
            if let Ok(mf_bytes) = read_chain(data, &fat, first_mini_fat_sector, sector_size, max_mf)
            {
                for chunk in mf_bytes.as_chunks::<4>().0 {
                    mini_fat.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }
            }
        }
        let mut mini_stream = Vec::new();
        if let Some(root) = entries.iter().find(|e| e.obj_type == 5) {
            if root.start_sector != ENDOFCHAIN && root.start_sector != FREESECT && root.size > 0 {
                let limit = (root.size as usize).min(16 * 1024 * 1024);
                if let Ok(mut ms) = read_chain(data, &fat, root.start_sector, sector_size, limit) {
                    ms.truncate(limit);
                    mini_stream = ms;
                }
            }
        }

        Ok(Self {
            data,
            sector_size,
            mini_sector_size,
            mini_cutoff,
            fat,
            mini_fat,
            mini_stream,
            entries,
        })
    }

    pub fn has_stream(&self, name: &str) -> bool {
        self.entries
            .iter()
            .any(|e| e.obj_type == 2 && e.name.eq_ignore_ascii_case(name))
    }

    pub fn stream_names(&self) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|e| e.obj_type == 2)
            .map(|e| e.name.as_str())
            .collect()
    }

    pub fn read_stream(
        &self,
        name: &str,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, OfficeError> {
        let Some(entry) = self
            .entries
            .iter()
            .find(|e| e.obj_type == 2 && e.name.eq_ignore_ascii_case(name))
        else {
            return Ok(None);
        };
        if entry.size == 0 || entry.start_sector == ENDOFCHAIN || entry.start_sector == NOSTREAM {
            return Ok(Some(Vec::new()));
        }
        if entry.size > max_bytes as u64 {
            return Err(OfficeError::limit(format!(
                "luồng {name} vượt giới hạn đọc"
            )));
        }
        let want = entry.size as usize;
        let mut out = if entry.size < self.mini_cutoff && !self.mini_stream.is_empty() {
            read_mini_chain(
                &self.mini_stream,
                &self.mini_fat,
                entry.start_sector,
                self.mini_sector_size,
                want,
            )?
        } else {
            read_chain(
                self.data,
                &self.fat,
                entry.start_sector,
                self.sector_size,
                want,
            )?
        };
        out.truncate(want);
        Ok(Some(out))
    }
}

fn sector_slice(data: &[u8], sector: u32, sector_size: usize) -> Result<&[u8], OfficeError> {
    let offset = (sector as usize)
        .checked_add(1)
        .and_then(|s| s.checked_mul(sector_size))
        .ok_or_else(|| OfficeError::corrupted("tràn địa chỉ sector CFB"))?;
    let end = offset
        .checked_add(sector_size)
        .ok_or_else(|| OfficeError::corrupted("tràn kích thước sector CFB"))?;
    data.get(offset..end)
        .ok_or_else(|| OfficeError::corrupted("sector CFB nằm ngoài tệp"))
}

fn read_chain(
    data: &[u8],
    fat: &[u32],
    start: u32,
    sector_size: usize,
    max_bytes: usize,
) -> Result<Vec<u8>, OfficeError> {
    let mut out = Vec::with_capacity(max_bytes.min(64 * 1024));
    let mut cur = start;
    let mut steps = 0usize;
    while cur != ENDOFCHAIN && cur != FREESECT {
        steps += 1;
        if steps > MAX_CHAIN_STEPS || out.len() >= max_bytes {
            break;
        }
        let sec = sector_slice(data, cur, sector_size)?;
        let take = (max_bytes - out.len()).min(sec.len());
        out.extend_from_slice(&sec[..take]);
        cur = match fat.get(cur as usize).copied() {
            Some(next) if next != cur => next,
            _ => break,
        };
    }
    Ok(out)
}

fn read_mini_chain(
    mini_stream: &[u8],
    mini_fat: &[u32],
    start: u32,
    mini_sector_size: usize,
    max_bytes: usize,
) -> Result<Vec<u8>, OfficeError> {
    let mut out = Vec::with_capacity(max_bytes.min(16 * 1024));
    let mut cur = start;
    let mut steps = 0usize;
    while cur != ENDOFCHAIN && cur != FREESECT {
        steps += 1;
        if steps > MAX_CHAIN_STEPS || out.len() >= max_bytes {
            break;
        }
        let offset = (cur as usize)
            .checked_mul(mini_sector_size)
            .ok_or_else(|| OfficeError::corrupted("tràn địa chỉ mini-sector CFB"))?;
        let end = offset
            .checked_add(mini_sector_size)
            .ok_or_else(|| OfficeError::corrupted("tràn kích thước mini-sector CFB"))?;
        let sec = mini_stream
            .get(offset..end)
            .ok_or_else(|| OfficeError::corrupted("mini-sector CFB nằm ngoài MiniStream"))?;
        let take = (max_bytes - out.len()).min(sec.len());
        out.extend_from_slice(&sec[..take]);
        cur = match mini_fat.get(cur as usize).copied() {
            Some(next) if next != cur => next,
            _ => break,
        };
    }
    Ok(out)
}

fn read_u16(data: &[u8], off: usize) -> Result<u16, OfficeError> {
    let b = data
        .get(off..off + 2)
        .ok_or_else(|| OfficeError::corrupted("thiếu dữ liệu CFB (u16)"))?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(data: &[u8], off: usize) -> Result<u32, OfficeError> {
    let b = data
        .get(off..off + 4)
        .ok_or_else(|| OfficeError::corrupted("thiếu dữ liệu CFB (u32)"))?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn decode_utf16le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}
