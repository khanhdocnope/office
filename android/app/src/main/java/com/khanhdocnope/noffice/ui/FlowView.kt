package com.khanhdocnope.noffice.ui

import android.annotation.SuppressLint
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import com.khanhdocnope.noffice.core.NativeBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayInputStream

private const val BASE_URL = "https://noffice.invalid/"
private const val INTERNAL_HOST = "noffice.invalid"

/**
 * Hiển thị tài liệu Flow bằng WebView chỉ đọc:
 * - JavaScript tắt, không truy cập file/content, chặn mạng.
 * - HTML do Rust sinh (đã escape, có CSP); ảnh nội bộ phục vụ qua
 *   shouldInterceptRequest tại `https://noffice.invalid/asset/<id>`.
 */
@Composable
fun FlowView(handle: Long) {
    var html by remember(handle) { mutableStateOf<String?>(null) }
    var failed by remember(handle) { mutableStateOf(false) }

    LaunchedEffect(handle) {
        val loaded = withContext(Dispatchers.IO) {
            try {
                NativeBridge.nativeFlowHtml(handle)
            } catch (_: Throwable) {
                ""
            }
        }
        if (loaded.isEmpty()) {
            failed = true
        } else {
            html = loaded
        }
    }

    val darkTheme = isSystemInDarkTheme()
    val currentHtml = html
    when {
        failed -> Box(
            modifier = Modifier.fillMaxSize(),
            contentAlignment = Alignment.Center,
        ) {
            Text("Không tạo được nội dung hiển thị.")
        }
        currentHtml == null -> Box(
            modifier = Modifier.fillMaxSize(),
            contentAlignment = Alignment.Center,
        ) {
            CircularProgressIndicator()
        }
        else -> AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                val webView = WebView(ctx)
                configureWebView(webView, handle, currentHtml, darkTheme)
                webView
            },
            onRelease = { view -> runCatching { view.destroy() } },
        )
    }
}

@SuppressLint("SetJavaScriptEnabled")
private fun configureWebView(webView: WebView, handle: Long, html: String, darkTheme: Boolean) {
    webView.setBackgroundColor((if (darkTheme) 0xFF0E1116 else 0xFFF1F4F8).toInt())
    val s = webView.settings
    s.javaScriptEnabled = false
    s.allowFileAccess = false
    s.allowContentAccess = false
    s.domStorageEnabled = false
    s.databaseEnabled = false
    s.loadsImagesAutomatically = true
    s.blockNetworkLoads = true
    s.cacheMode = WebSettings.LOAD_NO_CACHE
    s.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
    s.setSupportZoom(true)
    s.builtInZoomControls = true
    s.displayZoomControls = false
    s.mediaPlaybackRequiresUserGesture = true

    webView.webViewClient = object : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
            // Không bao giờ điều hướng ra khỏi nội dung nội bộ.
            return true
        }

        override fun shouldInterceptRequest(
            view: WebView?,
            request: WebResourceRequest?,
        ): WebResourceResponse? {
            val url = request?.url
            val scheme = url?.scheme?.lowercase()
            // Cho phép WebView tự nạp chuỗi HTML nội bộ từ loadDataWithBaseURL (data:/about:).
            if (scheme == "data" || scheme == "about") {
                return null
            }
            if (url != null && url.host == INTERNAL_HOST && url.path?.startsWith("/asset/") == true) {
                val id = url.path?.removePrefix("/asset/")?.toIntOrNull()
                val bytes = if (id != null && id >= 0) {
                    try {
                        NativeBridge.nativeAsset(handle, id)
                    } catch (_: Throwable) {
                        null
                    }
                } else {
                    null
                }
                if (bytes != null && bytes.isNotEmpty()) {
                    return WebResourceResponse(
                        guessMime(bytes),
                        null,
                        200,
                        "OK",
                        emptyMap(),
                        ByteArrayInputStream(bytes),
                    )
                }
                return emptyResponse(404, "Not Found")
            }
            return emptyResponse(403, "Forbidden")
        }
    }

    webView.loadDataWithBaseURL(BASE_URL, html, "text/html", "utf-8", null)
}

private fun emptyResponse(code: Int, reason: String): WebResourceResponse {
    return WebResourceResponse(
        "text/plain",
        "utf-8",
        code,
        reason,
        emptyMap(),
        ByteArrayInputStream(ByteArray(0)),
    )
}

private fun guessMime(b: ByteArray): String {
    fun starts(vararg sig: Int): Boolean {
        if (b.size < sig.size) return false
        for (i in sig.indices) {
            if ((b[i].toInt() and 0xFF) != sig[i]) return false
        }
        return true
    }
    return when {
        starts(0x89, 0x50, 0x4E, 0x47) -> "image/png"
        starts(0xFF, 0xD8, 0xFF) -> "image/jpeg"
        starts(0x47, 0x49, 0x46, 0x38) -> "image/gif"
        starts(0x52, 0x49, 0x46, 0x46) && b.size >= 12 &&
            (b[8].toInt() and 0xFF) == 0x57 && (b[9].toInt() and 0xFF) == 0x45 -> "image/webp"
        starts(0x42, 0x4D) -> "image/bmp"
        else -> "application/octet-stream"
    }
}
