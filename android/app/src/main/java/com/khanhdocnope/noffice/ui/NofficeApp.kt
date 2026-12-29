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
fun NofficeApp(
    incomingUris: Flow<Uri>,
    themeMode: ThemeMode = ThemeMode.SYSTEM,
    onCycleThemeMode: () -> Unit = {},
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var state by remember { mutableStateOf<AppState>(AppState.Home) }
    var busy by remember { mutableStateOf(false) }
    var loadStage by remember { mutableStateOf("Đang mở tài liệu…") }
    var recentFiles by remember { mutableStateOf<List<RecentFile>>(emptyList()) }
    var pendingUri by remember { mutableStateOf<Uri?>(null) }
    var pendingRecent by remember { mutableStateOf<RecentFile?>(null) }
    var triedPassword by remember { mutableStateOf(false) }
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

    fun openUri(uri: Uri, password: String? = null) {
        if (latestBusy) return
        busy = true
        loadStage = "Đang mở tài liệu…"
        pendingUri = uri
        pendingRecent = null
        triedPassword = !password.isNullOrEmpty()
        closeReady()
        state = AppState.Loading
        scope.launch {
            val outcome = withContext(Dispatchers.IO) {
                openFromUri(context, uri, password, onStage = { stage -> loadStage = stage })
            }
            state = when (outcome) {
                is OpenFlowOutcome.Ready -> {
                    pendingUri = null
                    triedPassword = false
                    AppState.Ready(
                        handle = outcome.handle,
                        info = outcome.info,
                        displayName = outcome.displayName,
                    )
                }
                is OpenFlowOutcome.Failed -> AppState.Error(outcome.kind, outcome.detail)
            }
            refreshRecents()
            busy = false
        }
    }

    fun openRecent(item: RecentFile, password: String? = null) {
        if (latestBusy) return
        busy = true
        loadStage = "Đang mở “${item.displayName}”…"
        pendingRecent = item
        pendingUri = null
        triedPassword = !password.isNullOrEmpty()
        closeReady()
        state = AppState.Loading
        scope.launch {
            val outcome = withContext(Dispatchers.IO) {
                openFromRecent(context, item, password, onStage = { stage -> loadStage = stage })
            }
            state = when (outcome) {
                is OpenFlowOutcome.Ready -> {
                    pendingRecent = null
                    triedPassword = false
                    AppState.Ready(
                        handle = outcome.handle,
                        info = outcome.info,
                        displayName = outcome.displayName,
                    )
                }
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
                themeMode = themeMode,
                onCycleThemeMode = onCycleThemeMode,
                onOpenFile = { picker.launch(arrayOf("*/*")) },
                onOpenRecent = { item -> openRecent(item) },
                onRemoveRecent = { item -> removeRecent(item) },
                onClearAllRecents = { clearAllRecents() },
            )
            AppState.Loading -> LoadingView(title = loadStage)
            is AppState.Error -> ErrorScreen(
                kind = s.kind,
                detail = s.detail,
                onBack = {
                    pendingUri = null
                    pendingRecent = null
                    triedPassword = false
                    goHome()
                },
                onSubmitPassword = if (pendingUri != null || pendingRecent != null) {
                    { pwd ->
                        val u = pendingUri
                        val r = pendingRecent
                        when {
                            u != null -> openUri(u, pwd)
                            r != null -> openRecent(r, pwd)
                        }
                    }
                } else null,
                triedPassword = triedPassword,
            )
            is AppState.Ready -> {
                BackHandler(onBack = { goHome() })
                DocumentScreen(state = s, onBack = { goHome() })
            }
        }
    }
}
