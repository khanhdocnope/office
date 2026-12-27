//! Đọc bảng quan hệ `word/_rels/document.xml.rels` cho ảnh nhúng và liên kết.

use std::collections::HashMap;

use office_common::{attr, parse_xml, Limits, OfficeError};

#[derive(Debug, Clone)]
pub(crate) struct Relationship {
    pub target: String,
    pub is_image: bool,
    pub is_hyperlink: bool,
    pub external: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Rels {
    map: HashMap<String, Relationship>,
}

impl Rels {
    pub fn parse(xml: &str, limits: &Limits) -> Result<Self, OfficeError> {
        let doc = parse_xml(xml, limits)?;
        let mut map = HashMap::new();
        for node in doc.descendants() {
            if !node.is_element() || node.tag_name().name() != "Relationship" {
                continue;
            }
            let Some(id) = attr(node, "Id") else {
                continue;
            };
            let Some(target) = attr(node, "Target") else {
                continue;
            };
            let rel_type = attr(node, "Type").unwrap_or("");
            let external = attr(node, "TargetMode")
                .map(|m| m.eq_ignore_ascii_case("External"))
                .unwrap_or(false);
            let is_image = rel_type.ends_with("/image");
            let is_hyperlink = rel_type.ends_with("/hyperlink");
            if !is_image && !is_hyperlink {
                continue;
            }
            map.insert(
                id.to_string(),
                Relationship {
                    target: target.to_string(),
                    is_image,
                    is_hyperlink,
                    external,
                },
            );
        }
        Ok(Self { map })
    }

    /// Trả về đường dẫn chuẩn hóa trong zip cho ảnh nội bộ (ví dụ `word/media/image1.png`).
    pub fn image_path(&self, rel_id: &str) -> Option<String> {
        let rel = self.map.get(rel_id)?;
        if !rel.is_image || rel.external {
            return None;
        }
        normalize_word_target(&rel.target)
    }

    /// Trả về URL liên kết chỉ để hiển thị (bỏ qua scheme nguy hiểm).
    pub fn hyperlink(&self, rel_id: &str) -> Option<String> {
        let rel = self.map.get(rel_id)?;
        if !rel.is_hyperlink || !rel.external {
            return None;
        }
        let target = rel.target.trim();
        let lower = target.to_ascii_lowercase();
        if lower.starts_with("https://")
            || lower.starts_with("http://")
            || lower.starts_with("mailto:")
        {
            Some(target.to_string())
        } else {
            None
        }
    }
}

/// Ghép đường dẫn tương đối theo thư mục `word/` và chặn leo thư mục (`..`).
fn normalize_word_target(raw: &str) -> Option<String> {
    let cleaned = raw.trim().replace('\\', "/");
    if cleaned.is_empty() || cleaned.contains("://") {
        return None;
    }
    let mut parts: Vec<&str> = if cleaned.starts_with('/') {
        Vec::new()
    } else {
        vec!["word"]
    };
    for seg in cleaned.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_media_and_blocks_traversal() {
        assert_eq!(
            normalize_word_target("media/image1.png").as_deref(),
            Some("word/media/image1.png")
        );
        assert_eq!(
            normalize_word_target("/word/media/image2.jpg").as_deref(),
            Some("word/media/image2.jpg")
        );
        assert_eq!(normalize_word_target("../../etc/passwd"), None);
    }
}
