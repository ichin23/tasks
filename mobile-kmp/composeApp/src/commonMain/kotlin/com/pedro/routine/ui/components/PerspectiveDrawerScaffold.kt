package com.pedro.routine.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import kotlinx.coroutines.launch

/**
 * Scaled perspective slide-out drawer: the drawer menu sits behind the active screen,
 * and opening it shifts the active screen to the right while scaling it down to 0.84x
 * with 28.dp rounded corners, elevation shadow, and interactive edge-drag / tap-to-close.
 */
@Composable
fun PerspectiveDrawerScaffold(
    isOpen: Boolean,
    gesturesEnabled: Boolean,
    onOpenChange: (Boolean) -> Unit,
    drawerContent: @Composable BoxScope.() -> Unit,
    content: @Composable () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()

    val progressAnim = remember { Animatable(if (isOpen) 1f else 0f) }

    LaunchedEffect(isOpen) {
        val target = if (isOpen) 1f else 0f
        if (progressAnim.targetValue != target || progressAnim.value != target) {
            progressAnim.animateTo(
                targetValue = target,
                animationSpec = ExpressiveSprings.defaultSpatial(),
            )
        }
    }

    val backdropBrush = remember(ext.isDark, cs.surfaceContainerLowest, cs.surfaceContainerHigh, cs.primary) {
        if (ext.isDark) {
            Brush.verticalGradient(
                colors = listOf(
                    Color(0xFF070A12),
                    Color(0xFF0D1424),
                    Color(0xFF070A12),
                ),
            )
        } else {
            Brush.verticalGradient(
                colors = listOf(
                    Color(0xFFDFE8F7),
                    Color(0xFFE9EFFA),
                    Color(0xFFDFE8F7),
                ),
            )
        }
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(backdropBrush),
    ) {
        val maxWidthPx = with(density) { maxWidth.toPx() }
        val maxDrawerDp = (maxWidth * 0.66f).coerceAtMost(284.dp)
        val targetOffsetPx = with(density) { maxDrawerDp.toPx() }.coerceAtMost(maxWidthPx * 0.72f)
        val progress = progressAnim.value.coerceIn(0f, 1f)
        val cornerRadiusDp = (28f * progress).dp
        val cardShape = RoundedCornerShape(cornerRadiusDp)
        val rimBorderColor = if (ext.isDark) {
            ext.cardRimTop.copy(alpha = 0.22f * progress)
        } else {
            cs.outlineVariant.copy(alpha = 0.75f * progress)
        }

        // Layer 1: Backdrop Drawer Menu
        Box(
            modifier = Modifier
                .align(Alignment.CenterStart)
                .fillMaxHeight()
                .width(maxDrawerDp)
                .graphicsLayer {
                    val menuAlpha = lerp(0.55f, 1f, progress)
                    alpha = menuAlpha
                    translationX = lerp(-24f, 0f, progress)
                },
            content = drawerContent,
        )

        // Subtle depth ghost layer behind the scaled active screen
        if (progress > 0.02f) {
            val ghostScale = lerp(0.98f, 0.79f, progress)
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        transformOrigin = TransformOrigin(0f, 0.5f)
                        translationX = (targetOffsetPx - with(density) { 14.dp.toPx() }) * progress
                        scaleX = ghostScale
                        scaleY = ghostScale
                        shape = cardShape
                        clip = true
                        alpha = 0.28f * progress
                    }
                    .background(cs.surfaceContainerHigh),
            )
        }

        // Layer 2: Foreground Scaled Screen Container
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    transformOrigin = TransformOrigin(0f, 0.5f)
                    translationX = targetOffsetPx * progress
                    val scale = lerp(1f, 0.84f, progress)
                    scaleX = scale
                    scaleY = scale
                    shape = cardShape
                    clip = progress > 0.005f
                    shadowElevation = with(density) { (24f * progress).dp.toPx() }
                    ambientShadowColor = ext.dockShadow
                    spotShadowColor = ext.dockShadow
                }
                .then(
                    if (progress > 0.01f) {
                        Modifier.border(width = 1.dp, color = rimBorderColor, shape = cardShape)
                    } else {
                        Modifier
                    },
                ),
        ) {
            content()

            // Left-edge drag opener when closed
            if (gesturesEnabled && progress <= 0.05f) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .fillMaxHeight()
                        .width(24.dp)
                        .pointerInput(gesturesEnabled, targetOffsetPx) {
                            var lastDragDelta = 0f
                            detectHorizontalDragGestures(
                                onDragEnd = {
                                    val shouldOpen = progressAnim.value > 0.32f || lastDragDelta > 8f
                                    onOpenChange(shouldOpen)
                                    scope.launch {
                                        progressAnim.animateTo(
                                            targetValue = if (shouldOpen) 1f else 0f,
                                            animationSpec = ExpressiveSprings.defaultSpatial(),
                                        )
                                    }
                                },
                                onDragCancel = {
                                    val shouldOpen = progressAnim.value > 0.35f
                                    onOpenChange(shouldOpen)
                                    scope.launch {
                                        progressAnim.animateTo(
                                            targetValue = if (shouldOpen) 1f else 0f,
                                            animationSpec = ExpressiveSprings.defaultSpatial(),
                                        )
                                    }
                                },
                                onHorizontalDrag = { _, dragAmount ->
                                    lastDragDelta = dragAmount
                                    if (targetOffsetPx > 0f) {
                                        val next = (progressAnim.value + dragAmount / targetOffsetPx).coerceIn(0f, 1f)
                                        scope.launch { progressAnim.snapTo(next) }
                                    }
                                },
                            )
                        },
                )
            }

            // Touch-blocking + swipe-to-close overlay over the shrunk screen when open
            if (progress > 0.05f) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = { onOpenChange(false) },
                        )
                        .pointerInput(gesturesEnabled, targetOffsetPx) {
                            if (!gesturesEnabled) return@pointerInput
                            var lastDragDelta = 0f
                            detectHorizontalDragGestures(
                                onDragEnd = {
                                    val shouldOpen = progressAnim.value > 0.55f && lastDragDelta >= -6f
                                    onOpenChange(shouldOpen)
                                    scope.launch {
                                        progressAnim.animateTo(
                                            targetValue = if (shouldOpen) 1f else 0f,
                                            animationSpec = ExpressiveSprings.defaultSpatial(),
                                        )
                                    }
                                },
                                onDragCancel = {
                                    val shouldOpen = progressAnim.value > 0.5f
                                    onOpenChange(shouldOpen)
                                    scope.launch {
                                        progressAnim.animateTo(
                                            targetValue = if (shouldOpen) 1f else 0f,
                                            animationSpec = ExpressiveSprings.defaultSpatial(),
                                        )
                                    }
                                },
                                onHorizontalDrag = { _, dragAmount ->
                                    lastDragDelta = dragAmount
                                    if (targetOffsetPx > 0f) {
                                        val next = (progressAnim.value + dragAmount / targetOffsetPx).coerceIn(0f, 1f)
                                        scope.launch { progressAnim.snapTo(next) }
                                    }
                                },
                            )
                        },
                )
            }
        }
    }
}
