package com.khanhdocnope.noffice.core

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.security.MessageDigest

sealed interface CopyOutcome {
    data class Ok(
        val path: String,
        val displayName: String,
        val sizeBytes: Long,
        val sha256: String,
    ) : CopyOutcome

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

/** Trùng với `max_file_bytes` của lõi Rust (300 MiB). */
private const val MAX_COPY_BYTES = 300L * 1024 * 1024

/**
 * Mở tệp từ URI (SAF / "Mở bằng" / chia sẻ). Đường nhanh: trao cho lõi Rust
 * fd của URI qua `/proc/self/fd/<fd>` để Rust đọc trực tiếp, bỏ lượt sao chép
 * toàn bộ tệp vào cache. Provider không seek được hoặc lỗi I/O thì rơi xuống
 * đường sao chép vào cache như trước. Chỉ lưu bản sao bền vững vào
 * `filesDir/library/` đối với tệp nhỏ hơn 15 MB (kèm băm SHA-256 chống trùng).
 * Blocking — gọi trên Dispatchers.IO.
 */
fun openFromUri(
    context: Context,
    uri: Uri,
    password: String? = null,
    onStage: ((String) -> Unit)? = null,
): OpenFlowOutcome {
    tryOpenViaFd(context, uri, password, onStage)?.let { return it }
    val copied = copyUriToCache(context, uri, onStage)
    val ok = when (copied) {
        is CopyOutcome.Ok -> copied
        is CopyOutcome.Error -> return OpenFlowOutcome.Failed(copied.kind, copied.message)
    }
    onStage?.invoke("Đang đọc tài liệu…")
    return when (val result = OfficeEngine.open(ok.path, ok.displayName, password)) {
        is OpenOutcome.Success -> {
            if (ok.sizeBytes < RecentStore.MAX_SAVE_BYTES) {
                runCatching {
                    RecentStore.upsertFromTempFile(
                        context = context,
                        tempFile = File(ok.path),
                        displayName = ok.displayName,
                        format = result.info.format,
                        kind = result.info.kind,
                        sizeBytes = ok.sizeBytes,
                        sha256 = ok.sha256,
                    )
                }
            } else {
                // Tệp >= 15 MB không lưu vào lịch sử; dọn bản tạm sau khi Rust đã nạp xong.
                runCatching { File(ok.path).delete() }
            }
            OpenFlowOutcome.Ready(result.handle, result.info, ok.displayName)
        }
        is OpenOutcome.Failure -> {
            // Xóa bản sao tạm nếu lõi từ chối tệp để không giữ dữ liệu lỗi.
            runCatching { File(ok.path).delete() }
            OpenFlowOutcome.Failed(result.kind, result.message)
        }
    }
}

/**
 * Mở lại một tệp đã lưu bản sao trong `filesDir/library/`.
 * Blocking — gọi trên Dispatchers.IO.
 */
fun openFromRecent(
    context: Context,
    item: RecentFile,
    password: String? = null,
    onStage: ((String) -> Unit)? = null,
): OpenFlowOutcome {
    val file = RecentStore.fileFor(context, item)
    if (!file.isFile) {
        RecentStore.remove(context, item.id)
        return OpenFlowOutcome.Failed("io", "Bản sao nội bộ của tệp này không còn tồn tại.")
    }
    onStage?.invoke("Đang đọc tài liệu…")
    return when (val result = OfficeEngine.open(file.absolutePath, item.displayName, password)) {
        is OpenOutcome.Success -> {
            RecentStore.touch(context, item.id)
            OpenFlowOutcome.Ready(result.handle, result.info, item.displayName)
        }
        is OpenOutcome.Failure -> OpenFlowOutcome.Failed(result.kind, result.message)
    }
}

fun copyUriToCache(
    context: Context,
    uri: Uri,
    onStage: ((String) -> Unit)? = null,
): CopyOutcome {
    val resolver = context.contentResolver
    val displayName = queryDisplayName(context, uri)
    val knownSize = querySize(context, uri)
    onStage?.invoke("Đang sao chép “$displayName”…")
    val dir = File(context.cacheDir, "open")
    if (!dir.exists() && !dir.mkdirs()) {
        return CopyOutcome.Error("io", "Không tạo được thư mục tạm nội bộ.")
    }
    // Chỉ giữ một bản sao tạm tại một thời điểm; bản lưu lâu dài nằm ở filesDir/library.
    dir.listFiles()?.forEach { old -> runCatching { old.delete() } }
    val target = File(dir, "current")
    val digest = MessageDigest.getInstance("SHA-256")
    return try {
        val input = resolver.openInputStream(uri)
            ?: return CopyOutcome.Error("io", "Không mở được tệp đã chọn.")
        var total = 0L
        var lastProgressAt = 0L
        input.use { src ->
            FileOutputStream(target).use { dst ->
                val buf = ByteArray(256 * 1024)
                while (true) {
                    val n = src.read(buf)
                    if (n < 0) break
                    total += n
                    if (total > MAX_COPY_BYTES) {
                        runCatching { target.delete() }
                        return CopyOutcome.Error(
                            "limit",
                            "Tệp vượt quá 300 MB nên Noffice không mở để bảo vệ thiết bị.",
                        )
                    }
                    if (total < RecentStore.MAX_SAVE_BYTES) {
                        digest.update(buf, 0, n)
                    }
                    dst.write(buf, 0, n)
                    if (total - lastProgressAt >= 1024L * 1024L) {
                        lastProgressAt = total
                        val sizeText = knownSize?.takeIf { it > 0L }?.let { " / ${formatFileSize(it)}" } ?: ""
                        onStage?.invoke("Đang sao chép “$displayName” — ${formatFileSize(total)}$sizeText")
                    }
                }
            }
        }
        val sha256 = if (total < RecentStore.MAX_SAVE_BYTES) {
            digest.digest().joinToString("") { b -> "%02x".format(b) }
        } else {
            ""
        }
        CopyOutcome.Ok(target.absolutePath, displayName, total, sha256)
    } catch (_: SecurityException) {
        runCatching { target.delete() }
        CopyOutcome.Error("io", "Không có quyền đọc tệp đã chọn.")
    } catch (e: IOException) {
        runCatching { target.delete() }
        CopyOutcome.Error("io", "Không đọc được tệp: ${e.message ?: "lỗi vào/ra"}")
    }
}

/** Chỉ xóa vùng đệm tạm (cacheDir/open), giữ nguyên thư viện lịch sử trong filesDir/library. */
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

private fun querySize(context: Context, uri: Uri): Long? {
    return try {
        context.contentResolver
            .query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (idx >= 0 && !cursor.isNull(idx)) cursor.getLong(idx) else null
                } else {
                    null
                }
            }
    } catch (_: Exception) {
        null
    }
}

/**
 * Đường mở nhanh qua fd trực tiếp. Trả `null` khi không áp dụng được
 * (provider không cho fd, kích thước không xác định, hoặc Rust báo lỗi I/O)
 * để người gọi rơi xuống đường sao chép vào cache. Lỗi phân tích
 * (hỏng/giới hạn/mã hóa...) là xác thực nên trả về ngay, không thử lại.
 * Chỉ dùng `/proc/self/fd` trong lúc `nativeOpen` chạy đồng bộ: mọi handler
 * đã nạp dữ liệu cần thiết vào bộ nhớ/session khi mở xong.
 */
private fun tryOpenViaFd(
    context: Context,
    uri: Uri,
    password: String?,
    onStage: ((String) -> Unit)?,
): OpenFlowOutcome? {
    val pfd = try {
        context.contentResolver.openFileDescriptor(uri, "r")
    } catch (_: Exception) {
        null
    } ?: return null
    try {
        val size = pfd.statSize
        if (size < 0L) return null
        val displayName = queryDisplayName(context, uri)
        onStage?.invoke("Đang đọc tài liệu…")
        return when (val result = OfficeEngine.open("/proc/self/fd/${pfd.fd}", displayName, password)) {
            is OpenOutcome.Success -> {
                if (size < RecentStore.MAX_SAVE_BYTES) {
                    // Lưu bản sao bền vững cho lịch sử gần đây (chỉ tệp nhỏ),
                    // tái dùng đường chép stream có sẵn vào cache.
                    val copied = copyUriToCache(context, uri)
                    if (copied is CopyOutcome.Ok) {
                        runCatching {
                            RecentStore.upsertFromTempFile(
                                context = context,
                                tempFile = File(copied.path),
                                displayName = displayName,
                                format = result.info.format,
                                kind = result.info.kind,
                                sizeBytes = copied.sizeBytes,
                                sha256 = copied.sha256,
                            )
                        }
                    }
                }
                OpenFlowOutcome.Ready(result.handle, result.info, displayName)
            }
            is OpenOutcome.Failure ->
                if (result.kind == "io") null
                else OpenFlowOutcome.Failed(result.kind, result.message)
        }
    } finally {
        runCatching { pfd.close() }
    }
}
