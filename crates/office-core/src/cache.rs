//! Cache bitmap LRU theo ngân sách byte cho `Session` (trang PDF/slide).

use std::collections::VecDeque;

use office_common::Bitmap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub page: u32,
    pub width: u32,
    pub height: u32,
}

impl CacheKey {
    pub fn new(page: u32, width: u32, height: u32) -> Self {
        Self {
            page,
            width,
            height,
        }
    }
}

pub struct BitmapCache {
    capacity_bytes: usize,
    used_bytes: usize,
    entries: VecDeque<(CacheKey, Bitmap)>,
}

impl BitmapCache {
    pub fn new(capacity_bytes: usize) -> Self {
        Self {
            capacity_bytes,
            used_bytes: 0,
            entries: VecDeque::new(),
        }
    }

    fn size_of(bitmap: &Bitmap) -> usize {
        bitmap
            .rgba
            .len()
            .saturating_add(std::mem::size_of::<Bitmap>())
    }

    pub fn get(&mut self, key: CacheKey) -> Option<Bitmap> {
        let pos = self.entries.iter().position(|(k, _)| *k == key)?;
        let entry = self.entries.remove(pos)?;
        let result = entry.1.clone();
        self.entries.push_back(entry);
        Some(result)
    }

    pub fn insert(&mut self, key: CacheKey, bitmap: Bitmap) {
        let size = Self::size_of(&bitmap);
        if size > self.capacity_bytes {
            return;
        }
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            self.remove_at(pos);
        }
        while self.used_bytes.saturating_add(size) > self.capacity_bytes {
            let Some((_, old)) = self.entries.pop_front() else {
                break;
            };
            self.used_bytes = self.used_bytes.saturating_sub(Self::size_of(&old));
        }
        self.used_bytes = self.used_bytes.saturating_add(size);
        self.entries.push_back((key, bitmap));
    }

    fn remove_at(&mut self, pos: usize) {
        if let Some((_, old)) = self.entries.remove(pos) {
            self.used_bytes = self.used_bytes.saturating_sub(Self::size_of(&old));
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitmap(byte: u8) -> Bitmap {
        Bitmap {
            width: 2,
            height: 2,
            rgba: vec![byte; 16],
        }
    }

    #[test]
    fn evicts_least_recently_used_by_bytes() {
        let mut cache = BitmapCache::new(100);
        let k1 = CacheKey::new(1, 10, 0);
        let k2 = CacheKey::new(2, 10, 0);
        cache.insert(k1, bitmap(1));
        cache.insert(k2, bitmap(2));
        // Chạm k1 để k1 thành mới nhất.
        assert!(cache.get(k1).is_some());
        cache.insert(CacheKey::new(3, 10, 0), bitmap(3));
        assert!(cache.get(k2).is_none(), "k2 phải bị đẩy ra");
        assert!(cache.get(k1).is_some());
        assert!(cache.used_bytes() <= 100);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn skips_bitmap_larger_than_capacity() {
        let mut cache = BitmapCache::new(16);
        cache.insert(CacheKey::new(1, 1, 1), bitmap(0));
        assert!(cache.is_empty());
    }
}
