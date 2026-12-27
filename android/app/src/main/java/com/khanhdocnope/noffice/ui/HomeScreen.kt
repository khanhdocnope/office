package com.khanhdocnope.noffice.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.khanhdocnope.noffice.core.RecentFile
import com.khanhdocnope.noffice.core.RecentStore
import com.khanhdocnope.noffice.core.formatFileSize
import com.khanhdocnope.noffice.core.formatRelativeTime

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HomeScreen(
    recentFiles: List<RecentFile>,
    themeMode: ThemeMode,
    onCycleThemeMode: () -> Unit,
    onOpenFile: () -> Unit,
    onOpenRecent: (RecentFile) -> Unit,
    onRemoveRecent: (RecentFile) -> Unit,
    onClearAllRecents: () -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    var showClearDialog by remember { mutableStateOf(false) }

    if (showClearDialog) {
        AlertDialog(
            onDismissRequest = { showClearDialog = false },
            title = { Text("Xóa toàn bộ lịch sử?") },
            text = {
                val totalSize = formatFileSize(RecentStore.totalBytes(recentFiles))
                Text("Noffice sẽ xóa ${recentFiles.size} bản sao cục bộ ($totalSize) và các tệp lưu tạm khỏi ứng dụng. Tệp gốc ở nơi khác không bị ảnh hưởng.")
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showClearDialog = false
                        onClearAllRecents()
                    },
                    colors = ButtonDefaults.textButtonColors(contentColor = colors.error),
                ) {
                    Text("Xóa tất cả")
                }
            },
            dismissButton = {
                TextButton(onClick = { showClearDialog = false }) {
                    Text("Hủy")
                }
            },
        )
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
        contentAlignment = Alignment.TopCenter,
    ) {
        val sidePad = if (maxWidth < 360.dp) 16.dp else 24.dp
        val isCompact = maxWidth < 360.dp

        Column(
            modifier = Modifier
                .fillMaxSize()
                .widthIn(max = 600.dp)
                .padding(horizontal = sidePad, vertical = 16.dp),
        ) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
            ) {
                Spacer(Modifier.height(if (isCompact) 12.dp else 20.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    NofficeLogoBadge()
                    Spacer(Modifier.width(14.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Noffice",
                            style = MaterialTheme.typography.displaySmall,
                            color = colors.onBackground,
                        )
                        Text(
                            text = "Trình đọc tài liệu ngoại tuyến",
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.onSurfaceVariant,
                        )
                    }
                    Surface(
                        shape = RoundedCornerShape(999.dp),
                        color = colors.surfaceVariant,
                        border = BorderStroke(0.5.dp, colors.outlineVariant),
                        modifier = Modifier
                            .heightIn(min = 40.dp)
                            .clip(RoundedCornerShape(999.dp))
                            .clickable { onCycleThemeMode() },
                    ) {
                        Box(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = themeMode.label,
                                style = MaterialTheme.typography.labelLarge,
                                color = colors.onSurface,
                                maxLines = 1,
                            )
                        }
                    }
                }

                Spacer(Modifier.height(18.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    InfoPill("Chỉ đọc")
                    InfoPill("Lưu bản sao nội bộ")
                    InfoPill("Không cần mạng")
                }

                if (recentFiles.isNotEmpty()) {
                    Spacer(Modifier.height(26.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 4.dp, bottom = 8.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "ĐÃ MỞ GẦN ĐÂY",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.onSurfaceVariant,
                            )
                            Text(
                                text = "${recentFiles.size} tệp · ${formatFileSize(RecentStore.totalBytes(recentFiles))}",
                                style = MaterialTheme.typography.bodySmall,
                                color = colors.onSurfaceVariant,
                            )
                        }
                        Box(
                            modifier = Modifier
                                .heightIn(min = 40.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .clickable { showClearDialog = true }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "Xóa tất cả",
                                style = MaterialTheme.typography.labelLarge,
                                color = colors.error,
                            )
                        }
                    }

                    Surface(
                        shape = RoundedCornerShape(18.dp),
                        color = colors.surface,
                        border = BorderStroke(0.5.dp, colors.outlineVariant),
                        tonalElevation = 1.dp,
                    ) {
                        Column {
                            recentFiles.forEachIndexed { idx, item ->
                                RecentFileRow(
                                    item = item,
                                    onClick = { onOpenRecent(item) },
                                    onRemove = { onRemoveRecent(item) },
                                )
                                if (idx < recentFiles.lastIndex) {
                                    RowDivider()
                                }
                            }
                        }
                    }
                }

                Spacer(Modifier.height(24.dp))
                Text(
                    text = "ĐỊNH DẠNG HỖ TRỢ",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSurfaceVariant,
                    modifier = Modifier.padding(start = 4.dp, bottom = 10.dp),
                )
                Surface(
                    shape = RoundedCornerShape(18.dp),
                    color = colors.surface,
                    border = BorderStroke(0.5.dp, colors.outlineVariant),
                    tonalElevation = 1.dp,
                ) {
                    Column {
                        FormatRow(
                            name = "Word",
                            description = "Tài liệu định dạng dòng chảy, bảng và ảnh",
                            badge = "W",
                            extensions = "DOCX · DOC · RTF · ODT",
                            formatKey = "docx",
                            compact = isCompact,
                        )
                        RowDivider()
                        FormatRow(
                            name = "PDF",
                            description = "Xem trang sắc nét, cuộn và phóng to",
                            badge = "PDF",
                            extensions = "PDF",
                            formatKey = "pdf",
                            compact = isCompact,
                        )
                        RowDivider()
                        FormatRow(
                            name = "Bảng tính",
                            description = "Nhiều trang tính, ô gộp và định dạng",
                            badge = "X",
                            extensions = "XLSX · XLS · XLSB · ODS · CSV",
                            formatKey = "xlsx",
                            compact = isCompact,
                        )
                        RowDivider()
                        FormatRow(
                            name = "Văn bản",
                            description = "Văn bản thuần và Markdown",
                            badge = "T",
                            extensions = "TXT · MD",
                            formatKey = "txt",
                            compact = isCompact,
                        )
                    }
                }
                Spacer(Modifier.height(20.dp))
            }

            Button(
                onClick = onOpenFile,
                shape = RoundedCornerShape(16.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.primary,
                    contentColor = colors.onPrimary,
                ),
                elevation = ButtonDefaults.buttonElevation(
                    defaultElevation = 2.dp,
                    pressedElevation = 0.dp,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 56.dp),
            ) {
                FolderOpenIcon(colors.onPrimary)
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "Mở tệp",
                    style = MaterialTheme.typography.titleMedium,
                )
            }
            Spacer(Modifier.height(10.dp))
            Text(
                text = "Chỉ lưu bản sao trong app cho tệp dưới 15 MB.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                modifier = Modifier.align(Alignment.CenterHorizontally),
            )
        }
    }
}

@Composable
private fun RecentFileRow(
    item: RecentFile,
    onClick: () -> Unit,
    onRemove: () -> Unit,
) {
    val palette = formatPalette(item.format)
    val colors = MaterialTheme.colorScheme
    val badge = when (item.format.lowercase()) {
        "docx", "docm", "doc" -> "W"
        "pdf" -> "PDF"
        "xlsx", "xlsm", "xls", "csv", "tsv" -> "X"
        else -> "T"
    }
    val timeLabel = formatRelativeTime(item.openedAtMillis)
    val metaLine = buildString {
        append(item.format.uppercase())
        append(" · ")
        append(formatFileSize(item.sizeBytes))
        if (timeLabel.isNotEmpty()) {
            append(" · ")
            append(timeLabel)
        }
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .clickable(onClick = onClick)
            .padding(start = 16.dp, end = 6.dp, top = 12.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(palette.softBg),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = badge,
                color = palette.accent,
                fontWeight = FontWeight.Bold,
                fontSize = if (badge.length > 1) 11.sp else 17.sp,
                letterSpacing = if (badge.length > 1) 0.2.sp else 0.sp,
            )
        }
        Spacer(Modifier.width(14.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = item.displayName,
                style = MaterialTheme.typography.titleMedium,
                color = colors.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = metaLine,
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        IconButton(
            onClick = onRemove,
            modifier = Modifier
                .size(48.dp)
                .semantics { contentDescription = "Xóa khỏi lịch sử" },
        ) {
            TrashIcon(colors.onSurfaceVariant)
        }
    }
}

@Composable
private fun TrashIcon(tint: Color) {
    Canvas(Modifier.size(20.dp)) {
        val w = size.width
        val h = size.height
        val stroke = 1.7.dp.toPx()
        drawLine(tint, Offset(w * 0.20f, h * 0.28f), Offset(w * 0.80f, h * 0.28f), stroke, StrokeCap.Round)
        drawLine(tint, Offset(w * 0.38f, h * 0.16f), Offset(w * 0.62f, h * 0.16f), stroke, StrokeCap.Round)
        drawRoundRect(
            color = tint,
            topLeft = Offset(w * 0.26f, h * 0.28f),
            size = Size(w * 0.48f, h * 0.56f),
            cornerRadius = CornerRadius(2.dp.toPx(), 2.dp.toPx()),
            style = androidx.compose.ui.graphics.drawscope.Stroke(width = stroke),
        )
        drawLine(tint, Offset(w * 0.42f, h * 0.44f), Offset(w * 0.42f, h * 0.70f), stroke * 0.85f, StrokeCap.Round)
        drawLine(tint, Offset(w * 0.58f, h * 0.44f), Offset(w * 0.58f, h * 0.70f), stroke * 0.85f, StrokeCap.Round)
    }
}

@Composable
private fun NofficeLogoBadge() {
    val primary = MaterialTheme.colorScheme.primary
    val container = MaterialTheme.colorScheme.primaryContainer
    Box(
        modifier = Modifier
            .size(56.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(primary),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(30.dp)) {
            val w = size.width
            val h = size.height
            drawRoundRect(
                color = container.copy(alpha = 0.45f),
                topLeft = Offset(w * 0.22f, h * 0.08f),
                size = Size(w * 0.66f, h * 0.72f),
                cornerRadius = CornerRadius(4.dp.toPx(), 4.dp.toPx()),
            )
            drawRoundRect(
                color = Color.White,
                topLeft = Offset(w * 0.12f, h * 0.2f),
                size = Size(w * 0.68f, h * 0.72f),
                cornerRadius = CornerRadius(4.dp.toPx(), 4.dp.toPx()),
            )
            val stroke = 2.dp.toPx()
            drawLine(
                color = primary,
                start = Offset(w * 0.26f, h * 0.42f),
                end = Offset(w * 0.66f, h * 0.42f),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color = primary.copy(alpha = 0.7f),
                start = Offset(w * 0.26f, h * 0.57f),
                end = Offset(w * 0.60f, h * 0.57f),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color = primary.copy(alpha = 0.45f),
                start = Offset(w * 0.26f, h * 0.72f),
                end = Offset(w * 0.48f, h * 0.72f),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
        }
    }
}

@Composable
private fun InfoPill(label: String) {
    val colors = MaterialTheme.colorScheme
    Surface(
        shape = RoundedCornerShape(999.dp),
        color = colors.surfaceVariant,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
        )
    }
}

@Composable
private fun FormatRow(
    name: String,
    description: String,
    badge: String,
    extensions: String,
    formatKey: String,
    compact: Boolean,
) {
    val palette = formatPalette(formatKey)
    val colors = MaterialTheme.colorScheme
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(palette.softBg),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = badge,
                color = palette.accent,
                fontWeight = FontWeight.Bold,
                fontSize = if (badge.length > 1) 11.sp else 17.sp,
                letterSpacing = if (badge.length > 1) 0.2.sp else 0.sp,
            )
        }
        Spacer(Modifier.width(14.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = name,
                style = MaterialTheme.typography.titleMedium,
                color = colors.onSurface,
            )
            Text(
                text = description,
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
            )
            if (compact) {
                Spacer(Modifier.height(6.dp))
                Surface(
                    shape = RoundedCornerShape(8.dp),
                    color = palette.softBg,
                ) {
                    Text(
                        text = extensions,
                        style = MaterialTheme.typography.labelSmall,
                        color = palette.accent,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                }
            }
        }
        if (!compact) {
            Spacer(Modifier.width(10.dp))
            Surface(
                shape = RoundedCornerShape(8.dp),
                color = palette.softBg,
            ) {
                Text(
                    text = extensions,
                    style = MaterialTheme.typography.labelSmall,
                    color = palette.accent,
                    modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
                )
            }
        }
    }
}

@Composable
private fun FolderOpenIcon(tint: Color) {
    Canvas(Modifier.size(20.dp)) {
        val w = size.width
        val h = size.height
        val stroke = 1.9.dp.toPx()
        drawRoundRect(
            color = tint,
            topLeft = Offset(w * 0.16f, h * 0.12f),
            size = Size(w * 0.68f, h * 0.76f),
            cornerRadius = CornerRadius(3.dp.toPx(), 3.dp.toPx()),
            style = androidx.compose.ui.graphics.drawscope.Stroke(width = stroke),
        )
        drawLine(
            color = tint,
            start = Offset(w * 0.50f, h * 0.34f),
            end = Offset(w * 0.50f, h * 0.66f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
        drawLine(
            color = tint,
            start = Offset(w * 0.34f, h * 0.50f),
            end = Offset(w * 0.66f, h * 0.50f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
    }
}

@Composable
private fun RowDivider() {
    HorizontalDivider(
        modifier = Modifier.padding(start = 74.dp, end = 16.dp),
        thickness = 0.5.dp,
        color = MaterialTheme.colorScheme.outlineVariant,
    )
}
