package com.khanhdocnope.noffice.core

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.io.FileOutputStream
import java.io.IOException

sealed interface CopyOutcome {
    data class Ok(val path: String, val displayName: String) : CopyOutcome
    data class Error(val kind: String, val message: String) : CopyOutcome
}

sealed interface OpenFlowOutcome {
    data class Ready(
        val handle: Long,
        val info: DocumentInfo,
        val displayName: String,
    ) : OpenFlowOutcome

    data class Failed(val kind: String, val detail: String) : OpenFlowOutcome
}

/** Sao chép tối đa 320 MB — thấp hơn giới hạn 300 MiB của lõi một chút để lõi báo lỗi rõ ràng. */
private const val MAX_COPY_BYTES = 320L * 1024 * 1024

/**
 * Mở tệp từ URI (SAF / "Mở bằng" / chia sẻ): sao chép vào cacheDir nội bộ rồi
 * chuyển đường dẫn cho lõi Rust. Blocking — gọi trên Dispatchers.IO.
 */
fun openFromUri(context: Context, uri: Uri): OpenFlowOutcome {
    val copied = copyUriToCache(context, uri)
    val path = when (copied) {
        is CopyOutcome.Ok -> copied.path
        is CopyOutcome.Error -> return OpenFlowOutcome.Failed(copied.kind, copied.message)
    }
    val displayName = if (copied is CopyOutcome.Ok) copied.displayName else "document"
    return when (val result = OfficeEngine.open(path, displayName)) {
        is OpenOutcome.Success -> OpenFlowOutcome.Ready(result.handle, result.info, displayName)
        is OpenOutcome.Failure -> {
            // Xóa bản sao nếu lõi từ chối tệp để không giữ dữ liệu thừa.
            runCatching { File(path).delete() }
            OpenFlowOutcome.Failed(result.kind, result.message)
        }
    }
}

fun copyUriToCache(context: Context, uri: Uri): CopyOutcome {
    val resolver = context.contentResolver
    val displayName = queryDisplayName(context, uri)
    val dir = File(context.cacheDir, "open")
    if (!dir.exists() && !dir.mkdirs()) {
        return CopyOutcome.Error("io", "Không tạo được thư mục tạm nội bộ.")
    }
    // Chỉ giữ một bản sao tại một thời điểm để cache không tích tụ.
    dir.listFiles()?.forEach { old -> runCatching { old.delete() } }
    val target = File(dir, "current")
    return try {
        val input = resolver.openInputStream(uri)
            ?: return CopyOutcome.Error("io", "Không mở được tệp đã chọn.")
        input.use { src ->
            FileOutputStream(target).use { dst ->
                val buf = ByteArray(256 * 1024)
                var total = 0L
                while (true) {
                    val n = src.read(buf)
                    if (n < 0) break
                    total += n
                    if (total > MAX_COPY_BYTES) {
                        runCatching { target.delete() }
                        return CopyOutcome.Error(
                            "limit",
                            "Tệp vượt quá 320 MB nên Noffice không mở để bảo vệ thiết bị.",
                        )
                    }
                    dst.write(buf, 0, n)
                }
            }
        }
        CopyOutcome.Ok(target.absolutePath, displayName)
    } catch (_: SecurityException) {
        runCatching { target.delete() }
        CopyOutcome.Error("io", "Không có quyền đọc tệp đã chọn.")
    } catch (e: IOException) {
        runCatching { target.delete() }
        CopyOutcome.Error("io", "Không đọc được tệp: ${e.message ?: "lỗi vào/ra"}")
    }
}

/** Xóa bản sao tệp trong cache nội bộ khi đóng tài liệu. */
fun clearOpenCache(context: Context) {
    val dir = File(context.cacheDir, "open")
    dir.listFiles()?.forEach { old -> runCatching { old.delete() } }
}

private fun queryDisplayName(context: Context, uri: Uri): String {
    var name: String? = null
    try {
        context.contentResolver
            .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) name = cursor.getString(idx)
                }
            }
    } catch (_: Exception) {
        // Trình cung cấp không hỗ trợ truy vấn tên: dùng tên suy ra từ URI.
    }
    val fallback = uri.lastPathSegment?.substringAfterLast('/') ?: "document"
    val raw = name?.takeIf { it.isNotBlank() } ?: fallback
    return raw
        .replace(Regex("[\\x00-\\x1f/\\\\]"), "_")
        .take(160)
        .ifBlank { "document" }
}
