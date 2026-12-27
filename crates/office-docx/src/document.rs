//! Chuyển `word/document.xml` sang `FlowDoc` (IR dòng chảy chỉ đọc).

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use office_common::{
    attr, child, descendant, image_mime, read_zip_entry, CancellationToken, Limits, OfficeError,
};
use office_ir::{
    AssetStore, FlowBlock, FlowDoc, Inline, ParagraphStyle, TableCell, TableRow, TextStyle, Warning,
};
use roxmltree::Node;
use zip::ZipArchive;

use crate::rels::Rels;
use crate::styles::{
    apply_run_props, format_ordered_marker, heading_from_style_id, parse_align, parse_hex_rgb,
    Numbering, StyleSheet,
};

const MAX_NESTING_DEPTH: usize = 16;

pub(crate) struct ParseCtx<'a> {
    pub archive: &'a mut ZipArchive<File>,
    pub rels: &'a Rels,
    pub styles: &'a StyleSheet,
    pub numbering: &'a Numbering,
    pub assets: &'a mut AssetStore,
    pub image_cache: HashMap<String, u32>,
    pub warnings: &'a mut Vec<Warning>,
    pub limits: &'a Limits,
    pub cancel: &'a CancellationToken,
    pub text_bytes: u64,
    pub list_counters: HashMap<(String, u8), u32>,
    pub warned_asset_limit: bool,
    pub warned_drawing: bool,
    pub warned_chart: bool,
}

impl<'a> ParseCtx<'a> {
    fn warn_once(&mut self, flag: &mut bool, code: &str, message: &str) {
        if !*flag {
            *flag = true;
            self.warnings.push(Warning::new(code, message));
        }
    }

    fn load_image(&mut self, rel_id: &str) -> Option<u32> {
        let path = self.rels.image_path(rel_id)?;
        if let Some(&id) = self.image_cache.get(&path) {
            return Some(id);
        }
        let ext = Path::new(&path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        let mime = image_mime(ext)?;
        if mime == "image/svg+xml" {
            // Không nhúng SVG thô trong WebView để tránh phức tạp/bảo mật.
            return None;
        }
        let remaining = self
            .limits
            .max_asset_bytes_total
            .saturating_sub(self.assets.total_bytes());
        if remaining == 0 {
            let mut flag = self.warned_asset_limit;
            self.warn_once(
                &mut flag,
                "docx.asset_limit",
                "Một số ảnh bị bỏ qua do vượt giới hạn dung lượng ảnh.",
            );
            self.warned_asset_limit = flag;
            return None;
        }
        let max_single = remaining.min(self.limits.max_entry_bytes);
        let bytes = read_zip_entry(self.archive, &path, max_single, self.cancel)
            .ok()
            .flatten()?;
        let id = self.assets.add(mime, bytes);
        self.image_cache.insert(path, id);
        Some(id)
    }

    fn track_text(&mut self, s: &str) -> Result<(), OfficeError> {
        self.text_bytes = self.text_bytes.saturating_add(s.len() as u64);
        if self.text_bytes > self.limits.max_text_bytes {
            return Err(OfficeError::limit("văn bản trong tệp Word quá lớn"));
        }
        Ok(())
    }
}

pub(crate) fn parse_body(
    body: Node<'_, '_>,
    ctx: &mut ParseCtx<'_>,
) -> Result<FlowDoc, OfficeError> {
    let mut blocks = Vec::new();
    collect_blocks(body, ctx, &mut blocks, 0)?;
    Ok(FlowDoc { blocks })
}

fn collect_blocks(
    container: Node<'_, '_>,
    ctx: &mut ParseCtx<'_>,
    out: &mut Vec<FlowBlock>,
    depth: usize,
) -> Result<(), OfficeError> {
    if depth > MAX_NESTING_DEPTH {
        return Ok(());
    }
    for node in container.children().filter(|n| n.is_element()) {
        ctx.cancel.check()?;
        match node.tag_name().name() {
            "p" => parse_paragraph(node, ctx, out)?,
            "tbl" => {
                if let Some(table) = parse_table(node, ctx, depth + 1)? {
                    out.push(table);
                }
            }
            "sdt" => {
                if let Some(content) = child(node, "sdtContent") {
                    collect_blocks(content, ctx, out, depth + 1)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

enum ParaItem {
    Inline(Inline),
    PageBreak,
}

fn parse_paragraph(
    node: Node<'_, '_>,
    ctx: &mut ParseCtx<'_>,
    out: &mut Vec<FlowBlock>,
) -> Result<(), OfficeError> {
    let ppr = child(node, "pPr");
    let p_style_id = ppr
        .and_then(|p| child(p, "pStyle"))
        .and_then(|n| attr(n, "val"));

    let mut heading_level = p_style_id.and_then(|id| {
        ctx.styles
            .heading_level(id)
            .or_else(|| heading_from_style_id(id))
    });
    if heading_level.is_none() {
        if let Some(lvl) = ppr
            .and_then(|p| child(p, "outlineLvl"))
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<u8>().ok())
        {
            if lvl < 6 {
                heading_level = Some(lvl + 1);
            }
        }
    }

    let align = ppr
        .and_then(|p| child(p, "jc"))
        .and_then(|n| attr(n, "val"))
        .and_then(parse_align)
        .or_else(|| p_style_id.and_then(|id| ctx.styles.align(id)));

    let num_info = ppr.and_then(|p| child(p, "numPr")).and_then(|num_pr| {
        let num_id = child(num_pr, "numId").and_then(|n| attr(n, "val"))?;
        if num_id == "0" {
            return None;
        }
        let ilvl = child(num_pr, "ilvl")
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(0)
            .min(8);
        Some((num_id.to_string(), ilvl))
    });

    let has_bottom_border = ppr
        .and_then(|p| child(p, "pBdr"))
        .and_then(|b| child(b, "bottom"))
        .and_then(|b| attr(b, "val"))
        .map(|v| !matches!(v, "none" | "nil"))
        .unwrap_or(false);

    let mut items = Vec::new();
    collect_para_items(node, p_style_id, None, ctx, &mut items, 0)?;

    // Kiểm tra đoạn trống có đường kẻ dưới -> HorizontalRule.
    if items.is_empty() && has_bottom_border {
        out.push(FlowBlock::HorizontalRule);
        return Ok(());
    }

    // Tách đoạn tại các dấu ngắt trang cứng (<w:br w:type="page"/>).
    let mut current: Vec<Inline> = Vec::new();
    let mut emitted_any = false;
    let total_items = items.len();
    for item in items {
        match item {
            ParaItem::Inline(inl) => current.push(inl),
            ParaItem::PageBreak => {
                if !current.is_empty() {
                    let chunk = std::mem::take(&mut current);
                    emit_para_block(chunk, heading_level, align, &num_info, ctx, out);
                    emitted_any = true;
                }
                out.push(FlowBlock::PageBreak);
            }
        }
    }

    if !current.is_empty() || (!emitted_any && total_items == 0) {
        emit_para_block(current, heading_level, align, &num_info, ctx, out);
    }
    Ok(())
}

fn emit_para_block(
    content: Vec<Inline>,
    heading_level: Option<u8>,
    align: Option<office_ir::Align>,
    num_info: &Option<(String, u8)>,
    ctx: &mut ParseCtx<'_>,
    out: &mut Vec<FlowBlock>,
) {
    if let Some((num_id, ilvl)) = num_info {
        let level_def = ctx.numbering.level_def(num_id, *ilvl);
        let (ordered, marker) = match level_def {
            Some(def) if def.ordered => {
                let key = (num_id.clone(), *ilvl);
                let next = {
                    let entry = ctx.list_counters.entry(key).or_insert(0);
                    *entry += 1;
                    *entry
                };
                // Đặt lại bộ đếm cấp con khi sang mục cấp cha mới.
                ctx.list_counters
                    .retain(|(id, l), _| id != num_id || *l <= *ilvl);
                (true, Some(format_ordered_marker(next, &def.num_fmt)))
            }
            Some(def) => (false, def.bullet_text.clone()),
            None => (false, Some("•".to_string())),
        };
        out.push(FlowBlock::ListItem {
            level: *ilvl,
            ordered,
            marker,
            content,
        });
        return;
    }

    if let Some(level) = heading_level {
        if !content.is_empty() {
            out.push(FlowBlock::Heading { level, content });
            return;
        }
    }

    // Nếu đoạn chỉ chứa đúng 1 ảnh, nâng cấp thành FlowBlock::Image cho bố cục đẹp hơn.
    if content.len() == 1 {
        if let Some(Inline::Image {
            asset,
            alt,
            width_pt,
            height_pt,
        }) = content.first()
        {
            out.push(FlowBlock::Image {
                asset: *asset,
                alt: alt.clone(),
                width_pt: *width_pt,
                height_pt: *height_pt,
            });
            return;
        }
    }

    out.push(FlowBlock::Paragraph {
        style: ParagraphStyle { align },
        content,
    });
}

fn collect_para_items(
    parent: Node<'_, '_>,
    p_style_id: Option<&str>,
    href: Option<&str>,
    ctx: &mut ParseCtx<'_>,
    out: &mut Vec<ParaItem>,
    depth: usize,
) -> Result<(), OfficeError> {
    if depth > MAX_NESTING_DEPTH {
        return Ok(());
    }
    for node in parent.children().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "r" => parse_run(node, p_style_id, href, ctx, out)?,
            "hyperlink" => {
                let link = attr(node, "id").and_then(|id| ctx.rels.hyperlink(id));
                collect_para_items(
                    node,
                    p_style_id,
                    link.as_deref().or(href),
                    ctx,
                    out,
                    depth + 1,
                )?;
            }
            "ins" | "smartTag" => {
                collect_para_items(node, p_style_id, href, ctx, out, depth + 1)?;
            }
            "sdt" => {
                if let Some(content) = child(node, "sdtContent") {
                    collect_para_items(content, p_style_id, href, ctx, out, depth + 1)?;
                }
            }
            // Bỏ qua nội dung đã xóa (<w:del>) trong chế độ xem.
            "del" => {}
            _ => {}
        }
    }
    Ok(())
}

fn parse_run(
    run: Node<'_, '_>,
    p_style_id: Option<&str>,
    href: Option<&str>,
    ctx: &mut ParseCtx<'_>,
    out: &mut Vec<ParaItem>,
) -> Result<(), OfficeError> {
    let rpr = child(run, "rPr");
    let r_style_id = rpr
        .and_then(|r| child(r, "rStyle"))
        .and_then(|n| attr(n, "val"));
    let mut style: TextStyle = ctx.styles.resolve_run_style(p_style_id, r_style_id);
    if let Some(rpr_node) = rpr {
        apply_run_props(&mut style, rpr_node);
    }
    if let Some(url) = href {
        style.href = Some(url.to_string());
    }

    for node in run.children().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "t" => {
                if let Some(text) = node.text() {
                    if !text.is_empty() {
                        ctx.track_text(text)?;
                        out.push(ParaItem::Inline(Inline::Text {
                            text: text.to_string(),
                            style: style.clone(),
                        }));
                    }
                }
            }
            "tab" => {
                out.push(ParaItem::Inline(Inline::Text {
                    text: "\t".to_string(),
                    style: style.clone(),
                }));
            }
            "br" => {
                if attr(node, "type") == Some("page") {
                    out.push(ParaItem::PageBreak);
                } else {
                    out.push(ParaItem::Inline(Inline::LineBreak));
                }
            }
            "cr" => {
                out.push(ParaItem::Inline(Inline::LineBreak));
            }
            "drawing" => parse_drawing(node, ctx, out),
            "pict" => parse_pict(node, ctx, out),
            _ => {}
        }
    }
    Ok(())
}

fn parse_drawing(drawing: Node<'_, '_>, ctx: &mut ParseCtx<'_>, out: &mut Vec<ParaItem>) {
    // 1. Lấy kích thước từ wp:extent (đơn vị EMU: 1 pt = 12700 EMU).
    let (width_pt, height_pt) = descendant(drawing, "extent")
        .map(|ext| {
            let w = attr(ext, "cx")
                .and_then(|v| v.parse::<f32>().ok())
                .map(|emu| emu / 12700.0)
                .filter(|v| *v > 1.0);
            let h = attr(ext, "cy")
                .and_then(|v| v.parse::<f32>().ok())
                .map(|emu| emu / 12700.0)
                .filter(|v| *v > 1.0);
            (w, h)
        })
        .unwrap_or((None, None));

    let alt = descendant(drawing, "docPr")
        .and_then(|n| attr(n, "descr").or_else(|| attr(n, "title")))
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);

    // 2. Ảnh bitmap qua <a:blip r:embed="..."/>.
    if let Some(blip) = descendant(drawing, "blip") {
        if let Some(rel_id) = attr(blip, "embed") {
            if let Some(asset) = ctx.load_image(rel_id) {
                out.push(ParaItem::Inline(Inline::Image {
                    asset,
                    alt,
                    width_pt,
                    height_pt,
                }));
                return;
            }
        }
    }

    // 3. Biểu đồ / hình vẽ chưa hỗ trợ trực tiếp.
    if descendant(drawing, "chart").is_some() {
        let mut flag = ctx.warned_chart;
        ctx.warn_once(
            &mut flag,
            "docx.chart_skipped",
            "Biểu đồ nhúng trong tệp Word chưa được hiển thị trực tiếp.",
        );
        ctx.warned_chart = flag;
    } else {
        let mut flag = ctx.warned_drawing;
        ctx.warn_once(
            &mut flag,
            "docx.drawing_simplified",
            "Một số hình vẽ/SmartArt đã được đơn giản hóa khi hiển thị.",
        );
        ctx.warned_drawing = flag;
    }
}

fn parse_pict(pict: Node<'_, '_>, ctx: &mut ParseCtx<'_>, out: &mut Vec<ParaItem>) {
    if let Some(img) = descendant(pict, "imagedata") {
        if let Some(rel_id) = attr(img, "id") {
            if let Some(asset) = ctx.load_image(rel_id) {
                out.push(ParaItem::Inline(Inline::Image {
                    asset,
                    alt: None,
                    width_pt: None,
                    height_pt: None,
                }));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Bảng (<w:tbl>) có hỗ trợ gridSpan, vMerge, tblHeader, màu nền ô
// ---------------------------------------------------------------------------

struct RawCell {
    cell: TableCell,
    col_start: usize,
    col_span: u32,
    vmerge_restart: bool,
    vmerge_continue: bool,
}

fn parse_table(
    tbl: Node<'_, '_>,
    ctx: &mut ParseCtx<'_>,
    depth: usize,
) -> Result<Option<FlowBlock>, OfficeError> {
    let col_widths: Vec<f32> = child(tbl, "tblGrid")
        .map(|grid| {
            grid.children()
                .filter(|n| n.is_element() && n.tag_name().name() == "gridCol")
                .filter_map(|col| {
                    attr(col, "w")
                        .and_then(|v| v.parse::<f32>().ok())
                        .map(|twips| (twips / 20.0).max(8.0))
                })
                .collect()
        })
        .unwrap_or_default();

    let mut raw_rows: Vec<(bool, Vec<RawCell>)> = Vec::new();
    for tr in tbl
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "tr")
    {
        ctx.cancel.check()?;
        let is_header = child(tr, "trPr")
            .and_then(|p| child(p, "tblHeader"))
            .map(|n| {
                attr(n, "val")
                    .map(|v| v != "0" && v != "false")
                    .unwrap_or(true)
            })
            .unwrap_or(false);

        let mut cells = Vec::new();
        let mut col_cursor = 0usize;
        for tc in tr
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "tc")
        {
            let tc_pr = child(tc, "tcPr");
            let col_span = tc_pr
                .and_then(|p| child(p, "gridSpan"))
                .and_then(|n| attr(n, "val"))
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(1)
                .clamp(1, 64);

            let (vmerge_restart, vmerge_continue) = match tc_pr.and_then(|p| child(p, "vMerge")) {
                None => (false, false),
                Some(vm) => {
                    if attr(vm, "val") == Some("restart") {
                        (true, false)
                    } else {
                        (false, true)
                    }
                }
            };

            let shaded = tc_pr
                .and_then(|p| child(p, "shd"))
                .and_then(|n| attr(n, "fill"))
                .and_then(parse_hex_rgb)
                .filter(|&rgb| rgb != 0xFFFFFF);

            let mut blocks = Vec::new();
            if !vmerge_continue {
                collect_blocks(tc, ctx, &mut blocks, depth)?;
            }

            cells.push(RawCell {
                cell: TableCell {
                    col_span,
                    row_span: 1,
                    shaded,
                    blocks,
                },
                col_start: col_cursor,
                col_span,
                vmerge_restart,
                vmerge_continue,
            });
            col_cursor += col_span as usize;
        }
        raw_rows.push((is_header, cells));
    }

    if raw_rows.is_empty() {
        return Ok(None);
    }

    let mut header_rows = 0u32;
    for (is_hdr, _) in &raw_rows {
        if *is_hdr {
            header_rows += 1;
        } else {
            break;
        }
    }

    // Tính rowspan cho các ô vMerge.
    let mut rows: Vec<TableRow> = Vec::with_capacity(raw_rows.len());
    // col_start -> (row_idx, cell_idx_in_row)
    let mut active_vmerge: HashMap<usize, (usize, usize)> = HashMap::new();

    for (_, raw_cells) in raw_rows {
        let mut out_cells = Vec::with_capacity(raw_cells.len());
        let row_idx = rows.len();
        for rc in raw_cells {
            if rc.vmerge_continue {
                if let Some(&(anchor_r, anchor_c)) = active_vmerge.get(&rc.col_start) {
                    if let Some(anchor) = rows
                        .get_mut(anchor_r)
                        .and_then(|r| r.cells.get_mut(anchor_c))
                    {
                        anchor.row_span = anchor.row_span.saturating_add(1);
                    }
                    continue;
                }
                // Không tìm thấy ô bắt đầu: giữ ô rỗng để tránh lệch cột.
                out_cells.push(rc.cell);
            } else {
                let cell_idx = out_cells.len();
                if rc.vmerge_restart {
                    active_vmerge.insert(rc.col_start, (row_idx, cell_idx));
                } else {
                    for c in rc.col_start..(rc.col_start + rc.col_span as usize) {
                        active_vmerge.remove(&c);
                    }
                }
                out_cells.push(rc.cell);
            }
        }
        rows.push(TableRow { cells: out_cells });
    }

    Ok(Some(FlowBlock::Table {
        col_widths,
        header_rows,
        rows,
    }))
}
