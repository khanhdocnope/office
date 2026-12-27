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

private val LightColors = lightColorScheme(
    primary = Color(0xFF1D4ED8),
    onPrimary = Color(0xFFFBF6EC),
    primaryContainer = Color(0xFFDCE6F9),
    onPrimaryContainer = Color(0xFF1E3A8A),
    secondary = Color(0xFF5C5246),
    onSecondary = Color(0xFFFBF6EC),
    background = Color(0xFFF4EDE0),
    onBackground = Color(0xFF2B241C),
    surface = Color(0xFFFBF6EC),
    onSurface = Color(0xFF2B241C),
    surfaceVariant = Color(0xFFEBE2D1),
    onSurfaceVariant = Color(0xFF6B6052),
    surfaceTint = Color(0xFFFBF6EC),
    surfaceContainer = Color(0xFFFBF6EC),
    surfaceContainerHigh = Color(0xFFF2EADF),
    surfaceContainerHighest = Color(0xFFE5DAC7),
    tertiaryContainer = Color(0xFFF5E6C8),
    onTertiaryContainer = Color(0xFF6B4414),
    error = Color(0xFFC22D2D),
    errorContainer = Color(0xFFF8E5E1),
    onErrorContainer = Color(0xFF7F1D1D),
    outline = Color(0xFF9C8D78),
    outlineVariant = Color(0xFFD5C8B3),
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF60A5FA),
    onPrimary = Color(0xFF0B1F3A),
    primaryContainer = Color(0xFF1E3A5F),
    onPrimaryContainer = Color(0xFFDBEAFE),
    secondary = Color(0xFF94A3B8),
    onSecondary = Color(0xFF0F172A),
    background = Color(0xFF0E1116),
    onBackground = Color(0xFFF1F5F9),
    surface = Color(0xFF161B22),
    onSurface = Color(0xFFF1F5F9),
    surfaceVariant = Color(0xFF1F2630),
    onSurfaceVariant = Color(0xFF94A3B8),
    surfaceTint = Color(0xFF161B22),
    surfaceContainer = Color(0xFF161B22),
    surfaceContainerHigh = Color(0xFF1C2128),
    surfaceContainerHighest = Color(0xFF28303B),
    tertiaryContainer = Color(0xFF2B2110),
    onTertiaryContainer = Color(0xFFFDE68A),
    error = Color(0xFFF87171),
    errorContainer = Color(0xFF2D1618),
    onErrorContainer = Color(0xFFFECACA),
    outline = Color(0xFF64748B),
    outlineVariant = Color(0xFF334155),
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
