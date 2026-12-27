package com.khanhdocnope.noffice.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.khanhdocnope.noffice.core.DocumentInfo
import com.khanhdocnope.noffice.core.NativeBridge
import com.khanhdocnope.noffice.core.OpenFlowOutcome
import com.khanhdocnope.noffice.core.RecentFile
import com.khanhdocnope.noffice.core.RecentStore
import com.khanhdocnope.noffice.core.clearOpenCache
import com.khanhdocnope.noffice.core.openFromRecent
import com.khanhdocnope.noffice.core.openFromUri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

sealed interface AppState {
    data object Home : AppState
    data object Loading : AppState
    data class Error(val kind: String, val detail: String) : AppState
    data class Ready(
        val handle: Long,
        val info: DocumentInfo,
        val displayName: String,
    ) : AppState
}

@Composable
fun NofficeApp(incomingUris: Flow<Uri>) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var state by remember { mutableStateOf<AppState>(AppState.Home) }
    var busy by remember { mutableStateOf(false) }
    var recentFiles by remember { mutableStateOf<List<RecentFile>>(emptyList()) }
    val latestState by rememberUpdatedState(state)
    val latestBusy by rememberUpdatedState(busy)

    suspend fun refreshRecents() {
        recentFiles = withContext(Dispatchers.IO) { RecentStore.list(context) }
    }

    fun closeReady() {
        (latestState as? AppState.Ready)?.let { ready ->
            runCatching { NativeBridge.nativeClose(ready.handle) }
        }
        runCatching { clearOpenCache(context) }
    }

    fun openUri(uri: Uri) {
        if (latestBusy) return
        busy = true
        closeReady()
        state = AppState.Loading
        scope.launch {
            val outcome = withContext(Dispatchers.IO) { openFromUri(context, uri) }
            state = when (outcome) {
                is OpenFlowOutcome.Ready -> AppState.Ready(
                    handle = outcome.handle,
                    info = outcome.info,
                    displayName = outcome.displayName,
                )
                is OpenFlowOutcome.Failed -> AppState.Error(outcome.kind, outcome.detail)
            }
            refreshRecents()
            busy = false
        }
    }

    fun openRecent(item: RecentFile) {
        if (latestBusy) return
        busy = true
        closeReady()
        state = AppState.Loading
        scope.launch {
            val outcome = withContext(Dispatchers.IO) { openFromRecent(context, item) }
            state = when (outcome) {
                is OpenFlowOutcome.Ready -> AppState.Ready(
                    handle = outcome.handle,
                    info = outcome.info,
                    displayName = outcome.displayName,
                )
                is OpenFlowOutcome.Failed -> AppState.Error(outcome.kind, outcome.detail)
            }
            refreshRecents()
            busy = false
        }
    }

    fun removeRecent(item: RecentFile) {
        scope.launch {
            recentFiles = withContext(Dispatchers.IO) { RecentStore.remove(context, item.id) }
        }
    }

    fun clearAllRecents() {
        scope.launch {
            withContext(Dispatchers.IO) { RecentStore.clearAll(context) }
            recentFiles = emptyList()
        }
    }

    LaunchedEffect(Unit) {
        refreshRecents()
    }

    LaunchedEffect(incomingUris) {
        incomingUris.collect { uri -> openUri(uri) }
    }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) openUri(uri)
    }

    fun goHome() {
        closeReady()
        state = AppState.Home
        scope.launch { refreshRecents() }
    }

    DisposableEffect(Unit) {
        onDispose {
            (latestState as? AppState.Ready)?.let { ready ->
                runCatching { NativeBridge.nativeClose(ready.handle) }
            }
            runCatching { clearOpenCache(context) }
        }
    }

    val colors = MaterialTheme.colorScheme
    Surface(
        modifier = Modifier.fillMaxSize(),
        color = colors.background,
    ) {
        when (val s = state) {
            AppState.Home -> HomeScreen(
                recentFiles = recentFiles,
                onOpenFile = { picker.launch(arrayOf("*/*")) },
                onOpenRecent = { item -> openRecent(item) },
                onRemoveRecent = { item -> removeRecent(item) },
                onClearAllRecents = { clearAllRecents() },
            )
            AppState.Loading -> Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center,
            ) {
                Surface(
                    shape = RoundedCornerShape(20.dp),
                    color = colors.surface,
                    border = BorderStroke(0.5.dp, colors.outlineVariant),
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier.padding(horizontal = 32.dp, vertical = 28.dp),
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(34.dp),
                            strokeWidth = 3.dp,
                            color = colors.primary,
                        )
                        Spacer(Modifier.height(16.dp))
                        Text(
                            text = "Đang mở tài liệu…",
                            style = MaterialTheme.typography.titleMedium,
                            color = colors.onSurface,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = "Tệp lớn có thể mất vài giây",
                            style = MaterialTheme.typography.bodySmall,
                            color = colors.onSurfaceVariant,
                        )
                    }
                }
            }
            is AppState.Error -> ErrorScreen(kind = s.kind, detail = s.detail, onBack = { goHome() })
            is AppState.Ready -> {
                BackHandler(onBack = { goHome() })
                DocumentScreen(state = s, onBack = { goHome() })
            }
        }
    }
}
