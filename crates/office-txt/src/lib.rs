//! Bộ đọc TXT và Markdown (tập con) → `FlowDoc`.

use office_common::{
    decode_text, FormatHandler, OfficeError, OpenContext, OpenHint, ProbeResult,
};
use office_common::DocSource;
use office_ir::{
    DocumentBody, DocumentIr, DocumentMeta, FlowBlock, FlowDoc, Inline, ParagraphStyle,
    SCHEMA_VERSION,
};

/// TXT: mỗi dòng là một đoạn văn, giữ nguyên dòng trống ngăn cách.
pub struct TxtHandler;

impl FormatHandler for TxtHandler {
    fn id(&self) -> &'static str {
        "txt"
    }

    fn probe(&self, source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["txt", "text", "log"]) {
            return ProbeResult::Strong;
        }
        // Không có đuôi (hoặc đuôi lạ): chỉ nhận nếu phần đầu là văn bản UTF-8 không có NUL.
        match source.read_head(4096) {
            Ok(head) => {
                if head.is_empty() || head.contains(&0) {
                    return ProbeResult::NoMatch;
                }
                match std::str::from_utf8(&head) {
                    Ok(_) => ProbeResult::Weak,
                    Err(e) if e.error_len().is_none() => ProbeResult::Weak,
                    Err(_) => ProbeResult::NoMatch,
                }
            }
            Err(_) => ProbeResult::NoMatch,
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        let bytes = source.read_all_limited(ctx.limits.max_text_bytes)?;
        let text = decode_text(&bytes);
        let blocks = text_to_blocks(&text);
        Ok(make_ir("txt", blocks))
    }
}

/// Markdown tập con: tiêu đề, đoạn, danh sách, trích dẫn, khối mã, đường kẻ, nhấn mạnh đơn giản.
pub struct MarkdownHandler;

impl FormatHandler for MarkdownHandler {
    fn id(&self) -> &'static str {
        "markdown"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["md", "markdown", "mdown"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        let bytes = source.read_all_limited(ctx.limits.max_text_bytes)?;
        let text = decode_text(&bytes);
        let blocks = markdown_to_blocks(&text);
        Ok(make_ir("markdown", blocks))
    }
}

fn make_ir(format: &str, blocks: Vec<FlowBlock>) -> DocumentIr {
    let meta = DocumentMeta {
        source_format: format.to_string(),
        ..Default::default()
    };
    DocumentIr {
        schema_version: SCHEMA_VERSION,
        meta,
        body: DocumentBody::Flow(FlowDoc { blocks }),
        assets: Default::default(),
    }
}

fn text_to_blocks(text: &str) -> Vec<FlowBlock> {
    let mut blocks = Vec::new();
    for line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        blocks.push(FlowBlock::Paragraph {
            style: ParagraphStyle::default(),
            content: vec![Inline::Text {
                text: line.to_string(),
                style: Default::default(),
            }],
        });
    }
    blocks
}

fn markdown_to_blocks(text: &str) -> Vec<FlowBlock> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut blocks: Vec<FlowBlock> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut in_code = false;
    let mut code: Vec<String> = Vec::new();

    fn flush_para(blocks: &mut Vec<FlowBlock>, para: &mut Vec<String>) {
        if para.is_empty() {
            return;
        }
        let joined = para.join(" ");
        blocks.push(FlowBlock::Paragraph {
            style: ParagraphStyle::default(),
            content: parse_inline(joined.trim()),
        });
        para.clear();
    }

    for line in lines {
        let trimmed = line.trim();
        if in_code {
            if trimmed.starts_with("```") {
                blocks.push(FlowBlock::CodeBlock(code.join("\n")));
                code.clear();
                in_code = false;
            } else {
                code.push(line.to_string());
            }
            continue;
        }
        if trimmed.starts_with("```") {
            flush_para(&mut blocks, &mut para);
            in_code = true;
            continue;
        }
        if trimmed.is_empty() {
            flush_para(&mut blocks, &mut para);
            continue;
        }
        // Tiêu đề ATX
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) {
            let rest = &trimmed[hashes..];
            if rest.starts_with(' ') {
                flush_para(&mut blocks, &mut para);
                blocks.push(FlowBlock::Heading {
                    level: hashes as u8,
                    content: parse_inline(rest.trim()),
                });
                continue;
            }
        }
        // Đường kẻ ngang
        if matches!(trimmed, "---" | "***" | "___") {
            flush_para(&mut blocks, &mut para);
            blocks.push(FlowBlock::HorizontalRule);
            continue;
        }
        // Trích dẫn
        if let Some(rest) = trimmed.strip_prefix("> ") {
            flush_para(&mut blocks, &mut para);
            let inner = markdown_to_blocks(rest);
            blocks.push(FlowBlock::Quote(inner));
            continue;
        }
        // Danh sách không thứ tự
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
            flush_para(&mut blocks, &mut para);
            blocks.push(FlowBlock::ListItem {
                level: 0,
                ordered: false,
                marker: Some("•".to_string()),
                content: parse_inline(trimmed[2..].trim()),
            });
            continue;
        }
        // Danh sách có thứ tự
        let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 {
            let rest = &trimmed[digits..];
            if let Some(item) = rest.strip_prefix(". ") {
                flush_para(&mut blocks, &mut para);
                blocks.push(FlowBlock::ListItem {
                    level: 0,
                    ordered: true,
                    marker: Some(format!("{}.", &trimmed[..digits])),
                    content: parse_inline(item.trim()),
                });
                continue;
            }
        }
        para.push(trimmed.to_string());
    }
    if in_code {
        blocks.push(FlowBlock::CodeBlock(code.join("\n")));
    }
    flush_para(&mut blocks, &mut para);
    blocks
}

fn find_char(chars: &[char], from: usize, target: char) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] == target {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_double_star(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 1 < chars.len() {
        if chars[i] == '*' && chars[i + 1] == '*' {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Phân tích inline tối giản: `**đậm**`, `*nghiêng*`, `` `mã` ``, `[chữ](liên kết)`.
fn parse_inline(text: &str) -> Vec<Inline> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<Inline> = Vec::new();
    let mut buf = String::new();
    let mut i = 0;

    fn flush(out: &mut Vec<Inline>, buf: &mut String) {
        if !buf.is_empty() {
            out.push(Inline::Text {
                text: std::mem::take(buf),
                style: Default::default(),
            });
        }
    }

    while i < chars.len() {
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            if let Some(end) = find_double_star(&chars, i + 2) {
                flush(&mut out, &mut buf);
                let inner: String = chars[i + 2..end].iter().collect();
                let style = office_ir::TextStyle {
                    bold: true,
                    ..Default::default()
                };
                out.push(Inline::Text { text: inner, style });
                i = end + 2;
                continue;
            }
        }
        if chars[i] == '`' {
            if let Some(end) = find_char(&chars, i + 1, '`') {
                flush(&mut out, &mut buf);
                let inner: String = chars[i + 1..end].iter().collect();
                let style = office_ir::TextStyle {
                    code: true,
                    ..Default::default()
                };
                out.push(Inline::Text { text: inner, style });
                i = end + 1;
                continue;
            }
        }
        if chars[i] == '*' {
            if let Some(end) = find_char(&chars, i + 1, '*') {
                if end > i + 1 {
                    flush(&mut out, &mut buf);
                    let inner: String = chars[i + 1..end].iter().collect();
                    let style = office_ir::TextStyle {
                        italic: true,
                        ..Default::default()
                    };
                    out.push(Inline::Text { text: inner, style });
                    i = end + 1;
                    continue;
                }
            }
        }
        if chars[i] == '[' {
            if let Some(close) = find_char(&chars, i + 1, ']') {
                if close + 1 < chars.len() && chars[close + 1] == '(' {
                    if let Some(paren) = find_char(&chars, close + 2, ')') {
                        flush(&mut out, &mut buf);
                        let label: String = chars[i + 1..close].iter().collect();
                        let url: String = chars[close + 2..paren].iter().collect();
                        let style = office_ir::TextStyle {
                            href: Some(url),
                            underline: true,
                            ..Default::default()
                        };
                        out.push(Inline::Text { text: label, style });
                        i = paren + 1;
                        continue;
                    }
                }
            }
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut out, &mut buf);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_headings_lists_and_inline() {
        let blocks = markdown_to_blocks(
            "# Tiêu đề\n\nXin **chào** bạn *nhỏ*\n\n- một\n- hai\n\n1. đầu\n2. sau\n\n```\ncode\n```\n",
        );
        assert!(matches!(blocks[0], FlowBlock::Heading { level: 1, .. }));
        match &blocks[1] {
            FlowBlock::Paragraph { content, .. } => {
                let joined: String = content
                    .iter()
                    .map(|i| match i {
                        Inline::Text { text, .. } => text.clone(),
                        _ => String::new(),
                    })
                    .collect();
                assert_eq!(joined, "Xin chào bạn nhỏ");
                let bold = content.iter().any(|i| match i {
                    Inline::Text { text, style } => text == "chào" && style.bold,
                    _ => false,
                });
                assert!(bold);
            }
            other => panic!("unexpected block: {other:?}"),
        }
        assert!(matches!(
            blocks[2],
            FlowBlock::ListItem { ordered: false, .. }
        ));
        assert!(matches!(
            blocks[3],
            FlowBlock::ListItem { ordered: false, .. }
        ));
        assert!(matches!(
            blocks[4],
            FlowBlock::ListItem { ordered: true, .. }
        ));
        assert!(matches!(blocks[6], FlowBlock::CodeBlock(_)));
    }
}
