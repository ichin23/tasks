package com.pedro.routine.ui.screens

import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.ProposalPayload
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.durationMinutes
import com.pedro.routine.model.formatDatePt
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.localDate
import com.pedro.routine.model.nowInstant
import com.pedro.routine.model.parseInstantOrNull
import com.pedro.routine.model.todayLocal
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.TimelineMarker
import com.pedro.routine.ui.theme.WavyProgressBar
import com.pedro.routine.ui.theme.blockKindAccent
import com.pedro.routine.ui.theme.neumorphicHeroPrimary
import com.pedro.routine.ui.theme.neumorphicHeroTertiary
import com.pedro.routine.ui.theme.neumorphicRaised

@Composable
fun TodayScreen(
    state: RoutineUiState,
    onRefresh: () -> Unit,
    onUndo: () -> Unit,
    onReschedule: () -> Unit,
    onMarkBlockDone: (TimeBlock) -> Unit,
    onReportBlockDelay: (TimeBlock) -> Unit,
    onToggleBlockLock: (TimeBlock) -> Unit,
    onApproveProposal: (PendingProposal) -> Unit,
    onRejectProposal: (String) -> Unit,
    onOpenSettings: () -> Unit,
    onOpenCoursesPdf: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val today = todayLocal()
    val now = nowInstant()

    val todayBlocks = state.overview?.blocks
        .orEmpty()
        .filter { it.localDate() == today && !it.isSkipped }
        .sortedBy { it.startAt }

    val focusBlock = todayBlocks.firstOrNull { block ->
        val start = parseInstantOrNull(block.startAt)
        val end = parseInstantOrNull(block.endAt)
        block.status != BlockStatus.COMPLETED &&
            block.kind != BlockKind.SLEEP &&
            start != null && end != null &&
            end >= now
    } ?: todayBlocks.firstOrNull { it.status != BlockStatus.COMPLETED && it.kind != BlockKind.SLEEP }

    val proposals = state.overview?.pendingProposals.orEmpty()
    val canUndo = state.overview?.recentChangesets?.any { !it.reverted } == true

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 104.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        // Header: direct date headline, zero eyebrow/kicker
        item(key = "header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = formatDatePt(today),
                        style = MaterialTheme.typography.headlineSmall,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(4.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        val dotColor = when (state.connectionStatus) {
                            ConnectionStatus.ONLINE -> ext.success
                            ConnectionStatus.CONNECTING -> cs.tertiary
                            ConnectionStatus.OFFLINE -> cs.error
                            ConnectionStatus.UNCONFIGURED -> cs.outline
                        }
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(dotColor),
                        )
                        val subtitle = when (state.connectionStatus) {
                            ConnectionStatus.ONLINE -> "${todayBlocks.count { it.kind != BlockKind.SLEEP }} blocos hoje · sincronizado"
                            ConnectionStatus.CONNECTING -> "Conectando ao servidor..."
                            ConnectionStatus.OFFLINE -> "Servidor offline · toque em atualizar"
                            ConnectionStatus.UNCONFIGURED -> "Servidor não configurado"
                        }
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (canUndo) {
                        IconButton(onClick = onUndo) {
                            Icon(
                                imageVector = RoutineIcons.Undo,
                                contentDescription = "Desfazer última alteração",
                                tint = cs.onSurfaceVariant,
                            )
                        }
                    }
                    IconButton(onClick = onRefresh) {
                        Icon(
                            imageVector = RoutineIcons.Refresh,
                            contentDescription = "Atualizar agenda",
                            tint = cs.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        // Unconfigured prompt
        if (state.connectionStatus == ConnectionStatus.UNCONFIGURED) {
            item(key = "setup_card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = "Conecte ao seu servidor doméstico",
                        style = MaterialTheme.typography.titleLarge,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "Informe o endereço Tailscale ou LAN e o Bearer Token em Ajustes para sincronizar tarefas, aulas e o histórico do WhatsApp em tempo real.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = cs.onSurfaceVariant,
                    )
                    ExpressiveActionButton(
                        onClick = onOpenSettings,
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                    ) {
                        Text("Abrir Ajustes", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }

        // Hero 1: Current / Next Focus Block
        if (focusBlock != null) {
            item(key = "hero_focus") {
                HeroFocusCard(
                    block = focusBlock,
                    onMarkDone = { onMarkBlockDone(focusBlock) },
                    onDelay = { onReportBlockDelay(focusBlock) },
                )
            }
        } else if (state.overview != null) {
            item(key = "hero_free") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .neumorphicHeroPrimary()
                        .padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Text(
                        text = "Dia livre de pendências",
                        style = MaterialTheme.typography.headlineSmall,
                        color = cs.onPrimaryContainer,
                    )
                    Text(
                        text = "Nenhum bloco pendente para o resto de hoje. Se quiser antecipar tarefas do TCC ou encaixar a academia, peça para replanejar.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = ext.onPrimaryContainerMuted,
                    )
                    ExpressiveActionButton(
                        onClick = onReschedule,
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                    ) {
                        Icon(RoutineIcons.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                        Text("Replanejar semana", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }

        // Hero 2: Pending Proposals (class-skip NEVER auto-applies)
        if (proposals.isNotEmpty()) {
            itemsIndexed(proposals, key = { _, p -> "proposal_${p.id}" }) { _, proposal ->
                PendingProposalHeroCard(
                    proposal = proposal,
                    onApprove = { onApproveProposal(proposal) },
                    onReject = { onRejectProposal(proposal.id) },
                    onReviewPdf = onOpenCoursesPdf,
                )
            }
        }

        // Section heading: Timeline do dia
        if (todayBlocks.isNotEmpty()) {
            item(key = "timeline_heading") {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Linha do tempo",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    TextButton(onClick = onReschedule) {
                        Text("Replanejar", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }

            itemsIndexed(todayBlocks, key = { _, b -> "block_${b.id}" }) { idx, block ->
                val isCurrent = focusBlock?.id == block.id
                TimelineBlockRow(
                    block = block,
                    isCurrent = isCurrent,
                    showLineBelow = idx < todayBlocks.lastIndex,
                    onToggleDone = {
                        if (block.status != BlockStatus.COMPLETED) onMarkBlockDone(block)
                    },
                    onToggleLock = { onToggleBlockLock(block) },
                )
                if (idx < todayBlocks.lastIndex) {
                    HorizontalDivider(
                        modifier = Modifier.padding(start = 34.dp),
                        thickness = 1.dp,
                        color = ext.divider,
                    )
                }
            }
        }
    }
}

@Composable
private fun HeroFocusCard(
    block: TimeBlock,
    onMarkDone: () -> Unit,
    onDelay: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val now = nowInstant()
    val start = parseInstantOrNull(block.startAt)
    val end = parseInstantOrNull(block.endAt)

    val progress = if (start != null && end != null && end > start) {
        val total = (end - start).inWholeSeconds.coerceAtLeast(1).toFloat()
        val elapsed = (now - start).inWholeSeconds.toFloat()
        (elapsed / total).coerceIn(0.06f, 1f)
    } else {
        0.15f
    }

    val isLiveNow = start != null && end != null && now >= start && now <= end
    val timeRange = "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)}"

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .neumorphicHeroPrimary()
            .padding(22.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "$timeRange · ${formatDurationMinutes(block.durationMinutes())}",
                style = MaterialTheme.typography.labelLarge.copy(fontFamily = ext.monoFont),
                color = ext.onPrimaryContainerMuted,
            )
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(RoutineRadius.Full))
                    .background(cs.primary.copy(alpha = 0.2f))
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = if (isLiveNow) "Em andamento" else block.kind.labelPt,
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = cs.onPrimaryContainer,
                )
            }
        }

        Text(
            text = block.title,
            style = MaterialTheme.typography.headlineSmall,
            color = cs.onPrimaryContainer,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )

        WavyProgressBar(
            progress = progress,
            activeColor = cs.primary,
            trackColor = cs.onPrimaryContainer.copy(alpha = 0.22f),
        )

        // Button emphasis hierarchy: lower-emphasis on left, single high-emphasis Filled CTA on right
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (block.kind == BlockKind.TASK && block.refId != null) {
                OutlinedButton(
                    onClick = onDelay,
                    shape = RoundedCornerShape(RoutineRadius.Full),
                ) {
                    Text(
                        text = "Atrasou +1h",
                        style = MaterialTheme.typography.labelLarge,
                        color = cs.onPrimaryContainer,
                    )
                }
            }
            Spacer(Modifier.weight(1f))
            ExpressiveActionButton(
                onClick = onMarkDone,
                containerColor = cs.primary,
                contentColor = cs.onPrimary,
            ) {
                Icon(RoutineIcons.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                Text("Concluir", style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}

@Composable
private fun PendingProposalHeroCard(
    proposal: PendingProposal,
    onApprove: () -> Unit,
    onReject: () -> Unit,
    onReviewPdf: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .neumorphicHeroTertiary()
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(
                imageVector = RoutineIcons.Warning,
                contentDescription = null,
                tint = cs.tertiary,
                modifier = Modifier.size(20.dp),
            )
            Text(
                text = when (proposal.payload) {
                    is ProposalPayload.ClassSkip -> "Aprovação necessária: dispensa de aula"
                    is ProposalPayload.PdfImport -> "Horário em PDF pronto para revisão"
                    is ProposalPayload.MajorReschedule -> "Replanejamento sugerido"
                },
                style = MaterialTheme.typography.titleMedium,
                color = cs.onTertiaryContainer,
            )
        }

        Text(
            text = proposal.summaryPt,
            style = MaterialTheme.typography.bodyMedium,
            color = cs.onTertiaryContainer.copy(alpha = 0.9f),
        )

        if (proposal.payload is ProposalPayload.ClassSkip) {
            val candidates = (proposal.payload as ProposalPayload.ClassSkip).candidates
            candidates.forEach { cand ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(RoutineRadius.opticalInner(RoutineRadius.XL, 12.dp)))
                        .background(cs.onTertiaryContainer.copy(alpha = 0.08f))
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = "${cand.courseName} · ${formatLocalTime(cand.startAt)}–${formatLocalTime(cand.endAt)}",
                        style = MaterialTheme.typography.titleSmall,
                        color = cs.onTertiaryContainer,
                    )
                    Text(
                        text = "Faltas após dispensa: ${cand.absencesUsedAfter}/${cand.maxAbsences} (${cand.remainingSafeSkipsAfter} seguras restantes)",
                        style = MaterialTheme.typography.labelMedium.copy(fontFamily = ext.monoFont),
                        color = cs.onTertiaryContainer.copy(alpha = 0.8f),
                    )
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onReject) {
                Text("Recusar", color = cs.onTertiaryContainer)
            }
            Spacer(Modifier.width(8.dp))
            if (proposal.payload is ProposalPayload.PdfImport) {
                ExpressiveActionButton(
                    onClick = onReviewPdf,
                    containerColor = cs.tertiary,
                    contentColor = cs.onTertiary,
                ) {
                    Text("Revisar grade", style = MaterialTheme.typography.labelLarge)
                }
            } else {
                ExpressiveActionButton(
                    onClick = onApprove,
                    containerColor = cs.tertiary,
                    contentColor = cs.onTertiary,
                ) {
                    Icon(RoutineIcons.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                    Text("Aprovar", style = MaterialTheme.typography.labelLarge)
                }
            }
        }
    }
}

@Composable
fun TimelineBlockRow(
    block: TimeBlock,
    isCurrent: Boolean,
    showLineBelow: Boolean,
    onToggleDone: () -> Unit,
    onToggleLock: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val accent = blockKindAccent(block.kind)
    val isDone = block.status == BlockStatus.COMPLETED

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onToggleDone)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        TimelineMarker(
            color = if (isDone) ext.success else accent,
            isActive = isCurrent,
            showLineBelow = showLineBelow,
        )

        Column(
            modifier = Modifier.weight(1f).padding(top = 6.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "${formatLocalTime(block.startAt)}–${formatLocalTime(block.endAt)}",
                    style = MaterialTheme.typography.labelMedium.copy(fontFamily = ext.monoFont),
                    color = if (isCurrent) cs.primary else cs.onSurfaceVariant,
                )
                Text(
                    text = block.kind.labelPt,
                    style = MaterialTheme.typography.labelSmall,
                    color = accent,
                )
                if (isDone) {
                    Text(
                        text = "Concluído",
                        style = MaterialTheme.typography.labelSmall,
                        color = ext.success,
                    )
                } else if (block.isLocked && block.kind != BlockKind.WORK && block.kind != BlockKind.SLEEP) {
                    Text(
                        text = if (block.kind == BlockKind.CLASS) "Obrigatória" else "Fixo",
                        style = MaterialTheme.typography.labelSmall,
                        color = cs.tertiary,
                    )
                }
            }
            Text(
                text = block.title,
                style = MaterialTheme.typography.bodyLarge.copy(
                    fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
                ),
                color = if (isDone) cs.onSurfaceVariant else cs.onSurface,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }

        if (block.kind == BlockKind.CLASS || block.kind == BlockKind.TASK || block.kind == BlockKind.PERSONAL) {
            IconButton(onClick = onToggleLock) {
                Icon(
                    imageVector = RoutineIcons.lock(block.isLocked),
                    contentDescription = if (block.isLocked) "Destravar horário" else "Travar horário fixo",
                    tint = if (block.isLocked) cs.tertiary else cs.onSurfaceVariant,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
    }
}
