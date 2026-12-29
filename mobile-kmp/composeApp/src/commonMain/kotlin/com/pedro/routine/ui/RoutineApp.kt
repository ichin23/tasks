package com.pedro.routine.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.localDate
import com.pedro.routine.model.parseInstantOrNull
import com.pedro.routine.model.todayLocal
import com.pedro.routine.state.BannerFeedback
import com.pedro.routine.state.RoutineStore
import com.pedro.routine.ui.components.FloatingDockBar
import com.pedro.routine.ui.components.QuickAddSheet
import com.pedro.routine.ui.screens.AgentChatScreen
import com.pedro.routine.ui.screens.FocusSessionScreen
import com.pedro.routine.ui.screens.ProjectsAndCoursesScreen
import com.pedro.routine.ui.screens.SettingsScreen
import com.pedro.routine.ui.screens.TodayScreen
import com.pedro.routine.ui.screens.WeekScreen
import com.pedro.routine.ui.screens.WorkoutSessionScreen
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.RoutineTheme
import com.pedro.routine.ui.theme.atmosphericBackground
import com.pedro.routine.ui.theme.rememberMinuteTickInstant
import com.pedro.routine.ui.theme.tactileCard

enum class PdfPickTarget {
    TIMETABLE,
    WORKOUT,
}

enum class MobileDestination(val label: String) {
    TODAY("Hoje"),
    WEEK("Semana"),
    PLANS("Planos"),
    AGENT("Agente"),
}

@Composable
fun RoutineApp(
    store: RoutineStore,
    onRequestPdfPick: (target: PdfPickTarget, hint: String?) -> Unit,
    platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
    openQuickAddRequestId: Int = 0,
) {
    val state by store.state.collectAsState()
    var destination by remember { mutableStateOf(MobileDestination.TODAY) }
    var showSettings by remember { mutableStateOf(false) }
    var showQuickAdd by remember { mutableStateOf(false) }
    var activeFocusSnapshot by remember { mutableStateOf<TimeBlock?>(null) }
    var plansInitialTab by remember { mutableIntStateOf(0) }
    var focusedProjectId by remember { mutableStateOf<String?>(null) }
    var chatPrefill by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(openQuickAddRequestId) {
        if (openQuickAddRequestId > 0) {
            showSettings = false
            activeFocusSnapshot = null
            showQuickAdd = true
        }
    }

    val pendingCount = state.overview?.pendingProposals?.size ?: 0
    val now = rememberMinuteTickInstant()
    val today = todayLocal()
    val todayBlocks = remember(state.overview?.blocks, today) {
        state.overview?.blocks
            .orEmpty()
            .filter { it.localDate() == today && !it.isSkipped }
            .sortedBy { it.startAt }
    }
    val currentFocusBlock = remember(todayBlocks, now) {
        todayBlocks.firstOrNull { block ->
            val start = parseInstantOrNull(block.startAt)
            val end = parseInstantOrNull(block.endAt)
            block.status != BlockStatus.COMPLETED &&
                block.kind != BlockKind.SLEEP &&
                start != null && end != null &&
                end >= now
        } ?: todayBlocks.firstOrNull { it.status != BlockStatus.COMPLETED && it.kind != BlockKind.SLEEP }
    }

    val workoutOverlayVisible = state.activeWorkoutSession != null || state.workoutFinishSummary != null

    fun handleStartFocusBlock(block: TimeBlock) {
        val dash = state.workoutDashboard
        val linkedHabitId = dash?.activeProgram?.linkedHabitId
        if (block.kind == BlockKind.HABIT && linkedHabitId != null && block.refId == linkedHabitId) {
            val activeSess = dash.activeSession
            val nextTpl = dash.nextWorkout?.template
            when {
                activeSess != null -> {
                    store.resumeActiveWorkout(activeSess.session.id)
                    return
                }
                nextTpl != null -> {
                    store.startWorkoutSession(nextTpl.id)
                    return
                }
            }
        }
        activeFocusSnapshot = block
    }

    // Intercept system back button when Settings is open (FocusSessionScreen & WorkoutSessionScreen handle their own back)
    platformBackHandler(showSettings && activeFocusSnapshot == null && !workoutOverlayVisible) {
        showSettings = false
    }

    RoutineTheme(darkTheme = state.config.darkTheme) {
        val density = LocalDensity.current
        val isImeVisible = WindowInsets.ime.getBottom(density) > 0
        val dockVisible = !showSettings && activeFocusSnapshot == null && !workoutOverlayVisible && !isImeVisible

        Box(
            modifier = Modifier
                .fillMaxSize()
                .atmosphericBackground(),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding(),
            ) {
                if (showSettings) {
                    SettingsScreen(
                        state = state,
                        onBack = { showSettings = false },
                        onSaveConfig = { store.updateConfig(it, testAfterSave = true) },
                        onSetDarkTheme = { store.setDarkTheme(it) },
                        onToggleHideSleep = { store.toggleHideSleepInWeek() },
                    )
                } else {
                    when (destination) {
                        MobileDestination.TODAY -> TodayScreen(
                            state = state,
                            onRefresh = { store.refreshAll() },
                            onUndo = { store.undoLastChange() },
                            onReschedule = { store.rescheduleNow() },
                            onCompleteBlockSession = { block, mins, wholeTask ->
                                store.completeBlockSession(block, mins, wholeTask)
                            },
                            onReportBlockDelay = { block, extra ->
                                val taskId = block.refId
                                if (taskId != null) {
                                    store.reportTaskDelay(taskId, extraMinutes = extra)
                                }
                            },
                            onToggleBlockLock = { block -> store.setBlockLocked(block.id, !block.isLocked) },
                            onStartFocus = { block -> handleStartFocusBlock(block) },
                            onApproveProposal = { prop -> store.approveProposal(prop) },
                            onRejectProposal = { id -> store.rejectProposal(id) },
                            onOpenSettings = { showSettings = true },
                            onOpenCoursesPdf = {
                                plansInitialTab = 2
                                destination = MobileDestination.PLANS
                            },
                            onOpenProject = { projId ->
                                focusedProjectId = projId
                                plansInitialTab = 0
                                destination = MobileDestination.PLANS
                            },
                            onOpenPlansTab = { tabIdx ->
                                plansInitialTab = tabIdx.coerceIn(0, 3)
                                destination = MobileDestination.PLANS
                            },
                            onStartWorkoutTemplate = { tplId -> store.startWorkoutSession(tplId) },
                            onResumeWorkoutSession = { sid -> store.resumeActiveWorkout(sid) },
                        )

                        MobileDestination.WEEK -> WeekScreen(
                            state = state,
                            onShiftWeek = { store.shiftWeek(it) },
                            onResetWeek = { store.resetToCurrentWeek() },
                            onSelectDate = { store.selectDate(it) },
                            onToggleHideSleep = { store.toggleHideSleepInWeek() },
                            onToggleBlockLock = { block -> store.setBlockLocked(block.id, !block.isLocked) },
                            onCompleteBlockSession = { block, mins, wholeTask ->
                                store.completeBlockSession(block, mins, wholeTask)
                            },
                            onReportBlockDelay = { block, extra ->
                                val taskId = block.refId
                                if (taskId != null) {
                                    store.reportTaskDelay(taskId, extraMinutes = extra)
                                }
                            },
                            onStartFocus = { block -> handleStartFocusBlock(block) },
                        )

                        MobileDestination.PLANS -> ProjectsAndCoursesScreen(
                            state = state,
                            initialTab = plansInitialTab,
                            focusedProjectId = focusedProjectId,
                            platformBackHandler = platformBackHandler,
                            onFocusedProjectConsumed = { focusedProjectId = null },
                            onCreateProject = { name, prio -> store.createProject(name, prio) },
                            onUpdateProjectPriority = { id, prio -> store.updateProjectPriority(id, prio) },
                            onCreateTask = { projectId, title, mins -> store.createTask(projectId, title, mins) },
                            onMarkTaskDone = { taskId -> store.reportTaskDone(taskId) },
                            onReportTaskDelay = { taskId -> store.reportTaskDelay(taskId, 60) },
                            onAskAgentBreakdown = { project ->
                                chatPrefill = "Quebre o projeto \"${project.name}\" em subtarefas executáveis com estimativas e encaixe na minha semana."
                                destination = MobileDestination.AGENT
                            },
                            onCreateHabit = { name, mins, target -> store.createHabit(name, mins, target) },
                            onPickPdf = { hint -> onRequestPdfPick(PdfPickTarget.TIMETABLE, hint) },
                            onUpdateTimetable = { store.updateEditingTimetable(it) },
                            onConfirmPdfProposal = { prop, tt -> store.approveProposal(prop, tt) },
                            onRejectProposal = { id -> store.rejectProposal(id) },
                            onPickWorkoutPdf = { onRequestPdfPick(PdfPickTarget.WORKOUT, null) },
                            onActivateWorkoutProgram = { pid, startOrder, hid ->
                                store.activateWorkoutProgram(pid, startOrder, hid)
                            },
                            onDeleteWorkoutProgram = { pid -> store.deleteWorkoutProgram(pid) },
                            onUpdateWorkoutProgramSettings = { pid, order, updHabit, hid ->
                                store.updateWorkoutProgramSettings(pid, order, updHabit, hid)
                            },
                            onStartWorkout = { tplId -> store.startWorkoutSession(tplId) },
                            onResumeWorkout = { sid -> store.resumeActiveWorkout(sid) },
                            onLoadExerciseHistory = { key -> store.loadExerciseHistory(key) },
                            onCloseExerciseHistory = { store.clearSelectedExerciseHistory() },
                            onOpenCompletedSession = { sid -> store.openCompletedSessionForEdit(sid) },
                            onCloseEditingSession = { store.closeEditingCompletedSession() },
                            onUpsertCompletedSet = { sid, exId, setNum, w, r, note, done ->
                                store.upsertWorkoutSet(sid, exId, setNum, w, r, note, done)
                            },
                            onDeleteCompletedSession = { sid -> store.deleteWorkoutSession(sid) },
                        )

                        MobileDestination.AGENT -> AgentChatScreen(
                            state = state,
                            prefillPrompt = chatPrefill,
                            onPrefillConsumed = { chatPrefill = null },
                            onSendMessage = { store.sendChat(it) },
                            onUndo = { store.undoLastChange() },
                            onReschedule = { store.rescheduleNow() },
                            onPickPdf = { onRequestPdfPick(PdfPickTarget.TIMETABLE, null) },
                        )
                    }
                }
            }

            // Floating Pill Dock + Detached `+` Quick-Add Button
            AnimatedVisibility(
                visible = dockVisible,
                enter = fadeIn() + slideInVertically { it },
                exit = fadeOut() + slideOutVertically { it },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 12.dp),
            ) {
                FloatingDockBar(
                    selected = destination,
                    pendingProposalCount = pendingCount,
                    onSelect = { destination = it },
                    onQuickAdd = { showQuickAdd = true },
                )
            }

            // Full-screen Focus Session Overlay (snapshot-backed so SSE reschedules never drop active focus)
            val activeFocusBlock = remember(activeFocusSnapshot, state.overview?.blocks) {
                activeFocusSnapshot?.let { snap ->
                    state.overview?.blocks?.firstOrNull { it.id == snap.id } ?: snap
                }
            }
            AnimatedVisibility(
                visible = activeFocusBlock != null,
                enter = fadeIn() + slideInVertically { it / 6 },
                exit = fadeOut() + slideOutVertically { it / 6 },
            ) {
                activeFocusBlock?.let { focusBlk ->
                    val linkedTask = focusBlk.refId?.let { tid ->
                        state.overview?.tasks?.firstOrNull { it.id == tid }
                    }
                    val linkedProject = linkedTask?.projectId?.let { pid ->
                        state.overview?.projects?.firstOrNull { it.id == pid }
                    }
                    FocusSessionScreen(
                        block = focusBlk,
                        linkedTask = linkedTask,
                        linkedProject = linkedProject,
                        platformBackHandler = platformBackHandler,
                        onClose = { activeFocusSnapshot = null },
                        onSavePartialProgress = { taskId, mins ->
                            store.saveTaskPartialFocus(taskId, mins)
                        },
                        onCompleteSession = { blk, mins, wholeTask ->
                            store.completeBlockSession(blk, mins, wholeTask)
                            activeFocusSnapshot = null
                        },
                    )
                }
            }

            // Full-screen Guided Workout Session Overlay
            AnimatedVisibility(
                visible = workoutOverlayVisible,
                enter = fadeIn() + slideInVertically { it / 6 },
                exit = fadeOut() + slideOutVertically { it / 6 },
            ) {
                val activeSess = state.activeWorkoutSession
                WorkoutSessionScreen(
                    session = activeSess,
                    finishSummary = state.workoutFinishSummary,
                    platformBackHandler = platformBackHandler,
                    onMinimize = { store.minimizeActiveWorkout() },
                    onUpsertSet = { exId, setNum, weight, reps, note, done ->
                        activeSess?.let { s ->
                            store.upsertWorkoutSet(s.session.id, exId, setNum, weight, reps, note, done)
                        }
                    },
                    onDeleteSet = { setId ->
                        activeSess?.let { s -> store.deleteWorkoutSet(s.session.id, setId) }
                    },
                    onBlockAction = { blockId, action, reason ->
                        activeSess?.let { s ->
                            store.applyWorkoutBlockAction(s.session.id, blockId, action, reason)
                        }
                    },
                    onFinishSession = { abandon, notes ->
                        activeSess?.let { s -> store.finishWorkoutSession(s.session.id, abandon, notes) }
                    },
                    onDismissFinishSummary = { store.dismissWorkoutFinishSummary() },
                )
            }

            // Contextual feedback banner with Undo (rendered ABOVE full-screen overlays so mid-workout errors/toasts are visible)
            AnimatedVisibility(
                visible = state.banner != null,
                enter = fadeIn() + slideInVertically { -it },
                exit = fadeOut() + slideOutVertically { -it },
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            ) {
                state.banner?.let { banner ->
                    FeedbackBannerBar(
                        banner = banner,
                        onUndo = {
                            store.undoLastChange()
                            store.dismissBanner()
                        },
                        onDismiss = { store.dismissBanner() },
                    )
                }
            }

            if (showQuickAdd) {
                QuickAddSheet(
                    projects = state.overview?.projects.orEmpty(),
                    currentFocusBlock = currentFocusBlock,
                    onDismiss = { showQuickAdd = false },
                    onCreateTask = { projectId, title, mins -> store.createTask(projectId, title, mins) },
                    onSendAgentPrompt = { prompt ->
                        store.sendChat(prompt)
                        destination = MobileDestination.AGENT
                    },
                    onCreateProject = { name, prio -> store.createProject(name, prio) },
                    onCreateHabit = { name, mins, target -> store.createHabit(name, mins, target) },
                    onPickPdf = { onRequestPdfPick(PdfPickTarget.TIMETABLE, null) },
                    onStartFocus = { block -> handleStartFocusBlock(block) },
                )
            }
        }
    }
}

@Composable
private fun FeedbackBannerBar(
    banner: BannerFeedback,
    onUndo: () -> Unit,
    onDismiss: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val bg = if (banner.isError) cs.errorContainer else cs.surfaceContainerHigh
    val fg = if (banner.isError) cs.onErrorContainer else cs.onSurface

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(
                shape = RoundedCornerShape(RoutineRadius.LG),
                backgroundColor = bg,
                elevation = 8.dp,
            )
            .padding(start = 16.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            text = banner.message,
            style = MaterialTheme.typography.bodySmall,
            color = fg,
            modifier = Modifier.weight(1f),
        )
        if (banner.showUndo) {
            TextButton(onClick = onUndo) {
                Text("Desfazer", color = cs.primary, style = MaterialTheme.typography.labelLarge)
            }
        }
        IconButton(onClick = onDismiss) {
            Icon(
                imageVector = RoutineIcons.Close,
                contentDescription = "Fechar aviso",
                tint = fg.copy(alpha = 0.75f),
                modifier = Modifier.size(18.dp),
            )
        }
    }
}
