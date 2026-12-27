//! Style XLSX (`styles.xml`) và định dạng hiển thị số/ngày/tiền tệ/percent.

use std::collections::HashMap;

use calamine::Data;
use office_common::{attr, child, children_named, parse_xml, Limits, OfficeError};
use office_ir::{
    CellStyle, CellValue, HAlign, NumFmtKind, VAlign, BORDER_BOTTOM, BORDER_LEFT, BORDER_RIGHT,
    BORDER_TOP,
};

#[derive(Debug, Clone, Default)]
pub(crate) struct FormatSpec {
    pub kind: NumFmtKind,
    pub code: Option<String>,
    pub decimals: usize,
    pub grouping: bool,
    pub currency_prefix: Option<String>,
    pub currency_suffix: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ResolvedStyle {
    pub cell: CellStyle,
    pub format: FormatSpec,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Styles {
    xfs: Vec<ResolvedStyle>,
}

impl Styles {
    pub fn resolve(&self, idx: u32) -> ResolvedStyle {
        self.xfs
            .get(idx as usize)
            .cloned()
            .unwrap_or_else(|| self.xfs.first().cloned().unwrap_or_default())
    }
}

pub(crate) fn parse_styles(text: &str, limits: &Limits) -> Result<Styles, OfficeError> {
    let doc = parse_xml(text, limits)?;
    let root = doc.root_element();
    let mut num_fmts: HashMap<u32, String> = HashMap::new();
    if let Some(nf) = child(root, "numFmts") {
        for n in children_named(nf, "numFmt") {
            if let (Some(id), Some(code)) = (attr(n, "numFmtId"), attr(n, "formatCode")) {
                if let Ok(id) = id.parse::<u32>() {
                    num_fmts.insert(id, code.to_string());
                }
            }
        }
    }
    let mut fonts: Vec<FontInfo> = Vec::new();
    if let Some(f) = child(root, "fonts") {
        for font in children_named(f, "font") {
            fonts.push(parse_font(font));
        }
    }
    let mut fills: Vec<Option<u32>> = Vec::new();
    if let Some(f) = child(root, "fills") {
        for fill in children_named(f, "fill") {
            let color = child(fill, "patternFill")
                .filter(|pf| attr(*pf, "patternType") == Some("solid"))
                .and_then(|pf| child(pf, "fgColor"))
                .and_then(parse_color);
            fills.push(color);
        }
    }
    let mut borders: Vec<u8> = Vec::new();
    if let Some(b) = child(root, "borders") {
        for border in children_named(b, "border") {
            let mut mask = 0u8;
            if has_side(border, "left") {
                mask |= BORDER_LEFT;
            }
            if has_side(border, "right") {
                mask |= BORDER_RIGHT;
            }
            if has_side(border, "top") {
                mask |= BORDER_TOP;
            }
            if has_side(border, "bottom") {
                mask |= BORDER_BOTTOM;
            }
            borders.push(mask);
        }
    }
    let mut xfs = Vec::new();
    if let Some(cell_xfs) = office_common::descendant(root, "cellXfs") {
        for xf in children_named(cell_xfs, "xf") {
            let num_fmt_id = attr(xf, "numFmtId")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let font_id = attr(xf, "fontId")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            let fill_id = attr(xf, "fillId")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            let border_id = attr(xf, "borderId")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            let mut cell = CellStyle::default();
            if let Some(font) = fonts.get(font_id) {
                cell.bold = font.bold;
                cell.italic = font.italic;
                cell.underline = font.underline;
                cell.size_pt = font.size_pt;
                cell.color = font.color;
            }
            if let Some(Some(fill)) = fills.get(fill_id) {
                cell.fill = Some(*fill);
            }
            if let Some(mask) = borders.get(border_id) {
                cell.borders = *mask;
            }
            if let Some(al) = child(xf, "alignment") {
                cell.h_align = match attr(al, "horizontal") {
                    Some("center") | Some("centerContinuous") => Some(HAlign::Center),
                    Some("right") => Some(HAlign::Right),
                    Some("left") | Some("justify") | Some("distributed") => Some(HAlign::Left),
                    _ => None,
                };
                cell.v_align = match attr(al, "vertical") {
                    Some("top") => Some(VAlign::Top),
                    Some("bottom") => Some(VAlign::Bottom),
                    Some("center") => Some(VAlign::Center),
                    _ => None,
                };
                cell.wrap = matches!(attr(al, "wrapText"), Some("1") | Some("true"));
            }
            let custom = num_fmts.get(&num_fmt_id).cloned();
            let format = build_format(num_fmt_id, custom.as_deref());
            cell.num_fmt = format.kind;
            xfs.push(ResolvedStyle { cell, format });
        }
    }
    if xfs.is_empty() {
        xfs.push(ResolvedStyle::default());
    }
    Ok(Styles { xfs })
}

struct FontInfo {
    bold: bool,
    italic: bool,
    underline: bool,
    size_pt: Option<f32>,
    color: Option<u32>,
}

fn parse_font(font: roxmltree::Node<'_, '_>) -> FontInfo {
    let flag = |name: &str| -> bool {
        child(font, name)
            .map(|n| !matches!(attr(n, "val"), Some("0") | Some("false") | Some("none")))
            .unwrap_or(false)
    };
    FontInfo {
        bold: flag("b"),
        italic: flag("i"),
        underline: flag("u"),
        size_pt: child(font, "sz")
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<f32>().ok()),
        color: child(font, "color").and_then(parse_color),
    }
}

fn has_side(border: roxmltree::Node<'_, '_>, side: &str) -> bool {
    child(border, side)
        .and_then(|n| attr(n, "style"))
        .map(|s| s != "none")
        .unwrap_or(false)
}

fn parse_color(node: roxmltree::Node<'_, '_>) -> Option<u32> {
    if let Some(rgb) = attr(node, "rgb") {
        return parse_hex_color(rgb);
    }
    if let Some(idx) = attr(node, "indexed").and_then(|v| v.parse::<u32>().ok()) {
        return indexed_color(idx);
    }
    None
}

pub(crate) fn parse_hex_color(rgb: &str) -> Option<u32> {
    let hex = rgb.trim().trim_start_matches('#');
    let hex6 = if hex.len() == 8 {
        &hex[2..]
    } else if hex.len() == 6 {
        hex
    } else {
        return None;
    };
    u32::from_str_radix(hex6, 16).ok()
}

fn indexed_color(idx: u32) -> Option<u32> {
    let palette = [
        0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x000000,
        0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x800000, 0x008000,
        0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0, 0x808080, 0x9999FF, 0x993366, 0xFFFFCC,
        0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, 0x000080, 0xFF00FF, 0xFFFF00, 0x00FFFF,
        0x800080, 0x800000, 0x008080, 0x0000FF, 0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99, 0x99CCFF,
        0xFF99CC, 0xCC99FF, 0xFFCC99, 0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900, 0xFF6600,
        0x666699, 0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399,
        0x333333,
    ];
    palette.get(idx as usize).copied()
}

fn builtin_format(id: u32) -> Option<(&'static str, NumFmtKind)> {
    use NumFmtKind::*;
    Some(match id {
        0 => ("General", General),
        1 => ("0", Number),
        2 => ("0.00", Number),
        3 => ("#,##0", Number),
        4 => ("#,##0.00", Number),
        5 => ("$#,##0", Currency),
        6 => ("$#,##0.00", Currency),
        7 => ("$#,##0.00", Currency),
        8 => ("$#,##0.00", Currency),
        9 => ("0%", Percent),
        10 => ("0.00%", Percent),
        11 => ("0.00E+00", Number),
        12 => ("# ?/?", Number),
        13 => ("# ??/??", Number),
        14 => ("mm-dd-yy", Date),
        15 => ("d-mmm-yy", Date),
        16 => ("d-mmm", Date),
        17 => ("mmm-yy", Date),
        18 => ("h:mm AM/PM", Time),
        19 => ("h:mm:ss AM/PM", Time),
        20 => ("h:mm", Time),
        21 => ("h:mm:ss", Time),
        22 => ("m/d/yy h:mm", Date),
        37..=40 => ("#,##0", Currency),
        41..=44 => ("#,##0", Currency),
        45 => ("mm:ss", Time),
        46 => ("[h]:mm:ss", Time),
        47 => ("mmss.0", Time),
        48 => ("##0.0E+0", Number),
        49 => ("@", Text),
        27..=36 => ("yyyy-mm-dd", Date),
        _ => return None,
    })
}

fn build_format(id: u32, custom: Option<&str>) -> FormatSpec {
    let (code, kind) = if let Some(code) = custom {
        let kind = classify_format(code);
        (Some(code.to_string()), kind)
    } else if let Some((code, kind)) = builtin_format(id) {
        (Some(code.to_string()), kind)
    } else {
        (None, NumFmtKind::General)
    };
    let mut spec = FormatSpec {
        kind,
        code,
        ..Default::default()
    };
    if let Some(code) = spec.code.as_deref() {
        let section = first_section(code);
        spec.decimals = decimals_of(section);
        spec.grouping = section.contains(',');
        let (prefix, suffix) = currency_parts(section);
        spec.currency_prefix = prefix;
        spec.currency_suffix = suffix;
        if spec.kind == NumFmtKind::Currency
            && spec.currency_prefix.is_none()
            && spec.currency_suffix.is_none()
        {
            spec.currency_prefix = Some("$".to_string());
        }
    }
    spec
}

fn strip_quoted(code: &str) -> String {
    let mut out = String::new();
    let mut chars = code.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                for c in chars.by_ref() {
                    if c == '"' {
                        break;
                    }
                }
            }
            '\\' => {
                let _ = chars.next();
            }
            '[' => {
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

fn classify_format(code: &str) -> NumFmtKind {
    use NumFmtKind::*;
    let lower = strip_quoted(code).to_ascii_lowercase();
    if lower.is_empty() || lower == "general" {
        return General;
    }
    if lower.contains('%') {
        return Percent;
    }
    let raw = first_section(code);
    if raw.contains('$')
        || raw.contains('€')
        || raw.contains('£')
        || raw.contains('¥')
        || raw.contains('₫')
        || lower.contains("usd")
        || lower.contains("vnd")
    {
        return Currency;
    }
    let has_placeholder = lower.contains('#') || lower.contains('0');
    let has_date = lower.contains('y') || lower.contains('d') || lower.contains("mmm");
    let has_time = (lower.contains('h') && lower.contains(':'))
        || (lower.contains('s') && lower.contains(':'));
    if (has_date || has_time) && !has_placeholder {
        if has_date && has_time {
            return Date;
        }
        if has_time {
            return Time;
        }
        return Date;
    }
    if lower.contains('@') && !has_placeholder {
        return Text;
    }
    if has_placeholder || lower.contains('?') {
        return Number;
    }
    General
}

fn first_section(code: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in code.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => return &code[..idx],
            _ => {}
        }
    }
    code
}

fn decimals_of(section: &str) -> usize {
    let mut in_quotes = false;
    let mut escaped = false;
    let mut after_dot = false;
    let mut count = 0usize;
    for ch in section.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            continue;
        }
        if in_quotes {
            continue;
        }
        if ch == '.' {
            after_dot = true;
            continue;
        }
        if after_dot {
            if ch == '0' || ch == '?' {
                count += 1;
            } else if ch != '#' {
                break;
            }
        }
    }
    count
}

fn currency_parts(section: &str) -> (Option<String>, Option<String>) {
    let symbols = ['$', '€', '£', '¥', '₫'];
    let first_ph = section.find(['#', '0']).unwrap_or(section.len());
    for (idx, ch) in section.char_indices() {
        if symbols.contains(&ch) {
            if idx < first_ph {
                return (Some(ch.to_string()), None);
            }
            return (None, Some(ch.to_string()));
        }
    }
    let lower = section.to_ascii_lowercase();
    for word in ["usd", "vnd"] {
        if let Some(pos) = lower.find(word) {
            let text = if word == "usd" { "$" } else { "₫" };
            if pos < first_ph {
                return (Some(text.to_string()), None);
            }
            return (None, Some(text.to_string()));
        }
    }
    (None, None)
}

// ---------------------------------------------------------------------------
// Định dạng giá trị ô
// ---------------------------------------------------------------------------

pub(crate) fn format_cell(
    data: &Data,
    style: &ResolvedStyle,
    date1904: bool,
) -> (CellValue, String) {
    match data {
        Data::Empty => (CellValue::Empty, String::new()),
        Data::String(s) => (CellValue::Text(s.clone()), s.clone()),
        Data::Bool(b) => (
            CellValue::Bool(*b),
            if *b { "TRUE" } else { "FALSE" }.to_string(),
        ),
        Data::Int(i) => {
            let v = *i as f64;
            numeric_cell(v, style, date1904)
        }
        Data::Float(f) => numeric_cell(*f, style, date1904),
        Data::DateTime(dt) => {
            if dt.is_duration() {
                let s = dt.to_string();
                (CellValue::Text(s.clone()), s)
            } else {
                let serial = dt.as_f64();
                let display = date_display(serial, style, date1904);
                (CellValue::DateTime(serial), display)
            }
        }
        Data::DateTimeIso(s) => (CellValue::Text(s.clone()), s.clone()),
        Data::DurationIso(s) => (CellValue::Text(s.clone()), s.clone()),
        Data::Error(e) => {
            let s = e.to_string();
            (CellValue::Error(s.clone()), s)
        }
    }
}

fn numeric_cell(v: f64, style: &ResolvedStyle, date1904: bool) -> (CellValue, String) {
    if !v.is_finite() {
        return (CellValue::Number(v), general_number(v));
    }
    match style.format.kind {
        NumFmtKind::Date | NumFmtKind::Time => {
            let display = date_display(v, style, date1904);
            (CellValue::DateTime(v), display)
        }
        _ => (CellValue::Number(v), format_number(v, &style.format)),
    }
}

fn date_display(serial: f64, style: &ResolvedStyle, date1904: bool) -> String {
    let code = match style.format.kind {
        NumFmtKind::Date | NumFmtKind::Time => style
            .format
            .code
            .clone()
            .unwrap_or_else(|| "dd/mm/yyyy".to_string()),
        _ => {
            let frac = serial - serial.floor();
            if frac.abs() > 0.00001 {
                "dd/mm/yyyy hh:mm".to_string()
            } else {
                "dd/mm/yyyy".to_string()
            }
        }
    };
    format_date_serial(serial, &code, date1904)
}

pub(crate) fn format_number(v: f64, fmt: &FormatSpec) -> String {
    use NumFmtKind::*;
    match fmt.kind {
        General | Text => general_number(v),
        Number => fixed_grouped(v, fmt.decimals, fmt.grouping),
        Percent => {
            let body = fixed_grouped(v * 100.0, fmt.decimals, fmt.grouping);
            format!("{body}%")
        }
        Currency => {
            let prefix = fmt.currency_prefix.as_deref().unwrap_or("");
            let suffix = fmt.currency_suffix.as_deref().unwrap_or("");
            let body = fixed_grouped(v.abs(), fmt.decimals, true);
            let sign = if v.is_sign_negative() && body.chars().any(|c| ('1'..='9').contains(&c)) {
                "-"
            } else {
                ""
            };
            format!("{sign}{prefix}{body}{suffix}")
        }
        Date | Time => format_date_serial(v, fmt.code.as_deref().unwrap_or("dd/mm/yyyy"), false),
    }
}

fn general_number(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() {
            "NaN".to_string()
        } else if v.is_sign_negative() {
            "-∞".to_string()
        } else {
            "∞".to_string()
        };
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let abs = v.abs();
    if v.fract() == 0.0 && abs < 1e15 {
        format!("{v:.0}")
    } else if !(1e-6..1e15).contains(&abs) {
        format!("{v:E}")
    } else {
        format!("{v}")
    }
}

fn fixed_grouped(v: f64, decimals: usize, grouping: bool) -> String {
    if !v.is_finite() {
        return general_number(v);
    }
    let rounded = format!("{:.*}", decimals, v.abs());
    let (int_part, frac_part) = match rounded.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rounded.as_str(), None),
    };
    let negative = v.is_sign_negative()
        && (int_part.chars().any(|c| c != '0')
            || frac_part.unwrap_or("").chars().any(|c| c != '0'));
    let mut grouped = String::new();
    if grouping {
        let len = int_part.len();
        for (i, ch) in int_part.chars().enumerate() {
            if i > 0 && (len - i) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(ch);
        }
    } else {
        grouped.push_str(int_part);
    }
    if let Some(frac) = frac_part {
        grouped.push('.');
        grouped.push_str(frac);
    }
    if negative {
        format!("-{grouped}")
    } else {
        grouped
    }
}

// ---------------------------------------------------------------------------
// Mẫu định dạng ngày/giờ
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum DateToken {
    Lit(String),
    Year(usize),
    Month(usize),
    Day(usize),
    Hour(usize),
    Minute(usize),
    Second(usize),
    AmPm,
}

fn parse_date_pattern(code: &str) -> Vec<DateToken> {
    let section = first_section(code);
    let lower_all = strip_quoted(section).to_ascii_lowercase();
    let has_ampm = lower_all.contains("am/pm") || lower_all.contains("a/p");
    let chars: Vec<char> = section.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    let mut prev_time = false;
    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '"' => {
                i += 1;
                let mut lit = String::new();
                while i < chars.len() && chars[i] != '"' {
                    lit.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
                tokens.push(DateToken::Lit(lit));
            }
            '\\' => {
                i += 1;
                if i < chars.len() {
                    tokens.push(DateToken::Lit(chars[i].to_string()));
                    i += 1;
                }
            }
            '_' | '*' => {
                i += 2;
            }
            '[' => {
                let mut content = String::new();
                i += 1;
                while i < chars.len() && chars[i] != ']' {
                    content.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
                let lc = content.to_ascii_lowercase();
                if lc.starts_with('h') && lc.chars().all(|c| c == 'h') {
                    tokens.push(DateToken::Hour(lc.len().max(1)));
                    prev_time = true;
                } else if lc.starts_with('m') && lc.chars().all(|c| c == 'm') {
                    tokens.push(DateToken::Minute(lc.len().max(1)));
                    prev_time = true;
                } else if lc.starts_with('s') && lc.chars().all(|c| c == 's') {
                    tokens.push(DateToken::Second(lc.len().max(1)));
                    prev_time = true;
                }
            }
            'a' | 'A' => {
                let rest: String = chars[i..chars.len().min(i + 5)]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                if rest.starts_with("am/pm") {
                    tokens.push(DateToken::AmPm);
                    i += 5;
                } else if rest.starts_with("a/p") {
                    tokens.push(DateToken::AmPm);
                    i += 3;
                } else {
                    tokens.push(DateToken::Lit(ch.to_string()));
                    i += 1;
                }
            }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                let lc = ch.to_ascii_lowercase();
                let mut len = 0usize;
                while i + len < chars.len() && chars[i + len].to_ascii_lowercase() == lc {
                    len += 1;
                }
                i += len;
                match lc {
                    'y' => tokens.push(DateToken::Year(len)),
                    'd' => tokens.push(DateToken::Day(len)),
                    'h' => {
                        tokens.push(DateToken::Hour(len));
                        prev_time = true;
                    }
                    's' => {
                        tokens.push(DateToken::Second(len));
                        prev_time = true;
                    }
                    'm' => {
                        // Sau 'h' hoặc trước 's' là phút; còn lại là tháng.
                        let after = chars[i..]
                            .iter()
                            .map(|c| c.to_ascii_lowercase())
                            .find(|c| c.is_ascii_alphabetic());
                        let minute = prev_time || after == Some('s');
                        if minute {
                            tokens.push(DateToken::Minute(len));
                            prev_time = true;
                        } else {
                            tokens.push(DateToken::Month(len));
                            prev_time = false;
                        }
                    }
                    _ => {}
                }
            }
            _ => {
                tokens.push(DateToken::Lit(ch.to_string()));
                i += 1;
                if ch != ' ' && ch != ':' && ch != '/' && ch != '-' && ch != '.' {
                    prev_time = false;
                }
            }
        }
    }
    if has_ampm && !tokens.iter().any(|t| matches!(t, DateToken::AmPm)) {
        tokens.push(DateToken::Lit(" AM/PM".to_string()));
    }
    tokens
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

fn weekday_from_days(z: i64) -> usize {
    // 1970-01-01 là thứ Năm (4) nếu 0 = Chủ nhật.
    ((z + 4).rem_euclid(7)) as usize
}

struct DateParts {
    year: i32,
    month: u32,
    day: u32,
    weekday: usize,
    hour: u32,
    minute: u32,
    second: u32,
}

fn serial_to_parts(serial: f64, date1904: bool) -> DateParts {
    let serial = if serial.is_finite() { serial } else { 0.0 };
    let floor = serial.floor();
    let days = floor as i64;
    let mut frac = serial - floor;
    if frac < 0.0 {
        frac += 1.0;
    }
    let epoch_days = if date1904 {
        days + 1_461 // 1904-01-01 cách 1899-12-31 đúng 1461 ngày
    } else if days > 60 {
        days - 1
    } else {
        days
    };
    // 1899-12-31 có số ngày Unix là -25568.
    let z = epoch_days - 25_568;
    let (year, month, day) = civil_from_days(z);
    let weekday = weekday_from_days(z);
    let total_secs = (frac * 86_400.0).round() as u64;
    let total_secs = total_secs.min(86_399);
    DateParts {
        year,
        month,
        day,
        weekday,
        hour: (total_secs / 3_600) as u32,
        minute: ((total_secs % 3_600) / 60) as u32,
        second: (total_secs % 60) as u32,
    }
}

const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTH_LONG: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAY_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DAY_LONG: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

pub(crate) fn format_date_serial(serial: f64, code: &str, date1904: bool) -> String {
    let tokens = parse_date_pattern(code);
    if tokens.is_empty() {
        return general_number(serial);
    }
    let p = serial_to_parts(serial, date1904);
    let has_ampm = tokens.iter().any(|t| matches!(t, DateToken::AmPm));
    let mut out = String::new();
    let mut ampm_text = String::new();
    for tok in &tokens {
        match tok {
            DateToken::Lit(s) => out.push_str(s),
            DateToken::Year(n) => {
                if *n <= 2 {
                    out.push_str(&format!("{:02}", p.year.rem_euclid(100)));
                } else {
                    out.push_str(&format!("{:04}", p.year));
                }
            }
            DateToken::Month(n) => {
                let idx = (p.month.clamp(1, 12) - 1) as usize;
                match *n {
                    1 => out.push_str(&p.month.to_string()),
                    2 => out.push_str(&format!("{:02}", p.month)),
                    3 => out.push_str(MONTH_SHORT[idx]),
                    _ => out.push_str(MONTH_LONG[idx]),
                }
            }
            DateToken::Day(n) => match *n {
                1 => out.push_str(&p.day.to_string()),
                2 => out.push_str(&format!("{:02}", p.day)),
                3 => out.push_str(DAY_SHORT[p.weekday]),
                _ => out.push_str(DAY_LONG[p.weekday]),
            },
            DateToken::Hour(n) => {
                let h = if has_ampm {
                    let h12 = p.hour % 12;
                    if h12 == 0 {
                        12
                    } else {
                        h12
                    }
                } else {
                    p.hour
                };
                if *n >= 2 {
                    out.push_str(&format!("{h:02}"));
                } else {
                    out.push_str(&h.to_string());
                }
            }
            DateToken::Minute(n) => {
                if *n >= 2 {
                    out.push_str(&format!("{:02}", p.minute));
                } else {
                    out.push_str(&p.minute.to_string());
                }
            }
            DateToken::Second(n) => {
                if *n >= 2 {
                    out.push_str(&format!("{:02}", p.second));
                } else {
                    out.push_str(&p.second.to_string());
                }
            }
            DateToken::AmPm => {
                let text = if p.hour < 12 { "AM" } else { "PM" };
                ampm_text = text.to_string();
                out.push_str(text);
            }
        }
    }
    if has_ampm && ampm_text.is_empty() {
        let text = if p.hour < 12 { "AM" } else { "PM" };
        out.push_str(&format!(" {text}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(code: &str, kind: NumFmtKind) -> FormatSpec {
        base_spec(code, kind)
    }

    fn base_spec(code: &str, kind: NumFmtKind) -> FormatSpec {
        let mut spec = FormatSpec {
            kind,
            code: Some(code.to_string()),
            ..Default::default()
        };
        let section = first_section(code);
        spec.decimals = decimals_of(section);
        spec.grouping = section.contains(',');
        let (p, s) = currency_parts(section);
        spec.currency_prefix = p;
        spec.currency_suffix = s;
        spec
    }

    #[test]
    fn formats_numbers_and_currency() {
        let n = spec("#,##0.00", NumFmtKind::Number);
        assert_eq!(format_number(1234567.5, &n), "1,234,567.50");
        let p = spec("0.0%", NumFmtKind::Percent);
        assert_eq!(format_number(0.1234, &p), "12.3%");
        let c = spec("#,##0 \"₫\"", NumFmtKind::Currency);
        assert_eq!(format_number(15000.0, &c), "15,000₫");
        let d = spec("$#,##0.00", NumFmtKind::Currency);
        assert_eq!(format_number(-12.5, &d), "-$12.50");
        let g = spec("General", NumFmtKind::General);
        assert_eq!(format_number(3.25, &g), "3.25");
        assert_eq!(format_number(1000000.0, &g), "1000000");
    }

    #[test]
    fn formats_dates_1900_and_1904() {
        // 45000 = 2023-03-15 trong hệ 1900.
        assert_eq!(
            format_date_serial(45000.0, "dd/mm/yyyy", false),
            "15/03/2023"
        );
        assert_eq!(format_date_serial(1.0, "dd/mm/yyyy", false), "01/01/1900");
        assert_eq!(format_date_serial(61.0, "dd/mm/yyyy", false), "01/03/1900");
        assert_eq!(format_date_serial(0.0, "dd/mm/yyyy", true), "01/01/1904");
        assert_eq!(
            format_date_serial(45000.5, "dd/mm/yyyy hh:mm", false),
            "15/03/2023 12:00"
        );
        assert_eq!(format_date_serial(0.75, "h:mm AM/PM", false), "6:00 PM");
    }

    #[test]
    fn classifies_formats() {
        assert_eq!(classify_format("General"), NumFmtKind::General);
        assert_eq!(classify_format("0.00"), NumFmtKind::Number);
        assert_eq!(classify_format("dd/mm/yyyy"), NumFmtKind::Date);
        assert_eq!(classify_format("hh:mm:ss"), NumFmtKind::Time);
        assert_eq!(classify_format("0.0%"), NumFmtKind::Percent);
        assert_eq!(classify_format("\"$\"#,##0"), NumFmtKind::Currency);
        assert_eq!(classify_format("#,##0 \"₫\""), NumFmtKind::Currency);
        assert_eq!(classify_format("@"), NumFmtKind::Text);
    }

    #[test]
    fn parses_color_and_builtin() {
        assert_eq!(parse_hex_color("FFFF0000"), Some(0xFF0000));
        assert_eq!(parse_hex_color("00FF00"), Some(0x00FF00));
        assert_eq!(parse_hex_color("xyz"), None);
        assert_eq!(builtin_format(14).map(|x| x.0), Some("mm-dd-yy"));
        assert_eq!(builtin_format(49).map(|x| x.1), Some(NumFmtKind::Text));
    }
}
