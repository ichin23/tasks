package com.pedro.routine.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.state.BannerFeedback
import com.pedro.routine.state.RoutineStore
import com.pedro.routine.ui.screens.AgentChatScreen
import com.pedro.routine.ui.screens.ProjectsAndCoursesScreen
import com.pedro.routine.ui.screens.SettingsScreen
import com.pedro.routine.ui.screens.TodayScreen
import com.pedro.routine.ui.screens.WeekScreen
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.RoutineTheme

enum class MobileDestination(val label: String) {
    TODAY("Hoje"),
    WEEK("Semana"),
    PLANS("Planos"),
    AGENT("Agente"),
    SETTINGS("Ajustes"),
}

@Composable
fun RoutineApp(
    store: RoutineStore,
    onRequestPdfPick: (hint: String?) -> Unit,
) {
    val state by store.state.collectAsState()
    var destination by remember { mutableStateOf(MobileDestination.TODAY) }
    var plansInitialTab by remember { mutableIntStateOf(0) }
    var chatPrefill by remember { mutableStateOf<String?>(null) }

    val pendingCount = state.overview?.pendingProposals?.size ?: 0

    RoutineTheme(darkTheme = state.config.darkTheme) {
        val cs = MaterialTheme.colorScheme

        Scaffold(
            modifier = Modifier.fillMaxSize(),
            containerColor = cs.surface,
            contentWindowInsets = WindowInsets.safeDrawing,
            bottomBar = {
                // M3 Expressive Navigation Bar: Surface Container fill, Secondary Container indicator,
                // filled icon + bold Secondary label for active item, outlined icon + On Surface Variant for inactive.
                NavigationBar(
                    containerColor = cs.surfaceContainer,
                    tonalElevation = 0.dp,
                ) {
                    MobileDestination.entries.forEach { dest ->
                        val selected = dest == destination
                        val iconVector = when (dest) {
                            MobileDestination.TODAY -> RoutineIcons.today(filled = selected)
                            MobileDestination.WEEK -> RoutineIcons.week(filled = selected)
                            MobileDestination.PLANS -> RoutineIcons.projects(filled = selected)
                            MobileDestination.AGENT -> RoutineIcons.agent(filled = selected)
                            MobileDestination.SETTINGS -> RoutineIcons.settings(filled = selected)
                        }
                        NavigationBarItem(
                            selected = selected,
                            onClick = { destination = dest },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = cs.onSecondaryContainer,
                                selectedTextColor = cs.secondary,
                                indicatorColor = cs.secondaryContainer,
                                unselectedIconColor = cs.onSurfaceVariant,
                                unselectedTextColor = cs.onSurfaceVariant,
                            ),
                            icon = {
                                if (dest == MobileDestination.TODAY && pendingCount > 0) {
                                    BadgedBox(
                                        badge = {
                                            Badge(containerColor = cs.tertiary, contentColor = cs.onTertiary) {
                                                Text(pendingCount.toString())
                                            }
                                        },
                                    ) {
                                        Icon(iconVector, contentDescription = dest.label)
                                    }
                                } else {
                                    Icon(iconVector, contentDescription = dest.label)
                                }
                            },
                            label = {
                                Text(
                                    text = dest.label,
                                    style = MaterialTheme.typography.labelMedium.copy(
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                    ),
                                    maxLines = 1,
                                )
                            },
                        )
                    }
                }
            },
            floatingActionButton = {
                if (destination != MobileDestination.AGENT && destination != MobileDestination.SETTINGS) {
                    FloatingActionButton(
                        onClick = { destination = MobileDestination.AGENT },
                        shape = RoundedCornerShape(RoutineRadius.LGIncreased),
                        containerColor = cs.primaryContainer,
                        contentColor = cs.onPrimaryContainer,
                        elevation = FloatingActionButtonDefaults.elevation(defaultElevation = 4.dp),
                    ) {
                        Icon(
                            imageVector = RoutineIcons.agent(filled = true),
                            contentDescription = "Falar com o Agente",
                        )
                    }
                }
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
            ) {
                when (destination) {
                    MobileDestination.TODAY -> TodayScreen(
                        state = state,
                        onRefresh = { store.refreshAll() },
                        onUndo = { store.undoLastChange() },
                        onReschedule = { store.rescheduleNow() },
                        onMarkBlockDone = { block ->
                            val taskId = block.refId
                            if (block.kind == BlockKind.TASK && taskId != null) {
                                store.reportTaskDone(taskId)
                            } else {
                                store.markBlockStatus(block.id, BlockStatus.COMPLETED)
                            }
                        },
                        onReportBlockDelay = { block ->
                            val taskId = block.refId
                            if (taskId != null) {
                                store.reportTaskDelay(taskId, extraMinutes = 60)
                            }
                        },
                        onToggleBlockLock = { block -> store.setBlockLocked(block.id, !block.isLocked) },
                        onApproveProposal = { prop -> store.approveProposal(prop) },
                        onRejectProposal = { id -> store.rejectProposal(id) },
                        onOpenSettings = { destination = MobileDestination.SETTINGS },
                        onOpenCoursesPdf = {
                            plansInitialTab = 1
                            destination = MobileDestination.PLANS
                        },
                    )

                    MobileDestination.WEEK -> WeekScreen(
                        state = state,
                        onShiftWeek = { store.shiftWeek(it) },
                        onResetWeek = { store.resetToCurrentWeek() },
                        onSelectDate = { store.selectDate(it) },
                        onToggleHideSleep = { store.toggleHideSleepInWeek() },
                        onToggleBlockLock = { block -> store.setBlockLocked(block.id, !block.isLocked) },
                        onMarkBlockDone = { block -> store.markBlockStatus(block.id, BlockStatus.COMPLETED) },
                    )

                    MobileDestination.PLANS -> ProjectsAndCoursesScreen(
                        state = state,
                        initialTab = plansInitialTab,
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
                        onPickPdf = onRequestPdfPick,
                        onUpdateTimetable = { store.updateEditingTimetable(it) },
                        onConfirmPdfProposal = { prop, tt -> store.approveProposal(prop, tt) },
                        onRejectProposal = { id -> store.rejectProposal(id) },
                    )

                    MobileDestination.AGENT -> AgentChatScreen(
                        state = state,
                        prefillPrompt = chatPrefill,
                        onPrefillConsumed = { chatPrefill = null },
                        onSendMessage = { store.sendChat(it) },
                        onUndo = { store.undoLastChange() },
                        onReschedule = { store.rescheduleNow() },
                        onPickPdf = { onRequestPdfPick(null) },
                    )

                    MobileDestination.SETTINGS -> SettingsScreen(
                        state = state,
                        onSaveConfig = { store.updateConfig(it, testAfterSave = true) },
                        onToggleDarkTheme = { store.toggleDarkTheme() },
                        onToggleHideSleep = { store.toggleHideSleepInWeek() },
                    )
                }

                // Contextual feedback banner with Undo
                AnimatedVisibility(
                    visible = state.banner != null,
                    enter = fadeIn() + slideInVertically { -it },
                    exit = fadeOut() + slideOutVertically { -it },
                    modifier = Modifier
                        .align(Alignment.TopCenter)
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
    val bg = if (banner.isError) cs.errorContainer else cs.surfaceContainerHighest
    val fg = if (banner.isError) cs.onErrorContainer else cs.onSurface

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(RoutineRadius.LG))
            .background(bg)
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
