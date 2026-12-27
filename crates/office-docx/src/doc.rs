//! Bộ đọc Word 97–2003 (`.doc`, định dạng nhị phân OLE2/MS-DOC) chỉ đọc.
//!
//! Dùng `office_common::cfb::Cfb` để đọc luồng `WordDocument` và `0Table`/`1Table`,
//! kiểm tra cờ `fEncrypted` trong FIB (trả `OfficeError::Encrypted` nếu có mật khẩu),
//! sau đó tái tạo văn bản qua bảng piece (`PlcPcd` trong `Clx`).

use office_common::cfb::Cfb;
use office_common::{DocSource, OfficeError, OpenContext};
use office_ir::{
    AssetStore, DocumentBody, DocumentIr, DocumentMeta, FlowBlock, FlowDoc, Inline, ParagraphStyle,
    TextStyle, Warning, SCHEMA_VERSION,
};

const MAX_DOC_STREAM_BYTES: usize = 64 * 1024 * 1024;
const WORD_DOC_IDENT: u16 = 0xA5EC;
const FIB_FLAG_ENCRYPTED: u16 = 0x0100;
const FIB_FLAG_WHICH_TBL_STM: u16 = 0x0200;
const MAX_PIECES: usize = 100_000;

pub(crate) fn open_doc(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    let bytes = source.read_all_limited(ctx.limits.max_file_bytes)?;
    let cfb = Cfb::open(&bytes)?;

    if cfb.has_stream("EncryptedPackage") || cfb.has_stream("EncryptionInfo") {
        return Err(OfficeError::Encrypted);
    }

    let word_doc = cfb
        .read_stream("WordDocument", MAX_DOC_STREAM_BYTES)?
        .ok_or_else(|| OfficeError::Unsupported {
            hint: Some("tệp OLE2 không chứa luồng WordDocument".into()),
        })?;

    if word_doc.len() < 0x01AA {
        return Err(OfficeError::corrupted("luồng WordDocument quá ngắn"));
    }

    let w_ident = read_u16(&word_doc, 0x0000)?;
    if w_ident != WORD_DOC_IDENT {
        return Err(OfficeError::corrupted(
            "chữ ký FIB của tệp .doc không hợp lệ",
        ));
    }

    let flags = read_u16(&word_doc, 0x000A)?;
    if (flags & FIB_FLAG_ENCRYPTED) != 0 {
        return Err(OfficeError::Encrypted);
    }

    let tbl_name = if (flags & FIB_FLAG_WHICH_TBL_STM) != 0 {
        "1Table"
    } else {
        "0Table"
    };
    let table_stream = cfb
        .read_stream(tbl_name, MAX_DOC_STREAM_BYTES)?
        .ok_or_else(|| OfficeError::corrupted(format!("thiếu luồng {tbl_name} trong tệp .doc")))?;

    // Vị trí fcClx / lcbClx trong FibRgFcLcb97 (cố định cho Word 97–2003).
    let fc_clx = read_u32(&word_doc, 0x01A2)? as usize;
    let lcb_clx = read_u32(&word_doc, 0x01A6)? as usize;

    let raw_text = if lcb_clx > 0
        && fc_clx
            .checked_add(lcb_clx)
            .is_some_and(|e| e <= table_stream.len())
    {
        extract_from_clx(
            &word_doc,
            &table_stream[fc_clx..fc_clx + lcb_clx],
            ctx.limits.max_text_bytes as usize,
            ctx,
        )?
    } else {
        // Fallback tối thiểu khi tệp cũ không có bảng piece hợp lệ.
        extract_fallback_text(&word_doc, ctx.limits.max_text_bytes as usize)?
    };

    let blocks = text_to_blocks(&raw_text);
    let warnings = vec![Warning::new(
        "doc.legacy_basic",
        "Định dạng .doc cũ (Word 97–2003) hiện hiển thị văn bản và đoạn dòng cơ bản.",
    )];

    Ok(DocumentIr {
        schema_version: SCHEMA_VERSION,
        meta: DocumentMeta {
            source_format: "doc".to_string(),
            warnings,
            ..Default::default()
        },
        body: DocumentBody::Flow(FlowDoc { blocks }),
        assets: AssetStore::default(),
    })
}

fn extract_from_clx(
    word_doc: &[u8],
    clx: &[u8],
    max_text_bytes: usize,
    ctx: &OpenContext,
) -> Result<String, OfficeError> {
    let mut pos = 0usize;
    let mut out = String::new();

    while pos < clx.len() {
        ctx.cancel.check()?;
        let clxt = clx[pos];
        pos += 1;
        if clxt == 0x01 {
            // Prc: 2-byte length + GrpPrl (bỏ qua định dạng nhị phân).
            if pos + 2 > clx.len() {
                break;
            }
            let cb = read_u16(clx, pos)? as usize;
            pos = pos.saturating_add(2 + cb);
        } else if clxt == 0x02 {
            // Pcdt: 4-byte length + PlcPcd.
            if pos + 4 > clx.len() {
                break;
            }
            let lcb = read_u32(clx, pos)? as usize;
            pos += 4;
            if pos.checked_add(lcb).is_none_or(|e| e > clx.len()) || lcb < 12 {
                return Err(OfficeError::corrupted(
                    "bảng piece (PlcPcd) của .doc không hợp lệ",
                ));
            }
            let plc = &clx[pos..pos + lcb];
            // PlcPcd gồm (n+1) CP (4 byte) + n PCD (8 byte): lcb = 4*(n+1) + 8*n = 12*n + 4.
            let n = (lcb - 4) / 12;
            if n > MAX_PIECES {
                return Err(OfficeError::limit("số đoạn piece trong .doc quá lớn"));
            }
            let cp_end = (n + 1) * 4;
            for i in 0..n {
                ctx.cancel.check()?;
                let cp0 = read_u32(plc, i * 4)? as usize;
                let cp1 = read_u32(plc, (i + 1) * 4)? as usize;
                if cp1 <= cp0 {
                    continue;
                }
                let char_count = cp1 - cp0;
                let pcd_off = cp_end + i * 8;
                let fc_raw = read_u32(plc, pcd_off + 2)?;
                let compressed = (fc_raw & 0x4000_0000) != 0;
                let fc = (fc_raw & 0x3FFF_FFFF) as usize;

                if compressed {
                    let start = fc / 2;
                    let end = start.saturating_add(char_count).min(word_doc.len());
                    if start < end {
                        for &b in &word_doc[start..end] {
                            out.push(cp1252_to_char(b));
                            if out.len() > max_text_bytes {
                                return Err(OfficeError::limit(
                                    "nội dung .doc vượt giới hạn văn bản",
                                ));
                            }
                        }
                    }
                } else {
                    let byte_len = char_count.saturating_mul(2);
                    let end = fc.saturating_add(byte_len).min(word_doc.len());
                    if fc < end {
                        let units: Vec<u16> = word_doc[fc..end]
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        out.push_str(&String::from_utf16_lossy(&units));
                        if out.len() > max_text_bytes {
                            return Err(OfficeError::limit("nội dung .doc vượt giới hạn văn bản"));
                        }
                    }
                }
            }
            break;
        } else {
            break;
        }
    }

    Ok(out)
}

fn extract_fallback_text(word_doc: &[u8], max_text_bytes: usize) -> Result<String, OfficeError> {
    let start = 0x0600usize.min(word_doc.len());
    let mut out = String::new();
    for &b in &word_doc[start..] {
        if b == b'\r' || b == b'\n' || b == b'\t' || (0x20..=0x7E).contains(&b) {
            out.push(b as char);
            if out.len() > max_text_bytes {
                return Err(OfficeError::limit("nội dung .doc vượt giới hạn văn bản"));
            }
        }
    }
    Ok(out)
}

fn text_to_blocks(raw: &str) -> Vec<FlowBlock> {
    let mut blocks = Vec::new();
    let mut current = String::new();
    let mut in_field_code = false;

    for ch in raw.chars() {
        match ch {
            '\u{0013}' => in_field_code = true,
            '\u{0014}' => in_field_code = false,
            '\u{0015}' => in_field_code = false,
            '\r' | '\n' | '\u{000B}' | '\u{0007}' | '\u{000C}' => {
                if in_field_code {
                    continue;
                }
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    blocks.push(FlowBlock::Paragraph {
                        style: ParagraphStyle::default(),
                        content: vec![Inline::Text {
                            text: trimmed.to_string(),
                            style: TextStyle::default(),
                        }],
                    });
                }
                current.clear();
            }
            '\u{0009}' => {
                if !in_field_code {
                    current.push_str("    ");
                }
            }
            c if c.is_control() => {}
            c => {
                if !in_field_code {
                    current.push(c);
                }
            }
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        blocks.push(FlowBlock::Paragraph {
            style: ParagraphStyle::default(),
            content: vec![Inline::Text {
                text: trimmed.to_string(),
                style: TextStyle::default(),
            }],
        });
    }
    blocks
}

fn cp1252_to_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

fn read_u16(data: &[u8], off: usize) -> Result<u16, OfficeError> {
    let b = data
        .get(off..off + 2)
        .ok_or_else(|| OfficeError::corrupted("thiếu byte .doc (u16)"))?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(data: &[u8], off: usize) -> Result<u32, OfficeError> {
    let b = data
        .get(off..off + 4)
        .ok_or_else(|| OfficeError::corrupted("thiếu byte .doc (u32)"))?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
