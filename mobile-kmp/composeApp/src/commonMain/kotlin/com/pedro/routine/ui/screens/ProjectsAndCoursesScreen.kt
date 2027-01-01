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
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.AppModule
import com.pedro.routine.model.CourseWithBudget
import com.pedro.routine.model.HabitWeekProgress
import com.pedro.routine.model.ParsedTimetable
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProjectProgressSummary
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.SUNDAY_FIRST_BACKEND_WEEKDAYS
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import com.pedro.routine.model.backendWeekdayToSundayIndex
import com.pedro.routine.model.computeHabitWeekProgress
import com.pedro.routine.model.computeProjectProgress
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatHhmm
import com.pedro.routine.model.sundayWeekDates
import com.pedro.routine.model.todayLocal
import com.pedro.routine.model.weekdayShortPtFromBackend
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.components.ModuleDisabledGate
import com.pedro.routine.ui.theme.AbsenceBudgetMeter
import com.pedro.routine.ui.theme.ConnectedPrioritySelector
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.HabitFrequencyDots
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.SegmentedProgressBar
import com.pedro.routine.ui.theme.TactileCheckbox
import com.pedro.routine.ui.theme.TactileCircleIconButton
import com.pedro.routine.ui.theme.neumorphicHeroTertiary
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono
import kotlin.math.roundToInt

@Composable
fun ProjectsAndCoursesScreen(
    state: RoutineUiState,
    initialTab: Int = 0,
    focusedProjectId: String? = null,
    onFocusedProjectConsumed: () -> Unit = {},
    onOpenDrawer: () -> Unit,
    onCreateProject: (String, Priority) -> Unit,
    onUpdateProjectPriority: (String, Priority) -> Unit,
    onCreateTask: (String, String, Int) -> Unit,
    onMarkTaskDone: (String) -> Unit,
    onReportTaskDelay: (String) -> Unit,
    onAskAgentBreakdown: (Project) -> Unit,
    onCreateHabit: (String, Int, Int) -> Unit,
    onPickPdf: (String?) -> Unit,
    onUpdateTimetable: (ParsedTimetable) -> Unit,
    onConfirmPdfProposal: (PendingProposal, ParsedTimetable) -> Unit,
    onRejectProposal: (String) -> Unit,
    onEnableModule: (AppModule) -> Unit = {},
) {
    val cs = MaterialTheme.colorScheme
    val modules = state.effectiveModules
    var selectedTab by remember(initialTab) { mutableIntStateOf(initialTab.coerceIn(0, 2)) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 10.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                TactileCircleIconButton(
                    icon = RoutineIcons.Menu,
                    contentDescription = "Abrir menu",
                    onClick = onOpenDrawer,
                )
                Text(
                    text = "Planos",
                    style = MaterialTheme.typography.headlineSmall,
                    color = cs.onSurface,
                )
            }

            SegmentedPillTabs(
                labels = listOf("Projetos", "Hábitos", "Aulas"),
                selectedIndex = selectedTab,
                onSelect = { selectedTab = it },
                modifier = Modifier.fillMaxWidth(),
            )
        }

        when (selectedTab) {
            0 -> if (!modules.projects) {
                ModuleDisabledGate(
                    module = AppModule.PROJECTS,
                    onEnable = { onEnableModule(AppModule.PROJECTS) },
                    modifier = Modifier.weight(1f).padding(bottom = 84.dp),
                )
            } else {
                ProjectsTab(
                    state = state,
                    focusedProjectId = focusedProjectId,
                    onFocusedProjectConsumed = onFocusedProjectConsumed,
                    onCreateProject = onCreateProject,
                    onUpdateProjectPriority = onUpdateProjectPriority,
                    onCreateTask = onCreateTask,
                    onMarkTaskDone = onMarkTaskDone,
                    onReportTaskDelay = onReportTaskDelay,
                    onAskAgentBreakdown = onAskAgentBreakdown,
                )
            }

            1 -> if (!modules.habits) {
                ModuleDisabledGate(
                    module = AppModule.HABITS,
                    onEnable = { onEnableModule(AppModule.HABITS) },
                    modifier = Modifier.weight(1f).padding(bottom = 84.dp),
                )
            } else {
                HabitsTab(
                    state = state,
                    onCreateHabit = onCreateHabit,
                )
            }

            else -> if (!modules.courses) {
                ModuleDisabledGate(
                    module = AppModule.COURSES,
                    onEnable = { onEnableModule(AppModule.COURSES) },
                    modifier = Modifier.weight(1f).padding(bottom = 84.dp),
                )
            } else {
                CoursesAndPdfTab(
                    state = state,
                    onPickPdf = onPickPdf,
                    onUpdateTimetable = onUpdateTimetable,
                    onConfirmPdfProposal = onConfirmPdfProposal,
                    onRejectProposal = onRejectProposal,
                )
            }
        }
    }
}

@Composable
private fun ProjectsTab(
    state: RoutineUiState,
    focusedProjectId: String?,
    onFocusedProjectConsumed: () -> Unit,
    onCreateProject: (String, Priority) -> Unit,
    onUpdateProjectPriority: (String, Priority) -> Unit,
    onCreateTask: (String, String, Int) -> Unit,
    onMarkTaskDone: (String) -> Unit,
    onReportTaskDelay: (String) -> Unit,
    onAskAgentBreakdown: (Project) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val projects = remember(state.overview?.projects) {
        state.overview?.projects.orEmpty().sortedByDescending { it.priority.level }
    }
    val tasksByProject = remember(state.overview?.tasks) {
        state.overview?.tasks.orEmpty().groupBy { it.projectId }
    }
    val summaries = remember(projects, tasksByProject) {
        projects.map { proj -> computeProjectProgress(proj, tasksByProject[proj.id].orEmpty()) }
    }

    val activeSummaries = remember(summaries) {
        summaries.filter { it.project.status == ProjectStatus.ACTIVE }
    }
    val overallEst = activeSummaries.sumOf { it.estimatedMinutes }
    val overallDone = activeSummaries.sumOf { it.completedMinutes }
    val overallRem = activeSummaries.sumOf { it.remainingMinutes }
    val overallFraction = if (overallEst > 0) (overallDone.toFloat() / overallEst.toFloat()).coerceIn(0f, 1f) else 0f

    var showNewProject by remember { mutableStateOf(false) }
    var newProjectName by remember { mutableStateOf("") }
    var newProjectPriority by remember { mutableStateOf(Priority.HIGH) }

    val listState = rememberLazyListState()

    LaunchedEffect(focusedProjectId, summaries) {
        if (!focusedProjectId.isNullOrBlank()) {
            val idx = summaries.indexOfFirst { it.project.id == focusedProjectId }
            if (idx >= 0) {
                // Account for overview bento + header items
                val targetIndex = idx + (if (activeSummaries.isNotEmpty()) 2 else 1)
                listState.animateScrollToItem(targetIndex.coerceAtLeast(0))
            }
            onFocusedProjectConsumed()
        }
    }

    LazyColumn(
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 120.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // Projects Overview Bento Card
        if (activeSummaries.isNotEmpty()) {
            item(key = "projects_overview") {
                val pct = (overallFraction * 100f).roundToInt()
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = "Progresso geral",
                                style = MaterialTheme.typography.labelMedium,
                                color = cs.onSurfaceVariant,
                            )
                            Text(
                                text = "$pct% concluído",
                                style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                color = cs.onSurface,
                            )
                        }
                        Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = "${activeSummaries.size} projetos ativos",
                                style = MaterialTheme.typography.labelMedium,
                                color = cs.onSurfaceVariant,
                            )
                            Text(
                                text = "${formatDurationMinutes(overallRem)} restantes",
                                style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont),
                                color = cs.primary,
                            )
                        }
                    }

                    SegmentedProgressBar(
                        progress = overallFraction,
                        activeColor = cs.primary,
                    )
                }
            }
        }

        // Projects header + quick create toggle
        item(key = "projects_header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Seus projetos", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                TextButton(onClick = { showNewProject = !showNewProject }) {
                    Icon(RoutineIcons.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text(if (showNewProject) "Fechar" else "Novo projeto")
                }
            }
        }

        if (showNewProject) {
            item(key = "new_project_form") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    OutlinedTextField(
                        value = newProjectName,
                        onValueChange = { newProjectName = it },
                        label = { Text("Nome do projeto (ex.: TCC)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    ConnectedPrioritySelector(
                        selected = newProjectPriority,
                        onSelect = { newProjectPriority = it },
                    )
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                        ExpressiveActionButton(
                            onClick = {
                                onCreateProject(newProjectName, newProjectPriority)
                                newProjectName = ""
                                showNewProject = false
                            },
                            enabled = newProjectName.isNotBlank(),
                        ) {
                            Text("Criar projeto", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
            }
        }

        if (summaries.isEmpty()) {
            item(key = "no_projects") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text("Nenhum projeto cadastrado", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                    Text(
                        text = "Crie o TCC ou outros projetos para acompanhar o progresso e deixar a IA dividir e encaixar na semana.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else {
            items(summaries, key = { "proj_${it.project.id}" }) { summary ->
                ProjectCard(
                    summary = summary,
                    tasks = tasksByProject[summary.project.id].orEmpty(),
                    onPriorityChange = { onUpdateProjectPriority(summary.project.id, it) },
                    onCreateTask = { title, mins -> onCreateTask(summary.project.id, title, mins) },
                    onMarkTaskDone = onMarkTaskDone,
                    onReportTaskDelay = onReportTaskDelay,
                    onAskAgentBreakdown = { onAskAgentBreakdown(summary.project) },
                    agentEnabled = state.effectiveModules.agent,
                )
            }
        }
    }
}

@Composable
private fun ProjectCard(
    summary: ProjectProgressSummary,
    tasks: List<Task>,
    onPriorityChange: (Priority) -> Unit,
    onCreateTask: (String, Int) -> Unit,
    onMarkTaskDone: (String) -> Unit,
    onReportTaskDelay: (String) -> Unit,
    onAskAgentBreakdown: () -> Unit,
    agentEnabled: Boolean = true,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val project = summary.project
    val pct = (summary.progressFraction * 100f).roundToInt()
    val accent = when (project.priority) {
        Priority.CRITICAL -> cs.error
        Priority.HIGH -> cs.primary
        Priority.MEDIUM -> cs.secondary
        else -> cs.tertiary
    }

    var addingTask by remember { mutableStateOf(false) }
    var taskTitle by remember { mutableStateOf("") }
    var taskMins by remember { mutableStateOf("90") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.XL))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = project.name,
                    style = MaterialTheme.typography.titleLarge,
                    color = cs.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (project.description.isNotBlank()) {
                    Text(
                        text = project.description,
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (agentEnabled) {
                Spacer(Modifier.width(8.dp))
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(cs.primaryContainer)
                        .clickable(onClick = onAskAgentBreakdown)
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Icon(
                            imageVector = RoutineIcons.agent(filled = true),
                            contentDescription = null,
                            tint = cs.onPrimaryContainer,
                            modifier = Modifier.size(14.dp),
                        )
                        Text(
                            text = "Quebrar",
                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                            color = cs.onPrimaryContainer,
                        )
                    }
                }
            }
        }

        // Segmented Progress Bar + Readouts
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            SegmentedProgressBar(
                progress = summary.progressFraction,
                activeColor = accent,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "$pct% · ${summary.completedTasks}/${summary.totalTasks} tarefas",
                    style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont).copy(
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = cs.onSurface,
                )
                Text(
                    text = when {
                        summary.totalTasks == 0 -> "Sem tarefas"
                        summary.remainingMinutes > 0 -> "${formatDurationMinutes(summary.remainingMinutes)} rest."
                        else -> "Concluído"
                    },
                    style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                    color = if (summary.totalTasks > 0 && summary.remainingMinutes == 0) ext.success else cs.onSurfaceVariant,
                )
            }
        }

        ConnectedPrioritySelector(
            selected = project.priority,
            onSelect = onPriorityChange,
        )

        // Task list with TactileCheckboxes
        tasks.filter { it.status != TaskStatus.CANCELLED }.forEachIndexed { idx, task ->
            val isDone = task.status == TaskStatus.DONE
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                TactileCheckbox(
                    checked = isDone,
                    accentColor = if (isDone) ext.success else accent,
                    onToggle = { if (!isDone) onMarkTaskDone(task.id) },
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = task.title,
                        style = MaterialTheme.typography.bodyMedium.copy(
                            fontWeight = if (isDone) FontWeight.Normal else FontWeight.Medium,
                            textDecoration = if (isDone) TextDecoration.LineThrough else TextDecoration.None,
                        ),
                        color = if (isDone) cs.onSurfaceVariant else cs.onSurface,
                    )
                    Text(
                        text = if (isDone) "Concluída" else "Restam ${formatDurationMinutes(task.remainingMinutes)}",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        color = if (isDone) ext.success else cs.onSurfaceVariant,
                    )
                }
                if (!isDone) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(cs.surfaceContainerHighest)
                            .clickable { onReportTaskDelay(task.id) }
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Text(
                            text = "+1h",
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont).copy(
                                fontWeight = FontWeight.SemiBold,
                            ),
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
            }
            if (idx < tasks.lastIndex) {
                HorizontalDivider(thickness = 1.dp, color = ext.divider)
            }
        }

        if (addingTask) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = taskTitle,
                    onValueChange = { taskTitle = it },
                    label = { Text("Nova tarefa") },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                OutlinedTextField(
                    value = taskMins,
                    onValueChange = { taskMins = it.filter(Char::isDigit) },
                    label = { Text("Min") },
                    singleLine = true,
                    modifier = Modifier.width(74.dp),
                )
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { addingTask = false }) { Text("Cancelar") }
                TextButton(
                    onClick = {
                        onCreateTask(taskTitle, taskMins.toIntOrNull() ?: 60)
                        taskTitle = ""
                        addingTask = false
                    },
                    enabled = taskTitle.isNotBlank(),
                ) {
                    Text("Adicionar")
                }
            }
        } else {
            TextButton(onClick = { addingTask = true }) {
                Icon(RoutineIcons.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text("Adicionar tarefa")
            }
        }
    }
}

@Composable
private fun HabitsTab(
    state: RoutineUiState,
    onCreateHabit: (String, Int, Int) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val today = todayLocal()
    val weekDates = remember(today) { sundayWeekDates(today) }
    val allBlocks = state.overview?.blocks.orEmpty()
    val habitsProgress = remember(state.overview?.habits, allBlocks, weekDates) {
        state.overview?.habits.orEmpty().map { h ->
            computeHabitWeekProgress(h, allBlocks, weekDates)
        }
    }

    var showNewHabit by remember { mutableStateOf(false) }
    var newHabitName by remember { mutableStateOf("") }
    var newHabitMinutes by remember { mutableStateOf("75") }
    var newHabitTarget by remember { mutableStateOf("4") }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 120.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "habits_header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Hábitos flexíveis", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                    Text(
                        text = "Progresso da semana (Dom a Sáb)",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
                TextButton(onClick = { showNewHabit = !showNewHabit }) {
                    Icon(RoutineIcons.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text(if (showNewHabit) "Fechar" else "Novo hábito")
                }
            }
        }

        if (showNewHabit) {
            item(key = "new_habit_form") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    OutlinedTextField(
                        value = newHabitName,
                        onValueChange = { newHabitName = it },
                        label = { Text("Hábito (ex.: Academia)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        OutlinedTextField(
                            value = newHabitMinutes,
                            onValueChange = { newHabitMinutes = it.filter(Char::isDigit) },
                            label = { Text("Minutos") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedTextField(
                            value = newHabitTarget,
                            onValueChange = { newHabitTarget = it.filter(Char::isDigit) },
                            label = { Text("Vezes/sem") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                        ExpressiveActionButton(
                            onClick = {
                                onCreateHabit(
                                    newHabitName,
                                    newHabitMinutes.toIntOrNull() ?: 60,
                                    newHabitTarget.toIntOrNull() ?: 3,
                                )
                                newHabitName = ""
                                showNewHabit = false
                            },
                            enabled = newHabitName.isNotBlank(),
                            containerColor = cs.secondary,
                            contentColor = cs.onSecondary,
                        ) {
                            Text("Salvar hábito", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
            }
        }

        if (habitsProgress.isEmpty()) {
            item(key = "no_habits") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text("Nenhum hábito cadastrado", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                    Text(
                        text = "Cadastre academia, leitura ou corrida para o agendador encaixar nos melhores horários livres da semana.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else {
            items(habitsProgress, key = { "habit_${it.habit.id}" }) { progress ->
                HabitRowCard(progress = progress)
            }
        }
    }
}

@Composable
private fun HabitRowCard(
    progress: HabitWeekProgress,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val habit = progress.habit
    val windowsText = habit.allowedWindows.joinToString(", ") {
        "${formatHhmm(it.startMinute)}–${formatHhmm(it.endMinute)}"
    }.ifBlank { "Qualquer horário livre" }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(habit.name, style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                Text(
                    text = "${formatDurationMinutes(habit.durationMinutes)} · $windowsText",
                    style = MaterialTheme.typography.bodySmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                )
            }
            Text(
                text = "${progress.completedCount}/${progress.targetPerWeek}",
                style = MaterialTheme.typography.titleMedium.tabularMono(ext.monoFont).copy(
                    fontWeight = FontWeight.Bold,
                ),
                color = cs.secondary,
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HabitFrequencyDots(
                completedCount = progress.completedCount,
                scheduledCount = progress.scheduledCount,
                targetCount = progress.targetPerWeek,
            )
            Text(
                text = "${progress.completedCount} feitas · ${progress.scheduledCount} agend.",
                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                color = cs.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun CoursesAndPdfTab(
    state: RoutineUiState,
    onPickPdf: (String?) -> Unit,
    onUpdateTimetable: (ParsedTimetable) -> Unit,
    onConfirmPdfProposal: (PendingProposal, ParsedTimetable) -> Unit,
    onRejectProposal: (String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    var pdfHint by remember { mutableStateOf("") }
    val courses = state.overview?.courses.orEmpty()
    val pdfProposal = state.overview?.pendingProposals?.firstOrNull { it.id == state.editingPdfProposalId }
    val timetable = state.editingTimetable

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 120.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(key = "pdf_upload_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .tactileCard(RoundedCornerShape(RoutineRadius.XL))
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(RoutineIcons.School, contentDescription = null, tint = cs.tertiary, modifier = Modifier.size(22.dp))
                    Text("Importar grade de aulas (PDF)", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                }
                Text(
                    text = "Envie o PDF do semestre para a IA extrair matérias, horários e margem de 25% de faltas. Você revisa tudo antes de salvar.",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
                OutlinedTextField(
                    value = pdfHint,
                    onValueChange = { pdfHint = it },
                    label = { Text("Observação opcional (ex.: turma B, 2026.2)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                ExpressiveActionButton(
                    onClick = { onPickPdf(pdfHint.takeIf { it.isNotBlank() }) },
                    enabled = !state.isUploadingPdf,
                    containerColor = cs.primary,
                    contentColor = cs.onPrimary,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(RoutineIcons.Upload, contentDescription = null, modifier = Modifier.size(18.dp))
                    Text(
                        text = if (state.isUploadingPdf) "Analisando PDF..." else "Selecionar PDF do celular",
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        }

        if (pdfProposal != null && timetable != null) {
            item(key = "pdf_preview_editor") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .neumorphicHeroTertiary()
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Text(
                        text = "Revisão do PDF (${timetable.courses.size} matérias)",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onTertiaryContainer,
                    )

                    timetable.courses.forEachIndexed { cIdx, course ->
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                text = "${course.code} — ${course.name}",
                                style = MaterialTheme.typography.titleSmall,
                                color = cs.onTertiaryContainer,
                            )
                            course.sessions.forEachIndexed { sIdx, sess ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    SUNDAY_FIRST_BACKEND_WEEKDAYS.forEach { wd ->
                                        val active = sess.weekday == wd
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(RoutineRadius.SM))
                                                .background(
                                                    if (active) cs.tertiary else cs.onTertiaryContainer.copy(alpha = 0.12f),
                                                )
                                                .clickable {
                                                    val newCourses = timetable.courses.toMutableList()
                                                    val newSessions = course.sessions.toMutableList()
                                                    newSessions[sIdx] = sess.copy(weekday = wd)
                                                    newCourses[cIdx] = course.copy(sessions = newSessions)
                                                    onUpdateTimetable(timetable.copy(courses = newCourses))
                                                }
                                                .padding(horizontal = 6.dp, vertical = 4.dp),
                                        ) {
                                            Text(
                                                text = weekdayShortPtFromBackend(wd),
                                                style = MaterialTheme.typography.labelSmall,
                                                color = if (active) cs.onTertiary else cs.onTertiaryContainer,
                                            )
                                        }
                                    }
                                    Spacer(Modifier.weight(1f))
                                    Text(
                                        text = "${sess.startHhmm}–${sess.endHhmm}",
                                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                                        color = cs.onTertiaryContainer,
                                    )
                                }
                            }
                        }
                        if (cIdx < timetable.courses.lastIndex) {
                            HorizontalDivider(color = cs.onTertiaryContainer.copy(alpha = 0.14f))
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End,
                    ) {
                        TextButton(onClick = { onRejectProposal(pdfProposal.id) }) {
                            Text("Descartar", color = cs.onTertiaryContainer)
                        }
                        Spacer(Modifier.width(8.dp))
                        ExpressiveActionButton(
                            onClick = { onConfirmPdfProposal(pdfProposal, timetable) },
                            containerColor = cs.tertiary,
                            contentColor = cs.onTertiary,
                        ) {
                            Icon(RoutineIcons.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                            Text("Confirmar grade", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
            }
        }

        if (courses.isEmpty()) {
            item(key = "no_courses") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
                        .padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text("Nenhuma matéria importada", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
                    Text(
                        text = "Envie o PDF da sua grade acima para acompanhar horários e margem segura de faltas.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        } else {
            items(courses, key = { "course_${it.course.id}" }) { item ->
                CourseBudgetCard(item)
            }
        }
    }
}

@Composable
private fun CourseBudgetCard(item: CourseWithBudget) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val sortedSessions = item.sessions.sortedBy { backendWeekdayToSundayIndex(it.weekday) }
    val sessionsSummary = sortedSessions.joinToString(" · ") { s ->
        "${weekdayShortPtFromBackend(s.weekday)} ${formatHhmm(s.startMinute)}–${formatHhmm(s.endMinute)}"
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(RoundedCornerShape(RoutineRadius.BentoCard))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "${item.course.code} · ${item.course.name}",
                    style = MaterialTheme.typography.titleMedium,
                    color = cs.onSurface,
                )
                val meta = listOf(item.course.professor, item.course.room).filter { it.isNotBlank() }.joinToString(" · ")
                if (meta.isNotBlank()) {
                    Text(meta, style = MaterialTheme.typography.bodySmall, color = cs.onSurfaceVariant)
                }
            }
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(cs.surfaceContainerHighest)
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = "Imp. ${item.course.importance}/5",
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                )
            }
        }

        if (sessionsSummary.isNotBlank()) {
            Text(
                text = sessionsSummary,
                style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                color = cs.primary,
            )
        }

        AbsenceBudgetMeter(budget = item.budget)
    }
}
