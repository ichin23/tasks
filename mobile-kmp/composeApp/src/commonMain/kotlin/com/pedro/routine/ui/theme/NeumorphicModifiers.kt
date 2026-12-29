package com.pedro.routine.ui.theme

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Exact M3 Expressive spatial & effects spring specs.
 */
object ExpressiveSprings {
    fun <T> fastSpatial() = spring<T>(dampingRatio = 0.65f, stiffness = 800f)
    fun <T> defaultSpatial() = spring<T>(dampingRatio = 0.8f, stiffness = 380f)
    fun <T> slowSpatial() = spring<T>(dampingRatio = 0.8f, stiffness = 200f)
    fun <T> fastEffects() = spring<T>(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = 3800f)
    fun <T> defaultEffects() = spring<T>(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = 1600f)
}

/**
 * Subtle luminous radial wash at the top of the screen over the base canvas.
 * Gives both Dark (deep atmospheric navy) and Light (airy sky mist) depth without clutter.
 */
fun Modifier.atmosphericBackground(
    tintOverride: Color? = null,
): Modifier = composed {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val wash = tintOverride ?: ext.ambientTopWash
    this
        .background(cs.surface)
        .drawBehind {
            val radius = maxOf(size.width * 1.05f, 340.dp.toPx())
            drawRect(
                brush = Brush.radialGradient(
                    colors = listOf(wash, Color.Transparent),
                    center = Offset(size.width * 0.5f, -size.width * 0.12f),
                    radius = radius,
                ),
            )
        }
}

/**
 * Airy Tactile Bento card surface:
 * - Dark mode: smooth elevated tonal gradient + delicate top-to-bottom luminous rim highlight.
 * - Light mode: crisp frosted white surface + soft blue-tinted diffused shadow (zero muddy border).
 */
fun Modifier.tactileCard(
    shape: Shape = RoundedCornerShape(RoutineRadius.BentoCard),
    backgroundColor: Color? = null,
    elevation: Dp = 6.dp,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    val base = if (backgroundColor != null) {
        Modifier.background(backgroundColor, shape)
    } else {
        Modifier.background(
            brush = Brush.linearGradient(
                colors = listOf(ext.neuRaiseHi, ext.neuRaiseLo),
                start = Offset(0f, 0f),
                end = Offset(0f, 650f),
            ),
            shape = shape,
        )
    }
    if (ext.isDark) {
        this
            .clip(shape)
            .then(base)
            .border(
                width = 0.75.dp,
                brush = Brush.verticalGradient(
                    colors = listOf(ext.cardRimTop, ext.cardRimBottom),
                ),
                shape = shape,
            )
    } else {
        this
            .shadow(
                elevation = elevation,
                shape = shape,
                ambientColor = ext.neuShadow,
                spotColor = ext.neuShadow,
            )
            .clip(shape)
            .then(base)
    }
}

/** Hero card surface with soft category-tinted directional wash and luminous depth. */
fun Modifier.tactileHeroCard(
    accentWash: Color? = null,
    shape: Shape = RoundedCornerShape(RoutineRadius.XL),
    elevation: Dp = 10.dp,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    val cs = MaterialTheme.colorScheme
    val topColor = accentWash ?: ext.primaryContainerHi
    val bottomColor = if (accentWash != null) {
        if (ext.isDark) cs.surfaceContainer else Color.White
    } else {
        cs.primaryContainer
    }
    val gradientModifier = Modifier.background(
        brush = Brush.linearGradient(
            colors = listOf(topColor, bottomColor),
            start = Offset(0f, 0f),
            end = Offset(600f, 700f),
        ),
        shape = shape,
    )
    if (ext.isDark) {
        this
            .clip(shape)
            .then(gradientModifier)
            .border(
                width = 0.9.dp,
                brush = Brush.verticalGradient(
                    colors = listOf(ext.cardRimTop.copy(alpha = 0.16f), ext.cardRimBottom),
                ),
                shape = shape,
            )
    } else {
        this
            .shadow(
                elevation = elevation,
                shape = shape,
                ambientColor = ext.neuShadow,
                spotColor = ext.neuShadow,
            )
            .clip(shape)
            .then(gradientModifier)
    }
}

/** Elevated floating dock capsule / circular quick-add surface. */
fun Modifier.floatingDockSurface(
    shape: Shape = CircleShape,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    if (ext.isDark) {
        this
            .shadow(
                elevation = 16.dp,
                shape = shape,
                ambientColor = ext.dockShadow,
                spotColor = ext.dockShadow,
            )
            .clip(shape)
            .background(ext.dockBg, shape)
            .border(
                width = 0.85.dp,
                brush = Brush.verticalGradient(
                    colors = listOf(Color.White.copy(alpha = 0.16f), Color.White.copy(alpha = 0.03f)),
                ),
                shape = shape,
            )
    } else {
        this
            .shadow(
                elevation = 14.dp,
                shape = shape,
                ambientColor = ext.dockShadow,
                spotColor = ext.dockShadow,
            )
            .clip(shape)
            .background(ext.dockBg, shape)
            .border(
                width = 0.75.dp,
                color = Color.White.copy(alpha = 0.9f),
                shape = shape,
            )
    }
}

/** Backwards-compatible alias delegating to [tactileCard]. */
fun Modifier.neumorphicRaised(
    shape: Shape = RoundedCornerShape(RoutineRadius.BentoCard),
    elevation: Dp = 6.dp,
): Modifier = tactileCard(shape = shape, elevation = elevation)

/** Hero 1 Primary container surface. */
fun Modifier.neumorphicHeroPrimary(
    shape: Shape = RoundedCornerShape(RoutineRadius.XL),
    elevation: Dp = 10.dp,
): Modifier = tactileHeroCard(accentWash = null, shape = shape, elevation = elevation)

/** Hero 2 Tertiary container surface (for class-skip / PDF approval proposals). */
fun Modifier.neumorphicHeroTertiary(
    shape: Shape = RoundedCornerShape(RoutineRadius.XL),
    elevation: Dp = 8.dp,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    val cs = MaterialTheme.colorScheme
    val fill = Modifier.background(
        brush = Brush.linearGradient(
            colors = listOf(ext.tertiaryContainerHi, cs.tertiaryContainer),
            start = Offset(0f, 0f),
            end = Offset(700f, 700f),
        ),
        shape = shape,
    )
    if (ext.isDark) {
        this
            .clip(shape)
            .then(fill)
            .border(
                width = 0.85.dp,
                brush = Brush.verticalGradient(
                    colors = listOf(cs.tertiary.copy(alpha = 0.35f), cs.tertiary.copy(alpha = 0.06f)),
                ),
                shape = shape,
            )
    } else {
        this
            .shadow(
                elevation = elevation,
                shape = shape,
                ambientColor = ext.neuShadow,
                spotColor = ext.neuShadow,
            )
            .clip(shape)
            .then(fill)
    }
}

/** Recessed well for pill composers, progress tracks, and segmented switches. */
fun Modifier.neumorphicInset(
    shape: Shape = RoundedCornerShape(RoutineRadius.Full),
): Modifier = composed {
    val ext = LocalRoutineColors.current
    this
        .clip(shape)
        .background(
            brush = Brush.linearGradient(
                colors = listOf(ext.neuInsetHi, ext.neuInsetLo),
                start = Offset(0f, 0f),
                end = Offset(0f, 200f),
            ),
            shape = shape,
        )
}

/**
 * M3 Expressive shape-morphing button: pill at rest, morphs smoothly to 14.dp on press.
 */
@Composable
fun ExpressiveActionButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    containerColor: Color = MaterialTheme.colorScheme.primary,
    contentColor: Color = MaterialTheme.colorScheme.onPrimary,
    restCorner: Dp = 24.dp,
    pressedCorner: Dp = RoutineRadius.MD,
    contentPadding: PaddingValues = PaddingValues(horizontal = 18.dp, vertical = 10.dp),
    content: @Composable () -> Unit,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val animatedRadius by animateDpAsState(
        targetValue = if (pressed) pressedCorner else restCorner,
        animationSpec = ExpressiveSprings.fastSpatial(),
        label = "expressive_btn_radius",
    )
    val shape = RoundedCornerShape(animatedRadius)
    val effectiveBg = if (enabled) containerColor else MaterialTheme.colorScheme.surfaceContainerHighest
    val effectiveFg = if (enabled) contentColor else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f)

    Box(
        modifier = modifier
            .defaultMinSize(minHeight = 44.dp)
            .clip(shape)
            .background(effectiveBg, shape)
            .clickable(
                enabled = enabled,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(contentPadding),
        contentAlignment = Alignment.Center,
    ) {
        CompositionLocalProvider(LocalContentColor provides effectiveFg) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                content()
            }
        }
    }
}
