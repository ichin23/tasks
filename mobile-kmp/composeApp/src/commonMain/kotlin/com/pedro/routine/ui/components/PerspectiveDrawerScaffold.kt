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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import com.pedro.routine.model.resolveDrawerSettleOpen
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import kotlinx.coroutines.Job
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
    var isDragging by remember { mutableStateOf(false) }
    var settleJob by remember { mutableStateOf<Job?>(null) }

    val currentIsOpen by rememberUpdatedState(isOpen)
    val currentGesturesEnabled by rememberUpdatedState(gesturesEnabled)
    val currentOnOpenChange by rememberUpdatedState(onOpenChange)

    fun animateToState(open: Boolean) {
        settleJob?.cancel()
        settleJob = scope.launch {
            progressAnim.animateTo(
                targetValue = if (open) 1f else 0f,
                animationSpec = ExpressiveSprings.defaultSpatial(),
            )
        }
    }

    LaunchedEffect(isOpen) {
        if (!isDragging) {
            animateToState(isOpen)
        }
    }

    val backdropBrush = remember(ext.isDark) {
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

        // Layer 1: Backdrop Drawer Menu (composed only when visible so closed drawer never receives touches/TalkBack)
        if (progress > 0.005f || isOpen) {
            Box(
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .fillMaxHeight()
                    .width(maxDrawerDp)
                    .graphicsLayer {
                        alpha = lerp(0.55f, 1f, progress)
                        translationX = lerp(-24f, 0f, progress)
                    },
                content = drawerContent,
            )
        }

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
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .then(
                        if (progress > 0.5f) {
                            Modifier.clearAndSetSemantics {}
                        } else {
                            Modifier
                        },
                    ),
            ) {
                content()
            }

            // Permanent left-edge drag opener (NEVER unmounts mid-drag as progress changes)
            if (!isOpen) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .fillMaxHeight()
                        .width(24.dp)
                        .pointerInput(targetOffsetPx) {
                            var lastDragDelta = 0f
                            var startedOpen = false
                            detectHorizontalDragGestures(
                                onDragStart = {
                                    if (!currentGesturesEnabled) return@detectHorizontalDragGestures
                                    settleJob?.cancel()
                                    isDragging = true
                                    lastDragDelta = 0f
                                    startedOpen = currentIsOpen
                                },
                                onDragEnd = {
                                    if (!isDragging) return@detectHorizontalDragGestures
                                    isDragging = false
                                    val shouldOpen = resolveDrawerSettleOpen(
                                        progress = progressAnim.value,
                                        lastDragDeltaPx = lastDragDelta,
                                        startedOpen = startedOpen,
                                    )
                                    currentOnOpenChange(shouldOpen)
                                    animateToState(shouldOpen)
                                },
                                onDragCancel = {
                                    if (!isDragging) return@detectHorizontalDragGestures
                                    isDragging = false
                                    val shouldOpen = resolveDrawerSettleOpen(
                                        progress = progressAnim.value,
                                        lastDragDeltaPx = 0f,
                                        startedOpen = startedOpen,
                                    )
                                    currentOnOpenChange(shouldOpen)
                                    animateToState(shouldOpen)
                                },
                                onHorizontalDrag = { _, dragAmount ->
                                    if (!isDragging || !currentGesturesEnabled || targetOffsetPx <= 0f) {
                                        return@detectHorizontalDragGestures
                                    }
                                    lastDragDelta = dragAmount
                                    val next = (progressAnim.value + dragAmount / targetOffsetPx).coerceIn(0f, 1f)
                                    scope.launch { progressAnim.snapTo(next) }
                                },
                            )
                        },
                )
            }

            // Open-state tap-to-close + swipe-left-to-close scrim (keyed on isOpen so it NEVER unmounts mid-drag)
            if (isOpen) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = {
                                currentOnOpenChange(false)
                                animateToState(false)
                            },
                        )
                        .pointerInput(targetOffsetPx) {
                            var lastDragDelta = 0f
                            detectHorizontalDragGestures(
                                onDragStart = {
                                    if (!currentGesturesEnabled) return@detectHorizontalDragGestures
                                    settleJob?.cancel()
                                    isDragging = true
                                    lastDragDelta = 0f
                                },
                                onDragEnd = {
                                    if (!isDragging) return@detectHorizontalDragGestures
                                    isDragging = false
                                    val shouldOpen = resolveDrawerSettleOpen(
                                        progress = progressAnim.value,
                                        lastDragDeltaPx = lastDragDelta,
                                        startedOpen = true,
                                    )
                                    currentOnOpenChange(shouldOpen)
                                    animateToState(shouldOpen)
                                },
                                onDragCancel = {
                                    if (!isDragging) return@detectHorizontalDragGestures
                                    isDragging = false
                                    val shouldOpen = resolveDrawerSettleOpen(
                                        progress = progressAnim.value,
                                        lastDragDeltaPx = 0f,
                                        startedOpen = true,
                                    )
                                    currentOnOpenChange(shouldOpen)
                                    animateToState(shouldOpen)
                                },
                                onHorizontalDrag = { _, dragAmount ->
                                    if (!isDragging || !currentGesturesEnabled || targetOffsetPx <= 0f) {
                                        return@detectHorizontalDragGestures
                                    }
                                    lastDragDelta = dragAmount
                                    val next = (progressAnim.value + dragAmount / targetOffsetPx).coerceIn(0f, 1f)
                                    scope.launch { progressAnim.snapTo(next) }
                                },
                            )
                        },
                )
            }
        }
    }
}
