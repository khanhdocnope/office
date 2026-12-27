package com.khanhdocnope.noffice

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.khanhdocnope.noffice.ui.NofficeApp
import com.khanhdocnope.noffice.ui.NofficeTheme
import com.khanhdocnope.noffice.ui.ThemeMode
import kotlinx.coroutines.flow.MutableSharedFlow

class MainActivity : ComponentActivity() {
    // replay = 1 để không mất URI của Intent khởi chạy trước khi Compose kịp đăng ký thu.
    private val incomingUris = MutableSharedFlow<Uri>(replay = 1, extraBufferCapacity = 8)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        emitFromIntent(intent)
        val prefs = getSharedPreferences("noffice_prefs", MODE_PRIVATE)
        val initialMode = ThemeMode.fromStored(prefs.getString("theme_mode", null))
        setContent {
            var themeMode by remember { mutableStateOf(initialMode) }
            val darkTheme = when (themeMode) {
                ThemeMode.SYSTEM -> isSystemInDarkTheme()
                ThemeMode.LIGHT -> false
                ThemeMode.DARK -> true
            }
            NofficeTheme(darkTheme = darkTheme) {
                NofficeApp(
                    incomingUris = incomingUris,
                    themeMode = themeMode,
                    onCycleThemeMode = {
                        val next = themeMode.next()
                        themeMode = next
                        prefs.edit().putString("theme_mode", next.name).apply()
                    },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        emitFromIntent(intent)
    }

    private fun emitFromIntent(intent: Intent?) {
        val uri = extractUri(intent) ?: return
        incomingUris.tryEmit(uri)
    }

    private fun extractUri(intent: Intent?): Uri? {
        if (intent == null) return null
        return when (intent.action) {
            Intent.ACTION_VIEW -> intent.data
            Intent.ACTION_SEND -> {
                val stream = intent.extras?.get(Intent.EXTRA_STREAM) as? Uri
                stream ?: intent.clipData?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri
            }
            else -> null
        }
    }
}
