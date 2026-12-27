package com.khanhdocnope.noffice.ui

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.khanhdocnope.noffice.core.friendlyErrorMessage

@Composable
fun ErrorScreen(kind: String, detail: String, onBack: () -> Unit) {
    InlineErrorView(
        title = "Không mở được tài liệu",
        message = friendlyErrorMessage(kind, detail),
        actionLabel = "Quay lại",
        onAction = onBack,
        modifier = Modifier.windowInsetsPadding(WindowInsets.safeDrawing),
    )
}
