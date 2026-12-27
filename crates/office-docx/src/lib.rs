//! Bộ đọc Word OOXML (`.docx`, `.docm`) chỉ đọc cho Noffice.
//!
//! Chuyển nội dung tài liệu sang `FlowDoc` trung lập trong `office-ir` để
//! render bằng `office-render` (HTML5 tĩnh, không JS, ảnh nhúng qua `AssetStore`).
//! Macro trong `.docm` không bao giờ được đọc hoặc thực thi.

use std::collections::HashMap;

use office_common::{
    child, open_zip, parse_xml, read_xml_entry, DocSource, FormatHandler, OfficeError, OpenContext,
    OpenHint, ProbeResult,
};
use office_ir::{AssetStore, DocumentBody, DocumentIr, DocumentMeta, Warning, SCHEMA_VERSION};

mod doc;
mod document;
mod odt;
mod rels;
mod rtf;
mod styles;

use document::{parse_body, ParseCtx};
use rels::Rels;
use styles::{Numbering, StyleSheet};

const OLE2_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ZIP_MAGIC: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];

/// Handler Word OOXML (`.docx` / `.docm`).
pub struct DocxHandler;

impl FormatHandler for DocxHandler {
    fn id(&self) -> &'static str {
        "docx"
    }

    fn probe(&self, source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["docx", "docm"]) {
            return ProbeResult::Strong;
        }
        if let Ok(head) = source.read_head(8) {
            if head.starts_with(&ZIP_MAGIC) {
                return ProbeResult::Weak;
            }
        }
        ProbeResult::NoMatch
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        let head = source.read_head(8)?;
        if head.starts_with(&OLE2_MAGIC) {
            return Err(OfficeError::Encrypted);
        }
        if !head.starts_with(&ZIP_MAGIC) {
            return Err(OfficeError::corrupted("tệp Word không phải gói ZIP OOXML"));
        }

        let mut archive = open_zip(source, &ctx.limits)?;

        // Kiểm tra xem có phải gói DOCX thật không (tránh nhận nhầm XLSX/PPTX khi probe Weak).
        let doc_xml =
            match read_xml_entry(&mut archive, "word/document.xml", &ctx.limits, &ctx.cancel)? {
                Some(xml) => xml,
                None => {
                    return Err(OfficeError::Unsupported {
                        hint: Some("gói nén không chứa word/document.xml".into()),
                    });
                }
            };

        let mut warnings = Vec::new();
        let is_macro = archive.by_name("word/vbaProject.bin").is_ok();
        let source_format = if is_macro { "docm" } else { "docx" };
        if is_macro {
            warnings.push(Warning::new(
                "docx.macro_ignored",
                "Tệp chứa macro (DOCM). Noffice chỉ đọc nội dung và bỏ qua toàn bộ macro.",
            ));
        }

        // Metadata (docProps/core.xml).
        let mut meta = DocumentMeta {
            source_format: source_format.to_string(),
            ..Default::default()
        };
        if let Ok(Some(core_xml)) =
            read_xml_entry(&mut archive, "docProps/core.xml", &ctx.limits, &ctx.cancel)
        {
            if let Ok(doc) = parse_xml(&core_xml, &ctx.limits) {
                let root = doc.root_element();
                meta.title = child(root, "title")
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                meta.author = child(root, "creator")
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                meta.language = child(root, "language")
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
            }
        }

        // Quan hệ, style và đánh số (best-effort — thiếu không làm hỏng việc mở tệp).
        let rels = read_xml_entry(
            &mut archive,
            "word/_rels/document.xml.rels",
            &ctx.limits,
            &ctx.cancel,
        )
        .ok()
        .flatten()
        .and_then(|xml| Rels::parse(&xml, &ctx.limits).ok())
        .unwrap_or_default();

        let styles = read_xml_entry(&mut archive, "word/styles.xml", &ctx.limits, &ctx.cancel)
            .ok()
            .flatten()
            .and_then(|xml| StyleSheet::parse(&xml, &ctx.limits).ok())
            .unwrap_or_default();

        let numbering =
            read_xml_entry(&mut archive, "word/numbering.xml", &ctx.limits, &ctx.cancel)
                .ok()
                .flatten()
                .and_then(|xml| Numbering::parse(&xml, &ctx.limits).ok())
                .unwrap_or_default();

        let parsed = parse_xml(&doc_xml, &ctx.limits)?;
        let root = parsed.root_element();
        let body_node = child(root, "body")
            .ok_or_else(|| OfficeError::corrupted("word/document.xml thiếu thẻ <body>"))?;

        let mut assets = AssetStore::default();
        let mut pctx = ParseCtx {
            archive: &mut archive,
            rels: &rels,
            styles: &styles,
            numbering: &numbering,
            assets: &mut assets,
            image_cache: HashMap::new(),
            warnings: &mut warnings,
            limits: &ctx.limits,
            cancel: &ctx.cancel,
            text_bytes: 0,
            list_counters: HashMap::new(),
            warned_asset_limit: false,
            warned_drawing: false,
            warned_chart: false,
        };
        let flow = parse_body(body_node, &mut pctx)?;
        meta.warnings = warnings;

        Ok(DocumentIr {
            schema_version: SCHEMA_VERSION,
            meta,
            body: DocumentBody::Flow(flow),
            assets,
        })
    }
}


/// Handler Word 97–2003 (`.doc` nhị phân OLE2/CFB).
pub struct DocHandler;

impl FormatHandler for DocHandler {
    fn id(&self) -> &'static str {
        "doc"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["doc"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        doc::open_doc(source, ctx)
    }
}

/// Handler RTF (`.rtf`).
pub struct RtfHandler;

impl FormatHandler for RtfHandler {
    fn id(&self) -> &'static str {
        "rtf"
    }

    fn probe(&self, source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["rtf"]) {
            return ProbeResult::Strong;
        }
        if let Ok(head) = source.read_head(8) {
            if head.starts_with(b"{\rtf") {
                return ProbeResult::Strong;
            }
        }
        ProbeResult::NoMatch
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        rtf::open_rtf(source, ctx)
    }
}

/// Handler OpenDocument Text (`.odt`).
pub struct OdtHandler;

impl FormatHandler for OdtHandler {
    fn id(&self) -> &'static str {
        "odt"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["odt"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        odt::open_odt(source, ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_common::{CancellationToken, Limits};
    use office_ir::FlowBlock;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::CompressionMethod;
    use zip::ZipWriter;

    fn build_docx(entries: &[(&str, &[u8])]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("noffice-docx-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!(
            "{}_{}.docx",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, data) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    #[test]
    fn opens_basic_docx_with_heading_list_and_table() {
        let doc_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Báo cáo quý 4</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:rPr><w:b/></w:rPr><w:t>Xin chào </w:t></w:r>
      <w:r><w:rPr><w:i/></w:rPr><w:t>Noffice</w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>
      <w:r><w:t>Mục thứ nhất</w:t></w:r>
    </w:p>
    <w:tbl>
      <w:tblGrid><w:gridCol w:w="2400"/><w:gridCol w:w="2400"/></w:tblGrid>
      <w:tr>
        <w:trPr><w:tblHeader/></w:trPr>
        <w:tc><w:p><w:r><w:t>Tên</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>Điểm</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:p><w:r><w:t>An</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>9.5</w:t></w:r></w:p></w:tc>
      </w:tr>
    </w:tbl>
  </w:body>
</w:document>"#;
        let styles_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
  </w:style>
</w:styles>"#;
        let core_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties"
  xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>Báo cáo Q4</dc:title>
  <dc:creator>Khánh</dc:creator>
</cp:coreProperties>"#;
        let numbering_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:abstractNum w:abstractNumId="0">
    <w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl>
  </w:abstractNum>
  <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
</w:numbering>"#;

        let path = build_docx(&[
            ("word/document.xml", doc_xml.as_bytes()),
            ("word/styles.xml", styles_xml.as_bytes()),
            ("word/numbering.xml", numbering_xml.as_bytes()),
            ("docProps/core.xml", core_xml.as_bytes()),
        ]);

        let limits = Limits::default();
        let src = DocSource::new(&path, &limits).unwrap();
        let ctx = OpenContext::new(limits, CancellationToken::new());
        let ir = DocxHandler.open(&src, &ctx).unwrap();
        assert_eq!(ir.meta.source_format, "docx");
        assert_eq!(ir.meta.title.as_deref(), Some("Báo cáo Q4"));
        assert_eq!(ir.meta.author.as_deref(), Some("Khánh"));
        let DocumentBody::Flow(flow) = ir.body else {
            panic!("phải là FlowDoc");
        };
        assert_eq!(flow.blocks.len(), 4);
        assert!(matches!(
            flow.blocks[0],
            FlowBlock::Heading { level: 1, .. }
        ));
        assert!(matches!(flow.blocks[1], FlowBlock::Paragraph { .. }));
        assert!(matches!(
            flow.blocks[2],
            FlowBlock::ListItem { ordered: true, .. }
        ));
        assert!(matches!(
            flow.blocks[3],
            FlowBlock::Table { header_rows: 1, .. }
        ));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn non_word_zip_returns_unsupported() {
        let path = build_docx(&[("xl/workbook.xml", b"<workbook/>")]);
        let limits = Limits::default();
        let src = DocSource::new(&path, &limits).unwrap();
        let ctx = OpenContext::new(limits, CancellationToken::new());
        let err = DocxHandler.open(&src, &ctx).unwrap_err();
        assert!(matches!(err, OfficeError::Unsupported { .. }));
        let _ = std::fs::remove_file(path);
    }
}
