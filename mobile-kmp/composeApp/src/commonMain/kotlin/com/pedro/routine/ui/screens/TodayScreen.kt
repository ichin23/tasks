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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.Priority
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.ProposalPayload
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.buildMediaHomeHighlight
import com.pedro.routine.model.computeHabitWeekProgress
import com.pedro.routine.model.computeProjectProgress
import com.pedro.routine.model.computeTodaySummary
import com.pedro.routine.model.durationMinutes
import com.pedro.routine.model.formatDatePt
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.formatProjectRemainingLabel
import com.pedro.routine.model.canEditOrDeleteDirectly
import com.pedro.routine.model.greetingForHourPt
import com.pedro.routine.model.isGoogleReadOnly
import com.pedro.routine.model.localDate
import com.pedro.routine.model.parseInstantOrNull
import com.pedro.routine.model.sundayWeekDates
import com.pedro.routine.model.todayLocal
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.BlockDetailBottomSheet
import com.pedro.routine.ui.theme.CompactProgressRing
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.HabitFrequencyDots
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedProgressBar
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.TactileScheduleCard
import com.pedro.routine.ui.theme.WavyProgressBar
import com.pedro.routine.ui.theme.blockColorSpec
import com.pedro.routine.ui.theme.neumorphicHeroTertiary
import com.pedro.routine.ui.theme.rememberMinuteTickInstant
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tactileHeroCard
import com.pedro.routine.ui.theme.tabularMono
import kotlinx.datetime.Instant
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodayScreen(
    state: RoutineUiState,
    onOpenDrawer: () -> Unit,
    onRefresh: () -> Unit,
    onUndo: () -> Unit,
    onReschedule: () -> Unit,
    onCompleteBlockSession: (TimeBlock, Int, Boolean?) -> Unit,
    onReportBlockDelay: (TimeBlock, Int) -> Unit,
    onToggleBlockLock: (TimeBlock) -> Unit,
    onEditFixedBlock: (blockId: String, title: String, dateLocal: String, startHhmm: String, endHhmm: String) -> Unit = { _, _, _, _, _ -> },
    onDeleteFixedBlock: (blockId: String) -> Unit = {},
    onStartFocus: (TimeBlock) -> Unit,
    onApproveProposal: (PendingProposal) -> Unit,
    onRejectProposal: (String) -> Unit,
    onOpenSettings: () -> Unit,
    onOpenCoursesPdf: () -> Unit,
    onOpenProject: (String) -> Unit,
    onOpenPlansTab: (Int) -> Unit,
    onOpenWorkouts: () -> Unit = {},
    onOpenLists: () -> Unit = {},
    onOpenHydration: () -> Unit = {},
    onLogWater: (Int) -> Unit = {},
    localNotificationUiState: LocalNotificationUiState? = null,
    onAskMediaRecommendation: (String) -> Unit = {},
    onStartWorkoutTemplate: (String) -> Unit = {},
    onResumeWorkoutSession: (String) -> Unit = {},
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val modules = state.effectiveModules
    val now = rememberMinuteTickInstant()
    val localNow = now.toLocalDateTime(TimeZone.currentSystemDefault())
    val today = todayLocal()
    val weekDates = remember(today) { sundayWeekDates(today) }

    val allBlocks = state.overview?.blocks.orEmpty()
    val allTasks = state.overview?.tasks.orEmpty()
    val allProjects = state.overview?.projects.orEmpty()
    val tasksById = remember(allTasks) { allTasks.associateBy { it.id } }
    val projectsById = remember(allProjects) { allProjects.associateBy { it.id } }
    val tasksByProject = remember(allTasks) { allTasks.groupBy { it.projectId } }

    val todayBlocks = remember(allBlocks, today, state.config.hideSleepInWeek) {
        allBlocks
            .filter { it.localDate() == today && !it.isSkipped }
            .filter { !state.config.hideSleepInWeek || it.kind != BlockKind.SLEEP }
            .sortedBy { it.startAt }
    }

    val focusBlock = remember(todayBlocks, now) {
        todayBlocks.firstOrNull { block ->
            val start = parseInstantOrNull(block.startAt)
            val end = parseInstantOrNull(block.endAt)
            block.status != BlockStatus.COMPLETED &&
                block.kind != BlockKind.SLEEP &&
                start != null && end != null &&
                end >= now
        } ?: todayBlocks.firstOrNull { it.status != BlockStatus.COMPLETED && it.kind != BlockKind.SLEEP }
    }

    val todaySummary = remember(allBlocks, today) {
        computeTodaySummary(allBlocks, today, includeSleep = false)
    }

    val projectSummaries = remember(allProjects, tasksByProject) {
        allProjects
            .filter { it.status == ProjectStatus.ACTIVE }
            .sortedByDescending { it.priority.level }
            .map { proj -> computeProjectProgress(proj, tasksByProject[proj.id].orEmpty()) }
    }

    val primaryHabitProgress = remember(state.overview?.habits, allBlocks, weekDates) {
        state.overview?.habits
            ?.firstOrNull { it.active }
            ?.let { habit -> computeHabitWeekProgress(habit, allBlocks, weekDates) }
    }

    val tightestCourse = remember(state.overview?.courses) {
        state.overview?.courses?.minByOrNull { it.budget.remainingSafe }
    }

    val proposals = state.overview?.pendingProposals.orEmpty()
    val canUndo = state.overview?.recentChangesets?.any { !it.reverted } == true

    var inspectingBlock by remember { mutableStateOf<TimeBlock?>(null) }

    PullToRefreshBox(
        isRefreshing = state.isLoading,
        onRefresh = onRefresh,
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding(),
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 120.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
        // 1. Contextual Greeting + Live Status + Header Controls
        item(key = "header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    TactileCircleIconButton(
                        icon = RoutineIcons.Menu,
                        contentDescription = "Abrir menu",
                        onClick = onOpenDrawer,
                    )
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(
                            text = greetingForHourPt(localNow.hour),
                            style = MaterialTheme.typography.headlineMedium,
                            color = cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(7.dp),
                        ) {
                            val dotColor = when (state.connectionStatus) {
                                ConnectionStatus.ONLINE -> ext.success
                                ConnectionStatus.CONNECTING -> cs.tertiary
                                ConnectionStatus.OFFLINE -> cs.error
                                ConnectionStatus.UNCONFIGURED -> cs.outline
                            }
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(dotColor),
                            )
                            val statusText = when (state.connectionStatus) {
                                ConnectionStatus.ONLINE -> formatDatePt(today)
                                ConnectionStatus.CONNECTING -> "Sincronizando..."
                                ConnectionStatus.OFFLINE -> "Offline · puxe para atualizar"
                                ConnectionStatus.UNCONFIGURED -> "Servidor não configurado"
                            }
                            Text(
                                text = statusText,
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                if (canUndo) {
                    TactileCircleIconButton(
                        icon = RoutineIcons.Undo,
                        contentDescription = "Desfazer última alteração",
                        onClick = onUndo,
                        tint = cs.onSurfaceVariant,
                    )
                }
            }
        }

        // 2. Unconfigured Server Setup Prompt
        if (state.connectionStatus == ConnectionStatus.UNCONFIGURED) {
            item(key = "setup_card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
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

        // 3. Pending Proposals (class-skip NEVER auto-applies)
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

        // 4. Active Workout Resume Banner (top priority when a gym session is minimized)
        if (modules.workouts) {
            state.workoutDashboard?.activeSession?.let { activeSession ->
                item(key = "active_workout_resume") {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .tactileCard(
                                shape = RoundedCornerShape(RoutineRadius.BentoCard),
                                backgroundColor = cs.primaryContainer,
                            )
                            .clickable { onResumeWorkoutSession(activeSession.session.id) }
                            .padding(16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            imageVector = RoutineIcons.Dumbbell,
                            contentDescription = null,
                            tint = cs.onPrimaryContainer,
                            modifier = Modifier.size(22.dp),
                        )
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = "Treino em andamento · Bloco ${(activeSession.session.completedBlocks + 1).coerceAtMost(activeSession.session.totalBlocks.coerceAtLeast(1))}/${activeSession.session.totalBlocks}",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Bold,
                                color = cs.onPrimaryContainer,
                            )
                            Text(
                                text = activeSession.session.title,
                                style = MaterialTheme.typography.titleSmall,
                                color = cs.onPrimaryContainer,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        ExpressiveActionButton(
                            onClick = { onResumeWorkoutSession(activeSession.session.id) },
                            containerColor = cs.primary,
                            contentColor = cs.onPrimary,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
                        ) {
                            Text("Retomar", style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }

        // 4b. Hero Focus Card
        if (focusBlock != null) {
            val linkedTask = focusBlock.refId?.let { tasksById[it] }
            val linkedProject = linkedTask?.projectId?.let { projectsById[it] }
            item(key = "hero_focus") {
                HeroFocusCard(
                    block = focusBlock,
                    now = now,
                    projectName = linkedProject?.name,
                    onStartFocus = { onStartFocus(focusBlock) },
                    onComplete = { onCompleteBlockSession(focusBlock, focusBlock.durationMinutes(), null) },
                    onDelay = { onReportBlockDelay(focusBlock, 60) },
                )
            }
        } else if (state.overview != null) {
            item(key = "hero_free") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileHeroCard()
                        .padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = "Dia livre de pendências",
                        style = MaterialTheme.typography.headlineSmall,
                        color = cs.onPrimaryContainer,
                    )
                    Text(
                        text = "Nenhum bloco pendente para o resto de hoje. Use o botão + para adicionar uma tarefa ou peça para replanejar.",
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

        // 4c. Próximo Treino Bento Card (zero-friction 1-tap start anytime)
        val workoutDash = state.workoutDashboard
        val nextWorkout = workoutDash?.nextWorkout
        if (modules.workouts && workoutDash?.activeSession == null && workoutDash?.activeProgram != null && nextWorkout != null) {
            item(key = "next_workout_card") {
                val c = workoutDash.consistency
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
                        .clickable { onOpenWorkouts() }
                        .padding(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(44.dp)
                            .clip(RoundedCornerShape(RoutineRadius.MD))
                            .background(if (c.trainedToday) ext.successContainer else cs.secondaryContainer),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = RoutineIcons.Dumbbell,
                            contentDescription = null,
                            tint = if (c.trainedToday) ext.onSuccessContainer else cs.onSecondaryContainer,
                            modifier = Modifier.size(22.dp),
                        )
                    }

                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(
                            text = if (c.trainedToday) {
                                "Treino de hoje concluído ✓ · ${c.workoutsThisWeek}/${c.weeklyTarget} na semana"
                            } else {
                                "Semana ${nextWorkout.template.weekNumber} · Treino ${nextWorkout.template.code} · ${c.workoutsThisWeek}/${c.weeklyTarget} na semana"
                            },
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = if (c.trainedToday) ext.success else cs.primary,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = nextWorkout.template.title,
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.Bold,
                            color = cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${nextWorkout.blocks.size} blocos · Sequência 100%: ${c.fullCompletionStreak}",
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = cs.onSurfaceVariant,
                        )
                    }

                    ExpressiveActionButton(
                        onClick = { onStartWorkoutTemplate(nextWorkout.template.id) },
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 9.dp),
                    ) {
                        Text("Começar", style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        // 4d. Listas (Ler / Ouvir / Assistir) Reference Bento Card
        if (modules.lists && (state.overview != null || state.mediaItems.isNotEmpty())) {
            item(key = "media_lists_card") {
                val mediaSummary = remember(state.mediaItems, state.mediaCounts) {
                    buildMediaHomeHighlight(state.mediaItems, state.mediaCounts)
                }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
                        .clickable(onClick = onOpenLists)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            modifier = Modifier.weight(1f),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(36.dp)
                                    .clip(RoundedCornerShape(RoutineRadius.MD))
                                    .background(cs.tertiaryContainer),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = RoutineIcons.lists(filled = true),
                                    contentDescription = null,
                                    tint = cs.onTertiaryContainer,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                                Text(
                                    text = "Listas",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold,
                                    color = cs.onSurface,
                                )
                                Text(
                                    text = if (mediaSummary.totalActive > 0) {
                                        "${mediaSummary.totalActive} ativos · ${mediaSummary.activeRead} ler · ${mediaSummary.activeListen} ouvir · ${mediaSummary.activeWatch} assistir"
                                    } else {
                                        "Ler · Ouvir · Assistir"
                                    },
                                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                                    color = cs.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }

                        if (modules.agent) {
                            Box(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(cs.primaryContainer)
                                    .clickable { onAskMediaRecommendation(DEFAULT_MEDIA_RECOMMENDATION_PROMPT) }
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    Icon(
                                        imageVector = RoutineIcons.agent(filled = true),
                                        contentDescription = null,
                                        tint = cs.onPrimaryContainer,
                                        modifier = Modifier.size(13.dp),
                                    )
                                    Text(
                                        text = "Indicar",
                                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                                        color = cs.onPrimaryContainer,
                                    )
                                }
                            }
                        }
                    }

                    when {
                        mediaSummary.inProgressItems.isNotEmpty() -> {
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                mediaSummary.inProgressItems.forEach { item ->
                                    val accent = mediaKindAccent(item.kind)
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(RoutineRadius.MD))
                                            .background(cs.surfaceContainer)
                                            .padding(horizontal = 10.dp, vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(accent.copy(alpha = 0.16f))
                                                .padding(horizontal = 8.dp, vertical = 3.dp),
                                        ) {
                                            Text(
                                                text = item.kind.labelPt,
                                                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                                                color = accent,
                                            )
                                        }
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = item.title,
                                                style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
                                                color = cs.onSurface,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                text = item.reason,
                                                style = MaterialTheme.typography.labelSmall,
                                                color = cs.onSurfaceVariant,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        mediaSummary.latestQueuedItem != null -> {
                            val latest = mediaSummary.latestQueuedItem!!
                            val accent = mediaKindAccent(latest.kind)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(RoutineRadius.MD))
                                    .background(cs.surfaceContainer)
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(accent.copy(alpha = 0.16f))
                                        .padding(horizontal = 8.dp, vertical = 3.dp),
                                ) {
                                    Text(
                                        text = latest.kind.labelPt,
                                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                                        color = accent,
                                    )
                                }
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = latest.title,
                                        style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
                                        color = cs.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = latest.reason,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = cs.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }

                        else -> {
                            Text(
                                text = "Salve livros, podcasts ou vídeos com o motivo para pedir recomendações aos agentes.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        }

        // 4.5. Interactive Expressive Hydration Card (1-tap water logging + live wave fill)
        if (modules.hydration && state.hydration != null) {
            item(key = "hydration_today_card") {
                HydrationTodayCard(
                    status = state.hydration!!,
                    onLogWater = onLogWater,
                    onOpenHydration = onOpenHydration,
                    localNotificationUiState = localNotificationUiState,
                )
            }
        }

        // 5. 2-Column Bento Metrics Row
        if (state.overview != null) {
            item(key = "bento_metrics") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    // Left Bento Tile: Today's Completion
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Text(
                                    text = "Hoje",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = cs.onSurfaceVariant,
                                )
                                Text(
                                    text = "${todaySummary.completedBlocks} / ${todaySummary.totalBlocks}",
                                    style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                    color = cs.onSurface,
                                )
                            }
                            CompactProgressRing(
                                progress = todaySummary.completionFraction,
                                activeColor = if (todaySummary.completionFraction >= 1f && todaySummary.totalBlocks > 0) ext.success else cs.primary,
                            )
                        }
                        Text(
                            text = "${formatDurationMinutes(todaySummary.plannedMinutes)} planejadas",
                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                            color = cs.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }

                    // Right Bento Tile: Top Habit or Course Safety or Active Tasks (only for enabled modules)
                    val activeHabitTile = if (modules.habits) primaryHabitProgress else null
                    val activeCourseTile = if (modules.courses) tightestCourse else null
                    val showRightBentoTile = activeHabitTile != null || activeCourseTile != null || modules.projects
                    if (showRightBentoTile) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                                .clickable {
                                    when {
                                        activeHabitTile != null -> onOpenPlansTab(1)
                                        activeCourseTile != null -> onOpenPlansTab(2)
                                        else -> onOpenPlansTab(0)
                                    }
                                }
                                .padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            when {
                                activeHabitTile != null -> {
                                    Text(
                                        text = activeHabitTile.habit.name,
                                        style = MaterialTheme.typography.labelMedium,
                                        color = cs.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${activeHabitTile.completedCount} / ${activeHabitTile.targetPerWeek}",
                                        style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                        color = cs.onSurface,
                                    )
                                    HabitFrequencyDots(
                                        completedCount = activeHabitTile.completedCount,
                                        scheduledCount = activeHabitTile.scheduledCount,
                                        targetCount = activeHabitTile.targetPerWeek,
                                    )
                                }
                                activeCourseTile != null -> {
                                    val safe = activeCourseTile.budget.remainingSafe
                                    Text(
                                        text = "Faltas seguras",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = cs.onSurfaceVariant,
                                    )
                                    Text(
                                        text = "$safe mín.",
                                        style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                        color = if (safe <= 2) cs.tertiary else ext.success,
                                    )
                                    Text(
                                        text = activeCourseTile.course.code,
                                        style = MaterialTheme.typography.labelMedium,
                                        color = cs.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                else -> {
                                    val remainingCount = projectSummaries.sumOf { it.remainingTasks }
                                    Text(
                                        text = "Tarefas ativas",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = cs.onSurfaceVariant,
                                    )
                                    Text(
                                        text = remainingCount.toString(),
                                        style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                        color = cs.onSurface,
                                    )
                                    Text(
                                        text = "em ${projectSummaries.size} projetos",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = cs.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // 6. Active Projects Progress Strip (with Pill-Segmented Progress Bars)
        if (modules.projects && projectSummaries.isNotEmpty()) {
            item(key = "projects_strip_header") {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Projetos ativos",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    TextButton(onClick = { onOpenPlansTab(0) }) {
                        Text("Ver tudo", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }

            item(key = "projects_strip") {
                LazyRow(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    items(projectSummaries, key = { "home_proj_${it.project.id}" }) { summary ->
                        val cardModifier = if (projectSummaries.size == 1) {
                            Modifier.fillParentMaxWidth()
                        } else {
                            Modifier.width(284.dp)
                        }
                        val accentColor = when (summary.project.priority) {
                            Priority.CRITICAL -> cs.error
                            Priority.HIGH -> cs.primary
                            Priority.MEDIUM -> cs.secondary
                            else -> cs.tertiary
                        }
                        val pct = (summary.progressFraction * 100f).roundToInt()

                        Column(
                            modifier = cardModifier
                                .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                                .clickable { onOpenProject(summary.project.id) }
                                .padding(18.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = summary.project.name,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = cs.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                Spacer(Modifier.width(8.dp))
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(accentColor.copy(alpha = 0.16f))
                                        .padding(horizontal = 10.dp, vertical = 4.dp),
                                ) {
                                    Text(
                                        text = summary.project.priority.shortLabel,
                                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont).copy(
                                            fontWeight = FontWeight.Bold,
                                        ),
                                        color = accentColor,
                                    )
                                }
                            }

                            SegmentedProgressBar(
                                progress = summary.progressFraction,
                                activeColor = accentColor,
                            )

                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "$pct%",
                                    style = MaterialTheme.typography.titleSmall.tabularMono(ext.monoFont).copy(
                                        fontWeight = FontWeight.Bold,
                                    ),
                                    color = cs.onSurface,
                                )
                                Text(
                                    text = formatProjectRemainingLabel(summary),
                                    style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                                    color = cs.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        }

        // 7. Agenda de Hoje (Tactile Schedule Cards)
        if (todayBlocks.isNotEmpty()) {
            item(key = "timeline_heading") {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Agenda de hoje",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    TextButton(onClick = onReschedule) {
                        Text("Replanejar", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }

            items(todayBlocks, key = { "today_blk_${it.id}" }) { block ->
                val linkedTask = block.refId?.let { tasksById[it] }
                val linkedProject = linkedTask?.projectId?.let { projectsById[it] }
                TactileScheduleCard(
                    block = block,
                    isCurrent = focusBlock?.id == block.id,
                    projectLabel = linkedProject?.name,
                    onClick = { inspectingBlock = block },
                    onToggleDone = { onCompleteBlockSession(block, block.durationMinutes(), null) },
                )
            }
        }
    }
    }

    val readOnlyGoogleBlockIds = remember(state.googleCalendarStatus?.readOnlyBlockIds) {
        state.googleCalendarStatus?.readOnlyBlockIds?.toSet().orEmpty()
    }
    inspectingBlock?.let { block ->
        val linkedTask = block.refId?.let { tasksById[it] }
        val linkedProject = linkedTask?.projectId?.let { projectsById[it] }
        BlockDetailBottomSheet(
            block = block,
            linkedTask = linkedTask,
            linkedProject = linkedProject,
            isGoogleReadOnly = block.isGoogleReadOnly(readOnlyGoogleBlockIds),
            canEditOrDelete = block.canEditOrDeleteDirectly(readOnlyGoogleBlockIds),
            onDismiss = { inspectingBlock = null },
            onStartFocus = { onStartFocus(block) },
            onCompleteBlock = { onCompleteBlockSession(block, block.durationMinutes(), null) },
            onCompleteWholeTask = { onCompleteBlockSession(block, block.durationMinutes(), true) },
            onDelayTask = { extra -> onReportBlockDelay(block, extra) },
            onToggleLock = { onToggleBlockLock(block) },
            onEditFixedBlock = { title, dateLocal, startHhmm, endHhmm ->
                onEditFixedBlock(block.id, title, dateLocal, startHhmm, endHhmm)
            },
            onDeleteFixedBlock = { onDeleteFixedBlock(block.id) },
        )
    }
}

@Composable
private fun HeroFocusCard(
    block: TimeBlock,
    now: Instant,
    projectName: String?,
    onStartFocus: () -> Unit,
    onComplete: () -> Unit,
    onDelay: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val spec = blockColorSpec(block.kind)
    val start = parseInstantOrNull(block.startAt)
    val end = parseInstantOrNull(block.endAt)

    val isLiveNow = start != null && end != null && now >= start && now <= end
    val progress = if (start != null && end != null && end > start) {
        val total = (end - start).inWholeSeconds.coerceAtLeast(1).toFloat()
        val elapsed = (now - start).inWholeSeconds.toFloat()
        if (isLiveNow) (elapsed / total).coerceIn(0.06f, 1f) else 0.04f
    } else {
        0.04f
    }

    val timeStatus = when {
        isLiveNow -> {
            val remMin = ((end - now).inWholeMinutes).toInt().coerceAtLeast(1)
            "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)} · ${formatDurationMinutes(remMin)} rest."
        }
        start != null && start > now -> {
            val untilMin = ((start - now).inWholeMinutes).toInt().coerceAtLeast(1)
            "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)} · em ${formatDurationMinutes(untilMin)}"
        }
        else -> "${formatLocalTime(block.startAt)} – ${formatLocalTime(block.endAt)} · ${formatDurationMinutes(block.durationMinutes())}"
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileHeroCard(accentWash = spec.wash)
            .padding(22.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = timeStatus,
                style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                color = spec.onWash.copy(alpha = 0.78f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(8.dp))
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(spec.accent.copy(alpha = 0.2f))
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = if (isLiveNow) "Em andamento" else "Próximo",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = spec.accent,
                )
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                text = block.title,
                style = MaterialTheme.typography.headlineSmall,
                color = spec.onWash,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (!projectName.isNullOrBlank()) {
                Text(
                    text = projectName,
                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = spec.accent,
                )
            }
        }

        WavyProgressBar(
            progress = progress,
            activeColor = spec.accent,
            trackColor = spec.onWash.copy(alpha = 0.18f),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (block.kind == BlockKind.TASK && block.refId != null) {
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(spec.onWash.copy(alpha = 0.10f))
                        .clickable(onClick = onDelay)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                ) {
                    Text(
                        text = "+1h",
                        style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont),
                        color = spec.onWash,
                    )
                }
            }

            Spacer(Modifier.weight(1f))

            ExpressiveActionButton(
                onClick = onStartFocus,
                containerColor = ext.pillActiveBg,
                contentColor = ext.pillActiveFg,
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
            ) {
                Icon(RoutineIcons.Focus, contentDescription = null, modifier = Modifier.size(17.dp))
                Text("Foco", style = MaterialTheme.typography.labelLarge)
            }

            ExpressiveActionButton(
                onClick = onComplete,
                containerColor = spec.accent,
                contentColor = if (ext.isDark) cs.surface else cs.onPrimary,
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
            ) {
                Icon(RoutineIcons.Check, contentDescription = null, modifier = Modifier.size(17.dp))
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
                        style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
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
