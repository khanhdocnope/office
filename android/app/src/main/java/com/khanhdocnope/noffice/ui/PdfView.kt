package com.khanhdocnope.noffice.ui

import android.graphics.Bitmap
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.khanhdocnope.noffice.core.NativeBridge
import com.khanhdocnope.noffice.core.PageInfo
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Trình xem PDF: danh sách trang cuộn dọc (lười), chỉ báo trang, nhảy trang,
 * zoom bằng hai ngón hoặc nhấp đúp. Bitmap do Rust render qua JNI và được
 * cache LRU theo byte ở cả phía Kotlin lẫn `office-core::Session`.
 */
@Composable
fun PdfView(handle: Long, pages: List<PageInfo>) {
    key(handle) {
        PdfViewContent(handle = handle, pages = pages)
    }
}

@Composable
private fun PdfViewContent(handle: Long, pages: List<PageInfo>) {
    if (pages.isEmpty()) {
        PlaceholderView("Tệp PDF không có trang nào.")
        return
    }
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val cache = remember { PdfBitmapCache() }
    var containerWidthPx by remember { mutableIntStateOf(0) }
    var zoom by remember { mutableFloatStateOf(1f) }
    var currentPage by remember { mutableIntStateOf(0) }
    var showJump by remember { mutableStateOf(false) }
    var jumpInput by remember { mutableStateOf("1") }

    LaunchedEffect(listState, pages.size) {
        snapshotFlow { listState.firstVisibleItemIndex }.collect { idx ->
            if (idx in pages.indices) currentPage = idx
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(Color(0xFF1C1C1E))
                .onSizeChanged { containerWidthPx = it.width }
                .pointerInput(Unit) {
                    // Chỉ bắt cử chỉ khi có từ hai ngón trở lên để không chặn cuộn dọc.
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        while (true) {
                            val event = awaitPointerEvent()
                            val pressed = event.changes.filter { it.pressed }
                            if (pressed.size >= 2) {
                                val zoomChange = event.calculateZoom()
                                if (zoomChange != 1f && zoomChange > 0f) {
                                    zoom = (zoom * zoomChange).coerceIn(0.5f, 4f)
                                    pressed.forEach { it.consume() }
                                }
                            }
                            if (pressed.isEmpty()) break
                        }
                    }
                }
                .pointerInput(Unit) {
                    detectTapGestures(
                        onDoubleTap = { zoom = if (zoom > 1.5f) 1f else 2f },
                    )
                },
        ) {
            if (containerWidthPx > 0) {
                val displayWidthPx = (containerWidthPx * zoom).roundToInt().coerceAtLeast(1)
                // Làm tròn bề rộng render lên bội số 128 px để cache không bị phình khi zoom.
                val renderWidthPx = (((displayWidthPx + 127) / 128) * 128)
                    .coerceIn(256, 3072)
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    contentPadding = PaddingValues(top = 8.dp, bottom = 76.dp),
                ) {
                    items(pages.size, key = { it }) { index ->
                        PdfPageItem(
                            handle = handle,
                            index = index,
                            page = pages[index],
                            displayWidthPx = displayWidthPx,
                            renderWidthPx = renderWidthPx,
                            cache = cache,
                        )
                    }
                }
            }
            Surface(
                shape = RoundedCornerShape(999.dp),
                tonalElevation = 6.dp,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 14.dp),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(
                        onClick = {
                            val target = (currentPage - 1).coerceAtLeast(0)
                            scope.launch { listState.animateScrollToItem(target) }
                        },
                        enabled = currentPage > 0,
                    ) {
                        Text("‹", fontSize = 18.sp)
                    }
                    Text(
                        text = "Trang ${currentPage + 1}/${pages.size}  •  ${(zoom * 100).roundToInt()}%",
                        modifier = Modifier
                            .clickable {
                                jumpInput = (currentPage + 1).toString()
                                showJump = true
                            }
                            .padding(horizontal = 6.dp, vertical = 10.dp),
                        textAlign = TextAlign.Center,
                        style = androidx.compose.material3.MaterialTheme.typography.bodyMedium,
                    )
                    TextButton(
                        onClick = {
                            val target = (currentPage + 1).coerceAtMost(pages.size - 1)
                            scope.launch { listState.animateScrollToItem(target) }
                        },
                        enabled = currentPage < pages.size - 1,
                    ) {
                        Text("›", fontSize = 18.sp)
                    }
                    TextButton(
                        onClick = { zoom = (zoom / 1.25f).coerceIn(0.5f, 4f) },
                        enabled = zoom > 0.5f,
                    ) {
                        Text("−", fontSize = 18.sp)
                    }
                    TextButton(
                        onClick = { zoom = (zoom * 1.25f).coerceIn(0.5f, 4f) },
                        enabled = zoom < 4f,
                    ) {
                        Text("+", fontSize = 18.sp)
                    }
                }
            }
        }
    }

    if (showJump) {
        AlertDialog(
            onDismissRequest = { showJump = false },
            title = { Text("Đi tới trang") },
            text = {
                OutlinedTextField(
                    value = jumpInput,
                    onValueChange = { value ->
                        jumpInput = value.filter { it.isDigit() }.take(7)
                    },
                    singleLine = true,
                    label = { Text("Số trang (1–${pages.size})") },
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val target = jumpInput.toIntOrNull()
                        if (target != null && target in 1..pages.size) {
                            showJump = false
                            scope.launch { listState.scrollToItem(target - 1) }
                        }
                    },
                ) {
                    Text("Đi tới")
                }
            },
            dismissButton = {
                TextButton(onClick = { showJump = false }) {
                    Text("Hủy")
                }
            },
        )
    }
}

@Composable
private fun PdfPageItem(
    handle: Long,
    index: Int,
    page: PageInfo,
    displayWidthPx: Int,
    renderWidthPx: Int,
    cache: PdfBitmapCache,
) {
    var bitmap by remember(handle, index) { mutableStateOf<Bitmap?>(null) }
    var failed by remember(handle, index) { mutableStateOf(false) }
    var retry by remember(handle, index) { mutableIntStateOf(0) }

    LaunchedEffect(handle, index, renderWidthPx, retry) {
        val cached = cache.get(index, renderWidthPx)
        if (cached != null) {
            bitmap = cached
            failed = false
            return@LaunchedEffect
        }
        failed = false
        val loaded = withContext(Dispatchers.IO) {
            renderPdfPage(handle, index, renderWidthPx)
        }
        if (loaded != null) {
            cache.put(index, renderWidthPx, loaded)
            bitmap = loaded
        } else {
            bitmap = null
            failed = true
        }
    }

    val aspect = if (page.w > 0f && page.h > 0f) page.w / page.h else 612f / 792f
    val density = LocalDensity.current
    val imageWidth = with(density) { displayWidthPx.toDp() }
    val bmp = bitmap
    when {
        failed -> Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(aspect),
            contentAlignment = Alignment.Center,
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = "Không hiển thị được trang ${index + 1}.",
                    color = Color.White,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(16.dp),
                )
                TextButton(onClick = { retry += 1 }) {
                    Text("Thử lại", color = Color(0xFF0A84FF))
                }
            }
        }
        bmp != null -> Box(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            contentAlignment = Alignment.Center,
        ) {
            Image(
                bitmap = bmp.asImageBitmap(),
                contentDescription = "Trang ${index + 1}",
                contentScale = ContentScale.FillBounds,
                modifier = Modifier
                    .width(imageWidth)
                    .aspectRatio(aspect),
            )
        }
        else -> Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(aspect),
            contentAlignment = Alignment.Center,
        ) {
            CircularProgressIndicator(color = Color.White)
        }
    }
}

/** Cache bitmap trang PDF theo (trang, bề rộng render), giới hạn 64 MB theo byte. */
private class PdfBitmapCache {
    private val lru = object : LruCache<Long, Bitmap>(64 * 1024 * 1024) {
        override fun sizeOf(key: Long, value: Bitmap): Int = value.byteCount
    }

    fun get(page: Int, widthPx: Int): Bitmap? = lru.get(key(page, widthPx))

    fun put(page: Int, widthPx: Int, bitmap: Bitmap) {
        lru.put(key(page, widthPx), bitmap)
    }

    private fun key(page: Int, widthPx: Int): Long =
        (page.toLong() shl 32) or (widthPx.toLong() and 0xFFFFFFFFL)
}

/** Render qua JNI: 8 byte header LE (width, height) + RGBA; giải mã thành Bitmap. */
private fun renderPdfPage(handle: Long, page: Int, widthPx: Int): Bitmap? {
    val wire = try {
        NativeBridge.nativeRenderPage(handle, page, widthPx, 0)
    } catch (_: Throwable) {
        return null
    }
    if (wire.size < 8) return null
    val header = ByteBuffer.wrap(wire, 0, 8).order(ByteOrder.LITTLE_ENDIAN)
    val width = header.int
    val height = header.int
    if (width <= 0 || height <= 0) return null
    val expected = 8L + width.toLong() * height.toLong() * 4L
    if (wire.size.toLong() != expected) return null
    return try {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val pixels = ByteBuffer.wrap(wire, 8, width * height * 4)
        bitmap.copyPixelsFromBuffer(pixels)
        bitmap
    } catch (_: Throwable) {
        null
    }
}
