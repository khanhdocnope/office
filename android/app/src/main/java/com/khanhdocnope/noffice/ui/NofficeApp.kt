package com.khanhdocnope.noffice.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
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
import com.khanhdocnope.noffice.core.clearOpenCache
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
    val latestState by rememberUpdatedState(state)
    val latestBusy by rememberUpdatedState(busy)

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
            busy = false
        }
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
    }

    DisposableEffect(Unit) {
        onDispose {
            (latestState as? AppState.Ready)?.let { ready ->
                runCatching { NativeBridge.nativeClose(ready.handle) }
            }
            runCatching { clearOpenCache(context) }
        }
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MaterialTheme.colorScheme.background,
    ) {
        when (val s = state) {
            AppState.Home -> HomeScreen(onOpenFile = { picker.launch(arrayOf("*/*")) })
            AppState.Loading -> Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    CircularProgressIndicator()
                    Spacer(Modifier.height(16.dp))
                    Text("Đang mở tài liệu…")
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
