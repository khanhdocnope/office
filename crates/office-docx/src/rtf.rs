//! Bộ đọc RTF (Rich Text Format) thuần Rust, chỉ đọc, có giới hạn độ sâu nhóm.

use office_common::{DocSource, OfficeError, OpenContext};
use office_ir::{
    AssetStore, DocumentBody, DocumentIr, DocumentMeta, FlowBlock, FlowDoc, Inline, ParagraphStyle,
    TextStyle, SCHEMA_VERSION,
};

const MAX_GROUP_DEPTH: usize = 64;

#[derive(Debug, Clone)]
struct RtfState {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    uc: usize,
    skip_group: bool,
}

impl Default for RtfState {
    fn default() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            uc: 1,
            skip_group: false,
        }
    }
}

pub(crate) fn open_rtf(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    let bytes = source.read_all_limited(ctx.limits.max_text_bytes)?;
    if !bytes.starts_with(b"{\\rtf") {
        return Err(OfficeError::corrupted("tệp RTF không bắt đầu bằng {\\rtf"));
    }

    let max_text = ctx.limits.max_text_bytes as usize;
    let mut stack: Vec<RtfState> = Vec::with_capacity(16);
    let mut state = RtfState::default();
    let mut blocks: Vec<FlowBlock> = Vec::new();
    let mut current_inlines: Vec<Inline> = Vec::new();
    let mut current_text = String::new();
    let mut current_style = TextStyle::default();
    let mut total_text = 0usize;
    let mut ignorable_next = false;

    let mut i = 0usize;
    let len = bytes.len();

    let flush_run = |text: &mut String, style: &TextStyle, inlines: &mut Vec<Inline>| {
        if !text.is_empty() {
            inlines.push(Inline::Text {
                text: std::mem::take(text),
                style: style.clone(),
            });
        }
    };

    let flush_para = |text: &mut String,
                      style: &TextStyle,
                      inlines: &mut Vec<Inline>,
                      blocks: &mut Vec<FlowBlock>| {
        flush_run(text, style, inlines);
        if !inlines.is_empty() {
            blocks.push(FlowBlock::Paragraph {
                style: ParagraphStyle::default(),
                content: std::mem::take(inlines),
            });
        }
    };

    let update_style =
        |st: &RtfState, text: &mut String, cur: &mut TextStyle, inlines: &mut Vec<Inline>| {
            let changed = cur.bold != st.bold
                || cur.italic != st.italic
                || cur.underline != st.underline
                || cur.strike != st.strike;
            if changed {
                flush_run(text, cur, inlines);
                cur.bold = st.bold;
                cur.italic = st.italic;
                cur.underline = st.underline;
                cur.strike = st.strike;
            }
        };

    while i < len {
        ctx.cancel.check()?;
        let b = bytes[i];
        match b {
            b'{' => {
                if stack.len() >= MAX_GROUP_DEPTH {
                    return Err(OfficeError::limit("độ lồng nhóm RTF vượt giới hạn"));
                }
                stack.push(state.clone());
                ignorable_next = false;
                i += 1;
            }
            b'}' => {
                if let Some(prev) = stack.pop() {
                    state = prev;
                    update_style(
                        &state,
                        &mut current_text,
                        &mut current_style,
                        &mut current_inlines,
                    );
                }
                ignorable_next = false;
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= len {
                    break;
                }
                let next = bytes[i];
                if next == b'\\' || next == b'{' || next == b'}' {
                    if !state.skip_group {
                        current_text.push(next as char);
                        total_text += 1;
                    }
                    i += 1;
                } else if next == b'*' {
                    ignorable_next = true;
                    i += 1;
                } else if next == b'\'' {
                    // Hex escape \'xx (Windows-1252)
                    if i + 2 < len {
                        let hi = hex_val(bytes[i + 1]);
                        let lo = hex_val(bytes[i + 2]);
                        if let (Some(h), Some(l)) = (hi, lo) {
                            if !state.skip_group {
                                let ch = cp1252_to_char((h << 4) | l);
                                current_text.push(ch);
                                total_text += ch.len_utf8();
                            }
                        }
                        i += 3;
                    } else {
                        i += 1;
                    }
                } else if next == b'~' {
                    if !state.skip_group {
                        current_text.push('\u{00A0}');
                    }
                    i += 1;
                } else if next == b'-' || next == b'_' {
                    if next == b'_' && !state.skip_group {
                        current_text.push('-');
                    }
                    i += 1;
                } else if next == b'\n' || next == b'\r' {
                    if !state.skip_group {
                        flush_para(
                            &mut current_text,
                            &current_style,
                            &mut current_inlines,
                            &mut blocks,
                        );
                    }
                    i += 1;
                } else if next.is_ascii_alphabetic() {
                    let word_start = i;
                    while i < len && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&bytes[word_start..i]).unwrap_or("");
                    let mut neg = false;
                    if i < len && bytes[i] == b'-' {
                        neg = true;
                        i += 1;
                    }
                    let num_start = i;
                    while i < len && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    let param: Option<i64> = if i > num_start {
                        let raw = std::str::from_utf8(&bytes[num_start..i])
                            .ok()
                            .and_then(|s| s.parse::<i64>().ok());
                        raw.map(|v| if neg { -v } else { v })
                    } else {
                        None
                    };
                    // Dấu cách đơn ngay sau control word chỉ là dấu kết thúc từ.
                    if i < len && bytes[i] == b' ' {
                        i += 1;
                    }

                    if ignorable_next {
                        state.skip_group = true;
                        ignorable_next = false;
                        continue;
                    }

                    match word {
                        "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "object"
                        | "header" | "headerl" | "headerr" | "headerf" | "footer" | "footerl"
                        | "footerr" | "footerf" | "footnote" | "annotation" | "field"
                        | "fldinst" | "listtable" | "listoverridetable" | "revtbl" | "rsidtbl"
                        | "generator" | "themedata" | "colorschememapping" => {
                            state.skip_group = true;
                        }
                        "uc" => {
                            if let Some(n) = param {
                                state.uc = n.clamp(0, 8) as usize;
                            }
                        }
                        "u" => {
                            if !state.skip_group {
                                if let Some(n) = param {
                                    let code = if n < 0 { (n + 65536) as u32 } else { n as u32 };
                                    if let Some(ch) = char::from_u32(code) {
                                        current_text.push(ch);
                                        total_text += ch.len_utf8();
                                    }
                                }
                            }
                            // Bỏ qua `uc` ký tự fallback sau `\uN`.
                            let mut skipped = 0usize;
                            while skipped < state.uc && i < len {
                                if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'\'' {
                                    i = (i + 4).min(len);
                                } else {
                                    i += 1;
                                }
                                skipped += 1;
                            }
                        }
                        "par" | "pard" if word == "par" => {
                            if !state.skip_group {
                                flush_para(
                                    &mut current_text,
                                    &mut current_style,
                                    &mut current_inlines,
                                    &mut blocks,
                                );
                            }
                        }
                        "line" => {
                            if !state.skip_group {
                                flush_run(&mut current_text, &current_style, &mut current_inlines);
                                current_inlines.push(Inline::LineBreak);
                            }
                        }
                        "tab" => {
                            if !state.skip_group {
                                current_text.push_str("    ");
                            }
                        }
                        "b" => {
                            state.bold = param != Some(0);
                            update_style(
                                &state,
                                &mut current_text,
                                &mut current_style,
                                &mut current_inlines,
                            );
                        }
                        "i" => {
                            state.italic = param != Some(0);
                            update_style(
                                &state,
                                &mut current_text,
                                &mut current_style,
                                &mut current_inlines,
                            );
                        }
                        "ul" => {
                            state.underline = param != Some(0);
                            update_style(
                                &state,
                                &mut current_text,
                                &mut current_style,
                                &mut current_inlines,
                            );
                        }
                        "ulnone" => {
                            state.underline = false;
                            update_style(
                                &state,
                                &mut current_text,
                                &mut current_style,
                                &mut current_inlines,
                            );
                        }
                        "strike" => {
                            state.strike = param != Some(0);
                            update_style(
                                &state,
                                &mut current_text,
                                &mut current_style,
                                &mut current_inlines,
                            );
                        }
                        "plain" => {
                            state.bold = false;
                            state.italic = false;
                            state.underline = false;
                            state.strike = false;
                            update_style(
                                &state,
                                &mut current_text,
                                &mut current_style,
                                &mut current_inlines,
                            );
                        }
                        _ => {}
                    }
                } else {
                    i += 1;
                }
            }
            b'\r' | b'\n' => {
                i += 1;
            }
            _ => {
                if !state.skip_group {
                    let ch = cp1252_to_char(b);
                    current_text.push(ch);
                    total_text += ch.len_utf8();
                    if total_text > max_text {
                        return Err(OfficeError::limit("nội dung RTF vượt giới hạn văn bản"));
                    }
                }
                i += 1;
            }
        }
    }

    flush_para(
        &mut current_text,
        &current_style,
        &mut current_inlines,
        &mut blocks,
    );

    Ok(DocumentIr {
        schema_version: SCHEMA_VERSION,
        meta: DocumentMeta {
            source_format: "rtf".to_string(),
            ..Default::default()
        },
        body: DocumentBody::Flow(FlowDoc { blocks }),
        assets: AssetStore::default(),
    })
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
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
