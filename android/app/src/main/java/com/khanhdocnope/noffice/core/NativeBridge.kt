package com.khanhdocnope.noffice.core

/**
 * Cầu nối JNI tới `office-ffi` (thư viện `liboffice_ffi.so`).
 *
 * Tên hàm phải khớp chính xác các ký hiệu `Java_com_khanhdocnope_noffice_core_NativeBridge_*`
 * được xuất trong `crates/office-ffi/src/lib.rs`.
 */
object NativeBridge {
    init {
        System.loadLibrary("office_ffi")
    }

    external fun nativeApiVersion(): Int

    /** Trả JSON `{ok, handle, info}` hoặc `{ok:false, error:{kind, message}}`. */
    external fun nativeOpen(path: String, displayName: String): String

    external fun nativeOpenWithPassword(path: String, displayName: String, password: String): String

    external fun nativeClose(handle: Long)

    /** 8 byte header (u32 LE width, height) + RGBA; mảng rỗng nếu lỗi. */
    external fun nativeRenderPage(handle: Long, page: Int, widthPx: Int, heightPx: Int): ByteArray

    external fun nativeFlowHtml(handle: Long): String

    external fun nativeAsset(handle: Long, assetId: Int): ByteArray?

    external fun nativeViewport(handle: Long, sheet: Int, r0: Int, r1: Int, c0: Int, c1: Int): String
}
