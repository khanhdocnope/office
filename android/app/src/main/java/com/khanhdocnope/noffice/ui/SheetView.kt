package com.khanhdocnope.noffice.ui

import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.ScrollState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.khanhdocnope.noffice.core.NativeBridge
import com.khanhdocnope.noffice.core.SheetInfo
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.json.JSONObject

private const val ROW_WINDOW = 120
private const val COL_WINDOW = 40
private const val ROW_BUFFER = 20

private data class SheetCell(
    val r: Int,
    val c: Int,
    val text: String,
    val bold: Boolean,
    val italic: Boolean,
    val underline: Boolean,
    val size: Float,
    val color: Int?,
    val bg: Int?,
    val ha: String,
    val va: String,
    val wrap: Boolean,
    val border: Int,
    val rs: Int,
    val cs: Int,
    val covered: Boolean,
)

private data class SheetViewport(
    val r0: Int,
    val c0: Int,
    val rowHeights: List<Float>,
    val colWidths: List<Float>,
    val frozenRows: Int,
    val frozenCols: Int,
    val totalRows: Int,
    val totalCols: Int,
    val cells: List<SheetCell>,
)

private data class SelectedCell(val r: Int, val c: Int, val text: String)

private data class RowPiece(
    val index: Int,
    val widthDp: Float,
    val cell: SheetCell?,
)

/**
 * Trình xem bảng tính: tab chọn trang tính, lưới ảo hóa theo hàng (cuộn tới hàng
 * trăm nghìn dòng), cửa sổ cột theo lô, gộp ô, đóng băng hàng/cột, style cơ bản
 * và sao chép giá trị ô. Dữ liệu viewport do `office-core` tính qua JNI.
 */
@Composable
fun SheetView(handle: Long, sheets: List<SheetInfo>) {
    key(handle) {
        SheetViewContent(handle = handle, sheets = sheets)
    }
}

@Composable
private fun SheetViewContent(handle: Long, sheets: List<SheetInfo>) {
    if (sheets.isEmpty()) {
        PlaceholderView("Tệp bảng tính không có trang tính nào.")
        return
    }
    val initialSheet = remember(sheets) {
        sheets.indexOfFirst { !it.hidden }.let { if (it >= 0) it else 0 }
    }
    var sheetIndex by remember { mutableIntStateOf(initialSheet) }
    var colStart by remember { mutableIntStateOf(0) }
    var mainVp by remember { mutableStateOf<SheetViewport?>(null) }
    var frozenVp by remember { mutableStateOf<SheetViewport?>(null) }
    var loadError by remember { mutableStateOf(false) }
    var retryKey by remember { mutableIntStateOf(0) }
    var selected by remember { mutableStateOf<SelectedCell?>(null) }
    val lastSheet = remember { mutableIntStateOf(-1) }
    val listState = rememberLazyListState()
    val hScroll = rememberScrollState()
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current

    val sheet = sheets.getOrNull(sheetIndex) ?: sheets[0]
    val totalRows = sheet.rows
    val totalCols = sheet.cols

    LaunchedEffect(handle, sheetIndex, colStart, retryKey) {
        mainVp = null
        frozenVp = null
        loadError = false
        selected = null
        if (lastSheet.intValue >= 0 && lastSheet.intValue != sheetIndex) {
            lastSheet.intValue = sheetIndex
            if (hScroll.value != 0) runCatching { hScroll.scrollTo(0) }
            if (totalRows > 0 && listState.firstVisibleItemIndex != 0) {
                runCatching { listState.scrollToItem(0) }
            }
        } else if (lastSheet.intValue < 0) {
            lastSheet.intValue = sheetIndex
        }
        if (totalRows <= 0 || totalCols <= 0) return@LaunchedEffect
        val c0 = colStart.coerceAtLeast(0)
        val c1 = min(totalCols - 1, c0 + COL_WINDOW - 1)
        if (c0 > c1) return@LaunchedEffect
        val first = listState.firstVisibleItemIndex
        val start = windowStart(first, totalRows)
        val end = min(totalRows - 1, start + ROW_WINDOW - 1)
        val vp = withContext(Dispatchers.IO) {
            fetchViewport(handle, sheetIndex, start, end, c0, c1)
        }
        if (vp == null) {
            loadError = true
            return@LaunchedEffect
        }
        mainVp = vp
        if (vp.frozenRows > 0) {
            val frozenEnd = min(totalRows - 1, vp.frozenRows - 1)
            frozenVp = withContext(Dispatchers.IO) {
                fetchViewport(handle, sheetIndex, 0, frozenEnd, c0, c1)
            }
        }
        snapshotFlow {
            val visible = listState.layoutInfo.visibleItemsInfo.size
            listState.firstVisibleItemIndex to visible
        }
            .distinctUntilChanged()
            .collectLatest { (firstVisible, visibleCount) ->
                val cur = mainVp ?: return@collectLatest
                val curStart = cur.r0
                val curEnd = cur.r0 + cur.rowHeights.size - 1
                val needStart = firstVisible
                val needEnd = min(totalRows - 1, firstVisible + maxOf(visibleCount, 1) - 1)
                val uncovered = needStart < curStart || needEnd > curEnd
                val nearEnd = curEnd < totalRows - 1 && needEnd + 15 > curEnd
                if (uncovered || nearEnd) {
                    val s = windowStart(needStart, totalRows)
                    val e = min(totalRows - 1, s + ROW_WINDOW - 1)
                    if (s != curStart || e != curEnd) {
                        val next = withContext(Dispatchers.IO) {
                            fetchViewport(handle, sheetIndex, s, e, c0, c1)
                        }
                        if (next != null) {
                            mainVp = next
                            loadError = false
                        } else {
                            loadError = true
                        }
                    }
                }
            }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        val sheetBg = MaterialTheme.colorScheme.background
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(sheetBg),
        ) {
            val vp = mainVp
            when {
                totalRows <= 0 || totalCols <= 0 ->
                    PlaceholderView("Trang tính trống.")
                vp == null && loadError -> InlineErrorView(
                    title = "Không đọc được trang tính",
                    message = "Không tải được dữ liệu bảng tính này. Bạn có thể thử mở lại.",
                    actionLabel = "Thử lại",
                    onAction = { retryKey += 1 },
                )
                vp == null -> LoadingView(
                    title = "Đang tải trang tính…",
                    subtitle = "Đang chuẩn bị dữ liệu hiển thị",
                )
                else -> {
                    val cellsByPos = remember(vp) {
                        vp.cells.associateBy { it.r to it.c }
                    }
                    val frozen = frozenVp
                    val frozenCells = remember(frozen) {
                        frozen?.cells?.associateBy { it.r to it.c } ?: emptyMap()
                    }
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        items(count = totalRows) { row ->
                            val height = if (row >= vp.r0 && row < vp.r0 + vp.rowHeights.size) {
                                vp.rowHeights[row - vp.r0]
                            } else {
                                20f
                            }
                            SheetRow(
                                vp = vp,
                                cells = cellsByPos,
                                row = row,
                                rowHeight = (if (height.isFinite()) height else 20f).coerceIn(1f, 4096f).dp,
                                hScroll = hScroll,
                                selected = selected,
                                onSelect = { r, c, text -> selected = SelectedCell(r, c, text) },
                            )
                        }
                    }
                    if (frozen != null && frozen.frozenRows > 0) {
                        Column(
                            modifier = Modifier
                                .align(Alignment.TopStart)
                                .background(MaterialTheme.colorScheme.background),
                        ) {
                            val count = min(frozen.frozenRows, totalRows)
                            for (row in 0 until count) {
                                val height = if (row < frozen.rowHeights.size) {
                                    frozen.rowHeights[row]
                                } else {
                                    20f
                                }
                                key(row) {
                                    SheetRow(
                                        vp = frozen,
                                        cells = frozenCells,
                                        row = row,
                                        rowHeight = (if (height.isFinite()) height else 20f).coerceIn(1f, 4096f).dp,
                                        hScroll = hScroll,
                                        selected = selected,
                                        onSelect = { r, c, text ->
                                            selected = SelectedCell(r, c, text)
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
        if (totalCols > COL_WINDOW) {
            Surface(tonalElevation = 2.dp) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(40.dp)
                        .padding(horizontal = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(
                        onClick = {
                            colStart = (colStart - COL_WINDOW).coerceAtLeast(0)
                        },
                        enabled = colStart > 0,
                    ) {
                        Text("‹ Cột", fontSize = 13.sp)
                    }
                    val endCol = min(totalCols, colStart + COL_WINDOW)
                    Text(
                        text = "Cột ${colStart + 1}–$endCol / $totalCols",
                        modifier = Modifier.weight(1f),
                        textAlign = TextAlign.Center,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    TextButton(
                        onClick = {
                            colStart += COL_WINDOW
                        },
                        enabled = colStart + COL_WINDOW < totalCols,
                    ) {
                        Text("Cột ›", fontSize = 13.sp)
                    }
                }
            }
        }
        Surface(tonalElevation = 3.dp) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val sel = selected
                val infoText = if (sel == null) {
                    "Chạm một ô để xem hoặc sao chép giá trị"
                } else {
                    "${colName(sel.c)}${sel.r + 1}: ${sel.text.replace('\n', ' ')}"
                }
                Text(
                    text = infoText,
                    modifier = Modifier.weight(1f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.bodyMedium,
                )
                TextButton(
                    onClick = {
                        val text = sel?.text
                        if (text != null) {
                            clipboard.setText(AnnotatedString(text))
                            Toast.makeText(context, "Đã sao chép", Toast.LENGTH_SHORT).show()
                        }
                    },
                    enabled = sel != null,
                ) {
                    Text("Sao chép")
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 8.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(MaterialTheme.colorScheme.surfaceVariant)
                .horizontalScroll(rememberScrollState())
                .padding(2.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            sheets.forEachIndexed { idx, info ->
                val active = idx == sheetIndex
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(
                            if (active) MaterialTheme.colorScheme.surface
                            else MaterialTheme.colorScheme.surfaceVariant,
                        )
                        .clickable {
                            if (idx != sheetIndex) {
                                sheetIndex = idx
                                colStart = 0
                            }
                        }
                        .padding(horizontal = 16.dp, vertical = 7.dp),
                ) {
                    val suffix = if (info.hidden) " (ẩn)" else ""
                    Text(
                        text = info.name + suffix,
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }
    }
}

private fun windowStart(firstVisible: Int, totalRows: Int): Int {
    val maxStart = (totalRows - ROW_WINDOW).coerceAtLeast(0)
    return (firstVisible - ROW_BUFFER).coerceAtLeast(0).coerceAtMost(maxStart)
}

private fun colName(col: Int): String {
    var n = col + 1
    val sb = StringBuilder()
    while (n > 0) {
        val rem = (n - 1) % 26
        sb.insert(0, ('A' + rem))
        n = (n - 1) / 26
    }
    return sb.toString()
}

private fun layoutRow(
    vp: SheetViewport,
    cells: Map<Pair<Int, Int>, SheetCell>,
    row: Int,
    fromIdx: Int,
    toIdx: Int,
): List<RowPiece> {
    val out = ArrayList<RowPiece>()
    var i = fromIdx
    while (i < toIdx) {
        val c = vp.c0 + i
        val cell = cells[row to c]
        if (cell != null && cell.covered) {
            val width = vp.colWidths.getOrElse(i) { 64f }
            out.add(RowPiece(i, width, cell))
            i += 1
            continue
        }
        var span = 1
        if (cell != null && cell.cs > 1) {
            span = cell.cs.coerceAtMost(toIdx - i)
        }
        var width = 0f
        for (k in 0 until span) {
            width += vp.colWidths.getOrElse(i + k) { 64f }
        }
        out.add(RowPiece(i, width, cell))
        i += span
    }
    return out
}

@Composable
private fun SheetRow(
    vp: SheetViewport,
    cells: Map<Pair<Int, Int>, SheetCell>,
    row: Int,
    rowHeight: Dp,
    hScroll: ScrollState,
    selected: SelectedCell?,
    onSelect: (Int, Int, String) -> Unit,
) {
    val colCount = vp.colWidths.size
    if (colCount == 0) return
    val frozenCount = if (vp.c0 == 0) vp.frozenCols.coerceIn(0, colCount) else 0
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(rowHeight)
            .background(MaterialTheme.colorScheme.background),
    ) {
        if (frozenCount > 0) {
            val leftPieces = remember(vp, cells, row, frozenCount) {
                layoutRow(vp, cells, row, 0, frozenCount)
            }
            Row(modifier = Modifier.height(rowHeight)) {
                for (piece in leftPieces) {
                    key(piece.index) {
                        SheetCellBox(
                            piece = piece,
                            row = row,
                            vp = vp,
                            rowHeight = rowHeight,
                            selected = selected,
                            onSelect = onSelect,
                        )
                    }
                }
            }
        }
        Row(
            modifier = Modifier
                .weight(1f)
                .height(rowHeight)
                .horizontalScroll(hScroll),
        ) {
            val rightPieces = remember(vp, cells, row, frozenCount, colCount) {
                layoutRow(vp, cells, row, frozenCount, colCount)
            }
            for (piece in rightPieces) {
                key(piece.index) {
                    SheetCellBox(
                        piece = piece,
                        row = row,
                        vp = vp,
                        rowHeight = rowHeight,
                        selected = selected,
                        onSelect = onSelect,
                    )
                }
            }
        }
    }
}

@Composable
private fun SheetCellBox(
    piece: RowPiece,
    row: Int,
    vp: SheetViewport,
    rowHeight: Dp,
    selected: SelectedCell?,
    onSelect: (Int, Int, String) -> Unit,
) {
    val cell = piece.cell
    val col = vp.c0 + piece.index
    val colors = MaterialTheme.colorScheme
    val hasExplicitBg = cell?.bg != null
    val bg = cell?.bg?.let { Color(0xFF000000L or it.toLong()) } ?: colors.background
    val fg = if (hasExplicitBg) {
        cell?.color?.let { Color(0xFF000000L or it.toLong()) } ?: Color(0xFF1A1B1F)
    } else {
        cell?.color?.let { Color(0xFF000000L or it.toLong()) } ?: colors.onBackground
    }
    val isDark = LocalIsDarkTheme.current
    val borderColor = if (isDark) Color(0xFFA3B3C7) else Color(0xFF5E4F3D)
    val gridColor = if (isDark) Color(0xFF55657C) else Color(0xFF9C8A6F)
    val selectionColor = colors.primary
    val isSelected = selected != null && selected.r == row && selected.c == col
    val borderMask = cell?.border ?: 0
    Box(
        modifier = Modifier
            .width(piece.widthDp.dp)
            .height(rowHeight)
            .background(bg)
            .drawBehind {
                // Luôn vẽ đường kẻ lưới rõ nét cho mọi ô (phải + dưới), rồi đè viền ô gốc nếu có.
                if (cell == null || !cell.covered) {
                    drawCellBorders(2 or 8, gridColor, strokeDp = 0.8f)
                }
                if (borderMask != 0) {
                    drawCellBorders(borderMask, borderColor, strokeDp = 1.2f)
                }
                if (isSelected) {
                    drawRect(
                        color = selectionColor,
                        style = Stroke(width = 2.dp.toPx()),
                    )
                }
            }
            .clickable { onSelect(row, col, cell?.text ?: "") },
        contentAlignment = if (cell != null) alignmentFor(cell) else Alignment.CenterStart,
    ) {
        if (cell != null && !cell.covered && cell.text.isNotEmpty()) {
            Text(
                text = cell.text,
                color = fg,
                fontSize = (cell.size * 1.15f).coerceIn(8f, 36f).sp,
                fontWeight = if (cell.bold) FontWeight.Bold else FontWeight.Normal,
                fontStyle = if (cell.italic) FontStyle.Italic else FontStyle.Normal,
                textDecoration = if (cell.underline) TextDecoration.Underline else null,
                textAlign = textAlignFor(cell.ha),
                maxLines = if (cell.wrap) Int.MAX_VALUE else 1,
                softWrap = cell.wrap,
                overflow = if (cell.wrap) TextOverflow.Clip else TextOverflow.Ellipsis,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 4.dp, vertical = 1.dp),
            )
        }
    }
}

private fun textAlignFor(ha: String): TextAlign = when (ha) {
    "center" -> TextAlign.Center
    "right" -> TextAlign.Right
    else -> TextAlign.Left
}

private fun alignmentFor(cell: SheetCell): Alignment {
    val h = when (cell.ha) {
        "center" -> 0
        "right" -> 1
        else -> -1
    }
    val v = when (cell.va) {
        "top" -> -1
        "bottom" -> 1
        else -> 0
    }
    return when {
        v < 0 && h < 0 -> Alignment.TopStart
        v < 0 && h == 0 -> Alignment.TopCenter
        v < 0 -> Alignment.TopEnd
        v > 0 && h < 0 -> Alignment.BottomStart
        v > 0 && h == 0 -> Alignment.BottomCenter
        v > 0 -> Alignment.BottomEnd
        h < 0 -> Alignment.CenterStart
        h == 0 -> Alignment.Center
        else -> Alignment.CenterEnd
    }
}

private fun DrawScope.drawCellBorders(mask: Int, color: Color, strokeDp: Float = 1f) {
    val stroke = strokeDp.dp.toPx()
    val w = size.width
    val h = size.height
    if (mask and 1 != 0) drawLine(color, Offset(0f, 0f), Offset(0f, h), stroke)
    if (mask and 2 != 0) drawLine(color, Offset(w, 0f), Offset(w, h), stroke)
    if (mask and 4 != 0) drawLine(color, Offset(0f, 0f), Offset(w, 0f), stroke)
    if (mask and 8 != 0) drawLine(color, Offset(0f, h), Offset(w, h), stroke)
}

private fun fetchViewport(
    handle: Long,
    sheet: Int,
    r0: Int,
    r1: Int,
    c0: Int,
    c1: Int,
): SheetViewport? {
    val raw = try {
        NativeBridge.nativeViewport(handle, sheet, r0, r1, c0, c1)
    } catch (_: Throwable) {
        return null
    }
    if (raw.isBlank()) return null
    return try {
        parseViewport(JSONObject(raw))
    } catch (_: JSONException) {
        null
    }
}

private fun parseViewport(o: JSONObject): SheetViewport {
    val rowHeights = ArrayList<Float>()
    o.optJSONArray("rowHeights")?.let { arr ->
        for (i in 0 until arr.length()) {
            rowHeights.add(arr.optDouble(i, 20.0).toFloat())
        }
    }
    val colWidths = ArrayList<Float>()
    o.optJSONArray("colWidths")?.let { arr ->
        for (i in 0 until arr.length()) {
            colWidths.add(arr.optDouble(i, 64.0).toFloat())
        }
    }
    val cells = ArrayList<SheetCell>()
    o.optJSONArray("cells")?.let { arr ->
        for (i in 0 until arr.length()) {
            val c = arr.optJSONObject(i) ?: continue
            cells.add(
                SheetCell(
                    r = c.optInt("r", 0),
                    c = c.optInt("c", 0),
                    text = c.optString("text", ""),
                    bold = c.optBoolean("bold", false),
                    italic = c.optBoolean("italic", false),
                    underline = c.optBoolean("underline", false),
                    size = c.optDouble("size", 11.0).toFloat(),
                    color = if (c.isNull("color")) null else c.optInt("color", 0),
                    bg = if (c.isNull("bg")) null else c.optInt("bg", 0),
                    ha = c.optString("ha", "left"),
                    va = c.optString("va", "center"),
                    wrap = c.optBoolean("wrap", false),
                    border = c.optInt("border", 0),
                    rs = c.optInt("rs", 1),
                    cs = c.optInt("cs", 1),
                    covered = c.optBoolean("covered", false),
                )
            )
        }
    }
    return SheetViewport(
        r0 = o.optInt("r0", 0),
        c0 = o.optInt("c0", 0),
        rowHeights = rowHeights,
        colWidths = colWidths,
        frozenRows = o.optInt("frozenRows", 0),
        frozenCols = o.optInt("frozenCols", 0),
        totalRows = o.optInt("totalRows", 0),
        totalCols = o.optInt("totalCols", 0),
        cells = cells,
    )
}
