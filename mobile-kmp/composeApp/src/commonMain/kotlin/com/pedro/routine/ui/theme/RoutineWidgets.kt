package com.pedro.routine.ui.theme

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.pedro.routine.model.AbsenceBudget
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.Task
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.durationMinutes
import com.pedro.routine.model.formatDatePt
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.localDate
import com.pedro.routine.model.nowInstant
import kotlinx.coroutines.delay
import kotlinx.datetime.Instant
import kotlin.math.PI
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Lightweight minute-quantized clock tick that refreshes live schedule progress
 * and the Week hour-grid "Now" line without thrashing recompositions on every millisecond.
 */
@Composable
fun rememberMinuteTickInstant(intervalMs: Long = 30_000L): Instant {
    fun quantizedNow(): Instant {
        val epochSec = nowInstant().epochSeconds
        return Instant.fromEpochSeconds((epochSec / 60L) * 60L)
    }

    var current by remember { mutableStateOf(quantizedNow()) }
    LaunchedEffect(intervalMs) {
        while (true) {
            current = quantizedNow()
            delay(intervalMs)
        }
    }
    return current
}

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

        if (activeX < size.width) {
            drawLine(
                color = trackColor,
                start = Offset(activeX + 4.dp.toPx(), midY),
                end = Offset(size.width, midY),
                strokeWidth = strokePx,
                cap = StrokeCap.Round,
            )
        }

        if (activeX > 2f) {
            val amplitude = 3.0.dp.toPx()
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

/**
 * Pill-segmented progress bar (signature visual for project progress cards).
 */
@Composable
fun SegmentedProgressBar(
    progress: Float,
    modifier: Modifier = Modifier,
    segments: Int = 22,
    activeColor: Color = MaterialTheme.colorScheme.primary,
    trackColor: Color = MaterialTheme.colorScheme.surfaceContainerHighest,
) {
    val clamped by animateFloatAsState(
        targetValue = progress.coerceIn(0f, 1f),
        animationSpec = ExpressiveSprings.defaultSpatial(),
        label = "segmented_progress",
    )
    val count = segments.coerceIn(8, 32)
    val filledCount = (clamped * count).roundToInt()

    Canvas(modifier = modifier.fillMaxWidth().height(16.dp)) {
        val gapPx = 3.5.dp.toPx()
        val segWidth = ((size.width - gapPx * (count - 1)) / count).coerceAtLeast(2f)
        val radius = CornerRadius(segWidth / 2f, segWidth / 2f)

        for (i in 0 until count) {
            val left = i * (segWidth + gapPx)
            val color = if (i < filledCount) {
                val ratio = (i + 1).toFloat() / count.toFloat()
                activeColor.copy(alpha = (0.72f + 0.28f * ratio).coerceIn(0.72f, 1f))
            } else {
                trackColor
            }
            drawRoundRect(
                color = color,
                topLeft = Offset(left, 0f),
                size = Size(segWidth, size.height),
                cornerRadius = radius,
            )
        }
    }
}

/** Compact circular progress ring for Bento metrics tiles. */
@Composable
fun CompactProgressRing(
    progress: Float,
    modifier: Modifier = Modifier,
    size: Dp = 40.dp,
    strokeWidth: Dp = 4.5.dp,
    activeColor: Color = MaterialTheme.colorScheme.primary,
    trackColor: Color = MaterialTheme.colorScheme.surfaceContainerHighest,
) {
    val animated by animateFloatAsState(
        targetValue = progress.coerceIn(0f, 1f),
        animationSpec = ExpressiveSprings.defaultSpatial(),
        label = "compact_ring",
    )
    Canvas(modifier = modifier.size(size)) {
        val strokePx = strokeWidth.toPx()
        val inset = strokePx / 2f
        val arcSize = Size(this.size.width - strokePx, this.size.height - strokePx)
        drawArc(
            color = trackColor,
            startAngle = 0f,
            sweepAngle = 360f,
            useCenter = false,
            topLeft = Offset(inset, inset),
            size = arcSize,
            style = Stroke(width = strokePx, cap = StrokeCap.Round),
        )
        if (animated > 0.01f) {
            drawArc(
                color = activeColor,
                startAngle = -90f,
                sweepAngle = 360f * animated,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = strokePx, cap = StrokeCap.Round),
            )
        }
    }
}

/** Tactile circular checkbox (44dp touch target, 26dp animated circle with checkmark). */
@Composable
fun TactileCheckbox(
    checked: Boolean,
    accentColor: Color,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val fill by animateColorAsState(
        targetValue = if (checked) accentColor else Color.Transparent,
        animationSpec = ExpressiveSprings.fastEffects(),
        label = "checkbox_fill",
    )
    val borderColor by animateColorAsState(
        targetValue = if (checked) accentColor else cs.outline.copy(alpha = 0.55f),
        animationSpec = ExpressiveSprings.fastEffects(),
        label = "checkbox_border",
    )

    Box(
        modifier = modifier
            .size(44.dp)
            .clip(CircleShape)
            .clickable(onClick = onToggle),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(26.dp)
                .clip(CircleShape)
                .background(fill, CircleShape)
                .border(width = 1.8.dp, color = borderColor, shape = CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) {
                Icon(
                    imageVector = RoutineIcons.Check,
                    contentDescription = "Concluído",
                    tint = if (LocalRoutineColors.current.isDark) Color(0xFF0A0D14) else Color.White,
                    modifier = Modifier.size(15.dp),
                )
            }
        }
    }
}

/** Semantic accent color for a schedule block kind. */
@Composable
fun blockKindAccent(kind: BlockKind): Color = blockColorSpec(kind).accent

/**
 * Tactile Schedule Card with a 4dp colored left category accent bar, soft category tint wash,
 * lock indicator, and direct circular completion checkbox.
 */
@Composable
fun TactileScheduleCard(
    block: TimeBlock,
    isCurrent: Boolean,
    projectLabel: String? = null,
    onClick: () -> Unit,
    onToggleDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val spec = blockColorSpec(block.kind)
    val isDone = block.status == BlockStatus.COMPLETED

    val cardBg = when {
        isDone -> cs.surfaceContainerLow
        isCurrent -> spec.wash
        else -> spec.wash.copy(alpha = if (ext.isDark) 0.55f else 0.72f)
    }
    val barColor = if (isDone) ext.success else spec.accent
    val titleColor = if (isDone) cs.onSurfaceVariant else cs.onSurface

    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .tactileCard(
                shape = RoundedCornerShape(RoutineRadius.ScheduleCard),
                backgroundColor = cardBg,
                elevation = if (isCurrent) 8.dp else 4.dp,
            )
            .clickable(onClick = onClick)
            .padding(start = 8.dp, end = 6.dp, top = 12.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // 4dp rounded category accent bar
        Box(
            modifier = Modifier
                .width(4.dp)
                .fillMaxHeight()
                .padding(vertical = 2.dp)
                .clip(CircleShape)
                .background(barColor),
        )

        Spacer(Modifier.width(12.dp))

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)}",
                    style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                    color = if (isCurrent && !isDone) spec.accent else cs.onSurfaceVariant,
                )
                Text(
                    text = projectLabel ?: block.kind.labelPt,
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = barColor,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (block.isLocked && block.kind != BlockKind.WORK && block.kind != BlockKind.SLEEP) {
                    Icon(
                        imageVector = RoutineIcons.lock(true),
                        contentDescription = "Horário travado",
                        tint = cs.tertiary,
                        modifier = Modifier.size(13.dp),
                    )
                }
            }

            Text(
                text = block.title,
                style = MaterialTheme.typography.bodyLarge.copy(
                    fontWeight = if (isCurrent && !isDone) FontWeight.SemiBold else FontWeight.Medium,
                    textDecoration = if (isDone) TextDecoration.LineThrough else TextDecoration.None,
                ),
                color = titleColor,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }

        if (block.kind != BlockKind.SLEEP) {
            TactileCheckbox(
                checked = isDone,
                accentColor = if (isDone) ext.success else spec.accent,
                onToggle = {
                    if (!isDone) onToggleDone()
                },
            )
        }
    }
}

/** Clean pill-segmented tab selector used in Planos, Semana (Grade|Lista), Quick-Add, and Ajustes. */
@Composable
fun SegmentedPillTabs(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    Row(
        modifier = modifier
            .neumorphicInset(CircleShape)
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        labels.forEachIndexed { idx, label ->
            val selected = idx == selectedIndex
            val bg by animateColorAsState(
                targetValue = if (selected) ext.pillActiveBg else Color.Transparent,
                animationSpec = ExpressiveSprings.fastEffects(),
                label = "seg_tab_bg_$idx",
            )
            val fg by animateColorAsState(
                targetValue = if (selected) ext.pillActiveFg else cs.onSurfaceVariant,
                animationSpec = ExpressiveSprings.fastEffects(),
                label = "seg_tab_fg_$idx",
            )
            val isCompact = labels.size >= 4
            Box(
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 36.dp)
                    .clip(CircleShape)
                    .background(bg, CircleShape)
                    .clickable { onSelect(idx) }
                    .padding(horizontal = if (isCompact) 6.dp else 12.dp, vertical = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    style = (if (isCompact) MaterialTheme.typography.labelMedium else MaterialTheme.typography.labelLarge).copy(
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    ),
                    color = fg,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** Compact circular icon button matching the airy bento header style. */
@Composable
fun TactileCircleIconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = MaterialTheme.colorScheme.onSurface,
    containerColor: Color? = null,
) {
    Box(
        modifier = modifier
            .size(40.dp)
            .tactileCard(
                shape = CircleShape,
                backgroundColor = containerColor,
                elevation = 4.dp,
            )
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
    }
}

/** Vertical timeline dot + connector line (retained for auxiliary views). */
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
                style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                color = cs.onSurfaceVariant,
            )
            Text(
                text = "${budget.remainingSafe} seguras",
                style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont).copy(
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
 * M3 Expressive Connected Button Group for P1..P5 project priority selection.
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
        horizontalArrangement = Arrangement.spacedBy(3.dp),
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
                targetValue = if (isSelected) ext.pillActiveBg else cs.surfaceContainerHighest,
                animationSpec = ExpressiveSprings.defaultEffects(),
                label = "prio_bg_$idx",
            )
            val fg by animateColorAsState(
                targetValue = if (isSelected) ext.pillActiveFg else cs.onSurfaceVariant,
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
                    .defaultMinSize(minHeight = 38.dp)
                    .clip(shape)
                    .background(bg, shape)
                    .clickable { onSelect(prio) }
                    .padding(vertical = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = prio.shortLabel,
                    style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont).copy(
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                        fontSize = 13.sp,
                    ),
                    color = fg,
                )
            }
        }
    }
}

/**
 * 3-state weekly frequency dots for flexible habits:
 * - Solid filled: completed this week
 * - Stroked ring: scheduled remaining this week
 * - Muted dot: unscheduled remaining toward target
 */
@Composable
fun HabitFrequencyDots(
    completedCount: Int,
    targetCount: Int,
    modifier: Modifier = Modifier,
    scheduledCount: Int = 0,
) {
    val cs = MaterialTheme.colorScheme
    val total = targetCount.coerceIn(1, 7)
    val done = completedCount.coerceIn(0, total)
    val scheduled = scheduledCount.coerceIn(0, (total - done).coerceAtLeast(0))

    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (i in 0 until total) {
            when {
                i < done -> {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(cs.secondary),
                    )
                }
                i < done + scheduled -> {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(cs.secondary.copy(alpha = 0.16f))
                            .border(1.5.dp, cs.secondary, CircleShape),
                    )
                }
                else -> {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(cs.surfaceContainerHighest),
                    )
                }
            }
        }
    }
}

/** Shared bottom sheet for inspecting and acting on any schedule block from Today or Week. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BlockDetailBottomSheet(
    block: TimeBlock,
    linkedTask: Task?,
    linkedProject: Project?,
    isGoogleReadOnly: Boolean = false,
    canEditOrDelete: Boolean = false,
    onDismiss: () -> Unit,
    onStartFocus: () -> Unit,
    onCompleteBlock: () -> Unit,
    onCompleteWholeTask: () -> Unit,
    onDelayTask: (Int) -> Unit,
    onToggleLock: () -> Unit,
    onEditFixedBlock: ((title: String, dateLocal: String, startHhmm: String, endHhmm: String) -> Unit)? = null,
    onDeleteFixedBlock: (() -> Unit)? = null,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val spec = blockColorSpec(block.kind)
    val isDone = block.status == BlockStatus.COMPLETED
    val isMultiChunkTask = block.kind == BlockKind.TASK &&
        linkedTask != null &&
        linkedTask.remainingMinutes > block.durationMinutes()
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var showEditDialog by remember(block.id) { mutableStateOf(false) }
    var showDeleteConfirm by remember(block.id) { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = cs.surfaceContainerHigh,
        contentColor = cs.onSurface,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 22.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // Category pill + status
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(spec.wash)
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                ) {
                    Text(
                        text = linkedProject?.name?.let { "${block.kind.labelPt} · $it" } ?: block.kind.labelPt,
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = spec.accent,
                    )
                }
                if (isDone) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(ext.successContainer)
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                    ) {
                        Text(
                            text = "Concluído",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = ext.onSuccessContainer,
                        )
                    }
                } else if (block.isLocked) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.tertiaryContainer)
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                    ) {
                        Text(
                            text = if (block.kind == BlockKind.CLASS) "Obrigatória" else "Horário fixo",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = cs.onTertiaryContainer,
                        )
                    }
                }
                if (isGoogleReadOnly) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.surfaceContainerHighest)
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                    ) {
                        Text(
                            text = "Somente leitura no Google",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = block.title,
                    style = MaterialTheme.typography.headlineSmall,
                    color = cs.onSurface,
                )
                val dateLabel = block.localDate()?.let { formatDatePt(it) }.orEmpty()
                Text(
                    text = "$dateLabel · ${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)} (${formatDurationMinutes(block.durationMinutes())})",
                    style = MaterialTheme.typography.bodySmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                )
                if (linkedTask != null && !isDone) {
                    Text(
                        text = "Restante na tarefa: ${formatDurationMinutes(linkedTask.remainingMinutes)} de ${formatDurationMinutes(linkedTask.estimatedMinutes)}",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        color = spec.accent,
                    )
                }
            }

            HorizontalDivider(color = ext.divider)

            // Primary actions
            if (!isDone && block.kind != BlockKind.SLEEP) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    ExpressiveActionButton(
                        onClick = {
                            onDismiss()
                            onStartFocus()
                        },
                        containerColor = ext.pillActiveBg,
                        contentColor = ext.pillActiveFg,
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(RoutineIcons.Focus, contentDescription = null, modifier = Modifier.size(18.dp))
                        Text("Iniciar foco", style = MaterialTheme.typography.labelLarge)
                    }
                    ExpressiveActionButton(
                        onClick = {
                            onDismiss()
                            onCompleteBlock()
                        },
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(RoutineIcons.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                        Text(
                            text = if (isMultiChunkTask) "Concluir bloco" else "Concluir",
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
            }

            // Secondary action list
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (!isDone && isMultiChunkTask) {
                    val remainingMins = linkedTask.remainingMinutes
                    SheetActionRow(
                        icon = RoutineIcons.Check,
                        label = "Concluir tarefa inteira",
                        subtitle = "Encerra os ${formatDurationMinutes(remainingMins)} restantes",
                        tint = ext.success,
                        onClick = {
                            onDismiss()
                            onCompleteWholeTask()
                        },
                    )
                }

                if (!isDone && block.kind == BlockKind.TASK && block.refId != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        SheetActionRow(
                            icon = RoutineIcons.Clock,
                            label = "Adiar +30 min",
                            tint = cs.tertiary,
                            onClick = {
                                onDismiss()
                                onDelayTask(30)
                            },
                            modifier = Modifier.weight(1f),
                        )
                        SheetActionRow(
                            icon = RoutineIcons.Clock,
                            label = "Adiar +1h",
                            tint = cs.tertiary,
                            onClick = {
                                onDismiss()
                                onDelayTask(60)
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }

                if (block.kind == BlockKind.CLASS || block.kind == BlockKind.TASK || block.kind == BlockKind.PERSONAL) {
                    SheetActionRow(
                        icon = RoutineIcons.lock(!block.isLocked),
                        label = if (block.isLocked) "Destravar horário" else "Travar horário fixo",
                        subtitle = if (block.isLocked) "Permite ao agendador mover se necessário" else "Impede reagendamento automático",
                        tint = cs.tertiary,
                        onClick = {
                            onDismiss()
                            onToggleLock()
                        },
                    )
                }

                if (canEditOrDelete && onEditFixedBlock != null) {
                    SheetActionRow(
                        icon = RoutineIcons.Edit,
                        label = "Editar compromisso",
                        subtitle = "Altera título, data ou horário (sincroniza com Google Agenda)",
                        tint = cs.primary,
                        onClick = { showEditDialog = true },
                    )
                }

                if (canEditOrDelete && onDeleteFixedBlock != null) {
                    SheetActionRow(
                        icon = RoutineIcons.Trash,
                        label = "Excluir compromisso",
                        subtitle = "Remove da agenda local e do Google Agenda se sincronizado",
                        tint = cs.error,
                        onClick = { showDeleteConfirm = true },
                    )
                }
            }
        }
    }

    if (showEditDialog && onEditFixedBlock != null) {
        var title by remember(block.id) { mutableStateOf(block.title) }
        var dateLocal by remember(block.id) { mutableStateOf(block.localDate()?.toString().orEmpty()) }
        var startHhmm by remember(block.id) { mutableStateOf(formatLocalTime(block.startAt)) }
        var endHhmm by remember(block.id) { mutableStateOf(formatLocalTime(block.endAt)) }
        AlertDialog(
            onDismissRequest = { showEditDialog = false },
            title = { Text("Editar compromisso") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = title,
                        onValueChange = { title = it },
                        label = { Text("Título") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = dateLocal,
                        onValueChange = { dateLocal = it },
                        label = { Text("Data (AAAA-MM-DD)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = startHhmm,
                            onValueChange = { startHhmm = it },
                            label = { Text("Início (HH:MM)") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedTextField(
                            value = endHhmm,
                            onValueChange = { endHhmm = it },
                            label = { Text("Fim (HH:MM)") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(
                    enabled = title.isNotBlank() && dateLocal.isNotBlank() && startHhmm.isNotBlank() && endHhmm.isNotBlank(),
                    onClick = {
                        showEditDialog = false
                        onDismiss()
                        onEditFixedBlock(title.trim(), dateLocal.trim(), startHhmm.trim(), endHhmm.trim())
                    },
                ) {
                    Text("Salvar")
                }
            },
            dismissButton = {
                TextButton(onClick = { showEditDialog = false }) {
                    Text("Cancelar")
                }
            },
        )
    }

    if (showDeleteConfirm && onDeleteFixedBlock != null) {
        AlertDialog(
            onDismissRequest = { showDeleteConfirm = false },
            title = { Text("Excluir compromisso?") },
            text = {
                Text("Tem certeza que deseja excluir \"${block.title}\"? Se estiver vinculado ao Google Agenda, também será removido lá.")
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDeleteConfirm = false
                        onDismiss()
                        onDeleteFixedBlock()
                    },
                ) {
                    Text("Excluir", color = cs.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeleteConfirm = false }) {
                    Text("Cancelar")
                }
            },
        )
    }
}

@Composable
private fun SheetActionRow(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
) {
    val cs = MaterialTheme.colorScheme
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(RoutineRadius.LG))
            .background(cs.surfaceContainer)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(19.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.titleSmall, color = cs.onSurface)
            if (!subtitle.isNullOrBlank()) {
                Text(subtitle, style = MaterialTheme.typography.bodySmall, color = cs.onSurfaceVariant)
            }
        }
    }
}
