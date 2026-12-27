package com.khanhdocnope.noffice.core

import org.json.JSONException
import org.json.JSONObject

data class PageInfo(val w: Float, val h: Float)

data class SheetInfo(
    val name: String,
    val hidden: Boolean,
    val rows: Int,
    val cols: Int,
)

data class DocumentInfo(
    val kind: String,
    val format: String,
    val title: String,
    val pages: List<PageInfo>,
    val slideCount: Int,
    val slideWidthPt: Float,
    val slideHeightPt: Float,
    val sheets: List<SheetInfo>,
    val notes: List<String>,
    val warnings: List<String>,
)

sealed interface OpenOutcome {
    data class Success(val handle: Long, val info: DocumentInfo) : OpenOutcome
    data class Failure(val kind: String, val message: String) : OpenOutcome
}

/** Facade Kotlin mỏng trên lõi Rust: chỉ đọc JSON và chuyển kiểu, không chứa logic định dạng. */
object OfficeEngine {
    const val API_VERSION = 1

    fun open(path: String, displayName: String, password: String? = null): OpenOutcome {
        val raw = try {
            if (password.isNullOrEmpty()) {
                NativeBridge.nativeOpen(path, displayName)
            } else {
                NativeBridge.nativeOpenWithPassword(path, displayName, password)
            }
        } catch (e: Throwable) {
            return OpenOutcome.Failure(
                "internal",
                "Không gọi được lõi Rust: ${e.message ?: e.javaClass.simpleName}",
            )
        }
        return try {
            val obj = JSONObject(raw)
            if (obj.optBoolean("ok", false)) {
                val handle = obj.getLong("handle")
                val info = parseInfo(obj.getJSONObject("info"))
                OpenOutcome.Success(handle, info)
            } else {
                val err = obj.optJSONObject("error")
                val kind = err?.optString("kind")?.takeIf { it.isNotBlank() } ?: "internal"
                val message = err?.optString("message")?.takeIf { it.isNotBlank() }
                    ?: "Lỗi không xác định từ lõi"
                OpenOutcome.Failure(kind, message)
            }
        } catch (e: JSONException) {
            OpenOutcome.Failure("internal", "Phản hồi không hợp lệ từ lõi: ${e.message}")
        }
    }

    private fun parseInfo(o: JSONObject): DocumentInfo {
        val pages = mutableListOf<PageInfo>()
        o.optJSONArray("pages")?.let { arr ->
            for (i in 0 until arr.length()) {
                val p = arr.optJSONObject(i) ?: continue
                pages.add(
                    PageInfo(
                        w = p.optDouble("w", 0.0).toFloat(),
                        h = p.optDouble("h", 0.0).toFloat(),
                    )
                )
            }
        }
        val sheets = mutableListOf<SheetInfo>()
        o.optJSONArray("sheets")?.let { arr ->
            for (i in 0 until arr.length()) {
                val s = arr.optJSONObject(i) ?: continue
                sheets.add(
                    SheetInfo(
                        name = s.optString("name"),
                        hidden = s.optBoolean("hidden", false),
                        rows = s.optInt("rows", 0),
                        cols = s.optInt("cols", 0),
                    )
                )
            }
        }
        val notes = mutableListOf<String>()
        o.optJSONArray("notes")?.let { arr ->
            for (i in 0 until arr.length()) notes.add(arr.optString(i))
        }
        val warnings = mutableListOf<String>()
        o.optJSONArray("warnings")?.let { arr ->
            for (i in 0 until arr.length()) warnings.add(arr.optString(i))
        }
        return DocumentInfo(
            kind = o.optString("kind"),
            format = o.optString("format"),
            title = o.optString("title"),
            pages = pages,
            slideCount = o.optInt("slideCount", 0),
            slideWidthPt = o.optDouble("slideWidthPt", 0.0).toFloat(),
            slideHeightPt = o.optDouble("slideHeightPt", 0.0).toFloat(),
            sheets = sheets,
            notes = notes,
            warnings = warnings,
        )
    }
}
