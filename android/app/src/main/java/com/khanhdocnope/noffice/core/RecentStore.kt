package com.khanhdocnope.noffice.core

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.UUID

/**
 * Một tệp đã mở được lưu bản sao cục bộ trong bộ nhớ nội bộ của ứng dụng
 * (`filesDir/library/`). Nhờ vậy, kể cả khi ứng dụng gửi (Zalo, Telegram, v.v.)
 * thu hồi hoặc xóa tệp gốc, người dùng vẫn mở lại được trong Noffice.
 */
data class RecentFile(
    val id: String,
    val displayName: String,
    val format: String,
    val kind: String,
    val sizeBytes: Long,
    val sha256: String,
    val openedAtMillis: Long,
    val storedFileName: String,
)

object RecentStore {
    private const val INDEX_FILE = "recent_files.json"
    private const val LIBRARY_DIR = "library"
    /** Chỉ lưu bản sao nội bộ cho các tệp nhỏ hơn 15 MiB để tránh chiếm dung lượng máy. */
    const val MAX_SAVE_BYTES = 15L * 1024 * 1024
    private const val MAX_ITEMS = 50
    private val lock = Any()

    fun libraryDir(context: Context): File {
        val dir = File(context.filesDir, LIBRARY_DIR)
        if (!dir.exists()) {
            dir.mkdirs()
        }
        return dir
    }

    fun fileFor(context: Context, item: RecentFile): File {
        // Chỉ lấy tên tệp đơn, tránh mọi đường dẫn ngoài libraryDir.
        val safeName = File(item.storedFileName).name
        return File(libraryDir(context), safeName)
    }

    fun list(context: Context): List<RecentFile> = synchronized(lock) {
        val raw = loadRaw(context)
        val dir = libraryDir(context)
        val alive = raw.filter { item ->
            val f = File(dir, File(item.storedFileName).name)
            f.isFile && f.length() > 0L
        }.sortedByDescending { it.openedAtMillis }
        if (alive.size != raw.size) {
            saveRaw(context, alive)
        }
        alive
    }

    /**
     * Đăng ký hoặc cập nhật tệp sau khi lõi Rust đã mở thành công từ [tempFile].
     * Nếu đã có bản sao cùng SHA-256 thì cập nhật thời gian mở và xóa [tempFile]
     * để không tốn dung lượng trùng lặp.
     */
    fun upsertFromTempFile(
        context: Context,
        tempFile: File,
        displayName: String,
        format: String,
        kind: String,
        sizeBytes: Long,
        sha256: String,
    ): RecentFile? = synchronized(lock) {
        if (sizeBytes >= MAX_SAVE_BYTES) {
            return@synchronized null
        }
        val now = System.currentTimeMillis()
        val current = loadRaw(context).toMutableList()
        val dir = libraryDir(context)

        val existingIdx = current.indexOfFirst { item ->
            item.sha256.isNotEmpty() &&
                item.sha256 == sha256 &&
                File(dir, File(item.storedFileName).name).isFile
        }

        val saved = if (existingIdx >= 0) {
            val prev = current.removeAt(existingIdx)
            runCatching { tempFile.delete() }
            prev.copy(
                displayName = displayName.ifBlank { prev.displayName },
                format = format.ifBlank { prev.format },
                kind = kind.ifBlank { prev.kind },
                openedAtMillis = now,
            )
        } else {
            val id = UUID.randomUUID().toString()
            val safeExt = format.lowercase(Locale.ROOT)
                .replace(Regex("[^a-z0-9]"), "")
                .take(8)
                .ifBlank { "bin" }
            val storedName = "$id.$safeExt"
            val dest = File(dir, storedName)
            val moved = tempFile.renameTo(dest)
            if (!moved) {
                tempFile.copyTo(dest, overwrite = true)
                runCatching { tempFile.delete() }
            }
            RecentFile(
                id = id,
                displayName = displayName,
                format = format,
                kind = kind,
                sizeBytes = sizeBytes,
                sha256 = sha256,
                openedAtMillis = now,
                storedFileName = storedName,
            )
        }

        current.add(0, saved)
        val sorted = current.sortedByDescending { it.openedAtMillis }
        val kept = sorted.take(MAX_ITEMS)
        val dropped = sorted.drop(MAX_ITEMS)
        for (old in dropped) {
            runCatching { File(dir, File(old.storedFileName).name).delete() }
        }
        saveRaw(context, kept)
        saved
    }

    fun touch(context: Context, id: String) = synchronized(lock) {
        val current = loadRaw(context).toMutableList()
        val idx = current.indexOfFirst { it.id == id }
        if (idx >= 0) {
            current[idx] = current[idx].copy(openedAtMillis = System.currentTimeMillis())
            saveRaw(context, current.sortedByDescending { it.openedAtMillis })
        }
    }

    fun remove(context: Context, id: String): List<RecentFile> = synchronized(lock) {
        val dir = libraryDir(context)
        val current = loadRaw(context)
        val target = current.firstOrNull { it.id == id }
        if (target != null) {
            runCatching { File(dir, File(target.storedFileName).name).delete() }
        }
        val remaining = current.filterNot { it.id == id }
            .sortedByDescending { it.openedAtMillis }
        saveRaw(context, remaining)
        clearOpenCache(context)
        remaining
    }

    fun clearAll(context: Context) = synchronized(lock) {
        val dir = libraryDir(context)
        dir.listFiles()?.forEach { f -> runCatching { f.delete() } }
        saveRaw(context, emptyList())
        clearOpenCache(context)
    }

    fun totalBytes(items: List<RecentFile>): Long = items.sumOf { it.sizeBytes }

    private fun indexFile(context: Context): File = File(context.filesDir, INDEX_FILE)

    private fun loadRaw(context: Context): List<RecentFile> {
        val file = indexFile(context)
        if (!file.isFile) return emptyList()
        return try {
            val arr = JSONArray(file.readText(Charsets.UTF_8))
            buildList(arr.length()) {
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("id")
                    val stored = obj.optString("storedFileName")
                    if (id.isBlank() || stored.isBlank()) continue
                    add(
                        RecentFile(
                            id = id,
                            displayName = obj.optString("displayName", "document"),
                            format = obj.optString("format", "txt"),
                            kind = obj.optString("kind", "flow"),
                            sizeBytes = obj.optLong("sizeBytes", 0L),
                            sha256 = obj.optString("sha256", ""),
                            openedAtMillis = obj.optLong("openedAtMillis", 0L),
                            storedFileName = stored,
                        )
                    )
                }
            }
        } catch (_: Exception) {
            emptyList()
        }
    }

    private fun saveRaw(context: Context, items: List<RecentFile>) {
        try {
            val arr = JSONArray()
            for (item in items) {
                val obj = JSONObject()
                obj.put("id", item.id)
                obj.put("displayName", item.displayName)
                obj.put("format", item.format)
                obj.put("kind", item.kind)
                obj.put("sizeBytes", item.sizeBytes)
                obj.put("sha256", item.sha256)
                obj.put("openedAtMillis", item.openedAtMillis)
                obj.put("storedFileName", item.storedFileName)
                arr.put(obj)
            }
            val target = indexFile(context)
            val tmp = File(context.filesDir, "$INDEX_FILE.tmp")
            tmp.writeText(arr.toString(), Charsets.UTF_8)
            if (!tmp.renameTo(target)) {
                tmp.copyTo(target, overwrite = true)
                runCatching { tmp.delete() }
            }
        } catch (_: Exception) {
            // Không làm sập app nếu bộ nhớ đầy hoặc lỗi ghi tạm.
        }
    }
}

fun formatFileSize(bytes: Long): String {
    if (bytes < 1024L) return "$bytes B"
    val kb = bytes / 1024.0
    if (kb < 1024.0) return String.format(Locale.US, "%.0f KB", kb)
    val mb = kb / 1024.0
    if (mb < 1024.0) return String.format(Locale.US, "%.1f MB", mb)
    val gb = mb / 1024.0
    return String.format(Locale.US, "%.2f GB", gb)
}

fun formatRelativeTime(timestampMillis: Long): String {
    if (timestampMillis <= 0L) return ""
    val now = Calendar.getInstance()
    val then = Calendar.getInstance().apply { timeInMillis = timestampMillis }
    val diffMs = (now.timeInMillis - timestampMillis).coerceAtLeast(0L)
    val diffMin = diffMs / 60_000L
    if (diffMin < 1L) return "Vừa xong"
    if (diffMin < 60L) return "$diffMin phút trước"

    val timeFmt = SimpleDateFormat("HH:mm", Locale.getDefault())
    val sameYear = now.get(Calendar.YEAR) == then.get(Calendar.YEAR)
    val dayDiff = now.get(Calendar.DAY_OF_YEAR) - then.get(Calendar.DAY_OF_YEAR)
    if (sameYear && dayDiff == 0) {
        return "Hôm nay, ${timeFmt.format(Date(timestampMillis))}"
    }
    if (sameYear && dayDiff == 1) {
        return "Hôm qua, ${timeFmt.format(Date(timestampMillis))}"
    }
    val dateFmt = SimpleDateFormat(if (sameYear) "dd/MM" else "dd/MM/yyyy", Locale.getDefault())
    return dateFmt.format(Date(timestampMillis))
}
