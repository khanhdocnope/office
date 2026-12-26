//! Renderer của Noffice.
//!
//! - `flow_html`: `FlowDoc` → HTML5 + CSS nội tuyến (hiển thị trong WebView chỉ đọc).
//! - Renderer bảng tính (`sheet`) và slide (`paged`) được thêm ở các giai đoạn sau.

pub mod flow_html;

pub use flow_html::{escape_html, render_flow_html};
