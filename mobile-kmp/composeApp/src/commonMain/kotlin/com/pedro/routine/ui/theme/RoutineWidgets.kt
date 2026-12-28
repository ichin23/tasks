package com.pedro.routine.ui.theme

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.pedro.routine.model.AbsenceBudget
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.Priority
import kotlin.math.PI
import kotlin.math.sin

/** M3 Expressive wavy progress line for the active Hero focus block. */
@Composable
fun WavyProgressBar(
    progress: Float,
    modifier: Modifier = Modifier,
    activeColor: Color = MaterialTheme.colorScheme.primary,
    trackColor: Color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.22f),
) {
    val clamped by animateFloatAsState(
        targetValue = progress.coerceIn(0f, 1f),
        animationSpec = ExpressiveSprings.defaultSpatial(),
        label = "wavy_progress",
    )

    Canvas(modifier = modifier.fillMaxWidth().height(12.dp)) {
        val midY = size.height / 2f
        val activeX = size.width * clamped
        val strokePx = 3.2.dp.toPx()

        // Remaining flat track
        if (activeX < size.width) {
            drawLine(
                color = trackColor,
                start = Offset(activeX + 4.dp.toPx(), midY),
                end = Offset(size.width, midY),
                strokeWidth = strokePx,
                cap = StrokeCap.Round,
            )
        }

        // Active sinusoidal wave
        if (activeX > 2f) {
            val amplitude = 3.2.dp.toPx()
            val wavelength = 22.dp.toPx()
            val path = Path().apply {
                moveTo(0f, midY)
                var x = 0f
                val step = 3f
                while (x <= activeX) {
                    val y = midY + sin((x / wavelength) * 2.0 * PI).toFloat() * amplitude
                    lineTo(x, y)
                    x += step
                }
            }
            drawPath(
                path = path,
                color = activeColor,
                style = Stroke(width = strokePx, cap = StrokeCap.Round),
            )
        }
    }
}

/** Semantic dot color for a schedule block kind. */
@Composable
fun blockKindAccent(kind: BlockKind): Color {
    val cs = MaterialTheme.colorScheme
    return when (kind) {
        BlockKind.TASK -> cs.primary
        BlockKind.CLASS -> cs.tertiary
        BlockKind.HABIT -> cs.secondary
        BlockKind.WORK -> cs.onSurfaceVariant
        BlockKind.SLEEP -> cs.outline
        BlockKind.PERSONAL -> cs.secondary.copy(alpha = 0.8f)
    }
}

/** Vertical timeline dot + connector line. */
@Composable
fun TimelineMarker(
    color: Color,
    isActive: Boolean,
    showLineBelow: Boolean,
    modifier: Modifier = Modifier,
) {
    val divider = LocalRoutineColors.current.divider
    Canvas(modifier = modifier.size(width = 18.dp, height = 56.dp)) {
        val cx = size.width / 2f
        val dotY = 18.dp.toPx()
        if (showLineBelow) {
            drawLine(
                color = divider.copy(alpha = 0.25f),
                start = Offset(cx, dotY + 8.dp.toPx()),
                end = Offset(cx, size.height),
                strokeWidth = 2.dp.toPx(),
                cap = StrokeCap.Round,
            )
        }
        if (isActive) {
            drawCircle(
                color = color.copy(alpha = 0.22f),
                radius = 8.dp.toPx(),
                center = Offset(cx, dotY),
            )
        }
        drawCircle(
            color = color,
            radius = if (isActive) 4.8.dp.toPx() else 3.8.dp.toPx(),
            center = Offset(cx, dotY),
        )
    }
}

/** Recessed absence budget meter with safe-skip margin readout. */
@Composable
fun AbsenceBudgetMeter(
    budget: AbsenceBudget,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val fillColor = when {
        budget.utilizationPct >= 0.85f -> cs.error
        budget.utilizationPct >= 0.65f -> cs.tertiary
        else -> cs.secondary
    }
    val animatedFill by animateFloatAsState(
        targetValue = budget.utilizationPct.coerceIn(0f, 1f),
        animationSpec = ExpressiveSprings.defaultSpatial(),
        label = "absence_meter",
    )

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Faltas usadas: ${budget.used}/${budget.maxAbsences}",
                style = MaterialTheme.typography.labelMedium.copy(fontFamily = ext.monoFont),
                color = cs.onSurfaceVariant,
            )
            Text(
                text = "${budget.remainingSafe} seguras",
                style = MaterialTheme.typography.labelMedium.copy(
                    fontFamily = ext.monoFont,
                    fontWeight = FontWeight.SemiBold,
                ),
                color = fillColor,
            )
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(8.dp)
                .neumorphicInset(RoundedCornerShape(RoutineRadius.Full)),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(animatedFill.coerceAtLeast(0.03f))
                    .height(8.dp)
                    .clip(RoundedCornerShape(RoutineRadius.Full))
                    .background(fillColor),
            )
        }
    }
}

/**
 * M3 Expressive Connected Button Group for P1..P5 project priority selection:
 * 2dp inner gaps, outer corners fully rounded, inner corners 8dp, selected item morphs to pill.
 */
@Composable
fun ConnectedPrioritySelector(
    selected: Priority,
    onSelect: (Priority) -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Priority.entries.forEachIndexed { idx, prio ->
            val isSelected = prio == selected
            val startCorner by animateDpAsState(
                targetValue = when {
                    isSelected -> 20.dp
                    idx == 0 -> 20.dp
                    else -> RoutineRadius.SM
                },
                animationSpec = ExpressiveSprings.fastSpatial(),
                label = "prio_start_$idx",
            )
            val endCorner by animateDpAsState(
                targetValue = when {
                    isSelected -> 20.dp
                    idx == Priority.entries.lastIndex -> 20.dp
                    else -> RoutineRadius.SM
                },
                animationSpec = ExpressiveSprings.fastSpatial(),
                label = "prio_end_$idx",
            )
            val bg by animateColorAsState(
                targetValue = if (isSelected) cs.primary else cs.surfaceContainerHigh,
                animationSpec = ExpressiveSprings.defaultEffects(),
                label = "prio_bg_$idx",
            )
            val fg by animateColorAsState(
                targetValue = if (isSelected) cs.onPrimary else cs.onSurfaceVariant,
                animationSpec = ExpressiveSprings.defaultEffects(),
                label = "prio_fg_$idx",
            )
            val shape = RoundedCornerShape(
                topStart = startCorner,
                bottomStart = startCorner,
                topEnd = endCorner,
                bottomEnd = endCorner,
            )
            Box(
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 40.dp)
                    .clip(shape)
                    .background(bg, shape)
                    .clickable { onSelect(prio) }
                    .padding(vertical = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = prio.shortLabel,
                    style = MaterialTheme.typography.labelLarge.copy(
                        fontFamily = ext.monoFont,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                        fontSize = 13.sp,
                    ),
                    color = fg,
                )
            }
        }
    }
}

/** Weekly frequency dots for flexible habits (e.g. Academia 4x/sem). */
@Composable
fun HabitFrequencyDots(
    completedCount: Int,
    targetCount: Int,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (i in 0 until targetCount.coerceIn(1, 7)) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(
                        if (i < completedCount) cs.secondary else cs.surfaceContainerHighest,
                    ),
            )
        }
    }
}
