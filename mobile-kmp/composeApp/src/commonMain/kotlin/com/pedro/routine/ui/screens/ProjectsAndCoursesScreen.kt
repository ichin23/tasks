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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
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
import com.pedro.routine.model.CourseWithBudget
import com.pedro.routine.model.ParsedTimetable
import com.pedro.routine.model.PendingProposal
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.RecurringHabit
import com.pedro.routine.model.SUNDAY_FIRST_BACKEND_WEEKDAYS
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import com.pedro.routine.model.backendWeekdayToSundayIndex
import com.pedro.routine.model.formatDurationMinutes
import com.pedro.routine.model.formatHhmm
import com.pedro.routine.model.weekdayShortPtFromBackend
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.AbsenceBudgetMeter
import com.pedro.routine.ui.theme.ConnectedPrioritySelector
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.HabitFrequencyDots
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.neumorphicHeroTertiary
import com.pedro.routine.ui.theme.neumorphicRaised

@Composable
fun ProjectsAndCoursesScreen(
    state: RoutineUiState,
    initialTab: Int = 0,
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
) {
    val cs = MaterialTheme.colorScheme
    var selectedTab by remember(initialTab) { mutableIntStateOf(initialTab) }

    Column(modifier = Modifier.fillMaxSize()) {
        Column(modifier = Modifier.padding(horizontal = 20.dp, vertical = 14.dp)) {
            Text(
                text = "Planos & Aulas",
                style = MaterialTheme.typography.headlineSmall,
                color = cs.onSurface,
            )
        }

        PrimaryTabRow(
            selectedTabIndex = selectedTab,
            containerColor = cs.surface,
            contentColor = cs.primary,
        ) {
            Tab(
                selected = selectedTab == 0,
                onClick = { selectedTab = 0 },
                text = { Text("Projetos e Hábitos", style = MaterialTheme.typography.labelLarge) },
            )
            Tab(
                selected = selectedTab == 1,
                onClick = { selectedTab = 1 },
                text = { Text("Aulas e PDF", style = MaterialTheme.typography.labelLarge) },
            )
        }

        if (selectedTab == 0) {
            ProjectsAndHabitsTab(
                state = state,
                onCreateProject = onCreateProject,
                onUpdateProjectPriority = onUpdateProjectPriority,
                onCreateTask = onCreateTask,
                onMarkTaskDone = onMarkTaskDone,
                onReportTaskDelay = onReportTaskDelay,
                onAskAgentBreakdown = onAskAgentBreakdown,
                onCreateHabit = onCreateHabit,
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

@Composable
private fun ProjectsAndHabitsTab(
    state: RoutineUiState,
    onCreateProject: (String, Priority) -> Unit,
    onUpdateProjectPriority: (String, Priority) -> Unit,
    onCreateTask: (String, String, Int) -> Unit,
    onMarkTaskDone: (String) -> Unit,
    onReportTaskDelay: (String) -> Unit,
    onAskAgentBreakdown: (Project) -> Unit,
    onCreateHabit: (String, Int, Int) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val projects = state.overview?.projects.orEmpty().sortedByDescending { it.priority.level }
    val tasksByProject = state.overview?.tasks.orEmpty().groupBy { it.projectId }
    val habits = state.overview?.habits.orEmpty()
    val habitBlockCounts = state.overview?.blocks.orEmpty()
        .filter { it.kind == BlockKind.HABIT && !it.isSkipped }
        .groupingBy { it.refId }
        .eachCount()

    var showNewProject by remember { mutableStateOf(false) }
    var newProjectName by remember { mutableStateOf("") }
    var newProjectPriority by remember { mutableStateOf(Priority.HIGH) }

    var showNewHabit by remember { mutableStateOf(false) }
    var newHabitName by remember { mutableStateOf("") }
    var newHabitMinutes by remember { mutableStateOf("75") }
    var newHabitTarget by remember { mutableStateOf("4") }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 104.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        // Projects header + quick create toggle
        item(key = "projects_header") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Projetos ativos", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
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
                        .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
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

        if (projects.isEmpty()) {
            item(key = "no_projects") {
                Text(
                    text = "Nenhum projeto cadastrado ainda. Crie o TCC ou outros projetos para a IA dividir e agendar automaticamente.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
            }
        } else {
            items(projects, key = { "proj_${it.id}" }) { project ->
                ProjectCard(
                    project = project,
                    tasks = tasksByProject[project.id].orEmpty(),
                    onPriorityChange = { onUpdateProjectPriority(project.id, it) },
                    onCreateTask = { title, mins -> onCreateTask(project.id, title, mins) },
                    onMarkTaskDone = onMarkTaskDone,
                    onReportTaskDelay = onReportTaskDelay,
                    onAskAgentBreakdown = { onAskAgentBreakdown(project) },
                )
            }
        }

        // Flexible habits section (e.g. Academia)
        item(key = "habits_header") {
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Hábitos flexíveis", style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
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
                        .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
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

        items(habits, key = { "habit_${it.id}" }) { habit ->
            HabitRowCard(
                habit = habit,
                scheduledCount = habitBlockCounts[habit.id] ?: 0,
            )
        }
    }
}

@Composable
private fun ProjectCard(
    project: Project,
    tasks: List<Task>,
    onPriorityChange: (Priority) -> Unit,
    onCreateTask: (String, Int) -> Unit,
    onMarkTaskDone: (String) -> Unit,
    onReportTaskDelay: (String) -> Unit,
    onAskAgentBreakdown: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val totalMin = tasks.sumOf { it.estimatedMinutes }.coerceAtLeast(1)
    val doneMin = tasks.sumOf { if (it.status == TaskStatus.DONE) it.estimatedMinutes else (it.estimatedMinutes - it.remainingMinutes).coerceAtLeast(0) }
    val progress = (doneMin.toFloat() / totalMin.toFloat()).coerceIn(0f, 1f)

    var addingTask by remember { mutableStateOf(false) }
    var taskTitle by remember { mutableStateOf("") }
    var taskMins by remember { mutableStateOf("90") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(project.name, style = MaterialTheme.typography.titleLarge, color = cs.onSurface)
                if (project.description.isNotBlank()) {
                    Text(project.description, style = MaterialTheme.typography.bodySmall, color = cs.onSurfaceVariant)
                }
            }
            TextButton(onClick = onAskAgentBreakdown) {
                Icon(RoutineIcons.agent(filled = true), contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text("Quebrar com IA")
            }
        }

        ConnectedPrioritySelector(
            selected = project.priority,
            onSelect = onPriorityChange,
        )

        LinearProgressIndicator(
            progress = { progress },
            modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(RoutineRadius.Full)),
            color = cs.primary,
            trackColor = cs.surfaceContainerHighest,
        )

        // Flat task rows with hairline dividers (no nested cards)
        tasks.forEachIndexed { idx, task ->
            val isDone = task.status == TaskStatus.DONE
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = task.title,
                        style = MaterialTheme.typography.bodyMedium.copy(
                            fontWeight = if (isDone) FontWeight.Normal else FontWeight.Medium,
                        ),
                        color = if (isDone) cs.onSurfaceVariant else cs.onSurface,
                    )
                    Text(
                        text = if (isDone) "Concluída" else "Restam ${formatDurationMinutes(task.remainingMinutes)}",
                        style = MaterialTheme.typography.labelSmall.copy(fontFamily = ext.monoFont),
                        color = if (isDone) ext.success else cs.onSurfaceVariant,
                    )
                }
                if (!isDone) {
                    TextButton(onClick = { onReportTaskDelay(task.id) }) {
                        Text("+1h", style = MaterialTheme.typography.labelMedium)
                    }
                    TextButton(onClick = { onMarkTaskDone(task.id) }) {
                        Text("Feito", style = MaterialTheme.typography.labelMedium, color = cs.primary)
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
private fun HabitRowCard(
    habit: RecurringHabit,
    scheduledCount: Int,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val windowsText = habit.allowedWindows.joinToString(", ") {
        "${formatHhmm(it.startMinute)}–${formatHhmm(it.endMinute)}"
    }.ifBlank { "Qualquer horário livre" }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .neumorphicRaised(RoundedCornerShape(RoutineRadius.LGIncreased))
            .padding(16.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(habit.name, style = MaterialTheme.typography.titleMedium, color = cs.onSurface)
            Text(
                text = "${formatDurationMinutes(habit.durationMinutes)} · ${habit.targetPerWeek}x/sem · $windowsText",
                style = MaterialTheme.typography.bodySmall.copy(fontFamily = ext.monoFont),
                color = cs.onSurfaceVariant,
            )
        }
        HabitFrequencyDots(
            completedCount = scheduledCount.coerceAtMost(habit.targetPerWeek),
            targetCount = habit.targetPerWeek,
        )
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
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 104.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        // Upload PDF Timetable Card
        item(key = "pdf_upload_card") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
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

        // Editable PDF preview when pending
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
                                    // Sunday-first weekday selector chips (Dom..Sáb)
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
                                        style = MaterialTheme.typography.labelSmall.copy(fontFamily = ext.monoFont),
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

        // Saved courses with AbsenceBudgetMeter
        if (courses.isEmpty()) {
            item(key = "no_courses") {
                Text(
                    text = "Nenhuma matéria importada ainda.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = cs.onSurfaceVariant,
                )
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
            .neumorphicRaised(RoundedCornerShape(RoutineRadius.XL))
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
            Text(
                text = "Imp. ${item.course.importance}/5",
                style = MaterialTheme.typography.labelSmall.copy(fontFamily = ext.monoFont),
                color = cs.onSurfaceVariant,
            )
        }

        if (sessionsSummary.isNotBlank()) {
            Text(
                text = sessionsSummary,
                style = MaterialTheme.typography.labelMedium.copy(fontFamily = ext.monoFont),
                color = cs.primary,
            )
        }

        AbsenceBudgetMeter(budget = item.budget)
    }
}
