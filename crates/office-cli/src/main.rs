//! office-cli — công cụ desktop để soi lỗi và sinh ảnh kiểm thử (golden) trên CI.
//!
//! ```text
//! office-cli info <tệp>
//! office-cli html <tệp> [tệp-ra.html]
//! office-cli render <tệp> <trang> <rộng-px> <cao-px|0> <tệp-ra.png>
//! office-cli viewport <tệp> <sheet> <r0> <r1> <c0> <c1>
//! ```

use std::io::Write;
use std::process::ExitCode;

use office_core::Engine;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("office-cli: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.get(1).map(|s| s.as_str()) else {
        return Err(usage());
    };
    match cmd {
        "version" => {
            println!(
                "office-cli {} (api {})",
                env!("CARGO_PKG_VERSION"),
                office_core::api_version()
            );
            Ok(())
        }
        "info" => {
            let path = args.get(2).ok_or_else(usage)?;
            let engine = Engine::default();
            let (_handle, info) = engine.open(path, path).map_err(|e| e.to_string())?;
            let json = serde_json::to_string(&info).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        "html" => {
            let path = args.get(2).ok_or_else(usage)?;
            let engine = Engine::default();
            let (handle, _info) = engine.open(path, path).map_err(|e| e.to_string())?;
            let html = engine.flow_html(handle).map_err(|e| e.to_string())?;
            match args.get(3) {
                Some(out) => std::fs::write(out, html).map_err(|e| e.to_string())?,
                None => {
                    let mut stdout = std::io::stdout().lock();
                    stdout
                        .write_all(html.as_bytes())
                        .map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        }
        "render" => {
            let path = args.get(2).ok_or_else(usage)?;
            let page: u32 = args
                .get(3)
                .ok_or_else(usage)?
                .parse()
                .map_err(|_| "số trang không hợp lệ".to_string())?;
            let width: u32 = args
                .get(4)
                .ok_or_else(usage)?
                .parse()
                .map_err(|_| "chiều rộng không hợp lệ".to_string())?;
            let height: u32 = args
                .get(5)
                .ok_or_else(usage)?
                .parse()
                .map_err(|_| "chiều cao không hợp lệ".to_string())?;
            let out = args.get(6).ok_or_else(usage)?;
            let engine = Engine::default();
            let (handle, _info) = engine.open(path, path).map_err(|e| e.to_string())?;
            let bitmap = engine
                .render_page(handle, page, width, height)
                .map_err(|e| e.to_string())?;
            write_png(out, &bitmap)?;
            println!(
                "đã ghi {out} ({}×{} px, trang {})",
                bitmap.width, bitmap.height, page
            );
            Ok(())
        }
        "viewport" => {
            let path = args.get(2).ok_or_else(usage)?;
            let num = |i: usize| -> Result<u32, String> {
                args.get(i)
                    .ok_or_else(usage)?
                    .parse::<u32>()
                    .map_err(|_| format!("đối số {i} không hợp lệ"))
            };
            let (sheet, r0, r1, c0, c1) = (num(3)?, num(4)?, num(5)?, num(6)?, num(7)?);
            let engine = Engine::default();
            let (handle, _info) = engine.open(path, path).map_err(|e| e.to_string())?;
            let vp = engine
                .viewport(handle, sheet, r0, r1, c0, c1)
                .map_err(|e| e.to_string())?;
            let json = serde_json::to_string(&vp).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        other => Err(format!("lệnh không hỗ trợ: {other}\n{}", usage())),
    }
}

fn write_png(path: &str, bitmap: &office_common::Bitmap) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(file, bitmap.width, bitmap.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(&bitmap.rgba)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn usage() -> String {
    "cách dùng:\n  office-cli info <tệp>\n  office-cli html <tệp> [tệp-ra.html]\n  office-cli render <tệp> <trang> <rộng-px> <cao-px|0> <tệp-ra.png>\n  office-cli viewport <tệp> <sheet> <r0> <r1> <c0> <c1>\n  office-cli version".to_string()
}
