package com.pedro.routine.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.width
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.MediaKind
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.QuickAddTab
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.formatLocalTime
import com.pedro.routine.model.parseTagsInput
import com.pedro.routine.model.validateMediaFormInput
import com.pedro.routine.model.visibleQuickAddTabs
import com.pedro.routine.ui.screens.mediaKindAccent
import com.pedro.routine.ui.screens.mediaKindIcon
import com.pedro.routine.ui.screens.mediaKindOnAccent
import com.pedro.routine.ui.theme.ConnectedPrioritySelector
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.SegmentedPillTabs
import com.pedro.routine.ui.theme.blockColorSpec
import com.pedro.routine.ui.theme.tabularMono

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QuickAddSheet(
    projects: List<Project>,
    currentFocusBlock: TimeBlock?,
    modules: FeatureModules = FeatureModules(),
    onDismiss: () -> Unit,
    onCreateTask: (projectId: String, title: String, minutes: Int) -> Unit,
    onCreateMediaItem: (kind: MediaKind, title: String, reason: String, url: String?, tags: List<String>) -> Unit = { _, _, _, _, _ -> },
    onSendAgentPrompt: (String) -> Unit,
    onCreateProject: (String, Priority) -> Unit,
    onCreateHabit: (String, Int, Int) -> Unit,
    onPickPdf: () -> Unit,
    onStartFocus: (TimeBlock) -> Unit,
    onOpenSettings: () -> Unit = {},
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val activeProjects = remember(projects) {
        projects.filter { it.status == ProjectStatus.ACTIVE }.sortedByDescending { it.priority.level }
    }
    val visibleTabs = remember(modules, currentFocusBlock != null) {
        visibleQuickAddTabs(modules, currentFocusBlock != null)
    }

    var selectedTab by remember(visibleTabs) { mutableIntStateOf(0) }
    val activeTab = visibleTabs.getOrNull(selectedTab.coerceIn(0, (visibleTabs.size - 1).coerceAtLeast(0)))

    // Task state
    var selectedProjectId by remember(activeProjects) {
        mutableStateOf(activeProjects.firstOrNull()?.id.orEmpty())
    }
    var taskTitle by remember { mutableStateOf("") }
    var taskMinutes by remember { mutableStateOf("60") }

    // Media quick-add state
    var mediaKind by remember { mutableStateOf(MediaKind.READ) }
    var mediaTitle by remember { mutableStateOf("") }
    var mediaReason by remember { mutableStateOf("") }
    var mediaUrl by remember { mutableStateOf("") }
    var mediaTags by remember { mutableStateOf("") }
    var mediaAttemptedSubmit by remember { mutableStateOf(false) }
    val mediaValidation = remember(mediaTitle, mediaReason, mediaUrl) {
        validateMediaFormInput(mediaTitle, mediaReason, mediaUrl)
    }

    // Agent prompt state
    var agentPrompt by remember { mutableStateOf("") }

    // More: inline project & habit state
    var projectName by remember { mutableStateOf("") }
    var projectPriority by remember { mutableStateOf(Priority.HIGH) }
    var habitName by remember { mutableStateOf("") }
    var habitMinutes by remember { mutableStateOf("75") }
    var habitTarget by remember { mutableStateOf("4") }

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
                .imePadding()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 22.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                text = "Ação rápida",
                style = MaterialTheme.typography.headlineSmall,
                color = cs.onSurface,
            )

            if (visibleTabs.isEmpty()) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(RoutineRadius.LG))
                        .background(cs.surfaceContainer)
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "Nenhuma função de criação rápida está ativa",
                        style = MaterialTheme.typography.titleMedium,
                        color = cs.onSurface,
                    )
                    Text(
                        text = "Ative Projetos, Hábitos, Listas, Aulas ou Agente em Ajustes para usar o menu rápido.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                    ExpressiveActionButton(
                        onClick = {
                            onDismiss()
                            onOpenSettings()
                        },
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Abrir Ajustes", style = MaterialTheme.typography.labelLarge)
                    }
                }
            } else {
                if (visibleTabs.size > 1) {
                    SegmentedPillTabs(
                        labels = visibleTabs.map { it.labelPt },
                        selectedIndex = selectedTab.coerceIn(0, visibleTabs.lastIndex),
                        onSelect = { selectedTab = it },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                when (activeTab) {
                    QuickAddTab.TASK -> {
                    if (activeProjects.isEmpty()) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainer)
                                .padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = "Crie um projeto primeiro",
                                style = MaterialTheme.typography.titleMedium,
                                color = cs.onSurface,
                            )
                            Text(
                                text = "Toda tarefa pertence a um projeto para que o agendador priorize corretamente.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                            val moreIdx = visibleTabs.indexOf(QuickAddTab.MORE)
                            if (moreIdx >= 0) {
                                TextButton(onClick = { selectedTab = moreIdx }) {
                                    Text("Ir para Novo projeto")
                                }
                            }
                        }
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                text = "Projeto",
                                style = MaterialTheme.typography.labelLarge,
                                color = cs.onSurfaceVariant,
                            )
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                activeProjects.forEach { proj ->
                                    val active = proj.id == selectedProjectId
                                    Box(
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(if (active) ext.pillActiveBg else cs.surfaceContainer)
                                            .clickable { selectedProjectId = proj.id }
                                            .padding(horizontal = 14.dp, vertical = 8.dp),
                                    ) {
                                        Text(
                                            text = proj.name,
                                            style = MaterialTheme.typography.labelLarge,
                                            color = if (active) ext.pillActiveFg else cs.onSurface,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }

                        OutlinedTextField(
                            value = taskTitle,
                            onValueChange = { taskTitle = it },
                            label = { Text("O que precisa ser feito?") },
                            placeholder = { Text("Ex.: Escrever capítulo 3 do TCC") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )

                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                text = "Duração estimada",
                                style = MaterialTheme.typography.labelLarge,
                                color = cs.onSurfaceVariant,
                            )
                            val presets = listOf(30 to "30m", 60 to "1h", 90 to "1h30", 120 to "2h", 180 to "3h")
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                presets.forEach { (mins, label) ->
                                    val active = taskMinutes.toIntOrNull() == mins
                                    Box(
                                        modifier = Modifier
                                            .weight(1f)
                                            .clip(CircleShape)
                                            .background(if (active) cs.primary else cs.surfaceContainer)
                                            .clickable { taskMinutes = mins.toString() }
                                            .padding(vertical = 8.dp),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            text = label,
                                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont).copy(
                                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                            ),
                                            color = if (active) cs.onPrimary else cs.onSurface,
                                        )
                                    }
                                }
                            }
                            OutlinedTextField(
                                value = taskMinutes,
                                onValueChange = { taskMinutes = it.filter(Char::isDigit) },
                                label = { Text("Ou informe em minutos") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }

                        ExpressiveActionButton(
                            onClick = {
                                val mins = (taskMinutes.toIntOrNull() ?: 60).coerceAtLeast(15)
                                onCreateTask(selectedProjectId, taskTitle.trim(), mins)
                                onDismiss()
                            },
                            enabled = selectedProjectId.isNotBlank() && taskTitle.isNotBlank(),
                            containerColor = cs.primary,
                            contentColor = cs.onPrimary,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(RoutineIcons.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                            Text("Agendar tarefa", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }

                QuickAddTab.LIST -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        MediaKind.entries.forEach { entry ->
                            val selected = entry == mediaKind
                            val accent = mediaKindAccent(entry)
                            val onAccent = mediaKindOnAccent(entry)
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(CircleShape)
                                    .background(if (selected) accent else cs.surfaceContainer)
                                    .clickable { mediaKind = entry }
                                    .padding(vertical = 9.dp),
                                horizontalArrangement = Arrangement.Center,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    imageVector = mediaKindIcon(entry),
                                    contentDescription = null,
                                    tint = if (selected) onAccent else cs.onSurfaceVariant,
                                    modifier = Modifier.size(15.dp),
                                )
                                Spacer(Modifier.width(5.dp))
                                Text(
                                    text = entry.labelPt,
                                    style = MaterialTheme.typography.labelLarge.copy(
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                    ),
                                    color = if (selected) onAccent else cs.onSurface,
                                )
                            }
                        }
                    }

                    OutlinedTextField(
                        value = mediaTitle,
                        onValueChange = { mediaTitle = it },
                        label = { Text("Título") },
                        placeholder = { Text("Ex.: Meditações — Marco Aurélio") },
                        isError = mediaAttemptedSubmit && mediaValidation.titleError != null,
                        supportingText = if (mediaAttemptedSubmit && mediaValidation.titleError != null) {
                            { Text(mediaValidation.titleError!!) }
                        } else {
                            null
                        },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    OutlinedTextField(
                        value = mediaReason,
                        onValueChange = { mediaReason = it },
                        label = { Text("Por que você salvou?") },
                        placeholder = { Text("Ex.: para lidar com ansiedade e foco no que controlo") },
                        isError = mediaAttemptedSubmit && mediaValidation.reasonError != null,
                        supportingText = if (mediaAttemptedSubmit && mediaValidation.reasonError != null) {
                            { Text(mediaValidation.reasonError!!) }
                        } else {
                            null
                        },
                        minLines = 2,
                        maxLines = 4,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    OutlinedTextField(
                        value = mediaUrl,
                        onValueChange = { mediaUrl = it },
                        label = { Text("Link (opcional)") },
                        placeholder = { Text("https://...") },
                        isError = mediaAttemptedSubmit && mediaValidation.urlError != null,
                        supportingText = if (mediaAttemptedSubmit && mediaValidation.urlError != null) {
                            { Text(mediaValidation.urlError!!) }
                        } else {
                            null
                        },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    OutlinedTextField(
                        value = mediaTags,
                        onValueChange = { mediaTags = it },
                        label = { Text("Tags (opcional, separadas por vírgula)") },
                        placeholder = { Text("Ex.: foco, filosofia") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    ExpressiveActionButton(
                        onClick = {
                            mediaAttemptedSubmit = true
                            if (!mediaValidation.isValid) return@ExpressiveActionButton
                            onCreateMediaItem(
                                mediaKind,
                                mediaTitle.trim(),
                                mediaReason.trim(),
                                mediaUrl.trim().takeIf { it.isNotEmpty() },
                                parseTagsInput(mediaTags),
                            )
                            onDismiss()
                        },
                        enabled = mediaTitle.isNotBlank() && mediaReason.isNotBlank(),
                        containerColor = mediaKindAccent(mediaKind),
                        contentColor = mediaKindOnAccent(mediaKind),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(RoutineIcons.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                        Text("Salvar na lista", style = MaterialTheme.typography.labelLarge)
                    }
                }

                QuickAddTab.AGENT -> {
                    OutlinedTextField(
                        value = agentPrompt,
                        onValueChange = { agentPrompt = it },
                        label = { Text("Fale naturalmente com o agente") },
                        placeholder = { Text("Ex.: Tenho dentista quinta às 15h...") },
                        minLines = 2,
                        maxLines = 4,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    val starters = listOf(
                        "Marcar evento fixo amanhã às " to "Evento fixo",
                        "Atrasei 1h na tarefa atual, pode ajustar a agenda?" to "Atrasei 1h",
                        "Posso faltar alguma aula esta semana sem risco?" to "Checar faltas",
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        starters.forEach { (prompt, label) ->
                            Box(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(cs.surfaceContainer)
                                    .clickable { agentPrompt = prompt }
                                    .padding(horizontal = 14.dp, vertical = 8.dp),
                            ) {
                                Text(label, style = MaterialTheme.typography.labelMedium, color = cs.onSurface)
                            }
                        }
                    }

                    ExpressiveActionButton(
                        onClick = {
                            onSendAgentPrompt(agentPrompt.trim())
                            onDismiss()
                        },
                        enabled = agentPrompt.isNotBlank(),
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(RoutineIcons.Send, contentDescription = null, modifier = Modifier.size(18.dp))
                        Text("Enviar ao agente", style = MaterialTheme.typography.labelLarge)
                    }
                }

                QuickAddTab.MORE, null -> {
                    // Shortcut to launch Focus Mode on current/next block
                    if (currentFocusBlock != null) {
                        val spec = blockColorSpec(currentFocusBlock.kind)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(spec.wash)
                                .clickable {
                                    onDismiss()
                                    onStartFocus(currentFocusBlock)
                                }
                                .padding(14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(40.dp)
                                    .clip(CircleShape)
                                    .background(spec.accent.copy(alpha = 0.2f)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(RoutineIcons.Focus, contentDescription = null, tint = spec.accent, modifier = Modifier.size(20.dp))
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Iniciar foco agora", style = MaterialTheme.typography.titleSmall, color = spec.onWash)
                                Text(
                                    text = "${currentFocusBlock.title} · ${formatLocalTime(currentFocusBlock.startAt)}–${formatLocalTime(currentFocusBlock.endAt)}",
                                    style = MaterialTheme.typography.bodySmall.tabularMono(ext.monoFont),
                                    color = spec.onWash.copy(alpha = 0.78f),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }

                    // Inline New Project
                    if (modules.projects) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainer)
                                .padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text("Novo projeto", style = MaterialTheme.typography.titleSmall, color = cs.onSurface)
                            OutlinedTextField(
                                value = projectName,
                                onValueChange = { projectName = it },
                                label = { Text("Nome (ex.: TCC)") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            ConnectedPrioritySelector(selected = projectPriority, onSelect = { projectPriority = it })
                            ExpressiveActionButton(
                                onClick = {
                                    onCreateProject(projectName.trim(), projectPriority)
                                    onDismiss()
                                },
                                enabled = projectName.isNotBlank(),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Criar projeto", style = MaterialTheme.typography.labelLarge)
                            }
                        }
                    }

                    // Inline New Habit
                    if (modules.habits) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainer)
                                .padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text("Novo hábito flexível", style = MaterialTheme.typography.titleSmall, color = cs.onSurface)
                            OutlinedTextField(
                                value = habitName,
                                onValueChange = { habitName = it },
                                label = { Text("Hábito (ex.: Academia)") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                OutlinedTextField(
                                    value = habitMinutes,
                                    onValueChange = { habitMinutes = it.filter(Char::isDigit) },
                                    label = { Text("Minutos") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                                OutlinedTextField(
                                    value = habitTarget,
                                    onValueChange = { habitTarget = it.filter(Char::isDigit) },
                                    label = { Text("Vezes/sem") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                            }
                            ExpressiveActionButton(
                                onClick = {
                                    onCreateHabit(
                                        habitName.trim(),
                                        habitMinutes.toIntOrNull() ?: 60,
                                        habitTarget.toIntOrNull() ?: 3,
                                    )
                                    onDismiss()
                                },
                                enabled = habitName.isNotBlank(),
                                containerColor = cs.secondary,
                                contentColor = cs.onSecondary,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Salvar hábito", style = MaterialTheme.typography.labelLarge)
                            }
                        }
                    }

                    // Direct PDF import tile
                    if (modules.courses) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(RoutineRadius.LG))
                                .background(cs.surfaceContainer)
                                .clickable {
                                    onDismiss()
                                    onPickPdf()
                                }
                                .padding(14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(RoutineIcons.Upload, contentDescription = null, tint = cs.tertiary, modifier = Modifier.size(20.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Importar grade de aulas (PDF)", style = MaterialTheme.typography.titleSmall, color = cs.onSurface)
                                Text("Extrai matérias, horários e margem de faltas", style = MaterialTheme.typography.bodySmall, color = cs.onSurfaceVariant)
                            }
                        }
                    }

                    Spacer(Modifier.height(4.dp))
                }
            }
            }
        }
    }
}
