//! Đọc `word/styles.xml` và `word/numbering.xml` (best-effort) cho DOCX.

use std::collections::HashMap;

use office_common::{attr, child, parse_xml, Limits, OfficeError};
use office_ir::{Align, TextStyle};
use roxmltree::Node;

#[derive(Debug, Clone, Default)]
pub(crate) struct ParagraphStyleDef {
    pub based_on: Option<String>,
    pub heading_level: Option<u8>,
    pub align: Option<Align>,
    pub run_style: TextStyle,
}

#[derive(Debug, Default)]
pub(crate) struct StyleSheet {
    styles: HashMap<String, ParagraphStyleDef>,
    default_run: TextStyle,
}

impl StyleSheet {
    pub fn parse(xml: &str, limits: &Limits) -> Result<Self, OfficeError> {
        let doc = parse_xml(xml, limits)?;
        let mut sheet = Self::default();
        for node in doc.descendants() {
            if !node.is_element() {
                continue;
            }
            match node.tag_name().name() {
                "rPrDefault" => {
                    if let Some(rpr) = child(node, "rPr") {
                        apply_run_props(&mut sheet.default_run, rpr);
                    }
                }
                "style" => {
                    let Some(style_id) = attr(node, "styleId") else {
                        continue;
                    };
                    let mut def = ParagraphStyleDef {
                        based_on: child(node, "basedOn")
                            .and_then(|n| attr(n, "val"))
                            .map(str::to_string),
                        ..Default::default()
                    };
                    let name = child(node, "name")
                        .and_then(|n| attr(n, "val"))
                        .unwrap_or("");
                    def.heading_level =
                        heading_from_name(name).or_else(|| heading_from_style_id(style_id));
                    if let Some(ppr) = child(node, "pPr") {
                        if let Some(jc) = child(ppr, "jc").and_then(|n| attr(n, "val")) {
                            def.align = parse_align(jc);
                        }
                        if def.heading_level.is_none() {
                            if let Some(lvl) = child(ppr, "outlineLvl")
                                .and_then(|n| attr(n, "val"))
                                .and_then(|v| v.parse::<u8>().ok())
                            {
                                if lvl < 6 {
                                    def.heading_level = Some(lvl + 1);
                                }
                            }
                        }
                    }
                    if let Some(rpr) = child(node, "rPr") {
                        apply_run_props(&mut def.run_style, rpr);
                    }
                    sheet.styles.insert(style_id.to_string(), def);
                }
                _ => {}
            }
        }
        Ok(sheet)
    }

    pub fn heading_level(&self, style_id: &str) -> Option<u8> {
        let mut current = Some(style_id);
        for _ in 0..8 {
            let id = current?;
            let def = self.styles.get(id)?;
            if let Some(lvl) = def.heading_level {
                return Some(lvl);
            }
            current = def.based_on.as_deref();
        }
        heading_from_style_id(style_id)
    }

    pub fn align(&self, style_id: &str) -> Option<Align> {
        let mut current = Some(style_id);
        for _ in 0..8 {
            let id = current?;
            let def = self.styles.get(id)?;
            if let Some(a) = def.align {
                return Some(a);
            }
            current = def.based_on.as_deref();
        }
        None
    }

    pub fn resolve_run_style(
        &self,
        p_style_id: Option<&str>,
        r_style_id: Option<&str>,
    ) -> TextStyle {
        let mut out = self.default_run.clone();
        if let Some(pid) = p_style_id {
            self.apply_chain(&mut out, pid);
        }
        if let Some(rid) = r_style_id {
            self.apply_chain(&mut out, rid);
        }
        out
    }

    fn apply_chain(&self, out: &mut TextStyle, style_id: &str) {
        let mut chain = Vec::new();
        let mut cur = Some(style_id);
        for _ in 0..8 {
            let Some(id) = cur else { break };
            let Some(def) = self.styles.get(id) else {
                break;
            };
            chain.push(&def.run_style);
            cur = def.based_on.as_deref();
        }
        for s in chain.into_iter().rev() {
            merge_text_style(out, s);
        }
    }
}

fn merge_text_style(dst: &mut TextStyle, src: &TextStyle) {
    if src.bold {
        dst.bold = true;
    }
    if src.italic {
        dst.italic = true;
    }
    if src.underline {
        dst.underline = true;
    }
    if src.strike {
        dst.strike = true;
    }
    if src.superscript {
        dst.superscript = true;
    }
    if src.subscript {
        dst.subscript = true;
    }
    if src.size_pt.is_some() {
        dst.size_pt = src.size_pt;
    }
    if src.color.is_some() {
        dst.color = src.color;
    }
    if src.highlight.is_some() {
        dst.highlight = src.highlight;
    }
    if src.font.is_some() {
        dst.font = src.font.clone();
    }
}

pub(crate) fn heading_from_name(name: &str) -> Option<u8> {
    let lower = name.trim().to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    for prefix in ["heading ", "tiêu đề "] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            if let Ok(n) = rest.trim().parse::<u8>() {
                if (1..=6).contains(&n) {
                    return Some(n);
                }
            }
        }
    }
    None
}

pub(crate) fn heading_from_style_id(id: &str) -> Option<u8> {
    let lower = id.trim().to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    for prefix in ["heading", "tiêuđề", "tieude", "h"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            if rest.len() == 1 {
                if let Ok(n) = rest.parse::<u8>() {
                    if (1..=6).contains(&n) {
                        return Some(n);
                    }
                }
            }
        }
    }
    None
}

pub(crate) fn parse_align(val: &str) -> Option<Align> {
    match val {
        "left" | "start" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" | "end" => Some(Align::Right),
        "both" | "distribute" => Some(Align::Justify),
        _ => None,
    }
}

fn on_flag(node: Node<'_, '_>) -> bool {
    match attr(node, "val") {
        None => true,
        Some(v) => !matches!(
            v.to_ascii_lowercase().as_str(),
            "0" | "false" | "off" | "none"
        ),
    }
}

/// Áp dụng các thuộc tính `<w:rPr>` lên `TextStyle`.
pub(crate) fn apply_run_props(style: &mut TextStyle, rpr: Node<'_, '_>) {
    for n in rpr.children().filter(|c| c.is_element()) {
        match n.tag_name().name() {
            "b" => style.bold = on_flag(n),
            "i" => style.italic = on_flag(n),
            "u" => style.underline = on_flag(n),
            "strike" | "dstrike" => style.strike = on_flag(n),
            "sz" => {
                if let Some(half_pt) = attr(n, "val").and_then(|v| v.parse::<f32>().ok()) {
                    if half_pt > 0.0 {
                        style.size_pt = Some((half_pt / 2.0).clamp(4.0, 200.0));
                    }
                }
            }
            "color" => {
                if let Some(hex) = attr(n, "val").and_then(parse_hex_rgb) {
                    style.color = Some(hex);
                }
            }
            "highlight" => {
                if let Some(hl) = attr(n, "val").and_then(parse_highlight) {
                    style.highlight = Some(hl);
                }
            }
            "vertAlign" => match attr(n, "val") {
                Some("superscript") => {
                    style.superscript = true;
                    style.subscript = false;
                }
                Some("subscript") => {
                    style.subscript = true;
                    style.superscript = false;
                }
                _ => {
                    style.superscript = false;
                    style.subscript = false;
                }
            },
            "rFonts" => {
                let font = attr(n, "ascii")
                    .or_else(|| attr(n, "hAnsi"))
                    .or_else(|| attr(n, "cs"));
                if let Some(f) = font.filter(|s| !s.trim().is_empty()) {
                    style.font = Some(f.to_string());
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn parse_hex_rgb(val: &str) -> Option<u32> {
    let s = val.trim().trim_start_matches('#');
    if s.eq_ignore_ascii_case("auto") || s.len() != 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

fn parse_highlight(val: &str) -> Option<u32> {
    match val {
        "yellow" => Some(0xFFF59D),
        "green" => Some(0xA5D6A7),
        "cyan" => Some(0x80DEEA),
        "magenta" => Some(0xF48FB1),
        "blue" => Some(0x90CAF9),
        "red" => Some(0xEF9A9A),
        "darkBlue" => Some(0x3B82F6),
        "darkCyan" => Some(0x06B6D4),
        "darkGreen" => Some(0x22C55E),
        "darkMagenta" => Some(0xEC4899),
        "darkRed" => Some(0xEF4444),
        "darkYellow" => Some(0xEAB308),
        "darkGray" => Some(0x9CA3AF),
        "lightGray" => Some(0xE5E7EB),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Numbering (`word/numbering.xml`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct LevelDef {
    pub ordered: bool,
    pub num_fmt: String,
    pub bullet_text: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct Numbering {
    abstracts: HashMap<String, HashMap<u8, LevelDef>>,
    nums: HashMap<String, String>,
}

impl Numbering {
    pub fn parse(xml: &str, limits: &Limits) -> Result<Self, OfficeError> {
        let doc = parse_xml(xml, limits)?;
        let mut out = Self::default();
        for node in doc.descendants().filter(|n| n.is_element()) {
            match node.tag_name().name() {
                "abstractNum" => {
                    let Some(id) = attr(node, "abstractNumId") else {
                        continue;
                    };
                    let mut levels = HashMap::new();
                    for lvl in node
                        .children()
                        .filter(|c| c.is_element() && c.tag_name().name() == "lvl")
                    {
                        let Some(ilvl) = attr(lvl, "ilvl").and_then(|v| v.parse::<u8>().ok())
                        else {
                            continue;
                        };
                        let fmt = child(lvl, "numFmt")
                            .and_then(|n| attr(n, "val"))
                            .unwrap_or("bullet");
                        let ordered = !matches!(fmt, "bullet" | "none");
                        let bullet_text = if ordered {
                            None
                        } else {
                            let raw = child(lvl, "lvlText").and_then(|n| attr(n, "val"));
                            Some(normalize_bullet(raw, ilvl))
                        };
                        levels.insert(
                            ilvl,
                            LevelDef {
                                ordered,
                                num_fmt: fmt.to_string(),
                                bullet_text,
                            },
                        );
                    }
                    out.abstracts.insert(id.to_string(), levels);
                }
                "num" => {
                    let Some(num_id) = attr(node, "numId") else {
                        continue;
                    };
                    if let Some(abs_id) = child(node, "abstractNumId").and_then(|n| attr(n, "val"))
                    {
                        out.nums.insert(num_id.to_string(), abs_id.to_string());
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }

    pub fn level_def(&self, num_id: &str, ilvl: u8) -> Option<&LevelDef> {
        let abs_id = self.nums.get(num_id)?;
        let levels = self.abstracts.get(abs_id)?;
        levels.get(&ilvl).or_else(|| levels.get(&0))
    }
}

fn normalize_bullet(raw: Option<&str>, ilvl: u8) -> String {
    match raw {
        Some(s) if !s.trim().is_empty() => {
            // Một số font Symbol dùng ký tự vùng riêng (Private Use Area) cho chấm tròn.
            let ch = s.chars().next().unwrap_or('•');
            let code = ch as u32;
            if (0xF000..=0xF8FF).contains(&code) {
                match ilvl % 3 {
                    0 => "•".to_string(),
                    1 => "◦".to_string(),
                    _ => "▪".to_string(),
                }
            } else {
                s.to_string()
            }
        }
        _ => match ilvl % 3 {
            0 => "•".to_string(),
            1 => "◦".to_string(),
            _ => "▪".to_string(),
        },
    }
}

pub(crate) fn format_ordered_marker(index: u32, fmt: &str) -> String {
    match fmt {
        "lowerLetter" => format!("{}.", index_to_alpha(index, false)),
        "upperLetter" => format!("{}.", index_to_alpha(index, true)),
        "lowerRoman" => format!("{}.", index_to_roman(index).to_ascii_lowercase()),
        "upperRoman" => format!("{}.", index_to_roman(index)),
        _ => format!("{index}."),
    }
}

fn index_to_alpha(n: u32, upper: bool) -> String {
    let base = if upper { b'A' } else { b'a' };
    let idx = n.saturating_sub(1) % 26;
    char::from(base + idx as u8).to_string()
}

fn index_to_roman(mut n: u32) -> String {
    if n == 0 || n > 3999 {
        return n.to_string();
    }
    const MAP: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for &(val, sym) in MAP {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    out
}
