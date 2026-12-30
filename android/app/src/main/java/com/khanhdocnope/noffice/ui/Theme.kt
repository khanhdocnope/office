package com.khanhdocnope.noffice.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

enum class ThemeMode(val label: String) {
    SYSTEM("Hệ thống"),
    LIGHT("Kem sáng"),
    DARK("Tối");

    fun next(): ThemeMode = when (this) {
        SYSTEM -> LIGHT
        LIGHT -> DARK
        DARK -> SYSTEM
    }

    companion object {
        fun fromStored(value: String?): ThemeMode = when (value) {
            LIGHT.name -> LIGHT
            DARK.name -> DARK
            else -> SYSTEM
        }
    }
}

val LocalIsDarkTheme = compositionLocalOf { false }

// Tông kem dịu (không trắng-kem) và chữ/viền đủ tương phản WCAG AA trên cả hai chế độ.
// Đồng bộ với CSS trong crates/office-render/src/flow_html.rs và FlowView.setBackgroundColor.
private val LightColors = lightColorScheme(
    primary = Color(0xFF1D4ED8),
    onPrimary = Color(0xFFF7F1E5),
    primaryContainer = Color(0xFFD3E0F7),
    onPrimaryContainer = Color(0xFF15327A),
    secondary = Color(0xFF4A4035),
    onSecondary = Color(0xFFF7F1E5),
    background = Color(0xFFE6DAC4),
    onBackground = Color(0xFF1F1A13),
    surface = Color(0xFFF1E8D7),
    onSurface = Color(0xFF1F1A13),
    surfaceVariant = Color(0xFFD8CBB4),
    onSurfaceVariant = Color(0xFF463C30),
    surfaceTint = Color(0xFFF1E8D7),
    surfaceContainer = Color(0xFFF1E8D7),
    surfaceContainerHigh = Color(0xFFE9DECA),
    surfaceContainerHighest = Color(0xFFD8CBB4),
    tertiaryContainer = Color(0xFFF2E1BF),
    onTertiaryContainer = Color(0xFF5E3B0F),
    error = Color(0xFFB42318),
    errorContainer = Color(0xFFF6DAD5),
    onErrorContainer = Color(0xFF6B120B),
    outline = Color(0xFF6E5F4C),
    outlineVariant = Color(0xFF88755D),
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF6AA6FF),
    onPrimary = Color(0xFF071A33),
    primaryContainer = Color(0xFF1C3A63),
    onPrimaryContainer = Color(0xFFDCEBFF),
    secondary = Color(0xFFB3C0D0),
    onSecondary = Color(0xFF0E1724),
    background = Color(0xFF0B0E13),
    onBackground = Color(0xFFF5F8FC),
    surface = Color(0xFF171D26),
    onSurface = Color(0xFFF5F8FC),
    surfaceVariant = Color(0xFF222B38),
    onSurfaceVariant = Color(0xFFC2CCDA),
    surfaceTint = Color(0xFF171D26),
    surfaceContainer = Color(0xFF171D26),
    surfaceContainerHigh = Color(0xFF1F2733),
    surfaceContainerHighest = Color(0xFF2C3748),
    tertiaryContainer = Color(0xFF33280F),
    onTertiaryContainer = Color(0xFFFFE08A),
    error = Color(0xFFFF8A8A),
    errorContainer = Color(0xFF3B191C),
    onErrorContainer = Color(0xFFFFD9D9),
    outline = Color(0xFF8797AD),
    outlineVariant = Color(0xFF5E6F89),
)

private val NofficeTypography = Typography(
    displaySmall = TextStyle(
        fontSize = 34.sp,
        lineHeight = 40.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = (-0.5).sp,
    ),
    headlineMedium = TextStyle(
        fontSize = 26.sp,
        lineHeight = 32.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = (-0.3).sp,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    bodyLarge = TextStyle(
        fontSize = 15.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.Normal,
    ),
    bodyMedium = TextStyle(
        fontSize = 13.5.sp,
        lineHeight = 19.sp,
        fontWeight = FontWeight.Normal,
    ),
    bodySmall = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Normal,
    ),
    labelLarge = TextStyle(
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    labelSmall = TextStyle(
        fontSize = 11.sp,
        lineHeight = 14.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.4.sp,
    ),
)

data class FormatPalette(val accent: Color, val softBg: Color)

@Composable
fun formatPalette(format: String): FormatPalette {
    val dark = LocalIsDarkTheme.current
    return when (format.lowercase()) {
        "docx", "docm", "doc", "rtf", "odt" -> if (dark) {
            FormatPalette(Color(0xFF60A5FA), Color(0xFF172554))
        } else {
            FormatPalette(Color(0xFF1D4ED8), Color(0xFFE3EBF8))
        }
        "pdf" -> if (dark) {
            FormatPalette(Color(0xFFF87171), Color(0xFF3F1616))
        } else {
            FormatPalette(Color(0xFFB91C1C), Color(0xFFF7E2DC))
        }
        "xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv" -> if (dark) {
            FormatPalette(Color(0xFF34D399), Color(0xFF064E3B))
        } else {
            FormatPalette(Color(0xFF047857), Color(0xFFDFEFE5))
        }
        else -> if (dark) {
            FormatPalette(Color(0xFF94A3B8), Color(0xFF1E293B))
        } else {
            FormatPalette(Color(0xFF5C5246), Color(0xFFEBE2D1))
        }
    }
}

@Composable
fun NofficeTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(LocalIsDarkTheme provides darkTheme) {
        MaterialTheme(
            colorScheme = if (darkTheme) DarkColors else LightColors,
            typography = NofficeTypography,
            shapes = Shapes(
                small = RoundedCornerShape(8.dp),
                medium = RoundedCornerShape(14.dp),
                large = RoundedCornerShape(18.dp),
            ),
            content = content,
        )
    }
}
