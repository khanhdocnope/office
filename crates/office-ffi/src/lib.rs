//! Cầu nối JNI cho Noffice.
//!
//! Lớp Kotlin `com.khanhdocnope.noffice.core.NativeBridge` gọi trực tiếp các hàm
//! `native*` dưới đây. Dữ liệu có cấu trúc đi qua JSON (hạt lớn, dễ tiến hóa);
//! bitmap đi qua mảng byte: 4 byte width (LE) + 4 byte height (LE) + RGBA.
//! Mọi lời gọi đều được bọc `catch_unwind` để panic không bao giờ làm sập app.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::LazyLock;

use jni::objects::{JObject, JString};
use jni::sys::{jbyteArray, jint, jlong, jstring};
use jni::JNIEnv;
use office_common::OfficeError;
use office_core::{DocumentInfo, Engine};
use serde::Serialize;

static ENGINE: LazyLock<Engine> = LazyLock::new(Engine::default);

const INTERNAL_JSON: &str =
    "{\"ok\":false,\"error\":{\"kind\":\"internal\",\"message\":\"lỗi nội bộ trong lõi Rust\"}}";

#[derive(Serialize)]
struct ErrorDto {
    kind: String,
    message: String,
}

#[derive(Serialize)]
struct OpenResponse {
    ok: bool,
    handle: Option<u64>,
    info: Option<DocumentInfo>,
    error: Option<ErrorDto>,
}

fn error_dto(e: &OfficeError) -> ErrorDto {
    ErrorDto {
        kind: e.kind().to_string(),
        message: e.to_string(),
    }
}

fn read_jstring(env: &mut JNIEnv, s: &JString) -> String {
    match env.get_string(s) {
        Ok(value) => value.into(),
        Err(_) => String::new(),
    }
}

fn to_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    match env.new_string(s) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn to_jbytes(env: &mut JNIEnv, data: &[u8]) -> jbyteArray {
    match env.byte_array_from_slice(data) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeApiVersion(
    _env: JNIEnv,
    _this: JObject,
) -> jint {
    office_core::api_version() as jint
}

#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeOpen(
    mut env: JNIEnv,
    _this: JObject,
    path: JString,
    display_name: JString,
) -> jstring {
    let json = catch_unwind(AssertUnwindSafe(|| {
        let path = read_jstring(&mut env, &path);
        let name = read_jstring(&mut env, &display_name);
        let response = match ENGINE.open(&path, &name) {
            Ok((handle, info)) => OpenResponse {
                ok: true,
                handle: Some(handle),
                info: Some(info),
                error: None,
            },
            Err(e) => OpenResponse {
                ok: false,
                handle: None,
                info: None,
                error: Some(error_dto(&e)),
            },
        };
        serde_json::to_string(&response).unwrap_or_else(|_| INTERNAL_JSON.to_string())
    }))
    .unwrap_or_else(|_| INTERNAL_JSON.to_string());
    to_jstring(&mut env, &json)
}


#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeOpenWithPassword(
    mut env: JNIEnv,
    _this: JObject,
    path: JString,
    display_name: JString,
    password: JString,
) -> jstring {
    let json = catch_unwind(AssertUnwindSafe(|| {
        let path = read_jstring(&mut env, &path);
        let name = read_jstring(&mut env, &display_name);
        let pwd = read_jstring(&mut env, &password);
        let pwd_opt = if pwd.is_empty() { None } else { Some(pwd) };
        let response = match ENGINE.open_with_password(&path, &name, pwd_opt) {
            Ok((handle, info)) => OpenResponse {
                ok: true,
                handle: Some(handle),
                info: Some(info),
                error: None,
            },
            Err(e) => OpenResponse {
                ok: false,
                handle: None,
                info: None,
                error: Some(error_dto(&e)),
            },
        };
        serde_json::to_string(&response).unwrap_or_else(|_| INTERNAL_JSON.to_string())
    }))
    .unwrap_or_else(|_| INTERNAL_JSON.to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeClose(
    _env: JNIEnv,
    _this: JObject,
    handle: jlong,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if handle > 0 {
            ENGINE.close(handle as u64);
        }
    }));
}

#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeRenderPage(
    mut env: JNIEnv,
    _this: JObject,
    handle: jlong,
    page: jint,
    width_px: jint,
    height_px: jint,
) -> jbyteArray {
    let data = catch_unwind(AssertUnwindSafe(|| {
        if handle <= 0 || page < 0 || width_px <= 0 {
            return Vec::new();
        }
        match ENGINE.render_page(
            handle as u64,
            page as u32,
            width_px as u32,
            height_px.max(0) as u32,
        ) {
            Ok(bitmap) => bitmap.to_wire(),
            Err(_) => Vec::new(),
        }
    }))
    .unwrap_or_default();
    to_jbytes(&mut env, &data)
}

#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeFlowHtml(
    mut env: JNIEnv,
    _this: JObject,
    handle: jlong,
) -> jstring {
    let html = catch_unwind(AssertUnwindSafe(|| {
        if handle <= 0 {
            return String::new();
        }
        ENGINE.flow_html(handle as u64).unwrap_or_default()
    }))
    .unwrap_or_default();
    to_jstring(&mut env, &html)
}

#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeAsset(
    mut env: JNIEnv,
    _this: JObject,
    handle: jlong,
    asset_id: jint,
) -> jbyteArray {
    let data = catch_unwind(AssertUnwindSafe(|| {
        if handle <= 0 || asset_id < 0 {
            return Vec::new();
        }
        match ENGINE.asset(handle as u64, asset_id as u32) {
            Ok((_mime, bytes)) => bytes,
            Err(_) => Vec::new(),
        }
    }))
    .unwrap_or_default();
    to_jbytes(&mut env, &data)
}

#[allow(clippy::too_many_arguments)] // chữ ký JNI cố định: env, this, handle, sheet, r0, r1, c0, c1
#[no_mangle]
pub extern "system" fn Java_com_khanhdocnope_noffice_core_NativeBridge_nativeViewport(
    mut env: JNIEnv,
    _this: JObject,
    handle: jlong,
    sheet: jint,
    r0: jint,
    r1: jint,
    c0: jint,
    c1: jint,
) -> jstring {
    let json = catch_unwind(AssertUnwindSafe(|| {
        if handle <= 0 || sheet < 0 {
            return String::new();
        }
        match ENGINE.viewport(
            handle as u64,
            sheet as u32,
            r0.max(0) as u32,
            r1.max(0) as u32,
            c0.max(0) as u32,
            c1.max(0) as u32,
        ) {
            Ok(vp) => serde_json::to_string(&vp).unwrap_or_default(),
            Err(_) => String::new(),
        }
    }))
    .unwrap_or_default();
    to_jstring(&mut env, &json)
}
