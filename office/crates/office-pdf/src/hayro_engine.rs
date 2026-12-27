//! Engine PDF mặc định dùng `hayro` 0.10.0 (thuần Rust, Apache-2.0/MIT).
//!
//! `hayro_syntax::Pdf` là `Send + Sync` nên `HayroDocument` giữ luôn `Pdf` đã phân tích
//! trong `Arc<Vec<u8>>` nguồn (không sao chép byte tệp, không phân tích lại mỗi lần
//! render). Cache bitmap LRU nằm ở `office-core::Session`.

use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use office_common::{Bitmap, CancellationToken, Limits, OfficeError, PdfDocument, PdfEngine};
use office_ir::PageSize;

pub struct HayroEngine;

impl HayroEngine {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HayroEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfEngine for HayroEngine {
    fn id(&self) -> &'static str {
        "hayro"
    }

    fn open(
        &self,
        data: Arc<Vec<u8>>,
        limits: &Limits,
        cancel: &CancellationToken,
    ) -> Result<Box<dyn PdfDocument>, OfficeError> {
        cancel.check()?;
        let pdf = Pdf::new(data).map_err(map_load_error)?;
        let count = pdf.pages().len();
        if count > limits.max_pages as usize {
            return Err(OfficeError::limit(format!(
                "PDF có {count} trang, vượt giới hạn {}",
                limits.max_pages
            )));
        }
        let mut pages = Vec::with_capacity(count);
        for (idx, page) in pdf.pages().iter().enumerate() {
            cancel.check()?;
            let (w, h) = page.render_dimensions();
            if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
                return Err(OfficeError::corrupted(format!(
                    "trang {} có kích thước không hợp lệ",
                    idx + 1
                )));
            }
            // Giới hạn kích thước trang để phép nhân scale không tràn số.
            if w > 200_000.0 || h > 200_000.0 {
                return Err(OfficeError::limit(format!(
                    "trang {} quá lớn ({w}×{h} pt)",
                    idx + 1
                )));
            }
            pages.push(PageSize { w_pt: w, h_pt: h });
        }
        Ok(Box::new(HayroDocument {
            pdf,
            pages,
            max_dim: limits.max_render_dim.max(16),
        }))
    }
}

struct HayroDocument {
    pdf: Pdf,
    pages: Vec<PageSize>,
    max_dim: u32,
}

impl PdfDocument for HayroDocument {
    fn engine_id(&self) -> &'static str {
        "hayro"
    }

    fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    fn page_sizes(&self) -> &[PageSize] {
        &self.pages
    }

    fn render_page(
        &self,
        page: u32,
        width_px: u32,
        height_px: u32,
        cancel: &CancellationToken,
    ) -> Result<Bitmap, OfficeError> {
        cancel.check()?;
        let size = self
            .pages
            .get(page as usize)
            .copied()
            .ok_or_else(|| OfficeError::corrupted(format!("không có trang {page}")))?;
        let Some(page_ref) = self.pdf.pages().get(page as usize) else {
            return Err(OfficeError::corrupted(format!("không có trang {page}")));
        };
        let target_w = width_px.max(1) as f32;
        let scale_x = target_w / size.w_pt;
        let scale_y = if height_px == 0 {
            scale_x
        } else {
            height_px.max(1) as f32 / size.h_pt
        };
        let max_scale = (self.max_dim as f32 / size.w_pt).min(self.max_dim as f32 / size.h_pt);
        let scale = scale_x.min(scale_y).min(max_scale).max(0.001);

        let cache = RenderCache::new();
        let interpreter_settings = InterpreterSettings::default();
        let render_settings = RenderSettings::default();
        let pixmap_settings = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        };

        cancel.check()?;
        let pixmap = render(
            page_ref,
            &cache,
            &interpreter_settings,
            &render_settings,
            &pixmap_settings,
        );
        let w = pixmap.width() as u32;
        let h = pixmap.height() as u32;
        let rgba = pixmap.take_rgba8(ImageAlphaType::Alpha);
        if w == 0 || h == 0 || rgba.len() != (w as usize) * (h as usize) * 4 {
            return Err(OfficeError::Internal(
                "kích thước bitmap PDF không hợp lệ".into(),
            ));
        }
        Ok(Bitmap {
            width: w,
            height: h,
            rgba,
        })
    }
}

fn map_load_error(err: LoadPdfError) -> OfficeError {
    match err {
        LoadPdfError::Decryption(_) => OfficeError::Encrypted,
        LoadPdfError::Invalid => {
            OfficeError::corrupted("không đọc được cấu trúc PDF (tệp hỏng hoặc không phải PDF)")
        }
    }
}
