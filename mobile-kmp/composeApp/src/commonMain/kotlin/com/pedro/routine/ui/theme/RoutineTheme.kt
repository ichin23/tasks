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
import com.pedro.routine.model.BlockKind
import org.jetbrains.compose.resources.Font

/** M3 Expressive + Airy Tactile Bento corner radius scale. */
object RoutineRadius {
    val None: Dp = 0.dp
    val XS: Dp = 4.dp
    val SM: Dp = 8.dp
    val MD: Dp = 12.dp
    val LG: Dp = 16.dp
    val ScheduleCard: Dp = 18.dp
    val LGIncreased: Dp = 20.dp
    val BentoCard: Dp = 22.dp
    val XL: Dp = 28.dp
    val XLIncreased: Dp = 32.dp
    val XXL: Dp = 48.dp
    val Full: Dp = 999.dp

    /** Strict M3 optical roundness for nested elements: inner = outer - padding. */
    fun opticalInner(outer: Dp, padding: Dp): Dp = (outer - padding).coerceAtLeast(SM)
}

@Immutable
data class BlockColorSpec(
    val accent: Color,
    val wash: Color,
    val onWash: Color,
)

@Immutable
data class RoutineExtendedColors(
    val isDark: Boolean,
    val ambientTopWash: Color,
    val pillActiveBg: Color,
    val pillActiveFg: Color,
    val cardRimTop: Color,
    val cardRimBottom: Color,
    val dockBg: Color,
    val dockShadow: Color,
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
    primary = Color(0xFF6EA0FF),
    onPrimary = Color(0xFF081B40),
    primaryContainer = Color(0xFF1B2F59),
    onPrimaryContainer = Color(0xFFE6EEFF),
    secondary = Color(0xFF4FD8B8),
    onSecondary = Color(0xFF042E26),
    secondaryContainer = Color(0xFF133C36),
    onSecondaryContainer = Color(0xFFC8F7EA),
    tertiary = Color(0xFFFFB46B),
    onTertiary = Color(0xFF3E1D02),
    tertiaryContainer = Color(0xFF462910),
    onTertiaryContainer = Color(0xFFFFE5CA),
    error = Color(0xFFFF8A8A),
    onError = Color(0xFF560D12),
    errorContainer = Color(0xFF5A1A20),
    onErrorContainer = Color(0xFFFFDADA),
    background = Color(0xFF0A0D14),
    onBackground = Color(0xFFF2F5FC),
    surface = Color(0xFF0A0D14),
    onSurface = Color(0xFFF2F5FC),
    surfaceVariant = Color(0xFF1F283D),
    onSurfaceVariant = Color(0xFF96A4C0),
    surfaceContainerLowest = Color(0xFF0F131E),
    surfaceContainerLow = Color(0xFF131826),
    surfaceContainer = Color(0xFF181F30),
    surfaceContainerHigh = Color(0xFF1F283D),
    surfaceContainerHighest = Color(0xFF2A354F),
    outline = Color(0xFF5D6B88),
    outlineVariant = Color(0xFF283249),
)

private val LightColorScheme: ColorScheme = lightColorScheme(
    primary = Color(0xFF2B62E0),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFDDE8FF),
    onPrimaryContainer = Color(0xFF0E255C),
    secondary = Color(0xFF0E8A74),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFD2F4EC),
    onSecondaryContainer = Color(0xFF073B31),
    tertiary = Color(0xFFC76810),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFFFE8CF),
    onTertiaryContainer = Color(0xFF4A2203),
    error = Color(0xFFC72630),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDADA),
    onErrorContainer = Color(0xFF600C12),
    background = Color(0xFFF2F6FC),
    onBackground = Color(0xFF121722),
    surface = Color(0xFFF2F6FC),
    onSurface = Color(0xFF121722),
    surfaceVariant = Color(0xFFE2E9F5),
    onSurfaceVariant = Color(0xFF5B6780),
    surfaceContainerLowest = Color(0xFFE7EEF9),
    surfaceContainerLow = Color(0xFFEDF2FA),
    surfaceContainer = Color(0xFFFFFFFF),
    surfaceContainerHigh = Color(0xFFFFFFFF),
    surfaceContainerHighest = Color(0xFFE2E9F5),
    outline = Color(0xFF8C98B0),
    outlineVariant = Color(0xFFD4DDEB),
)

private fun darkExtendedColors(mono: FontFamily) = RoutineExtendedColors(
    isDark = true,
    ambientTopWash = Color(0x73142038),
    pillActiveBg = Color(0xFFF2F5FC),
    pillActiveFg = Color(0xFF0C111C),
    cardRimTop = Color(0x1AFFFFFF),
    cardRimBottom = Color(0x05FFFFFF),
    dockBg = Color(0xF21B2336),
    dockShadow = Color(0x9903060D),
    primaryContainerHi = Color(0xFF243B6D),
    onPrimaryContainerMuted = Color(0xFFB3C9F7),
    tertiaryContainerHi = Color(0xFF593516),
    success = Color(0xFF5CE092),
    successContainer = Color(0xFF143D26),
    onSuccessContainer = Color(0xFFC4F8D6),
    neuRaiseHi = Color(0xFF1D2538),
    neuRaiseLo = Color(0xFF151C2C),
    neuInsetHi = Color(0xFF0D111B),
    neuInsetLo = Color(0xFF131826),
    neuShadow = Color(0x7802040A),
    neuShadowSoft = Color(0x4502040A),
    divider = Color(0x14FFFFFF),
    monoFont = mono,
)

private fun lightExtendedColors(mono: FontFamily) = RoutineExtendedColors(
    isDark = false,
    ambientTopWash = Color(0x8CDCE9FF),
    pillActiveBg = Color(0xFF121722),
    pillActiveFg = Color(0xFFFFFFFF),
    cardRimTop = Color(0xCCFFFFFF),
    cardRimBottom = Color(0x26D0DCF0),
    dockBg = Color(0xF7FFFFFF),
    dockShadow = Color(0x24223A6C),
    primaryContainerHi = Color(0xFFEAF1FF),
    onPrimaryContainerMuted = Color(0xFF395694),
    tertiaryContainerHi = Color(0xFFFFF1E0),
    success = Color(0xFF148445),
    successContainer = Color(0xFFD2F5DF),
    onSuccessContainer = Color(0xFF093D20),
    neuRaiseHi = Color(0xFFFFFFFF),
    neuRaiseLo = Color(0xFFF8FAFF),
    neuInsetHi = Color(0xFFE3EAF6),
    neuInsetLo = Color(0xFFEDF2FA),
    neuShadow = Color(0x1A223A6C),
    neuShadowSoft = Color(0x10223A6C),
    divider = Color(0x14121722),
    monoFont = mono,
)

val LocalRoutineColors = staticCompositionLocalOf<RoutineExtendedColors> {
    darkExtendedColors(FontFamily.Monospace)
}

@Composable
fun blockColorSpec(kind: BlockKind): BlockColorSpec {
    val isDark = LocalRoutineColors.current.isDark
    return if (isDark) {
        when (kind) {
            BlockKind.TASK -> BlockColorSpec(
                accent = Color(0xFF5B9BFF),
                wash = Color(0xFF1A2B4C),
                onWash = Color(0xFFEAF1FF),
            )
            BlockKind.CLASS -> BlockColorSpec(
                accent = Color(0xFFFF9E57),
                wash = Color(0xFF362417),
                onWash = Color(0xFFFFEFE0),
            )
            BlockKind.HABIT -> BlockColorSpec(
                accent = Color(0xFF47D6A8),
                wash = Color(0xFF14322B),
                onWash = Color(0xFFE0FBF2),
            )
            BlockKind.WORK -> BlockColorSpec(
                accent = Color(0xFFA38BFF),
                wash = Color(0xFF241E3E),
                onWash = Color(0xFFEEEAFF),
            )
            BlockKind.PERSONAL -> BlockColorSpec(
                accent = Color(0xFFF07CC8),
                wash = Color(0xFF341C2E),
                onWash = Color(0xFFFFE8F7),
            )
            BlockKind.SLEEP -> BlockColorSpec(
                accent = Color(0xFF7D8CA8),
                wash = Color(0xFF191E2A),
                onWash = Color(0xFFCFD8EA),
            )
        }
    } else {
        when (kind) {
            BlockKind.TASK -> BlockColorSpec(
                accent = Color(0xFF2B62E0),
                wash = Color(0xFFEAF1FF),
                onWash = Color(0xFF0E2354),
            )
            BlockKind.CLASS -> BlockColorSpec(
                accent = Color(0xFFD46B18),
                wash = Color(0xFFFFF1E4),
                onWash = Color(0xFF4D2304),
            )
            BlockKind.HABIT -> BlockColorSpec(
                accent = Color(0xFF128A68),
                wash = Color(0xFFE6F8F1),
                onWash = Color(0xFF073A2B),
            )
            BlockKind.WORK -> BlockColorSpec(
                accent = Color(0xFF6D4EE3),
                wash = Color(0xFFF0ECFF),
                onWash = Color(0xFF25165E),
            )
            BlockKind.PERSONAL -> BlockColorSpec(
                accent = Color(0xFFC43E96),
                wash = Color(0xFFFCEBF6),
                onWash = Color(0xFF4E113A),
            )
            BlockKind.SLEEP -> BlockColorSpec(
                accent = Color(0xFF6E7D99),
                wash = Color(0xFFEEF1F7),
                onWash = Color(0xFF273042),
            )
        }
    }
}

fun TextStyle.tabularMono(monoFont: FontFamily): TextStyle = copy(
    fontFamily = monoFont,
    fontFeatureSettings = "tnum",
)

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
        fontWeight = FontWeight.Bold,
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
        lineHeight = 32.sp,
        letterSpacing = (-0.25).sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
        letterSpacing = (-0.15).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 19.sp,
        lineHeight = 25.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
        letterSpacing = 0.1.sp,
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
        fontSize = 15.5.sp,
        lineHeight = 22.sp,
        letterSpacing = 0.15.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.15.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Normal,
        fontSize = 12.5.sp,
        lineHeight = 18.sp,
        letterSpacing = 0.2.sp,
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
        letterSpacing = 0.3.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = sans,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 15.sp,
        letterSpacing = 0.3.sp,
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
