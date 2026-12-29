package com.pedro.routine.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.PreviousSetHint
import com.pedro.routine.model.WorkoutBlockAction
import com.pedro.routine.model.WorkoutBlockStatus
import com.pedro.routine.model.WorkoutFinishSummary
import com.pedro.routine.model.WorkoutSessionBlockDetail
import com.pedro.routine.model.WorkoutSessionDetail
import com.pedro.routine.model.WorkoutSessionExerciseDetail
import com.pedro.routine.model.blockCompletedSetCount
import com.pedro.routine.model.canCompleteBlock
import com.pedro.routine.model.computeRestRemainingSeconds
import com.pedro.routine.model.extractLeadingRepsInt
import com.pedro.routine.model.formatClockSeconds
import com.pedro.routine.model.formatWeightKg
import com.pedro.routine.model.isPartialWeightedBlock
import com.pedro.routine.model.labelPt
import com.pedro.routine.model.parseDecimalWeight
import com.pedro.routine.model.parseInstantOrNull
import com.pedro.routine.model.selectActiveBlockIndex
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.TactileCheckbox
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.atmosphericBackground
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono
import kotlinx.coroutines.delay
import kotlinx.datetime.Clock
import kotlin.math.roundToInt

private enum class WorkoutOverlaySheet {
    NONE,
    REST_PRESETS,
    WORKOUT_MAP,
    SKIP_CONFIRM,
    PARTIAL_BLOCK_CONFIRM,
    FINISH_CONFIRM,
    DISCARD_CONFIRM,
}

@Composable
fun WorkoutSessionScreen(
    session: WorkoutSessionDetail?,
    finishSummary: WorkoutFinishSummary?,
    platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
    onMinimize: () -> Unit,
    onUpsertSet: (exerciseId: String, setNumber: Int, weightKg: Double?, reps: Int?, note: String, completed: Boolean) -> Unit,
    onDeleteSet: (setId: String) -> Unit,
    onBlockAction: (blockId: String, action: WorkoutBlockAction, skipReason: String?) -> Unit,
    onFinishSession: (abandon: Boolean, notes: String) -> Unit,
    onDismissFinishSummary: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val uriHandler = LocalUriHandler.current

    // If finish summary is visible, render celebratory/honest finish modal overlay
    if (finishSummary != null) {
        platformBackHandler(true) { onDismissFinishSummary() }
        WorkoutFinishSummaryOverlay(
            summary = finishSummary,
            onDismiss = onDismissFinishSummary,
        )
        return
    }

    if (session == null) return

    val blocks = session.blocks
    var focusedBlockId by remember(session.session.id) {
        mutableStateOf(blocks.getOrNull(selectActiveBlockIndex(blocks))?.block?.id)
    }

    // Keep focused block valid when queue order / statuses change
    val currentBlockIndex = remember(blocks, focusedBlockId) {
        val byId = blocks.indexOfFirst { it.block.id == focusedBlockId }
        if (byId >= 0) byId else selectActiveBlockIndex(blocks)
    }
    val currentBlock = blocks.getOrNull(currentBlockIndex)

    var activeSheet by remember(session.session.id) { mutableStateOf(WorkoutOverlaySheet.NONE) }
    var inlineHint by remember(session.session.id, focusedBlockId) { mutableStateOf<String?>(null) }
    var restDurationSec by remember { mutableIntStateOf(90) }
    var autoStartRestOnCheck by remember { mutableStateOf(true) }
    var restEndsAtEpochMs by remember(session.session.id) { mutableStateOf<Long?>(null) }
    var nowEpochMs by remember { mutableLongStateOf(Clock.System.now().toEpochMilliseconds()) }

    val startedEpochMs = remember(session.session.startedAt) {
        parseInstantOrNull(session.session.startedAt)?.toEpochMilliseconds()
            ?: Clock.System.now().toEpochMilliseconds()
    }

    LaunchedEffect(session.session.id) {
        while (true) {
            nowEpochMs = Clock.System.now().toEpochMilliseconds()
            delay(500L)
        }
    }

    val elapsedSeconds = ((nowEpochMs - startedEpochMs) / 1000L).coerceAtLeast(0L)
    val restRemainingSeconds = computeRestRemainingSeconds(restEndsAtEpochMs, nowEpochMs)
    LaunchedEffect(restEndsAtEpochMs, restRemainingSeconds) {
        if (restEndsAtEpochMs != null && restRemainingSeconds == 0L) {
            restEndsAtEpochMs = null
        }
    }

    fun startRestCountdown() {
        val now = Clock.System.now().toEpochMilliseconds()
        nowEpochMs = now
        restEndsAtEpochMs = now + restDurationSec * 1000L
    }

    fun jumpToNextPendingAfter(excludeBlockId: String) {
        val next = blocks.firstOrNull {
            it.block.id != excludeBlockId && it.block.status == WorkoutBlockStatus.PENDING
        }
        if (next != null) {
            focusedBlockId = next.block.id
        }
    }

    val pendingBlocks = remember(blocks) { blocks.filter { it.block.status == WorkoutBlockStatus.PENDING } }
    val completedBlocksCount = remember(blocks) { blocks.count { it.block.status == WorkoutBlockStatus.COMPLETED } }
    val isLastPendingBlock = currentBlock != null &&
        pendingBlocks.size == 1 &&
        pendingBlocks.first().block.id == currentBlock.block.id

    // Intercept system back: close inner sheets first, else minimize (never discard!)
    platformBackHandler(true) {
        if (activeSheet != WorkoutOverlaySheet.NONE) {
            activeSheet = WorkoutOverlaySheet.NONE
        } else {
            onMinimize()
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .atmosphericBackground()
            .pointerInput(Unit) {}
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 16.dp, vertical = 10.dp),
        ) {
            // 1. Top bar: Minimize | Title + Elapsed | Rest Timer | Map X/Y
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                TactileCircleIconButton(
                    icon = RoutineIcons.MinimizeDown,
                    contentDescription = "Minimizar treino",
                    onClick = onMinimize,
                )

                Column(modifier = Modifier.weight(1f)) {
                    val codeLabel = session.session.workoutCode?.let { "Treino $it" } ?: "Treino"
                    Text(
                        text = codeLabel,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = formatClockSeconds(elapsedSeconds),
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }

                // Rest timer pill
                val restActive = restRemainingSeconds > 0L
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoutineRadius.Full))
                        .background(
                            if (restActive) cs.primaryContainer else cs.surfaceContainerHigh,
                        )
                        .clickable { activeSheet = WorkoutOverlaySheet.REST_PRESETS }
                        .padding(horizontal = 11.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = RoutineIcons.DeferClock,
                        contentDescription = "Cronômetro de descanso",
                        tint = if (restActive) cs.onPrimaryContainer else cs.onSurfaceVariant,
                        modifier = Modifier.size(15.dp),
                    )
                    Text(
                        text = if (restActive) {
                            formatClockSeconds(restRemainingSeconds)
                        } else {
                            "${restDurationSec}s"
                        },
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        fontWeight = FontWeight.SemiBold,
                        color = if (restActive) cs.onPrimaryContainer else cs.onSurface,
                    )
                }

                // Workout Map pill
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoutineRadius.Full))
                        .background(cs.surfaceContainerHigh)
                        .clickable { activeSheet = WorkoutOverlaySheet.WORKOUT_MAP }
                        .padding(horizontal = 11.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = "Mapa $completedBlocksCount/${blocks.size}",
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        fontWeight = FontWeight.SemiBold,
                        color = cs.onSurface,
                    )
                }
            }

            Spacer(Modifier.height(10.dp))

            // 2. Segmented Block Progress Strip
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                blocks.forEachIndexed { idx, bd ->
                    val isFocused = idx == currentBlockIndex
                    val pillColor = when {
                        bd.block.status == WorkoutBlockStatus.COMPLETED -> ext.success
                        bd.block.status == WorkoutBlockStatus.SKIPPED -> cs.tertiary
                        isFocused -> cs.primary
                        else -> cs.surfaceContainerHighest
                    }
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(if (isFocused) 9.dp else 6.dp)
                            .clip(RoundedCornerShape(RoutineRadius.Full))
                            .background(pillColor)
                            .clickable {
                                focusedBlockId = bd.block.id
                                inlineHint = null
                            },
                    )
                }
            }

            Spacer(Modifier.height(6.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Bloco ${currentBlockIndex + 1} de ${blocks.size} · ${session.session.title}",
                    style = MaterialTheme.typography.labelMedium,
                    color = cs.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                if (pendingBlocks.isEmpty()) {
                    TextButton(
                        onClick = { onFinishSession(false, "") },
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
                    ) {
                        Text("Finalizar", color = ext.success, fontWeight = FontWeight.Bold)
                    }
                }
            }

            Spacer(Modifier.height(8.dp))

            // 3. Active Block Card (Scrollable center viewport)
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
            ) {
                if (currentBlock != null) {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        ActiveBlockCard(
                            blockDetail = currentBlock,
                            onOpenVideo = { url ->
                                val trimmed = url.trim()
                                if (trimmed.startsWith("https://") || trimmed.startsWith("http://")) {
                                    runCatching { uriHandler.openUri(trimmed) }
                                }
                            },
                            onUpsertSet = { exId, setNum, weight, reps, note, done ->
                                inlineHint = null
                                onUpsertSet(exId, setNum, weight, reps, note, done)
                                if (done && autoStartRestOnCheck) {
                                    startRestCountdown()
                                }
                            },
                            onInvalidInput = { msg -> inlineHint = msg },
                            onDeleteSet = onDeleteSet,
                        )

                        inlineHint?.let { hint ->
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(RoutineRadius.MD))
                                    .background(cs.tertiaryContainer)
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                            ) {
                                Text(
                                    text = hint,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = cs.onTertiaryContainer,
                                )
                            }
                        }

                        Spacer(Modifier.height(12.dp))
                    }
                }
            }

            Spacer(Modifier.height(8.dp))

            // 4. Bottom Anti-Skip Action Bar
            if (currentBlock != null) {
                val blockDone = currentBlock.block.status == WorkoutBlockStatus.COMPLETED
                val blockSkipped = currentBlock.block.status == WorkoutBlockStatus.SKIPPED
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (!blockDone && !blockSkipped) {
                        // Fazer depois (defer)
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainerHigh)
                                .clickable {
                                    inlineHint = null
                                    onBlockAction(currentBlock.block.id, WorkoutBlockAction.DEFER, null)
                                    jumpToNextPendingAfter(currentBlock.block.id)
                                }
                                .padding(horizontal = 12.dp, vertical = 13.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "Depois",
                                style = MaterialTheme.typography.labelLarge,
                                color = cs.onSurface,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }

                        // Pular (conscious confirmation)
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainerHigh)
                                .clickable {
                                    inlineHint = null
                                    activeSheet = WorkoutOverlaySheet.SKIP_CONFIRM
                                }
                                .padding(horizontal = 12.dp, vertical = 13.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "Pular",
                                style = MaterialTheme.typography.labelLarge,
                                color = cs.tertiary,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    } else if (blockSkipped) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainerHigh)
                                .clickable {
                                    onBlockAction(currentBlock.block.id, WorkoutBlockAction.REOPEN, null)
                                }
                                .padding(horizontal = 14.dp, vertical = 13.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "Reabrir bloco",
                                style = MaterialTheme.typography.labelLarge,
                                color = cs.primary,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }

                    // Primary CTA: Próximo bloco / Finalizar Treino
                    val canAdvance = blockDone || canCompleteBlock(currentBlock)
                    ExpressiveActionButton(
                        onClick = {
                            if (blockDone || blockSkipped) {
                                if (pendingBlocks.isEmpty()) {
                                    onFinishSession(false, "")
                                } else {
                                    focusedBlockId = pendingBlocks.first().block.id
                                }
                                return@ExpressiveActionButton
                            }
                            if (!canCompleteBlock(currentBlock)) {
                                inlineHint = "Marque ao menos 1 série, ou escolha Depois / Pular."
                                return@ExpressiveActionButton
                            }
                            if (isPartialWeightedBlock(currentBlock)) {
                                activeSheet = WorkoutOverlaySheet.PARTIAL_BLOCK_CONFIRM
                                return@ExpressiveActionButton
                            }
                            if (isLastPendingBlock) {
                                // finishWorkoutSession atomically auto-completes any pending block with >= 1 set
                                onFinishSession(false, "")
                            } else {
                                onBlockAction(currentBlock.block.id, WorkoutBlockAction.COMPLETE, null)
                                jumpToNextPendingAfter(currentBlock.block.id)
                            }
                        },
                        modifier = Modifier.weight(1f),
                        containerColor = if (canAdvance || blockSkipped) cs.primary else cs.surfaceContainerHighest,
                        contentColor = if (canAdvance || blockSkipped) cs.onPrimary else cs.onSurfaceVariant,
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 13.dp),
                    ) {
                        val ctaLabel = when {
                            pendingBlocks.isEmpty() -> "Finalizar Treino"
                            isLastPendingBlock && !blockDone && !blockSkipped -> "Concluir e Finalizar"
                            blockDone || blockSkipped -> "Ir para pendente →"
                            else -> "Próximo bloco →"
                        }
                        Text(
                            text = ctaLabel,
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                        )
                    }
                }
            }
        }

        // Modal Sheets Overlay
        if (activeSheet != WorkoutOverlaySheet.NONE && currentBlock != null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(cs.scrim.copy(alpha = 0.55f))
                    .clickable { activeSheet = WorkoutOverlaySheet.NONE },
                contentAlignment = Alignment.BottomCenter,
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = false) {}
                        .padding(14.dp)
                        .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL))
                        .padding(18.dp),
                ) {
                    when (activeSheet) {
                        WorkoutOverlaySheet.REST_PRESETS -> RestPresetsSheetContent(
                            currentSec = restDurationSec,
                            remainingSec = restRemainingSeconds,
                            autoStart = autoStartRestOnCheck,
                            onSelectPreset = { sec ->
                                restDurationSec = sec
                                startRestCountdown()
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onToggleAutoStart = { autoStartRestOnCheck = it },
                            onStopTimer = {
                                restEndsAtEpochMs = null
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onClose = { activeSheet = WorkoutOverlaySheet.NONE },
                        )

                        WorkoutOverlaySheet.SKIP_CONFIRM -> SkipConfirmSheetContent(
                            remainingBlocksCount = pendingBlocks.size,
                            onDeferInstead = {
                                onBlockAction(currentBlock.block.id, WorkoutBlockAction.DEFER, null)
                                jumpToNextPendingAfter(currentBlock.block.id)
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onConfirmSkip = { reason ->
                                onBlockAction(currentBlock.block.id, WorkoutBlockAction.SKIP, reason)
                                jumpToNextPendingAfter(currentBlock.block.id)
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onCancel = { activeSheet = WorkoutOverlaySheet.NONE },
                        )

                        WorkoutOverlaySheet.PARTIAL_BLOCK_CONFIRM -> {
                            val checkedCount = blockCompletedSetCount(currentBlock)
                            val totalPrescribed = currentBlock.exercises
                                .filter { it.exercise.isWeighted }
                                .sumOf { (it.exercise.targetSets ?: 1).coerceAtLeast(1) }
                            PartialBlockConfirmSheetContent(
                                checkedCount = checkedCount,
                                prescribedCount = totalPrescribed,
                                onContinueSets = { activeSheet = WorkoutOverlaySheet.NONE },
                                onClosePartialBlock = {
                                    activeSheet = WorkoutOverlaySheet.NONE
                                    if (isLastPendingBlock) {
                                        onFinishSession(false, "")
                                    } else {
                                        onBlockAction(currentBlock.block.id, WorkoutBlockAction.COMPLETE, null)
                                        jumpToNextPendingAfter(currentBlock.block.id)
                                    }
                                },
                            )
                        }

                        WorkoutOverlaySheet.WORKOUT_MAP -> WorkoutMapSheetContent(
                            blocks = blocks,
                            focusedBlockId = currentBlock.block.id,
                            onSelectBlock = { bid ->
                                focusedBlockId = bid
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onReopenBlock = { bid ->
                                onBlockAction(bid, WorkoutBlockAction.REOPEN, null)
                                focusedBlockId = bid
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onRequestFinish = {
                                if (pendingBlocks.isEmpty()) {
                                    activeSheet = WorkoutOverlaySheet.NONE
                                    onFinishSession(false, "")
                                } else {
                                    activeSheet = WorkoutOverlaySheet.FINISH_CONFIRM
                                }
                            },
                            onRequestDiscard = { activeSheet = WorkoutOverlaySheet.DISCARD_CONFIRM },
                            onClose = { activeSheet = WorkoutOverlaySheet.NONE },
                        )

                        WorkoutOverlaySheet.FINISH_CONFIRM -> FinishPartialConfirmSheetContent(
                            pendingBlocks = pendingBlocks,
                            completedCount = completedBlocksCount,
                            totalCount = blocks.size,
                            onDoRemaining = {
                                pendingBlocks.firstOrNull()?.let { focusedBlockId = it.block.id }
                                activeSheet = WorkoutOverlaySheet.NONE
                            },
                            onFinishPartial = {
                                activeSheet = WorkoutOverlaySheet.NONE
                                onFinishSession(false, "")
                            },
                        )

                        WorkoutOverlaySheet.DISCARD_CONFIRM -> DiscardSessionConfirmContent(
                            onCancel = { activeSheet = WorkoutOverlaySheet.WORKOUT_MAP },
                            onConfirmDiscard = {
                                activeSheet = WorkoutOverlaySheet.NONE
                                onFinishSession(true, "Descartado pelo usuário")
                            },
                        )

                        WorkoutOverlaySheet.NONE -> {}
                    }
                }
            }
        }
    }
}

@Composable
private fun ActiveBlockCard(
    blockDetail: WorkoutSessionBlockDetail,
    onOpenVideo: (String) -> Unit,
    onUpsertSet: (exerciseId: String, setNumber: Int, weightKg: Double?, reps: Int?, note: String, completed: Boolean) -> Unit,
    onInvalidInput: (String) -> Unit,
    onDeleteSet: (String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val methodBadge = blockDetail.block.methodLabel.ifBlank { blockDetail.block.method.labelPt() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // Method badge + block status pill
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(RoutineRadius.Full))
                    .background(cs.primaryContainer)
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = methodBadge,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.Bold,
                    color = cs.onPrimaryContainer,
                )
            }

            when (blockDetail.block.status) {
                WorkoutBlockStatus.COMPLETED -> Text(
                    text = "Concluído ✓",
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.Bold,
                    color = ext.success,
                )

                WorkoutBlockStatus.SKIPPED -> Text(
                    text = "Pulado",
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.Bold,
                    color = cs.tertiary,
                )

                WorkoutBlockStatus.PENDING -> Text(
                    text = "Bloco ${blockDetail.block.blockNumber.toString().padStart(2, '0')}",
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                )
            }
        }

        blockDetail.exercises.forEachIndexed { exIdx, exDetail ->
            if (exIdx > 0) {
                HorizontalDivider(color = ext.divider)
            }
            ExerciseSetLoggerSection(
                indexInBlock = if (blockDetail.exercises.size > 1) exIdx + 1 else null,
                exDetail = exDetail,
                onOpenVideo = onOpenVideo,
                onUpsertSet = onUpsertSet,
                onInvalidInput = onInvalidInput,
                onDeleteSet = onDeleteSet,
            )
        }
    }
}

@Composable
private fun ExerciseSetLoggerSection(
    indexInBlock: Int?,
    exDetail: WorkoutSessionExerciseDetail,
    onOpenVideo: (String) -> Unit,
    onUpsertSet: (exerciseId: String, setNumber: Int, weightKg: Double?, reps: Int?, note: String, completed: Boolean) -> Unit,
    onInvalidInput: (String) -> Unit,
    onDeleteSet: (String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val ex = exDetail.exercise
    val prescribedSets = (ex.targetSets ?: 1).coerceAtLeast(1)

    var forceWeighted by remember(ex.id) { mutableStateOf(false) }
    val showWeightedTable = ex.isWeighted || forceWeighted
    var extraRowCount by remember(ex.id) { mutableIntStateOf(0) }
    var showNoteField by remember(ex.id) { mutableStateOf(false) }
    var exerciseNote by remember(ex.id) {
        mutableStateOf(exDetail.sets.firstOrNull { it.note.isNotBlank() }?.note.orEmpty())
    }

    val maxLoggedSet = exDetail.sets.maxOfOrNull { it.setNumber } ?: 0
    val rowCount = maxOf(prescribedSets + extraRowCount, maxLoggedSet)

    // Editable local drafts per set number, seeded from logged set -> previous set -> target reps
    val weightDrafts = remember(ex.id) { mutableStateMapOf<Int, String>() }
    val repsDrafts = remember(ex.id) { mutableStateMapOf<Int, String>() }
    val defaultTargetReps = remember(ex.targetRepsText) { extractLeadingRepsInt(ex.targetRepsText) }

    fun previousForSet(setNum: Int): PreviousSetHint? =
        exDetail.previousSets.firstOrNull { it.setNumber == setNum }
            ?: exDetail.previousSets.lastOrNull()

    fun getWeightInput(setNum: Int): String {
        weightDrafts[setNum]?.let { return it }
        val logged = exDetail.sets.firstOrNull { it.setNumber == setNum }?.weightKg
        val prev = previousForSet(setNum)?.weightKg
        return (logged ?: prev)?.let { formatWeightKg(it) }.orEmpty()
    }

    fun getRepsInput(setNum: Int): String {
        repsDrafts[setNum]?.let { return it }
        val logged = exDetail.sets.firstOrNull { it.setNumber == setNum }?.reps
        val prev = previousForSet(setNum)?.reps
        return (logged ?: prev ?: defaultTargetReps)?.toString().orEmpty()
    }

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // Exercise header + Video button
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                val titleText = if (indexInBlock != null) "$indexInBlock. ${ex.displayName}" else ex.displayName
                Text(
                    text = titleText,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    color = cs.onSurface,
                )
                val prescLine = buildString {
                    if (ex.targetSets != null) append("${ex.targetSets} × ")
                    if (ex.targetRepsText.isNotBlank()) append(ex.targetRepsText)
                }.trim()
                if (prescLine.isNotEmpty()) {
                    Text(
                        text = prescLine,
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                        color = cs.primary,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            if (!ex.videoUrl.isNullOrBlank()) {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoutineRadius.Full))
                        .background(cs.secondaryContainer)
                        .clickable { onOpenVideo(ex.videoUrl!!) }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = RoutineIcons.VideoPlay,
                        contentDescription = "Abrir vídeo do exercício",
                        tint = cs.onSecondaryContainer,
                        modifier = Modifier.size(15.dp),
                    )
                    Text(
                        text = "Vídeo",
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSecondaryContainer,
                    )
                }
            }
        }

        if (showWeightedTable) {
            // Table header: SÉRIE | ANTERIOR | KG | REPS | ✓
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "SÉRIE",
                    style = MaterialTheme.typography.labelSmall,
                    color = cs.onSurfaceVariant,
                    modifier = Modifier.width(36.dp),
                    textAlign = TextAlign.Center,
                )
                Text(
                    text = "ANTERIOR",
                    style = MaterialTheme.typography.labelSmall,
                    color = cs.onSurfaceVariant,
                    modifier = Modifier.weight(1f),
                    textAlign = TextAlign.Center,
                )
                Text(
                    text = "KG",
                    style = MaterialTheme.typography.labelSmall,
                    color = cs.onSurfaceVariant,
                    modifier = Modifier.width(68.dp),
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = "REPS",
                    style = MaterialTheme.typography.labelSmall,
                    color = cs.onSurfaceVariant,
                    modifier = Modifier.width(56.dp),
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = "✓",
                    style = MaterialTheme.typography.labelSmall,
                    color = cs.onSurfaceVariant,
                    modifier = Modifier.width(34.dp),
                    textAlign = TextAlign.Center,
                )
            }

            for (setNum in 1..rowCount) {
                val existingLog = exDetail.sets.firstOrNull { it.setNumber == setNum }
                val isCompleted = existingLog?.completed == true
                val isPr = existingLog?.isPr == true
                val prevHint = exDetail.previousSets.firstOrNull { it.setNumber == setNum }
                val prevLabel = if (prevHint != null && prevHint.weightKg != null) {
                    val r = prevHint.reps?.let { " × $it" }.orEmpty()
                    "${formatWeightKg(prevHint.weightKg!!)}kg$r"
                } else {
                    "—"
                }

                val wStr = getWeightInput(setNum)
                val rStr = getRepsInput(setNum)

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(
                            if (isCompleted) ext.successContainer.copy(alpha = 0.45f)
                            else cs.surfaceContainerLow,
                        )
                        .padding(horizontal = 4.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(
                        modifier = Modifier.width(34.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(
                            text = setNum.toString(),
                            style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont),
                            fontWeight = FontWeight.Bold,
                            color = if (isCompleted) ext.onSuccessContainer else cs.onSurface,
                        )
                        if (isPr) {
                            Text(
                                text = "PR!",
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = FontWeight.ExtraBold,
                                color = cs.tertiary,
                            )
                        }
                    }

                    Text(
                        text = prevLabel,
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                        modifier = Modifier.weight(1f),
                        textAlign = TextAlign.Center,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )

                    CompactNumericBox(
                        value = wStr,
                        onValueChange = { weightDrafts[setNum] = it },
                        placeholder = "kg",
                        keyboardType = KeyboardType.Decimal,
                        modifier = Modifier.width(68.dp),
                    )

                    Spacer(Modifier.width(6.dp))

                    CompactNumericBox(
                        value = rStr,
                        onValueChange = { repsDrafts[setNum] = it.filter { ch -> ch.isDigit() } },
                        placeholder = "reps",
                        keyboardType = KeyboardType.Number,
                        modifier = Modifier.width(56.dp),
                    )

                    Spacer(Modifier.width(6.dp))

                    val savedWStr = existingLog?.weightKg?.let { formatWeightKg(it) }.orEmpty()
                    val savedRStr = existingLog?.reps?.toString().orEmpty()
                    val hasUnsavedEdit = isCompleted && (wStr != savedWStr || rStr != savedRStr)

                    if (hasUnsavedEdit) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(RoutineRadius.SM))
                                .background(cs.primary)
                                .clickable {
                                    val rawW = wStr.trim()
                                    val parsedW = if (rawW.isEmpty()) {
                                        null
                                    } else {
                                        parseDecimalWeight(rawW) ?: run {
                                            onInvalidInput("Peso inválido na série $setNum (use números como 27,5 ou 40).")
                                            return@clickable
                                        }
                                    }
                                    val rawR = rStr.trim()
                                    val parsedR = if (rawR.isEmpty()) {
                                        null
                                    } else {
                                        rawR.toIntOrNull()?.takeIf { it > 0 } ?: run {
                                            onInvalidInput("Repetições inválidas na série $setNum.")
                                            return@clickable
                                        }
                                    }
                                    onUpsertSet(ex.id, setNum, parsedW, parsedR, exerciseNote, true)
                                }
                                .padding(horizontal = 6.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = "Salvar",
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = FontWeight.Bold,
                                color = cs.onPrimary,
                            )
                        }
                    } else {
                        TactileCheckbox(
                            checked = isCompleted,
                            accentColor = ext.success,
                            onToggle = {
                                val nextDone = !isCompleted
                                val rawW = wStr.trim()
                                val parsedW = if (rawW.isEmpty()) {
                                    null
                                } else {
                                    parseDecimalWeight(rawW) ?: run {
                                        onInvalidInput("Peso inválido na série $setNum (use números como 27,5 ou 40).")
                                        return@TactileCheckbox
                                    }
                                }
                                val rawR = rStr.trim()
                                val parsedR = if (rawR.isEmpty()) {
                                    null
                                } else {
                                    rawR.toIntOrNull()?.takeIf { it > 0 } ?: run {
                                        onInvalidInput("Repetições inválidas na série $setNum.")
                                        return@TactileCheckbox
                                    }
                                }
                                onUpsertSet(ex.id, setNum, parsedW, parsedR, exerciseNote, nextDone)
                            },
                        )
                    }

                    if (setNum > prescribedSets && existingLog != null && !existingLog.id.startsWith("optimistic-")) {
                        Icon(
                            imageVector = RoutineIcons.Trash,
                            contentDescription = "Remover série",
                            tint = cs.onSurfaceVariant,
                            modifier = Modifier
                                .padding(start = 4.dp)
                                .size(16.dp)
                                .clickable { onDeleteSet(existingLog.id) },
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TextButton(
                    onClick = { extraRowCount += 1 },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                ) {
                    Text("+ Adicionar série", style = MaterialTheme.typography.labelMedium, color = cs.primary)
                }
                TextButton(
                    onClick = { showNoteField = !showNoteField },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                ) {
                    Text(
                        if (showNoteField) "Ocultar nota" else "+ Nota",
                        style = MaterialTheme.typography.labelMedium,
                        color = cs.onSurfaceVariant,
                    )
                }
            }

            if (showNoteField) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = exerciseNote,
                        onValueChange = { exerciseNote = it },
                        label = { Text("Nota (ex.: peso drop / sensação)") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(
                        onClick = {
                            val targetSet = exDetail.sets.firstOrNull { it.completed }
                                ?: exDetail.sets.firstOrNull()
                            val targetNum = targetSet?.setNumber ?: 1
                            val targetW = targetSet?.weightKg
                                ?: getWeightInput(targetNum).trim().takeIf { it.isNotEmpty() }?.let { parseDecimalWeight(it) }
                            val targetR = targetSet?.reps
                                ?: getRepsInput(targetNum).trim().toIntOrNull()?.takeIf { it > 0 }
                            onUpsertSet(
                                ex.id,
                                targetNum,
                                targetW,
                                targetR,
                                exerciseNote.trim(),
                                targetSet?.completed ?: false,
                            )
                        },
                    ) {
                        Text("Salvar", color = cs.primary, fontWeight = FontWeight.Bold)
                    }
                }
            }
        } else {
            // Non-weighted fast check pills (Aquecimento / Tabata / Flexão / Cadeira Chinesa)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    for (setNum in 1..prescribedSets) {
                        val done = exDetail.sets.any { it.setNumber == setNum && it.completed }
                        val label = when {
                            prescribedSets == 1 && ex.targetRepsText.isNotBlank() ->
                                "Concluir · ${ex.targetRepsText}"
                            prescribedSets == 1 -> "Concluir"
                            else -> "Série $setNum"
                        }
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(RoutineRadius.MD))
                                .background(
                                    if (done) ext.successContainer else cs.surfaceContainerHigh,
                                )
                                .clickable {
                                    onUpsertSet(
                                        ex.id,
                                        setNum,
                                        null,
                                        defaultTargetReps,
                                        "",
                                        !done,
                                    )
                                }
                                .padding(horizontal = 10.dp, vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = if (done) "✓ $label" else label,
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = FontWeight.SemiBold,
                                color = if (done) ext.onSuccessContainer else cs.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
                TextButton(
                    onClick = { forceWeighted = true },
                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp),
                ) {
                    Text(
                        "+ Adicionar carga (kg)",
                        style = MaterialTheme.typography.labelSmall,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun CompactNumericBox(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    keyboardType: KeyboardType,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Box(
        modifier = modifier
            .height(36.dp)
            .clip(RoundedCornerShape(RoutineRadius.SM))
            .background(cs.surfaceContainerHighest)
            .border(1.dp, cs.outlineVariant, RoundedCornerShape(RoutineRadius.SM))
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
            textStyle = MaterialTheme.typography.bodyMedium
                .tabularMono(ext.monoFont)
                .copy(color = cs.onSurface, textAlign = TextAlign.Center, fontWeight = FontWeight.SemiBold),
            cursorBrush = SolidColor(cs.primary),
            modifier = Modifier.fillMaxWidth(),
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.Center, modifier = Modifier.fillMaxWidth()) {
                    if (value.isEmpty()) {
                        Text(
                            text = placeholder,
                            style = MaterialTheme.typography.labelSmall,
                            color = cs.onSurfaceVariant.copy(alpha = 0.6f),
                        )
                    }
                    inner()
                }
            },
        )
    }
}

@Composable
private fun RestPresetsSheetContent(
    currentSec: Int,
    remainingSec: Long,
    autoStart: Boolean,
    onSelectPreset: (Int) -> Unit,
    onToggleAutoStart: (Boolean) -> Unit,
    onStopTimer: () -> Unit,
    onClose: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val presets = listOf(45 to "45s", 60 to "60s", 90 to "90s", 120 to "2min", 180 to "3min")
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Cronômetro de descanso", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        if (remainingSec > 0L) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    "Restando ${formatClockSeconds(remainingSec)}",
                    style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                    color = cs.primary,
                )
                TextButton(onClick = onStopTimer) {
                    Text("Zerar", color = cs.error)
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            presets.forEach { (sec, label) ->
                val selected = sec == currentSec
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(if (selected) cs.primary else cs.surfaceContainerHigh)
                        .clickable { onSelectPreset(sec) }
                        .padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.Bold,
                        color = if (selected) cs.onPrimary else cs.onSurface,
                    )
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "Iniciar descanso ao marcar série",
                style = MaterialTheme.typography.bodyMedium,
                color = cs.onSurface,
                modifier = Modifier.weight(1f),
            )
            Switch(checked = autoStart, onCheckedChange = onToggleAutoStart)
        }
        TextButton(onClick = onClose, modifier = Modifier.align(Alignment.End)) {
            Text("Fechar")
        }
    }
}

@Composable
private fun SkipConfirmSheetContent(
    remainingBlocksCount: Int,
    onDeferInstead: () -> Unit,
    onConfirmSkip: (String) -> Unit,
    onCancel: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            text = "Faltam $remainingBlocksCount blocos para 100%",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold,
            color = cs.onSurface,
        )
        Text(
            text = "Se o aparelho estiver ocupado, mover para o final mantém seu treino 100% completo.",
            style = MaterialTheme.typography.bodyMedium,
            color = cs.onSurfaceVariant,
        )
        ExpressiveActionButton(
            onClick = onDeferInstead,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Mover para o final", fontWeight = FontWeight.Bold)
        }
        Text(
            text = "Ou pular este bloco por:",
            style = MaterialTheme.typography.labelMedium,
            color = cs.onSurfaceVariant,
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf("Sem tempo", "Fadiga/desconforto", "Outro").forEach { reason ->
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(cs.tertiaryContainer)
                        .clickable { onConfirmSkip(reason) }
                        .padding(horizontal = 6.dp, vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = reason,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = cs.onTertiaryContainer,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }
        TextButton(onClick = onCancel, modifier = Modifier.align(Alignment.End)) {
            Text("Voltar")
        }
    }
}

@Composable
private fun PartialBlockConfirmSheetContent(
    checkedCount: Int,
    prescribedCount: Int,
    onContinueSets: () -> Unit,
    onClosePartialBlock: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            text = "Você marcou $checkedCount de $prescribedCount séries",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = "Deseja continuar as séries restantes ou fechar o bloco com $checkedCount séries registradas?",
            style = MaterialTheme.typography.bodyMedium,
            color = cs.onSurfaceVariant,
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            ExpressiveActionButton(
                onClick = onContinueSets,
                modifier = Modifier.weight(1f),
            ) {
                Text("Continuar séries", fontWeight = FontWeight.Bold)
            }
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(RoutineRadius.LG))
                    .background(cs.surfaceContainerHigh)
                    .clickable(onClick = onClosePartialBlock)
                    .padding(vertical = 12.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    "Fechar com $checkedCount",
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = cs.onSurface,
                )
            }
        }
    }
}

@Composable
private fun WorkoutMapSheetContent(
    blocks: List<WorkoutSessionBlockDetail>,
    focusedBlockId: String,
    onSelectBlock: (String) -> Unit,
    onReopenBlock: (String) -> Unit,
    onRequestFinish: () -> Unit,
    onRequestDiscard: () -> Unit,
    onClose: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Column(
        modifier = Modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Mapa do Treino", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            TextButton(onClick = onClose) { Text("Fechar") }
        }

        blocks.forEach { bd ->
            val isCurrent = bd.block.id == focusedBlockId
            val names = bd.exercises.joinToString(" + ") { it.exercise.displayName }
            val (statusLabel, statusColor) = when (bd.block.status) {
                WorkoutBlockStatus.COMPLETED -> "Concluído" to ext.success
                WorkoutBlockStatus.SKIPPED -> "Pulado" to cs.tertiary
                WorkoutBlockStatus.PENDING -> if (isCurrent) "Atual" to cs.primary else "Pendente" to cs.onSurfaceVariant
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(RoutineRadius.MD))
                    .background(if (isCurrent) cs.primaryContainer.copy(alpha = 0.5f) else cs.surfaceContainerLow)
                    .clickable { onSelectBlock(bd.block.id) }
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Bloco ${bd.block.blockNumber.toString().padStart(2, '0')} · ${bd.block.methodLabel}",
                        style = MaterialTheme.typography.labelSmall,
                        color = cs.onSurfaceVariant,
                    )
                    Text(
                        text = names,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = cs.onSurface,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (bd.block.status == WorkoutBlockStatus.SKIPPED) {
                    TextButton(
                        onClick = { onReopenBlock(bd.block.id) },
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                    ) {
                        Text("Reabrir", style = MaterialTheme.typography.labelSmall, color = cs.primary)
                    }
                } else {
                    Text(
                        text = statusLabel,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold,
                        color = statusColor,
                    )
                }
            }
        }

        Spacer(Modifier.height(4.dp))
        ExpressiveActionButton(
            onClick = onRequestFinish,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Finalizar Treino", fontWeight = FontWeight.Bold)
        }
        TextButton(
            onClick = onRequestDiscard,
            modifier = Modifier.align(Alignment.CenterHorizontally),
        ) {
            Text("Descartar treino", color = cs.error, style = MaterialTheme.typography.labelMedium)
        }
    }
}

@Composable
private fun FinishPartialConfirmSheetContent(
    pendingBlocks: List<WorkoutSessionBlockDetail>,
    completedCount: Int,
    totalCount: Int,
    onDoRemaining: () -> Unit,
    onFinishPartial: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            text = "Ainda faltam ${pendingBlocks.size} bloco(s)",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold,
        )
        pendingBlocks.take(5).forEach { bd ->
            val names = bd.exercises.joinToString(" + ") { it.exercise.displayName }
            Text(
                text = "• Bloco ${bd.block.blockNumber.toString().padStart(2, '0')}: $names",
                style = MaterialTheme.typography.bodySmall,
                color = cs.onSurfaceVariant,
            )
        }
        ExpressiveActionButton(
            onClick = onDoRemaining,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Fazer os que faltam", fontWeight = FontWeight.Bold)
        }
        TextButton(
            onClick = onFinishPartial,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(
                "Encerrar parcial ($completedCount/$totalCount)",
                color = cs.tertiary,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun DiscardSessionConfirmContent(
    onCancel: () -> Unit,
    onConfirmDiscard: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Descartar este treino?", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        Text(
            "O treino não avançará sua fila nem contará na meta semanal.",
            style = MaterialTheme.typography.bodyMedium,
            color = cs.onSurfaceVariant,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            TextButton(onClick = onCancel, modifier = Modifier.weight(1f)) {
                Text("Voltar")
            }
            ExpressiveActionButton(
                onClick = onConfirmDiscard,
                containerColor = cs.error,
                contentColor = cs.onError,
                modifier = Modifier.weight(1f),
            ) {
                Text("Descartar", fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun WorkoutFinishSummaryOverlay(
    summary: WorkoutFinishSummary,
    onDismiss: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val full = summary.isFullCompletion
    val accent = if (full) ext.success else cs.tertiary
    val badgeBg = if (full) ext.successContainer else cs.tertiaryContainer
    val badgeFg = if (full) ext.onSuccessContainer else cs.onTertiaryContainer

    Box(
        modifier = Modifier
            .fillMaxSize()
            .atmosphericBackground()
            .pointerInput(Unit) {}
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL))
                .padding(22.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(56.dp)
                    .clip(CircleShape)
                    .background(badgeBg),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = RoutineIcons.Trophy,
                    contentDescription = null,
                    tint = badgeFg,
                    modifier = Modifier.size(28.dp),
                )
            }

            Text(
                text = if (full) {
                    "${summary.session.completedBlocks}/${summary.session.totalBlocks} · 100% Treino Completo!"
                } else {
                    "${summary.session.completedBlocks}/${summary.session.totalBlocks} · Treino parcial (${summary.session.skippedBlocks} pulado${if (summary.session.skippedBlocks == 1) "" else "s"})"
                },
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold,
                color = accent,
                textAlign = TextAlign.Center,
            )

            Text(
                text = summary.session.title,
                style = MaterialTheme.typography.bodyMedium,
                color = cs.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )

            // Stats Bento Grid
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                SummaryStatChip(
                    label = "Duração",
                    value = "${summary.durationMinutes} min",
                    modifier = Modifier.weight(1f),
                )
                SummaryStatChip(
                    label = "Volume",
                    value = "${summary.session.totalVolumeKg.roundToInt()} kg",
                    modifier = Modifier.weight(1f),
                )
                SummaryStatChip(
                    label = "Recordes",
                    value = "${summary.session.prCount} PR",
                    modifier = Modifier.weight(1f),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                SummaryStatChip(
                    label = "Semana",
                    value = "${summary.workoutsThisWeek}/${summary.weeklyTarget}",
                    modifier = Modifier.weight(1f),
                )
                SummaryStatChip(
                    label = "Sequência 100%",
                    value = "${summary.fullCompletionStreak}",
                    modifier = Modifier.weight(1f),
                )
            }

            if (summary.linkedHabitCompleted) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(ext.successContainer)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Hábito ${summary.linkedHabitName ?: "Academia"} concluído ✓",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = ext.onSuccessContainer,
                    )
                }
            }

            summary.nextWorkoutLabel?.let { next ->
                Text(
                    text = "Próximo na fila: $next",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }

            ExpressiveActionButton(
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Concluir", fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun SummaryStatChip(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(RoutineRadius.MD))
            .background(cs.surfaceContainerLow)
            .padding(horizontal = 10.dp, vertical = 10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            text = value,
            style = MaterialTheme.typography.titleSmall.tabularMono(ext.monoFont),
            fontWeight = FontWeight.Bold,
            color = cs.onSurface,
        )
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = cs.onSurfaceVariant,
        )
    }
}
