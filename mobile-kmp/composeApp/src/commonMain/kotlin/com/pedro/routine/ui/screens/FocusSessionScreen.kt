package com.pedro.routine.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.Project
import com.pedro.routine.model.Task
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.computeFocusSnapshot
import com.pedro.routine.model.formatClockSeconds
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.initialFocusDurationSeconds
import com.pedro.routine.model.nowInstant
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.atmosphericBackground
import com.pedro.routine.ui.theme.blockColorSpec
import com.pedro.routine.ui.theme.floatingDockSurface
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono
import kotlinx.coroutines.delay
import kotlinx.datetime.Clock
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * Full-screen immersive Focus Session mode with a 60-tick Canvas countdown dial,
 * wall-clock anchored timing (drift-free across backgrounding), pointer isolation,
 * scrollable center viewport for compact screens, and real progress logging.
 */
@Composable
fun FocusSessionScreen(
    block: TimeBlock,
    linkedTask: Task?,
    linkedProject: Project?,
    platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
    onClose: () -> Unit,
    onSavePartialProgress: (taskId: String, elapsedMinutes: Int) -> Unit,
    onCompleteSession: (block: TimeBlock, elapsedMinutes: Int, completeWholeTask: Boolean?) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val spec = blockColorSpec(block.kind)

    val plannedSeconds = remember(block.id) { initialFocusDurationSeconds(block, nowInstant()) }
    var extraSeconds by remember(block.id) { mutableLongStateOf(0L) }
    var accumulatedElapsedSeconds by remember(block.id) { mutableLongStateOf(0L) }
    var runningSinceEpochMs by remember(block.id) {
        mutableStateOf<Long?>(Clock.System.now().toEpochMilliseconds())
    }
    var nowEpochMs by remember(block.id) {
        mutableLongStateOf(Clock.System.now().toEpochMilliseconds())
    }

    var showCompleteChoice by remember(block.id) { mutableStateOf(false) }
    var showExitConfirm by remember(block.id) { mutableStateOf(false) }

    val isRunning = runningSinceEpochMs != null

    LaunchedEffect(isRunning) {
        while (isRunning) {
            nowEpochMs = Clock.System.now().toEpochMilliseconds()
            delay(500L)
        }
    }

    val snapshot = computeFocusSnapshot(
        plannedSeconds = plannedSeconds,
        extraSeconds = extraSeconds,
        accumulatedElapsedSeconds = accumulatedElapsedSeconds,
        runningSinceEpochMs = runningSinceEpochMs,
        nowEpochMs = nowEpochMs,
    )

    fun freshElapsedSeconds(): Long {
        val now = Clock.System.now().toEpochMilliseconds()
        return computeFocusSnapshot(
            plannedSeconds = plannedSeconds,
            extraSeconds = extraSeconds,
            accumulatedElapsedSeconds = accumulatedElapsedSeconds,
            runningSinceEpochMs = runningSinceEpochMs,
            nowEpochMs = now,
        ).elapsedSeconds
    }

    fun pauseTimer(): Long {
        val now = Clock.System.now().toEpochMilliseconds()
        val started = runningSinceEpochMs
        if (started != null) {
            val delta = ((now - started) / 1000L).coerceAtLeast(0L)
            accumulatedElapsedSeconds += delta
            runningSinceEpochMs = null
        }
        nowEpochMs = now
        return accumulatedElapsedSeconds
    }

    fun resumeTimer() {
        if (runningSinceEpochMs != null) return
        val now = Clock.System.now().toEpochMilliseconds()
        runningSinceEpochMs = now
        nowEpochMs = now
    }

    fun handleCloseRequest() {
        val taskId = block.refId
        val freshElapsed = freshElapsedSeconds()
        if (block.kind == BlockKind.TASK && taskId != null && freshElapsed >= 60L) {
            pauseTimer()
            showCompleteChoice = false
            showExitConfirm = true
        } else {
            onClose()
        }
    }

    platformBackHandler(true) {
        handleCloseRequest()
    }

    val elapsedMinutes = (snapshot.elapsedSeconds / 60L).toInt().coerceAtLeast(1)
    val washTint = spec.accent.copy(alpha = if (ext.isDark) 0.32f else 0.20f)
    val arcColor = if (snapshot.isOvertime) cs.tertiary else spec.accent

    Box(
        modifier = Modifier
            .fillMaxSize()
            .atmosphericBackground(tintOverride = washTint),
    ) {
        // Consume any unhandled taps/drags so gestures never bleed through to the screen behind
        Box(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(Unit) {
                    awaitPointerEventScope {
                        while (true) {
                            awaitPointerEvent().changes.forEach { it.consume() }
                        }
                    }
                },
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 22.dp, vertical = 16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // Top Bar (pinned)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(spec.wash)
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(if (isRunning) arcColor else cs.outline),
                    )
                    Text(
                        text = "Foco · ${block.kind.labelPt}",
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                        color = spec.onWash,
                    )
                }

                TactileCircleIconButton(
                    icon = RoutineIcons.Close,
                    contentDescription = "Fechar modo foco",
                    onClick = { handleCloseRequest() },
                )
            }

            // Scrollable center viewport so compact phones & scaled fonts never clip controls
            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(vertical = 12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                // 256dp 60-Tick Circular Countdown Dial
                Box(
                    modifier = Modifier.size(256.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    val tickMuted = cs.outline.copy(alpha = if (ext.isDark) 0.35f else 0.28f)
                    val trackBg = cs.surfaceContainerHighest.copy(alpha = if (ext.isDark) 0.65f else 0.8f)

                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val center = Offset(size.width / 2f, size.height / 2f)
                        val outerRadius = size.minDimension / 2f - 4.dp.toPx()

                        val activeTicks = (snapshot.progressFraction * 60f).toInt().coerceIn(0, 60)
                        for (i in 0 until 60) {
                            val angleRad = ((i * 6.0) - 90.0) * PI / 180.0
                            val isMajor = i % 5 == 0
                            val tickLen = if (isMajor) 10.dp.toPx() else 5.5.dp.toPx()
                            val startR = outerRadius - tickLen
                            val start = Offset(
                                x = center.x + cos(angleRad).toFloat() * startR,
                                y = center.y + sin(angleRad).toFloat() * startR,
                            )
                            val end = Offset(
                                x = center.x + cos(angleRad).toFloat() * outerRadius,
                                y = center.y + sin(angleRad).toFloat() * outerRadius,
                            )
                            drawLine(
                                color = if (i < activeTicks) arcColor.copy(alpha = if (isMajor) 0.95f else 0.65f) else tickMuted,
                                start = start,
                                end = end,
                                strokeWidth = if (isMajor) 2.2.dp.toPx() else 1.3.dp.toPx(),
                                cap = StrokeCap.Round,
                            )
                        }

                        val arcInset = 22.dp.toPx()
                        val arcSize = Size(size.width - arcInset * 2f, size.height - arcInset * 2f)
                        val strokeWidth = 10.dp.toPx()
                        drawArc(
                            color = trackBg,
                            startAngle = 0f,
                            sweepAngle = 360f,
                            useCenter = false,
                            topLeft = Offset(arcInset, arcInset),
                            size = arcSize,
                            style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                        )
                        if (snapshot.progressFraction > 0.005f) {
                            drawArc(
                                color = arcColor,
                                startAngle = -90f,
                                sweepAngle = 360f * snapshot.progressFraction,
                                useCenter = false,
                                topLeft = Offset(arcInset, arcInset),
                                size = arcSize,
                                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                            )
                        }
                    }

                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = snapshot.primaryClockText,
                            style = MaterialTheme.typography.displaySmall.tabularMono(ext.monoFont).copy(
                                fontSize = if (snapshot.primaryClockText.length > 6) 32.sp else 38.sp,
                                fontWeight = FontWeight.Bold,
                            ),
                            color = if (snapshot.isOvertime) cs.tertiary else cs.onSurface,
                        )
                        Text(
                            text = when {
                                snapshot.isOvertime -> "Tempo extra"
                                isRunning -> "Em foco"
                                else -> "Pausado"
                            },
                            style = MaterialTheme.typography.labelLarge,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }

                Spacer(Modifier.height(20.dp))

                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                ) {
                    Text(
                        text = block.title,
                        style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold),
                        color = cs.onSurface,
                        textAlign = TextAlign.Center,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val meta = listOfNotNull(
                        linkedProject?.name,
                        "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)}",
                    ).joinToString(" · ")
                    Text(
                        text = meta,
                        style = MaterialTheme.typography.bodySmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                    )
                }

                Spacer(Modifier.height(18.dp))

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    FocusStatTile(
                        label = "Decorrido",
                        value = formatClockSeconds(snapshot.elapsedSeconds),
                        modifier = Modifier.weight(1f),
                    )
                    FocusStatTile(
                        label = "Meta da sessão",
                        value = formatClockSeconds(snapshot.targetSeconds),
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            // Inline multi-chunk completion confirmation (pinned above controls)
            AnimatedVisibility(
                visible = showCompleteChoice && linkedTask != null,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                linkedTask?.let { task ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 12.dp)
                            .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = "Restam ${formatDurationMinutes(task.remainingMinutes)} nesta tarefa",
                            style = MaterialTheme.typography.titleSmall,
                            color = cs.onSurface,
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            ExpressiveActionButton(
                                onClick = {
                                    val freshMins = (pauseTimer() / 60L).toInt().coerceAtLeast(1)
                                    showCompleteChoice = false
                                    onCompleteSession(block, freshMins, false)
                                },
                                containerColor = cs.surfaceContainerHighest,
                                contentColor = cs.onSurface,
                                modifier = Modifier.weight(1f),
                            ) {
                                Text("Registrar ${elapsedMinutes}m", style = MaterialTheme.typography.labelLarge)
                            }
                            ExpressiveActionButton(
                                onClick = {
                                    val freshMins = (pauseTimer() / 60L).toInt().coerceAtLeast(1)
                                    showCompleteChoice = false
                                    onCompleteSession(block, freshMins, true)
                                },
                                containerColor = cs.primary,
                                contentColor = cs.onPrimary,
                                modifier = Modifier.weight(1f),
                            ) {
                                Text("Tarefa inteira", style = MaterialTheme.typography.labelLarge)
                            }
                        }
                    }
                }
            }

            // Inline partial-progress save confirmation on close (pinned above controls)
            AnimatedVisibility(
                visible = showExitConfirm,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 12.dp)
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "Salvar ${elapsedMinutes}min de progresso antes de sair?",
                        style = MaterialTheme.typography.titleSmall,
                        color = cs.onSurface,
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        TextButton(onClick = onClose) {
                            Text("Descartar", color = cs.onSurfaceVariant)
                        }
                        ExpressiveActionButton(
                            onClick = {
                                val taskId = block.refId
                                val freshMins = (pauseTimer() / 60L).toInt().coerceAtLeast(1)
                                if (taskId != null) {
                                    onSavePartialProgress(taskId, freshMins)
                                }
                                onClose()
                            },
                            containerColor = cs.primary,
                            contentColor = cs.onPrimary,
                        ) {
                            Text("Salvar progresso", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
            }

            // Tactile Glass Control Pill (+15m | Play/Pause | Concluir) — pinned at bottom
            Row(
                modifier = Modifier
                    .floatingDockSurface(CircleShape)
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(18.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(52.dp)
                        .clip(CircleShape)
                        .background(cs.surfaceContainerHighest)
                        .clickable { extraSeconds += 900L },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "+15m",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont).copy(
                            fontWeight = FontWeight.Bold,
                        ),
                        color = cs.onSurface,
                    )
                }

                Box(
                    modifier = Modifier
                        .size(68.dp)
                        .clip(CircleShape)
                        .background(ext.pillActiveBg)
                        .clickable {
                            showCompleteChoice = false
                            showExitConfirm = false
                            if (isRunning) pauseTimer() else resumeTimer()
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (isRunning) RoutineIcons.Pause else RoutineIcons.Play,
                        contentDescription = if (isRunning) "Pausar" else "Retomar",
                        tint = ext.pillActiveFg,
                        modifier = Modifier.size(28.dp),
                    )
                }

                Box(
                    modifier = Modifier
                        .size(52.dp)
                        .clip(CircleShape)
                        .background(ext.successContainer)
                        .clickable {
                            val freshSec = pauseTimer()
                            val freshMins = (freshSec / 60L).toInt().coerceAtLeast(1)
                            showExitConfirm = false
                            val isMultiChunk = block.kind == BlockKind.TASK &&
                                linkedTask != null &&
                                linkedTask.remainingMinutes > freshMins
                            if (isMultiChunk) {
                                showCompleteChoice = true
                            } else {
                                onCompleteSession(block, freshMins, null)
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = RoutineIcons.Check,
                        contentDescription = "Concluir sessão",
                        tint = ext.onSuccessContainer,
                        modifier = Modifier.size(24.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun FocusStatTile(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    Column(
        modifier = modifier
            .tactileCard(RoundedCornerShape(RoutineRadius.ScheduleCard), elevation = 4.dp)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = cs.onSurfaceVariant,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.titleMedium.tabularMono(ext.monoFont).copy(
                fontWeight = FontWeight.Bold,
            ),
            color = cs.onSurface,
        )
    }
}
