package com.pedro.routine.ui.theme

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Exact M3 Expressive spatial & effects spring specs (from m3-expressive/references/tokens.md).
 */
object ExpressiveSprings {
    fun <T> fastSpatial() = spring<T>(dampingRatio = 0.6f, stiffness = 800f)
    fun <T> defaultSpatial() = spring<T>(dampingRatio = 0.8f, stiffness = 380f)
    fun <T> slowSpatial() = spring<T>(dampingRatio = 0.8f, stiffness = 200f)
    fun <T> fastEffects() = spring<T>(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = 3800f)
    fun <T> defaultEffects() = spring<T>(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = 1600f)
}

/**
 * Subtle directional 135° neumorphic raised surface: soft diffused shadow + gentle light gradient.
 * Strictly NO 1px outline border (never a ghost card).
 */
fun Modifier.neumorphicRaised(
    shape: Shape = RoundedCornerShape(RoutineRadius.LGIncreased),
    elevation: Dp = 8.dp,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    this
        .shadow(
            elevation = elevation,
            shape = shape,
            ambientColor = ext.neuShadow,
            spotColor = ext.neuShadow,
        )
        .clip(shape)
        .background(
            brush = Brush.linearGradient(
                colors = listOf(ext.neuRaiseHi, ext.neuRaiseLo),
                start = Offset(0f, 0f),
                end = Offset(700f, 700f),
            ),
            shape = shape,
        )
}

/** Hero 1 Primary container surface (soft tonal lift, high visual priority). */
fun Modifier.neumorphicHeroPrimary(
    shape: Shape = RoundedCornerShape(RoutineRadius.XL),
    elevation: Dp = 10.dp,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    val cs = MaterialTheme.colorScheme
    this
        .shadow(
            elevation = elevation,
            shape = shape,
            ambientColor = ext.neuShadow,
            spotColor = ext.neuShadow,
        )
        .clip(shape)
        .background(
            brush = Brush.linearGradient(
                colors = listOf(ext.primaryContainerHi, cs.primaryContainer),
                start = Offset(0f, 0f),
                end = Offset(800f, 800f),
            ),
            shape = shape,
        )
}

/** Hero 2 Tertiary container surface (for class-skip / PDF approval proposals). */
fun Modifier.neumorphicHeroTertiary(
    shape: Shape = RoundedCornerShape(RoutineRadius.XL),
    elevation: Dp = 8.dp,
): Modifier = composed {
    val ext = LocalRoutineColors.current
    val cs = MaterialTheme.colorScheme
    this
        .shadow(
            elevation = elevation,
            shape = shape,
            ambientColor = ext.neuShadow,
            spotColor = ext.neuShadow,
        )
        .clip(shape)
        .background(
            brush = Brush.linearGradient(
                colors = listOf(ext.tertiaryContainerHi, cs.tertiaryContainer),
                start = Offset(0f, 0f),
                end = Offset(800f, 800f),
            ),
            shape = shape,
        )
}

/** Recessed neumorphic well for pill composers, progress tracks, and input fields. */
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
                end = Offset(400f, 400f),
            ),
            shape = shape,
        )
}

/**
 * M3 Expressive shape-morphing button: pill at rest (Full), morphs smoothly to 12.dp on press
 * using M3 Expressive fast spatial spring (damping 0.6, stiffness 800).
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
