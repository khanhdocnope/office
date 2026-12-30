//! Sinh HTML5 + CSS từ `FlowDoc`. Mọi chuỗi lấy từ tệp đều được escape.

use office_ir::{Align, DocumentIr, FlowBlock, FlowDoc, Inline, TableCell, TableRow, TextStyle};
use std::fmt::Write;

const CSS: &str = r#"
:root { color-scheme: light dark; }
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body {
  background: #e6dac4;
  color: #1f1a13;
  font-family: "Roboto", "Noto Sans", "Segoe UI", system-ui, -apple-system, sans-serif;
  font-size: 16px;
  line-height: 1.62;
  -webkit-text-size-adjust: 100%;
  overflow-wrap: anywhere;
}
.doc {
  max-width: 820px;
  margin: 0 auto;
  padding: 28px 20px 64px;
  background: #f1e8d7;
  min-height: 100vh;
}
@media (min-width: 860px) {
  body { padding: 20px 16px; }
  .doc {
    min-height: calc(100vh - 40px);
    padding: 40px 48px 72px;
    border-radius: 14px;
    box-shadow: 0 2px 14px rgba(15, 23, 42, 0.08), 0 0 0 1px rgba(15, 23, 42, 0.10);
  }
}
h1, h2, h3, h4, h5, h6 {
  line-height: 1.28;
  margin: 1.25em 0 0.45em;
  font-weight: 700;
  color: #1a150f;
  letter-spacing: -0.015em;
}
h1 { font-size: 1.72em; padding-bottom: 0.25em; border-bottom: 1px solid #88755d; margin-top: 0.4em; }
h2 { font-size: 1.4em; }
h3 { font-size: 1.2em; }
h4 { font-size: 1.06em; }
h5 { font-size: 0.98em; }
h6 { font-size: 0.9em; color: #463c30; }
p { margin: 0 0 0.78em; }
.li { margin: 0.24em 0; }
.li .marker { display: inline-block; min-width: 1.55em; color: #1d4ed8; font-weight: 600; }
table {
  border-collapse: collapse;
  width: 100%;
  margin: 0.9em 0 1.25em;
  font-size: 0.92em;
  border-radius: 8px;
  overflow: hidden;
  border: 1px solid #88755d;
}
th {
  background: #d8cbb4;
  color: #1a150f;
  font-weight: 600;
}
tr:nth-child(even) td { background: #e9dfcc; }
td, th {
  border: 1px solid #b09d83;
  padding: 7px 10px;
  vertical-align: top;
  text-align: left;
}
td > :last-child, th > :last-child { margin-bottom: 0; }
td > :first-child, th > :first-child { margin-top: 0; }
img.img {
  max-width: 100%;
  height: auto;
  display: block;
  margin: 0.9em auto;
  border-radius: 6px;
}
figure { margin: 0.9em 0; }
.fallback {
  border: 1px dashed #88755d;
  border-radius: 8px;
  padding: 10px 12px;
  margin: 0.7em 0;
  color: #463c30;
  background: #e9dfcc;
  font-size: 0.9em;
}
pre {
  background: #d8cbb4;
  border: 1px solid #88755d;
  border-radius: 10px;
  padding: 12px 14px;
  overflow-x: auto;
  font-size: 0.87em;
  line-height: 1.5;
}
code {
  font-family: ui-monospace, "Roboto Mono", monospace;
  background: #d8cbb4;
  padding: 1px 5px;
  border-radius: 4px;
  font-size: 0.89em;
  color: #1f1a13;
}
pre code { background: transparent; padding: 0; color: inherit; }
blockquote {
  margin: 0.85em 0;
  padding: 8px 14px;
  border-left: 3.5px solid #1d4ed8;
  background: #e9dfcc;
  border-radius: 0 8px 8px 0;
  color: #3a3025;
}
blockquote > :last-child { margin-bottom: 0; }
hr { border: none; border-top: 1px solid #b09d83; margin: 1.2em 0; }
hr.pagebreak {
  border-top: 2px dashed #88755d;
  margin: 1.8em 0;
}
.link { color: #1d4ed8; text-decoration: underline; text-underline-offset: 2px; }
.u { text-decoration: underline; text-underline-offset: 2px; }
.s { text-decoration: line-through; }
.sub { font-size: 0.75em; vertical-align: sub; }
.sup { font-size: 0.75em; vertical-align: super; }
.center { text-align: center; } .right { text-align: right; } .justify { text-align: justify; }
.meta { color: #463c30; font-size: 0.85em; margin-bottom: 1.1em; }
.warn {
  background: #f7e9c8;
  border: 1px solid #b98a2a;
  border-radius: 10px;
  padding: 10px 14px;
  margin-bottom: 1.2em;
  font-size: 0.88em;
  color: #5e360c;
}
.warn ul { margin: 0.35em 0 0; padding-left: 1.25em; }

html.dark { color-scheme: dark; }
html.dark body { background: #0b0e13; color: #f5f8fc; }
html.dark .doc { background: #171d26; color: #f5f8fc; box-shadow: none; }
html.dark h1, html.dark h2, html.dark h3, html.dark h4, html.dark h5 { color: #ffffff; }
html.dark h1 { border-bottom-color: #5e6f89; }
html.dark h6 { color: #c2ccda; }
html.dark .li .marker { color: #6aa6ff; }
html.dark table { border-color: #5e6f89; }
html.dark th { background: #222b38; color: #f5f8fc; }
html.dark tr:nth-child(even) td { background: #1c2430; }
html.dark td, html.dark th { border-color: #4e5d74; }
html.dark .fallback { background: #1f2733; border-color: #5e6f89; color: #d5deea; }
html.dark pre { background: #10151c; border-color: #4e5d74; }
html.dark code { background: #222b38; color: #f5f8fc; }
html.dark blockquote { background: #1c2430; border-left-color: #6aa6ff; color: #d5deea; }
html.dark hr { border-top-color: #4e5d74; }
html.dark hr.pagebreak { border-top-color: #5e6f89; }
html.dark .link { color: #6aa6ff; }
html.dark .meta { color: #c2ccda; }
html.dark .warn { background: #33280f; border-color: #a16207; color: #ffe08a; }
@media (prefers-color-scheme: dark) {
  body { background: #0b0e13; color: #f5f8fc; }
  .doc { background: #171d26; color: #f5f8fc; box-shadow: none; }
  h1, h2, h3, h4, h5 { color: #ffffff; }
  h1 { border-bottom-color: #5e6f89; }
  h6 { color: #c2ccda; }
  .li .marker { color: #6aa6ff; }
  table { border-color: #5e6f89; }
  th { background: #222b38; color: #f5f8fc; }
  tr:nth-child(even) td { background: #1c2430; }
  td, th { border-color: #4e5d74; }
  .fallback { background: #1f2733; border-color: #5e6f89; color: #d5deea; }
  pre { background: #10151c; border-color: #4e5d74; }
  code { background: #222b38; color: #f5f8fc; }
  blockquote { background: #1c2430; border-left-color: #6aa6ff; color: #d5deea; }
  hr { border-top-color: #4e5d74; }
  hr.pagebreak { border-top-color: #5e6f89; }
  .link { color: #6aa6ff; }
  .meta { color: #c2ccda; }
  .warn { background: #33280f; border-color: #a16207; color: #ffe08a; }
}

html.light body { background: #e6dac4 !important; color: #1f1a13 !important; }
html.light .doc { background: #f1e8d7 !important; }
html.light h1, html.light h2, html.light h3, html.light h4, html.light h5, html.light h6 { color: #1a150f !important; border-color: #88755d !important; }
html.light table, html.light td, html.light th { border-color: #b09d83 !important; }
html.light th { background: #d8cbb4 !important; color: #1a150f !important; }
html.light tr:nth-child(even) td { background: #e9dfcc !important; }
html.light pre, html.light code { background: #d8cbb4 !important; color: #1a150f !important; border-color: #88755d !important; }
"#;

/// Escape ký tự đặc biệt HTML.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn color_hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xFFFFFF)
}

/// Sinh tài liệu HTML hoàn chỉnh cho toàn bộ `DocumentIr` (chỉ dùng khi body là Flow).
pub fn render_flow_html(ir: &DocumentIr, fallback_title: &str) -> String {
    let title = ir
        .meta
        .title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or(fallback_title);
    let mut body = String::new();
    if !ir.meta.warnings.is_empty() {
        body.push_str("<div class=\"warn\"><strong>Đã đơn giản hóa hiển thị:</strong><ul>");
        for w in &ir.meta.warnings {
            let _ = write!(body, "<li>{}</li>", escape_html(&w.message));
        }
        body.push_str("</ul></div>");
    }
    if let office_ir::DocumentBody::Flow(flow) = &ir.body {
        render_flow(&mut body, flow);
    }

    let mut html = String::with_capacity(body.len() + 2048);
    html.push_str("<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    html.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src https://noffice.invalid; style-src 'unsafe-inline'\">");
    let _ = write!(html, "<title>{}</title>", escape_html(title));
    html.push_str("<style>");
    html.push_str(CSS);
    html.push_str("</style></head><body><article class=\"doc\">");
    html.push_str(&body);
    html.push_str("</article></body></html>");
    html
}

/// Render danh sách khối Flow vào bộ đệm.
pub fn render_flow(out: &mut String, flow: &FlowDoc) {
    for block in &flow.blocks {
        render_block(out, block);
    }
}

fn render_blocks(out: &mut String, blocks: &[FlowBlock]) {
    for b in blocks {
        render_block(out, b);
    }
}

fn align_class(align: Option<Align>) -> &'static str {
    match align {
        Some(Align::Center) => " center",
        Some(Align::Right) => " right",
        Some(Align::Justify) => " justify",
        _ => "",
    }
}

fn render_block(out: &mut String, block: &FlowBlock) {
    match block {
        FlowBlock::Heading { level, content } => {
            let lvl = (*level).clamp(1, 6);
            let _ = write!(out, "<h{lvl}>");
            render_inlines(out, content);
            let _ = write!(out, "</h{lvl}>");
        }
        FlowBlock::Paragraph { style, content } => {
            let class = align_class(style.align);
            if content.is_empty() {
                out.push_str("<p>&nbsp;</p>");
            } else if class.is_empty() {
                out.push_str("<p>");
                render_inlines(out, content);
                out.push_str("</p>");
            } else {
                let _ = write!(out, "<p class=\"{}\">", class.trim());
                render_inlines(out, content);
                out.push_str("</p>");
            }
        }
        FlowBlock::ListItem {
            level,
            ordered,
            marker,
            content,
        } => {
            let indent = 0.4 + (*level as f32) * 1.5;
            let _ = write!(
                out,
                "<div class=\"li\" data-kind=\"{}\" style=\"padding-left:{indent:.2}em\"><span class=\"marker\">",
                if *ordered { "ol" } else { "ul" }
            );
            let marker_text = marker.clone().unwrap_or_else(|| "•".to_string());
            out.push_str(&escape_html(&marker_text));
            out.push_str("</span>");
            render_inlines(out, content);
            out.push_str("</div>");
        }
        FlowBlock::Table {
            col_widths,
            header_rows,
            rows,
        } => {
            out.push_str("<table>");
            if !col_widths.is_empty() {
                let total: f32 = col_widths.iter().copied().filter(|w| *w > 0.0).sum();
                if total > 0.0 {
                    out.push_str("<colgroup>");
                    for w in col_widths {
                        let pct = if total > 0.0 {
                            (w.max(0.0) / total * 100.0).clamp(1.0, 100.0)
                        } else {
                            100.0 / col_widths.len() as f32
                        };
                        let _ = write!(out, "<col style=\"width:{pct:.1}%\">");
                    }
                    out.push_str("</colgroup>");
                }
            }
            out.push_str("<tbody>");
            for (idx, row) in rows.iter().enumerate() {
                let _ = render_table_row(out, row, idx < *header_rows as usize);
            }
            out.push_str("</tbody></table>");
        }
        FlowBlock::Image {
            asset,
            alt,
            width_pt,
            height_pt,
        } => {
            render_image(out, *asset, alt.as_deref(), *width_pt, *height_pt);
        }
        FlowBlock::PageBreak => out.push_str("<hr class=\"pagebreak\">"),
        FlowBlock::Quote(inner) => {
            out.push_str("<blockquote>");
            render_blocks(out, inner);
            out.push_str("</blockquote>");
        }
        FlowBlock::CodeBlock(text) => {
            let _ = write!(out, "<pre><code>{}</code></pre>", escape_html(text));
        }
        FlowBlock::Fallback { kind, alt } => {
            let _ = write!(
                out,
                "<div class=\"fallback\">[Không hiển thị được: {}] {}</div>",
                escape_html(kind),
                escape_html(alt.as_deref().unwrap_or(""))
            );
        }
        FlowBlock::HorizontalRule => out.push_str("<hr>"),
    }
}

fn render_table_row(out: &mut String, row: &TableRow, header: bool) -> std::fmt::Result {
    out.push_str("<tr>");
    for cell in &row.cells {
        render_table_cell(out, cell, header);
    }
    out.push_str("</tr>");
    Ok(())
}

fn render_table_cell(out: &mut String, cell: &TableCell, header: bool) {
    let tag = if header { "th" } else { "td" };
    out.push('<');
    out.push_str(tag);
    if cell.col_span > 1 {
        let _ = write!(out, " colspan=\"{}\"", cell.col_span);
    }
    if cell.row_span > 1 {
        let _ = write!(out, " rowspan=\"{}\"", cell.row_span);
    }
    if let Some(bg) = cell.shaded {
        let _ = write!(out, " style=\"background:{}\"", color_hex(bg));
    }
    out.push('>');
    if cell.blocks.is_empty() {
        out.push_str("&nbsp;");
    } else {
        render_blocks(out, &cell.blocks);
    }
    let _ = write!(out, "</{tag}>");
}

fn render_image(
    out: &mut String,
    asset: u32,
    alt: Option<&str>,
    width_pt: Option<f32>,
    height_pt: Option<f32>,
) {
    let _ = write!(
        out,
        "<img class=\"img\" src=\"/asset/{asset}\" alt=\"{}\"",
        escape_html(alt.unwrap_or(""))
    );
    if let Some(w) = width_pt {
        let _ = write!(out, " style=\"width:{:.0}px\"", (w * 96.0 / 72.0).max(8.0));
    } else if let Some(h) = height_pt {
        let _ = write!(
            out,
            " style=\"height:{:.0}px;width:auto\"",
            (h * 96.0 / 72.0).max(8.0)
        );
    }
    out.push('>');
}

fn render_inlines(out: &mut String, inlines: &[Inline]) {
    for inline in inlines {
        match inline {
            Inline::Text { text, style } => render_text(out, text, style),
            Inline::LineBreak => out.push_str("<br>"),
            Inline::Image {
                asset,
                alt,
                width_pt,
                height_pt,
            } => render_image(out, *asset, alt.as_deref(), *width_pt, *height_pt),
        }
    }
}

fn render_text(out: &mut String, text: &str, style: &TextStyle) {
    let mut css = String::new();
    if let Some(size) = style.size_pt {
        let _ = write!(css, "font-size:{:.1}pt;", size.clamp(4.0, 200.0));
    }
    if let Some(color) = style.color {
        let _ = write!(css, "color:{};", color_hex(color));
    }
    if let Some(hl) = style.highlight {
        let _ = write!(css, "background:{};", color_hex(hl));
    }
    if let Some(font) = &style.font {
        let safe: String = font
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
            .take(40)
            .collect();
        if !safe.trim().is_empty() {
            let _ = write!(css, "font-family:'{}', sans-serif;", safe.trim());
        }
    }

    let mut open = String::new();
    let mut close = String::new();
    if let Some(href) = &style.href {
        let _ = write!(
            open,
            "<span class=\"link\" title=\"{}&#10;(liên kết chỉ hiển thị)\">",
            escape_html(href)
        );
        close.push_str("</span>");
    }
    if style.subscript {
        open.push_str("<span class=\"sub\">");
        close.push_str("</span>");
    }
    if style.superscript {
        open.push_str("<span class=\"sup\">");
        close.push_str("</span>");
    }
    if style.bold {
        open.push_str("<strong>");
        close.push_str("</strong>");
    }
    if style.italic {
        open.push_str("<em>");
        close.push_str("</em>");
    }
    if style.underline && style.href.is_none() {
        open.push_str("<span class=\"u\">");
        close.push_str("</span>");
    }
    if style.strike {
        open.push_str("<span class=\"s\">");
        close.push_str("</span>");
    }
    if style.code {
        open.push_str("<code>");
        close.push_str("</code>");
    }
    if !css.is_empty() {
        let _ = write!(open, "<span style=\"{}\">", css);
        close.push_str("</span>");
    }

    out.push_str(&open);
    for (idx, part) in text.split('\n').enumerate() {
        if idx > 0 {
            out.push_str("<br>");
        }
        out.push_str(&escape_html(part));
    }
    out.push_str(&close);
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_ir::{DocumentBody, DocumentMeta};

    #[test]
    fn escapes_text_and_blocks_script() {
        let ir = DocumentIr {
            schema_version: office_ir::SCHEMA_VERSION,
            meta: DocumentMeta {
                title: Some("<b>Tiêu đề</b>".into()),
                ..Default::default()
            },
            body: DocumentBody::Flow(FlowDoc {
                blocks: vec![FlowBlock::Paragraph {
                    style: Default::default(),
                    content: vec![office_ir::TextStyle::plain(
                        "<script>alert(1)</script> & \"x\"",
                    )],
                }],
            }),
            assets: Default::default(),
        };
        let html = render_flow_html(&ir, "x");
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;x&quot;"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("Content-Security-Policy"));
        assert!(html.contains("&lt;b&gt;Tiêu đề&lt;/b&gt;"));
    }
}
