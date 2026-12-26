package com.khanhdocnope.noffice.core

/** Ánh xạ mã lỗi ổn định từ lõi Rust sang thông báo tiếng Việt thân thiện. */
fun friendlyErrorMessage(kind: String, detail: String): String {
    val base = when (kind) {
        "unsupported" -> "Noffice chưa hỗ trợ định dạng tệp này.\n\n" +
            "Hiện hỗ trợ: PDF, TXT, Markdown.\n" +
            "Đang phát triển: Word (DOCX), Excel (XLSX/CSV), PowerPoint (PPTX)."
        "encrypted" -> "Tệp được bảo vệ bằng mật khẩu. Noffice chưa hỗ trợ mở tệp mã hóa."
        "corrupted" -> "Tệp bị hỏng hoặc không đúng định dạng."
        "limit" -> "Tệp vượt giới hạn an toàn nên Noffice không mở để bảo vệ thiết bị."
        "cancelled" -> "Thao tác đã bị hủy."
        "io" -> "Không đọc được tệp."
        else -> "Đã xảy ra lỗi không mong muốn."
    }
    val d = detail.trim()
    return if (d.isEmpty()) base else "$base\n\nChi tiết kỹ thuật: $d"
}
