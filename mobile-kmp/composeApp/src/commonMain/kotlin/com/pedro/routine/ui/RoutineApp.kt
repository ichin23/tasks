package com.pedro.routine.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.AppModule
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.localDate
import com.pedro.routine.model.parseInstantOrNull
import com.pedro.routine.model.todayLocal
import com.pedro.routine.notifications.LocalNotificationPrefs
import com.pedro.routine.state.BannerFeedback
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineStore
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.components.FloatingDockBar
import com.pedro.routine.ui.components.ModuleDisabledScreenShell
import com.pedro.routine.ui.components.PerspectiveDrawerScaffold
import com.pedro.routine.ui.components.QuickAddSheet
import com.pedro.routine.ui.screens.AgentChatScreen
import com.pedro.routine.ui.screens.FocusSessionScreen
import com.pedro.routine.ui.screens.HydrationScreen
import com.pedro.routine.ui.screens.MediaListsScreen
import com.pedro.routine.ui.screens.ProjectsAndCoursesScreen
import com.pedro.routine.ui.screens.LocalNotificationUiState
import com.pedro.routine.ui.screens.SettingsScreen
import com.pedro.routine.ui.screens.TodayScreen
import com.pedro.routine.ui.screens.WeekScreen
import com.pedro.routine.ui.screens.WelcomeOnboardingScreen
import com.pedro.routine.ui.screens.WorkoutSessionScreen
import com.pedro.routine.ui.screens.WorkoutsScreen
import com.pedro.routine.ui.theme.ExpressiveSprings
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.RoutineTheme
import com.pedro.routine.ui.theme.atmosphericBackground
import com.pedro.routine.ui.theme.rememberMinuteTickInstant
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono

enum class PdfPickTarget {
    TIMETABLE,
    WORKOUT,
}

enum class AppDestination(val label: String) {
    TODAY("Hoje"),
    WEEK("Semana"),
    AGENT("Agente"),
    PLANS("Planos"),
    WORKOUTS("Academia"),
    LISTS("Listas"),
    HYDRATION("Hidratação"),
}

enum class DockDestination(val label: String, val destination: AppDestination) {
    TODAY("Hoje", AppDestination.TODAY),
    WEEK("Semana", AppDestination.WEEK),
    AGENT("Agente", AppDestination.AGENT),
}

private fun AppDestination.toDockOrNull(): DockDestination? = when (this) {
    AppDestination.TODAY -> DockDestination.TODAY
    AppDestination.WEEK -> DockDestination.WEEK
    AppDestination.AGENT -> DockDestination.AGENT
    AppDestination.PLANS, AppDestination.WORKOUTS, AppDestination.LISTS, AppDestination.HYDRATION -> null
}

@Composable
fun RoutineApp(
    store: RoutineStore,
    onRequestPdfPick: (target: PdfPickTarget, hint: String?) -> Unit,
    platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
    openQuickAddRequestId: Int = 0,
    openHydrationRequestId: Int = 0,
    googleOAuthReturnId: Int = 0,
    onOpenExternalUrl: (String) -> Unit = {},
    onRequestNativeGoogleSignIn: (
        (
            serverClientId: String,
            onAuthCode: (String) -> Unit,
            onFallbackWeb: () -> Unit,
        ) -> Unit
    )? = null,
    localNotificationUiState: LocalNotificationUiState? = null,
    onToggleLocalNotifications: (Boolean) -> Unit = {},
    onUpdateLocalNotificationPrefs: ((LocalNotificationPrefs) -> LocalNotificationPrefs) -> Unit = {},
    onSendTestNotification: () -> Unit = {},
    onSyncNotificationsNow: () -> Unit = {},
    onOpenNotificationSettings: () -> Unit = {},
    onOpenExactAlarmSettings: () -> Unit = {},
) {
    val state by store.state.collectAsState()
    var destination by remember { mutableStateOf(AppDestination.TODAY) }
    var drawerOpen by remember { mutableStateOf(false) }
    var showSettings by remember { mutableStateOf(false) }
    var showOnboarding by remember { mutableStateOf(false) }
    var showQuickAdd by remember { mutableStateOf(false) }
    var showUndoConfirmDialog by remember { mutableStateOf(false) }
    var activeFocusSnapshot by remember { mutableStateOf<TimeBlock?>(null) }
    var plansInitialTab by remember { mutableIntStateOf(0) }
    var focusedProjectId by remember { mutableStateOf<String?>(null) }
    var chatPrefill by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(openQuickAddRequestId) {
        if (openQuickAddRequestId > 0) {
            drawerOpen = false
            showSettings = false
            activeFocusSnapshot = null
            showQuickAdd = true
        }
    }

    LaunchedEffect(openHydrationRequestId) {
        if (openHydrationRequestId > 0) {
            drawerOpen = false
            showSettings = false
            activeFocusSnapshot = null
            showQuickAdd = false
            destination = AppDestination.HYDRATION
            store.refreshHydration()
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

    val modules = state.effectiveModules
    val onboardingVisible = !state.config.onboardingCompleted || showOnboarding
    val workoutOverlayVisible = state.activeWorkoutSession != null || state.workoutFinishSummary != null
    val fullScreenOverlayVisible = onboardingVisible || showSettings || activeFocusSnapshot != null || workoutOverlayVisible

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

    // Back button closes drawer first, then Settings or reopened Onboarding
    platformBackHandler(drawerOpen && !fullScreenOverlayVisible) {
        drawerOpen = false
    }
    platformBackHandler(showOnboarding && state.config.onboardingCompleted) {
        showOnboarding = false
    }
    platformBackHandler(showSettings && !onboardingVisible && activeFocusSnapshot == null && !workoutOverlayVisible) {
        showSettings = false
    }

    RoutineTheme(darkTheme = state.config.darkTheme) {
        val density = LocalDensity.current
        val isImeVisible = WindowInsets.ime.getBottom(density) > 0
        val dockVisible = !fullScreenOverlayVisible && !isImeVisible

        Box(modifier = Modifier.fillMaxSize()) {
            // Layer 1 + Layer 2: Scaled Perspective Drawer + Active Screen + Floating Dock
            PerspectiveDrawerScaffold(
                isOpen = drawerOpen && !fullScreenOverlayVisible,
                gesturesEnabled = !fullScreenOverlayVisible,
                onOpenChange = { drawerOpen = it },
                drawerContent = {
                    RoutineDrawerMenu(
                        state = state,
                        selected = destination,
                        pendingProposalCount = pendingCount,
                        onSelectDestination = { target ->
                            destination = target
                            drawerOpen = false
                        },
                        onOpenSettings = {
                            drawerOpen = false
                            showSettings = true
                        },
                    )
                },
            ) {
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
                        when (destination) {
                            AppDestination.TODAY -> TodayScreen(
                                state = state,
                                onOpenDrawer = { drawerOpen = true },
                                onRefresh = { store.refreshAll() },
                                onUndo = { showUndoConfirmDialog = true },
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
                                onEditFixedBlock = { id, title, dateLocal, startHhmm, endHhmm ->
                                    store.updateFixedBlock(id, title, dateLocal, startHhmm, endHhmm)
                                },
                                onDeleteFixedBlock = { id -> store.deleteFixedBlock(id) },
                                onStartFocus = { block -> handleStartFocusBlock(block) },
                                onApproveProposal = { prop -> store.approveProposal(prop) },
                                onRejectProposal = { id -> store.rejectProposal(id) },
                                onOpenSettings = { showSettings = true },
                                onOpenCoursesPdf = {
                                    plansInitialTab = 2
                                    destination = AppDestination.PLANS
                                },
                                onOpenProject = { projId ->
                                    focusedProjectId = projId
                                    plansInitialTab = 0
                                    destination = AppDestination.PLANS
                                },
                                onOpenPlansTab = { tabIdx ->
                                    plansInitialTab = tabIdx.coerceIn(0, 2)
                                    destination = AppDestination.PLANS
                                },
                                onOpenWorkouts = { destination = AppDestination.WORKOUTS },
                                onOpenLists = { destination = AppDestination.LISTS },
                                onOpenHydration = { destination = AppDestination.HYDRATION },
                                onLogWater = { ml -> store.logWater(ml) },
                                localNotificationUiState = localNotificationUiState,
                                onAskMediaRecommendation = { prompt ->
                                    chatPrefill = prompt
                                    destination = AppDestination.AGENT
                                },
                                onStartWorkoutTemplate = { tplId -> store.startWorkoutSession(tplId) },
                                onResumeWorkoutSession = { sid -> store.resumeActiveWorkout(sid) },
                            )

                            AppDestination.WEEK -> WeekScreen(
                                state = state,
                                onOpenDrawer = { drawerOpen = true },
                                onRefresh = { store.refreshAll() },
                                onShiftWeek = { store.shiftWeek(it) },
                                onResetWeek = { store.resetToCurrentWeek() },
                                onSelectDate = { store.selectDate(it) },
                                onToggleHideSleep = { store.toggleHideSleepInWeek() },
                                onToggleBlockLock = { block -> store.setBlockLocked(block.id, !block.isLocked) },
                                onEditFixedBlock = { id, title, dateLocal, startHhmm, endHhmm ->
                                    store.updateFixedBlock(id, title, dateLocal, startHhmm, endHhmm)
                                },
                                onDeleteFixedBlock = { id -> store.deleteFixedBlock(id) },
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

                            AppDestination.PLANS -> ProjectsAndCoursesScreen(
                                state = state,
                                initialTab = plansInitialTab,
                                focusedProjectId = focusedProjectId,
                                onFocusedProjectConsumed = { focusedProjectId = null },
                                onOpenDrawer = { drawerOpen = true },
                                onCreateProject = { name, prio -> store.createProject(name, prio) },
                                onUpdateProjectPriority = { id, prio -> store.updateProjectPriority(id, prio) },
                                onCreateTask = { projectId, title, mins -> store.createTask(projectId, title, mins) },
                                onMarkTaskDone = { taskId -> store.reportTaskDone(taskId) },
                                onReportTaskDelay = { taskId -> store.reportTaskDelay(taskId, 60) },
                                onAskAgentBreakdown = { project ->
                                    chatPrefill = "Quebre o projeto \"${project.name}\" em subtarefas executáveis com estimativas e encaixe na minha semana."
                                    destination = AppDestination.AGENT
                                },
                                onCreateHabit = { name, mins, target -> store.createHabit(name, mins, target) },
                                onPickPdf = { hint -> onRequestPdfPick(PdfPickTarget.TIMETABLE, hint) },
                                onUpdateTimetable = { store.updateEditingTimetable(it) },
                                onConfirmPdfProposal = { prop, tt -> store.approveProposal(prop, tt) },
                                onRejectProposal = { id -> store.rejectProposal(id) },
                                onEnableModule = { mod -> store.setModuleEnabled(mod, true) },
                            )

                            AppDestination.WORKOUTS -> AnimatedContent(
                                targetState = modules.workouts,
                                transitionSpec = {
                                    fadeIn(ExpressiveSprings.fastEffects()) togetherWith
                                        fadeOut(ExpressiveSprings.fastEffects())
                                },
                                label = "workouts_gate",
                            ) { enabled ->
                                if (!enabled) {
                                    ModuleDisabledScreenShell(
                                        module = AppModule.WORKOUTS,
                                        onOpenDrawer = { drawerOpen = true },
                                        onEnable = { store.setModuleEnabled(AppModule.WORKOUTS, true) },
                                    )
                                } else {
                                    WorkoutsScreen(
                                        state = state,
                                        platformBackHandler = platformBackHandler,
                                        onOpenDrawer = { drawerOpen = true },
                                        onPickWorkoutPdf = { onRequestPdfPick(PdfPickTarget.WORKOUT, null) },
                                        onActivateProgram = { pid, startOrder, hid ->
                                            store.activateWorkoutProgram(pid, startOrder, hid)
                                        },
                                        onDeleteProgram = { pid -> store.deleteWorkoutProgram(pid) },
                                        onUpdateProgramSettings = { pid, order, updHabit, hid ->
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
                                }
                            }

                            AppDestination.LISTS -> AnimatedContent(
                                targetState = modules.lists,
                                transitionSpec = {
                                    fadeIn(ExpressiveSprings.fastEffects()) togetherWith
                                        fadeOut(ExpressiveSprings.fastEffects())
                                },
                                label = "lists_gate",
                            ) { enabled ->
                                if (!enabled) {
                                    ModuleDisabledScreenShell(
                                        module = AppModule.LISTS,
                                        onOpenDrawer = { drawerOpen = true },
                                        onEnable = { store.setModuleEnabled(AppModule.LISTS, true) },
                                    )
                                } else {
                                    MediaListsScreen(
                                        state = state,
                                        onOpenDrawer = { drawerOpen = true },
                                        onCreateItem = { kind, title, reason, url, tags ->
                                            store.createMediaItem(kind, title, reason, url, tags)
                                        },
                                        onUpdateItem = { id, kind, title, reason, url, tags, status ->
                                            store.updateMediaItem(id, kind, title, reason, url, tags, status)
                                        },
                                        onSetStatus = { id, status -> store.setMediaItemStatus(id, status) },
                                        onDeleteItem = { id -> store.deleteMediaItem(id) },
                                        onAskRecommendation = { prompt ->
                                            chatPrefill = prompt
                                            destination = AppDestination.AGENT
                                        },
                                    )
                                }
                            }

                            AppDestination.HYDRATION -> AnimatedContent(
                                targetState = modules.hydration,
                                transitionSpec = {
                                    fadeIn(ExpressiveSprings.fastEffects()) togetherWith
                                        fadeOut(ExpressiveSprings.fastEffects())
                                },
                                label = "hydration_gate",
                            ) { enabled ->
                                if (!enabled) {
                                    ModuleDisabledScreenShell(
                                        module = AppModule.HYDRATION,
                                        onOpenDrawer = { drawerOpen = true },
                                        onEnable = { store.setModuleEnabled(AppModule.HYDRATION, true) },
                                    )
                                } else {
                                    HydrationScreen(
                                        status = state.hydration,
                                        isLoading = state.isLoading,
                                        localNotificationUiState = localNotificationUiState,
                                        onOpenDrawer = { drawerOpen = true },
                                        onRefresh = { store.refreshHydration(showLoading = true) },
                                        onLogWater = { ml -> store.logWater(ml) },
                                        onDeleteLog = { id -> store.deleteWaterLog(id) },
                                        onUpdateSettings = { req -> store.updateHydrationSettings(req) },
                                    )
                                }
                            }

                            AppDestination.AGENT -> AnimatedContent(
                                targetState = modules.agent,
                                transitionSpec = {
                                    fadeIn(ExpressiveSprings.fastEffects()) togetherWith
                                        fadeOut(ExpressiveSprings.fastEffects())
                                },
                                label = "agent_gate",
                            ) { enabled ->
                                if (!enabled) {
                                    ModuleDisabledScreenShell(
                                        module = AppModule.AGENT,
                                        onOpenDrawer = { drawerOpen = true },
                                        onEnable = { store.setModuleEnabled(AppModule.AGENT, true) },
                                    )
                                } else {
                                    AgentChatScreen(
                                        state = state,
                                        prefillPrompt = chatPrefill,
                                        onPrefillConsumed = { chatPrefill = null },
                                        onOpenDrawer = { drawerOpen = true },
                                        onSendMessage = { store.sendChat(it) },
                                        onUndo = { showUndoConfirmDialog = true },
                                        onReschedule = { store.rescheduleNow() },
                                        onPickPdf = { onRequestPdfPick(PdfPickTarget.TIMETABLE, null) },
                                    )
                                }
                            }
                        }
                    }

                    // Floating 3-Tab Pill Dock + Detached `+` Quick-Add Button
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
                            selected = destination.toDockOrNull(),
                            pendingProposalCount = pendingCount,
                            onSelect = { destination = it.destination },
                            onQuickAdd = { showQuickAdd = true },
                            agentEnabled = modules.agent,
                        )
                    }
                }
            }

            // Layer 3: Full-Screen Overlays (rendered ABOVE PerspectiveDrawerScaffold)
            AnimatedVisibility(
                visible = showSettings,
                enter = fadeIn() + slideInVertically { it / 8 },
                exit = fadeOut() + slideOutVertically { it / 8 },
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .atmosphericBackground()
                        .statusBarsPadding(),
                ) {
                    SettingsScreen(
                        state = state,
                        onBack = { showSettings = false },
                        onSaveConfig = { store.updateConfig(it, testAfterSave = true) },
                        onSetDarkTheme = { store.setDarkTheme(it) },
                        onToggleHideSleep = { store.toggleHideSleepInWeek() },
                        onSetAutoReschedule = { store.setAutoRescheduleEnabled(it) },
                        onToggleModule = { mod, enabled -> store.setModuleEnabled(mod, enabled) },
                        onToggleHydrationReminders = { enabled ->
                            store.updateHydrationSettings(
                                com.pedro.routine.model.UpdateHydrationSettingsRequest(enabled = enabled),
                            )
                        },
                        onReopenOnboarding = {
                            showSettings = false
                            showOnboarding = true
                        },
                        onConnectGoogleCalendar = {
                            val startWeb = {
                                store.requestGoogleAuthUrl { authUrl -> onOpenExternalUrl(authUrl) }
                            }
                            if (onRequestNativeGoogleSignIn != null) {
                                store.resolveGoogleOAuthClientId { clientId ->
                                    if (clientId != null) {
                                        onRequestNativeGoogleSignIn(
                                            clientId,
                                            { code -> store.exchangeGoogleAuthCode(code) },
                                            startWeb,
                                        )
                                    } else {
                                        startWeb()
                                    }
                                }
                            } else {
                                startWeb()
                            }
                        },
                        onRefreshGoogleCalendars = { store.refreshGoogleCalendars() },
                        onSyncGoogleCalendar = { store.syncGoogleCalendarNow() },
                        onUpdateGoogleCalendarSettings = { req ->
                            store.updateGoogleCalendarSettings(req)
                        },
                        onDisconnectGoogleCalendar = { delPushed, remPulled ->
                            store.disconnectGoogleCalendar(delPushed, remPulled)
                        },
                        localNotificationUiState = localNotificationUiState,
                        onToggleLocalNotifications = onToggleLocalNotifications,
                        onUpdateLocalNotificationPrefs = onUpdateLocalNotificationPrefs,
                        onSendTestNotification = onSendTestNotification,
                        onSyncNotificationsNow = onSyncNotificationsNow,
                        onOpenNotificationSettings = onOpenNotificationSettings,
                        onOpenExactAlarmSettings = onOpenExactAlarmSettings,
                    )
                }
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

            // Contextual feedback banner with Undo (rendered ABOVE drawer and full-screen overlays)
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
                        onUndo = { showUndoConfirmDialog = true },
                        onDismiss = { store.dismissBanner() },
                    )
                }
            }

            // Full-screen Welcome / Onboarding Wizard (first launch or reopened from Settings)
            AnimatedVisibility(
                visible = onboardingVisible,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                WelcomeOnboardingScreen(
                    state = state,
                    canDismiss = state.config.onboardingCompleted,
                    googleOAuthReturnId = googleOAuthReturnId,
                    onDismiss = { showOnboarding = false },
                    onPreviewDarkTheme = { store.setDarkTheme(it) },
                    onProbeConnection = { url, tok -> store.probeOnboardingConnection(url, tok) },
                    onRefreshGoogleStatus = { url, tok ->
                        store.refreshGoogleCalendarStatus(url, tok)
                    },
                    onConnectGoogleCalendar = { url, tok ->
                        val startWeb = {
                            store.requestGoogleAuthUrl(url, tok) { authUrl ->
                                onOpenExternalUrl(authUrl)
                            }
                        }
                        if (onRequestNativeGoogleSignIn != null) {
                            store.resolveGoogleOAuthClientId(url, tok) { clientId ->
                                if (clientId != null) {
                                    onRequestNativeGoogleSignIn(
                                        clientId,
                                        { code -> store.exchangeGoogleAuthCode(code, url, tok) },
                                        startWeb,
                                    )
                                } else {
                                    startWeb()
                                }
                            }
                        } else {
                            startWeb()
                        }
                    },
                    onSaveGooglePreferences = { url, tok, req, syncAfter ->
                        store.updateGoogleCalendarSettings(
                            req = req,
                            syncAfter = syncAfter,
                            serverUrlOverride = url,
                            authTokenOverride = tok,
                        )
                    },
                    onComplete = { url, tok, dark, hideSleep, autoResched, selectedMods ->
                        showOnboarding = false
                        store.completeOnboarding(
                            serverUrl = url,
                            authToken = tok,
                            darkTheme = dark,
                            hideSleepInWeek = hideSleep,
                            autoRescheduleEnabled = autoResched,
                            modules = selectedMods,
                        )
                    },
                    localNotificationUiState = localNotificationUiState,
                    onToggleLocalNotifications = onToggleLocalNotifications,
                    onOpenNotificationSettings = onOpenNotificationSettings,
                )
            }

            if (showQuickAdd && !onboardingVisible) {
                QuickAddSheet(
                    projects = state.overview?.projects.orEmpty(),
                    currentFocusBlock = currentFocusBlock,
                    modules = modules,
                    onDismiss = { showQuickAdd = false },
                    onCreateTask = { projectId, title, mins -> store.createTask(projectId, title, mins) },
                    onCreateMediaItem = { kind, title, reason, url, tags ->
                        store.createMediaItem(kind, title, reason, url, tags)
                    },
                    onSendAgentPrompt = { prompt ->
                        store.sendChat(prompt)
                        destination = AppDestination.AGENT
                    },
                    onCreateProject = { name, prio -> store.createProject(name, prio) },
                    onCreateHabit = { name, mins, target -> store.createHabit(name, mins, target) },
                    onPickPdf = { onRequestPdfPick(PdfPickTarget.TIMETABLE, null) },
                    onStartFocus = { block -> handleStartFocusBlock(block) },
                    onOpenSettings = { showSettings = true },
                )
            }

            if (showUndoConfirmDialog) {
                val latestSummary = state.overview?.recentChangesets
                    ?.firstOrNull { !it.reverted }
                    ?.summaryPt
                    ?.takeIf { it.isNotBlank() }
                AlertDialog(
                    onDismissRequest = { showUndoConfirmDialog = false },
                    title = { Text("Desfazer última alteração?") },
                    text = {
                        Text(
                            if (latestSummary != null) {
                                "Isso vai reverter a última alteração na agenda:\n\"$latestSummary\""
                            } else {
                                "Tem certeza que deseja desfazer a última alteração na sua agenda?"
                            },
                        )
                    },
                    confirmButton = {
                        TextButton(
                            onClick = {
                                showUndoConfirmDialog = false
                                store.undoLastChange()
                                store.dismissBanner()
                            },
                        ) {
                            Text("Desfazer", color = MaterialTheme.colorScheme.error)
                        }
                    },
                    dismissButton = {
                        TextButton(onClick = { showUndoConfirmDialog = false }) {
                            Text("Cancelar")
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun RoutineDrawerMenu(
    state: RoutineUiState,
    selected: AppDestination,
    pendingProposalCount: Int,
    onSelectDestination: (AppDestination) -> Unit,
    onOpenSettings: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val activeProjectsCount = remember(state.overview?.projects) {
        state.overview?.projects.orEmpty().count { it.status == ProjectStatus.ACTIVE }
    }
    val nextWorkoutBadge = state.workoutDashboard?.nextWorkout?.template?.let { "Treino ${it.code}" }
    val activeListsCount = state.mediaCounts.totalActive

    Column(
        modifier = Modifier
            .fillMaxHeight()
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(horizontal = 18.dp, vertical = 22.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            // App Identity + Server Status
            Column(
                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "Linity",
                    style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Bold),
                    color = cs.onSurface,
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
                    val statusLabel = when (state.connectionStatus) {
                        ConnectionStatus.ONLINE -> "Servidor conectado"
                        ConnectionStatus.CONNECTING -> "Sincronizando..."
                        ConnectionStatus.OFFLINE -> "Offline"
                        ConnectionStatus.UNCONFIGURED -> "Não configurado"
                    }
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(dotColor),
                    )
                    Text(
                        text = statusLabel,
                        style = MaterialTheme.typography.labelMedium,
                        color = cs.onSurfaceVariant,
                    )
                }
            }

            Spacer(Modifier.height(10.dp))

            DrawerNavRow(
                label = "Hoje",
                subtitle = "Resumo e agenda",
                icon = RoutineIcons.today(filled = selected == AppDestination.TODAY),
                selected = selected == AppDestination.TODAY,
                badge = if (pendingProposalCount > 0) "$pendingProposalCount" else null,
                onClick = { onSelectDestination(AppDestination.TODAY) },
            )

            Spacer(Modifier.height(6.dp))
            HorizontalDivider(color = ext.divider, modifier = Modifier.padding(horizontal = 8.dp))
            Spacer(Modifier.height(4.dp))

            Text(
                text = "ÁREAS",
                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                color = cs.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 2.dp),
            )

            val modules = state.effectiveModules
            val plansSubtitle = buildList {
                if (modules.projects) add("Projetos")
                if (modules.habits) add("Hábitos")
                if (modules.courses) add("Aulas")
            }.joinToString(" · ").ifBlank { "Desativada" }

            DrawerNavRow(
                label = "Planos",
                subtitle = plansSubtitle,
                icon = RoutineIcons.projects(filled = selected == AppDestination.PLANS),
                selected = selected == AppDestination.PLANS,
                muted = !modules.anyPlanSubmoduleEnabled,
                badge = when {
                    !modules.anyPlanSubmoduleEnabled -> "Off"
                    modules.projects && activeProjectsCount > 0 -> "$activeProjectsCount"
                    else -> null
                },
                onClick = { onSelectDestination(AppDestination.PLANS) },
            )

            DrawerNavRow(
                label = "Academia",
                subtitle = "Treinos e cargas",
                icon = RoutineIcons.Dumbbell,
                selected = selected == AppDestination.WORKOUTS,
                muted = !modules.workouts,
                badge = if (modules.workouts) nextWorkoutBadge else "Off",
                onClick = { onSelectDestination(AppDestination.WORKOUTS) },
            )

            DrawerNavRow(
                label = "Listas",
                subtitle = "Ler · Ouvir · Assistir",
                icon = RoutineIcons.lists(filled = selected == AppDestination.LISTS),
                selected = selected == AppDestination.LISTS,
                muted = !modules.lists,
                badge = when {
                    !modules.lists -> "Off"
                    activeListsCount > 0 -> "$activeListsCount"
                    else -> null
                },
                onClick = { onSelectDestination(AppDestination.LISTS) },
            )

            val hydrationBadge = state.hydration?.let { h ->
                val pct = (h.progressFraction * 100f).toInt().coerceAtLeast(0)
                "$pct%"
            }
            DrawerNavRow(
                label = "Hidratação",
                subtitle = "Água e lembretes",
                icon = RoutineIcons.WaterDrop,
                selected = selected == AppDestination.HYDRATION,
                muted = !modules.hydration,
                badge = if (modules.hydration) hydrationBadge else "Off",
                onClick = { onSelectDestination(AppDestination.HYDRATION) },
            )
        }

        // Bottom-pinned Settings footer
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            HorizontalDivider(color = ext.divider, modifier = Modifier.padding(horizontal = 8.dp))
            DrawerNavRow(
                label = "Ajustes",
                subtitle = "Servidor, tema e conexão",
                icon = RoutineIcons.settings(filled = false),
                selected = false,
                badge = null,
                onClick = onOpenSettings,
            )
        }
    }
}

@Composable
private fun DrawerNavRow(
    label: String,
    subtitle: String,
    icon: ImageVector,
    selected: Boolean,
    badge: String?,
    muted: Boolean = false,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val bg = if (selected) ext.pillActiveBg else Color.Transparent
    val fg = if (selected) ext.pillActiveFg else cs.onSurface
    val subFg = if (selected) ext.pillActiveFg.copy(alpha = 0.72f) else cs.onSurfaceVariant

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .alpha(if (muted && !selected) 0.55f else 1f)
            .clip(RoundedCornerShape(RoutineRadius.LG))
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = fg,
            modifier = Modifier.size(20.dp),
        )
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
            Text(
                text = label,
                style = MaterialTheme.typography.titleSmall.copy(
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                ),
                color = fg,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.labelSmall,
                color = subFg,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (!badge.isNullOrBlank()) {
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(if (selected) ext.pillActiveFg.copy(alpha = 0.14f) else cs.surfaceContainerHigh)
                    .padding(horizontal = 8.dp, vertical = 3.dp),
            ) {
                Text(
                    text = badge,
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont).copy(
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = if (selected) ext.pillActiveFg else cs.onSurfaceVariant,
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
