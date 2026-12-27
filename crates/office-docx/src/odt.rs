//! Bộ đọc OpenDocument Text (`.odt`) chỉ đọc cho Noffice.

use office_common::{
    attr, child, open_zip, parse_xml, read_xml_entry, DocSource, OfficeError, OpenContext,
};
use office_ir::{
    AssetStore, DocumentBody, DocumentIr, DocumentMeta, FlowBlock, FlowDoc, Inline, ParagraphStyle,
    TableCell, TableRow, TextStyle, SCHEMA_VERSION,
};
use roxmltree::Node;

const MAX_DEPTH: usize = 16;

pub(crate) fn open_odt(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    let mut archive = open_zip(source, &ctx.limits)?;

    let content_xml = match read_xml_entry(&mut archive, "content.xml", &ctx.limits, &ctx.cancel)? {
        Some(xml) => xml,
        None => {
            return Err(OfficeError::Unsupported {
                hint: Some("gói nén không chứa content.xml của ODT".into()),
            });
        }
    };

    let mut meta = DocumentMeta {
        source_format: "odt".to_string(),
        ..Default::default()
    };
    if let Ok(Some(meta_xml)) = read_xml_entry(&mut archive, "meta.xml", &ctx.limits, &ctx.cancel) {
        if let Ok(doc) = parse_xml(&meta_xml, &ctx.limits) {
            if let Some(m) = child(doc.root_element(), "meta") {
                meta.title = child(m, "title")
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                meta.author = child(m, "creator")
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                meta.language = child(m, "language")
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
            }
        }
    }

    let doc = parse_xml(&content_xml, &ctx.limits)?;
    let root = doc.root_element();
    let text_node = child(root, "body")
        .and_then(|b| child(b, "text"))
        .ok_or_else(|| {
            OfficeError::corrupted("content.xml của ODT thiếu <office:body><office:text>")
        })?;

    let mut blocks = Vec::new();
    collect_blocks(text_node, &mut blocks, 0, ctx)?;

    Ok(DocumentIr {
        schema_version: SCHEMA_VERSION,
        meta,
        body: DocumentBody::Flow(FlowDoc { blocks }),
        assets: AssetStore::default(),
    })
}

fn collect_blocks(
    parent: Node<'_, '_>,
    out: &mut Vec<FlowBlock>,
    depth: usize,
    ctx: &OpenContext,
) -> Result<(), OfficeError> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    for node in parent.children().filter(|n| n.is_element()) {
        ctx.cancel.check()?;
        match node.tag_name().name() {
            "h" => {
                let level = attr(node, "outline-level")
                    .and_then(|v| v.parse::<u8>().ok())
                    .unwrap_or(1)
                    .clamp(1, 6);
                let mut inlines = Vec::new();
                collect_inlines(node, &mut inlines, 0);
                if !inlines.is_empty() {
                    out.push(FlowBlock::Heading {
                        level,
                        content: inlines,
                    });
                }
            }
            "p" => {
                let mut inlines = Vec::new();
                collect_inlines(node, &mut inlines, 0);
                if !inlines.is_empty() {
                    out.push(FlowBlock::Paragraph {
                        style: ParagraphStyle::default(),
                        content: inlines,
                    });
                }
            }
            "list" => {
                collect_list(node, out, 0, ctx)?;
            }
            "table" => {
                if let Some(tbl) = parse_table(node, depth + 1, ctx)? {
                    out.push(tbl);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn collect_list(
    list_node: Node<'_, '_>,
    out: &mut Vec<FlowBlock>,
    level: u8,
    ctx: &OpenContext,
) -> Result<(), OfficeError> {
    if level as usize > MAX_DEPTH {
        return Ok(());
    }
    for item in list_node
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "list-item")
    {
        ctx.cancel.check()?;
        for child_node in item.children().filter(|n| n.is_element()) {
            match child_node.tag_name().name() {
                "p" | "h" => {
                    let mut inlines = Vec::new();
                    collect_inlines(child_node, &mut inlines, 0);
                    if !inlines.is_empty() {
                        out.push(FlowBlock::ListItem {
                            ordered: false,
                            level,
                            marker: Some("•".to_string()),
                            content: inlines,
                        });
                    }
                }
                "list" => {
                    collect_list(child_node, out, level.saturating_add(1), ctx)?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn parse_table(
    tbl_node: Node<'_, '_>,
    depth: usize,
    ctx: &OpenContext,
) -> Result<Option<FlowBlock>, OfficeError> {
    let mut rows = Vec::new();
    for tr in tbl_node
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "table-row")
    {
        ctx.cancel.check()?;
        let mut cells = Vec::new();
        for tc in tr
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "table-cell")
        {
            let col_span = attr(tc, "number-columns-spanned")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(1)
                .max(1);
            let row_span = attr(tc, "number-rows-spanned")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(1)
                .max(1);
            let mut blocks = Vec::new();
            collect_blocks(tc, &mut blocks, depth + 1, ctx)?;
            cells.push(TableCell {
                col_span,
                row_span,
                shaded: None,
                blocks,
            });
        }
        if !cells.is_empty() {
            rows.push(TableRow { cells });
        }
    }
    if rows.is_empty() {
        Ok(None)
    } else {
        Ok(Some(FlowBlock::Table {
            rows,
            header_rows: 0,
            col_widths: Vec::new(),
        }))
    }
}

fn collect_inlines(node: Node<'_, '_>, out: &mut Vec<Inline>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    for ch in node.children() {
        if ch.is_text() {
            if let Some(t) = ch.text() {
                if !t.is_empty() {
                    out.push(Inline::Text {
                        text: t.to_string(),
                        style: TextStyle::default(),
                    });
                }
            }
        } else if ch.is_element() {
            match ch.tag_name().name() {
                "line-break" => out.push(Inline::LineBreak),
                "tab" => out.push(Inline::Text {
                    text: "    ".to_string(),
                    style: TextStyle::default(),
                }),
                "s" => {
                    let count = attr(ch, "c")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(64);
                    out.push(Inline::Text {
                        text: " ".repeat(count),
                        style: TextStyle::default(),
                    });
                }
                "a" => {
                    let href = attr(ch, "href")
                        .map(str::to_string)
                        .filter(|h| !h.is_empty());
                    let mut children = Vec::new();
                    collect_inlines(ch, &mut children, depth + 1);
                    if let Some(url) = href {
                        for item in &mut children {
                            if let Inline::Text { style, .. } = item {
                                style.href = Some(url.clone());
                            }
                        }
                    }
                    out.extend(children);
                }
                _ => collect_inlines(ch, out, depth + 1),
            }
        }
    }
}
