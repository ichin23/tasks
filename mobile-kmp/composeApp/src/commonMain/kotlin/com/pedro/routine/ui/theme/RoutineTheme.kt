package com.pedro.routine.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.pedro.routine.compose.resources.Res
import com.pedro.routine.compose.resources.jetbrains_mono_regular
import com.pedro.routine.compose.resources.jetbrains_mono_semibold
import com.pedro.routine.compose.resources.plus_jakarta_sans_bold
import com.pedro.routine.compose.resources.plus_jakarta_sans_medium
import com.pedro.routine.compose.resources.plus_jakarta_sans_regular
import com.pedro.routine.compose.resources.plus_jakarta_sans_semibold
import org.jetbrains.compose.resources.Font

/** Exact M3 Expressive 10-step corner radius scale. */
object RoutineRadius {
    val None: Dp = 0.dp
    val XS: Dp = 4.dp
    val SM: Dp = 8.dp
    val MD: Dp = 12.dp
    val LG: Dp = 16.dp
    val LGIncreased: Dp = 20.dp
    val XL: Dp = 28.dp
    val XLIncreased: Dp = 32.dp
    val XXL: Dp = 48.dp
    val Full: Dp = 999.dp

    /** Strict M3 optical roundness for nested elements: inner = outer - padding. */
    fun opticalInner(outer: Dp, padding: Dp): Dp = (outer - padding).coerceAtLeast(SM)
}

@Immutable
data class RoutineExtendedColors(
    val isDark: Boolean,
    val primaryContainerHi: Color,
    val onPrimaryContainerMuted: Color,
    val tertiaryContainerHi: Color,
    val success: Color,
    val successContainer: Color,
    val onSuccessContainer: Color,
    val neuRaiseHi: Color,
    val neuRaiseLo: Color,
    val neuInsetHi: Color,
    val neuInsetLo: Color,
    val neuShadow: Color,
    val neuShadowSoft: Color,
    val divider: Color,
    val monoFont: FontFamily,
)

private val DarkColorScheme: ColorScheme = darkColorScheme(
    primary = Color(0xFF94B6FF),
    onPrimary = Color(0xFF0B1F4A),
    primaryContainer = Color(0xFF1E315E),
    onPrimaryContainer = Color(0xFFE0EAFF),
    secondary = Color(0xFF76D6C6),
    onSecondary = Color(0xFF06342E),
    secondaryContainer = Color(0xFF19443F),
    onSecondaryContainer = Color(0xFFC6F4EC),
    tertiary = Color(0xFFFFBA7A),
    onTertiary = Color(0xFF442204),
    tertiaryContainer = Color(0xFF4C2E12),
    onTertiaryContainer = Color(0xFFFFE0C2),
    error = Color(0xFFFF9898),
    onError = Color(0xFF580E12),
    errorContainer = Color(0xFF601A20),
    onErrorContainer = Color(0xFFFFDADA),
    background = Color(0xFF10131A),
    onBackground = Color(0xFFEBEFF8),
    surface = Color(0xFF10131A),
    onSurface = Color(0xFFEBEFF8),
    surfaceVariant = Color(0xFF222838),
    onSurfaceVariant = Color(0xFF9CA8C0),
    surfaceContainerLowest = Color(0xFF0B0E14),
    surfaceContainerLow = Color(0xFF151923),
    surfaceContainer = Color(0xFF1B202D),
    surfaceContainerHigh = Color(0xFF222838),
    surfaceContainerHighest = Color(0xFF2C3448),
    outline = Color(0xFF74809A),
    outlineVariant = Color(0xFF343D52),
)

private val LightColorScheme: ColorScheme = lightColorScheme(
    primary = Color(0xFF2C58C4),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFD8E4FF),
    onPrimaryContainer = Color(0xFF102860),
    secondary = Color(0xFF0F766A),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFC6F2EA),
    onSecondaryContainer = Color(0xFF083832),
    tertiary = Color(0xFFA4540E),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFFFE4C8),
    onTertiaryContainer = Color(0xFF4C2404),
    error = Color(0xFFBA1A24),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDADA),
    onErrorContainer = Color(0xFF600C12),
    background = Color(0xFFF3F6FC),
    onBackground = Color(0xFF161B27),
    surface = Color(0xFFF3F6FC),
    onSurface = Color(0xFF161B27),
    surfaceVariant = Color(0xFFDFE6F4),
    onSurfaceVariant = Color(0xFF4E586E),
    surfaceContainerLowest = Color(0xFFE8ECF6),
    surfaceContainerLow = Color(0xFFEDF1FA),
    surfaceContainer = Color(0xFFF9FAFF),
    surfaceContainerHigh = Color(0xFFFFFFFF),
    surfaceContainerHighest = Color(0xFFDFE6F4),
    outline = Color(0xFF768098),
    outlineVariant = Color(0xFFCED6E6),
)

private fun darkExtendedColors(mono: FontFamily) = RoutineExtendedColors(
    isDark = true,
    primaryContainerHi = Color(0xFF294076),
    onPrimaryContainerMuted = Color(0xFFACC4F4),
    tertiaryContainerHi = Color(0xFF5E3A18),
    success = Color(0xFF7EE09E),
    successContainer = Color(0xFF164428),
    onSuccessContainer = Color(0xFFC6F6D4),
    neuRaiseHi = Color(0xFF212736),
    neuRaiseLo = Color(0xFF181D29),
    neuInsetHi = Color(0xFF0C0F16),
    neuInsetLo = Color(0xFF131721),
    neuShadow = Color(0x6B02040A),
    neuShadowSoft = Color(0x3D02040A),
    divider = Color(0x0FFFFFFF),
    monoFont = mono,
)

private fun lightExtendedColors(mono: FontFamily) = RoutineExtendedColors(
    isDark = false,
    primaryContainerHi = Color(0xFFE8F0FF),
    onPrimaryContainerMuted = Color(0xFF36508E),
    tertiaryContainerHi = Color(0xFFFFEEDC),
    success = Color(0xFF147C3E),
    successContainer = Color(0xFFD0F4DA),
    onSuccessContainer = Color(0xFF0A3E1E),
    neuRaiseHi = Color(0xFFFFFFFF),
    neuRaiseLo = Color(0xFFF2F5FC),
    neuInsetHi = Color(0xFFE4E9F4),
    neuInsetLo = Color(0xFFF0F3FA),
    neuShadow = Color(0x1C30426C),
    neuShadowSoft = Color(0x0F30426C),
    divider = Color(0x1418223A),
    monoFont = mono,
)

val LocalRoutineColors = staticCompositionLocalOf<RoutineExtendedColors> {
    darkExtendedColors(FontFamily.Monospace)
}

@Composable
private fun rememberPlusJakartaSans(): FontFamily = FontFamily(
    Font(Res.font.plus_jakarta_sans_regular, FontWeight.Normal),
    Font(Res.font.plus_jakarta_sans_medium, FontWeight.Medium),
    Font(Res.font.plus_jakarta_sans_semibold, FontWeight.SemiBold),
    Font(Res.font.plus_jakarta_sans_bold, FontWeight.Bold),
)

@Composable
private fun rememberJetBrainsMono(): FontFamily = FontFamily(
    Font(Res.font.jetbrains_mono_regular, FontWeight.Normal),
    Font(Res.font.jetbrains_mono_semibold, FontWeight.SemiBold),
)

private fun routineTypography(sans: FontFamily): Typography = Typography(
    displaySmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 36.sp,
        lineHeight = 44.sp,
        letterSpacing = (-0.5).sp,
    ),
    headlineLarge = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Bold,
        fontSize = 30.sp,
        lineHeight = 38.sp,
        letterSpacing = (-0.3).sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Bold,
        fontSize = 26.sp,
        lineHeight = 34.sp,
        letterSpacing = (-0.2).sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 24.sp,
        letterSpacing = 0.15.sp,
    ),
    titleSmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.1.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Normal,
        fontSize = 16.sp,
        lineHeight = 24.sp,
        letterSpacing = 0.2.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.2.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Normal,
        fontSize = 12.5.sp,
        lineHeight = 18.sp,
        letterSpacing = 0.3.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.1.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.4.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.4.sp,
    ),
)

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private val RoutineShapes = Shapes(
    extraSmall = RoundedCornerShape(RoutineRadius.XS),
    small = RoundedCornerShape(RoutineRadius.SM),
    medium = RoundedCornerShape(RoutineRadius.MD),
    large = RoundedCornerShape(RoutineRadius.LG),
    largeIncreased = RoundedCornerShape(RoutineRadius.LGIncreased),
    extraLarge = RoundedCornerShape(RoutineRadius.XL),
    extraLargeIncreased = RoundedCornerShape(RoutineRadius.XLIncreased),
    extraExtraLarge = RoundedCornerShape(RoutineRadius.XXL),
)

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun RoutineTheme(
    darkTheme: Boolean = true,
    content: @Composable () -> Unit,
) {
    val sans = rememberPlusJakartaSans()
    val mono = rememberJetBrainsMono()
    val colorScheme = if (darkTheme) DarkColorScheme else LightColorScheme
    val extended = if (darkTheme) darkExtendedColors(mono) else lightExtendedColors(mono)

    CompositionLocalProvider(LocalRoutineColors provides extended) {
        MaterialExpressiveTheme(
            colorScheme = colorScheme,
            shapes = RoutineShapes,
            typography = routineTypography(sans),
            motionScheme = MotionScheme.expressive(),
            content = content,
        )
    }
}
