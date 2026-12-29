package com.pedro.routine.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pedro.routine.model.ExerciseChartMetric
import com.pedro.routine.model.ExerciseHistoryResponse
import com.pedro.routine.model.RecurringHabit
import com.pedro.routine.model.TrackedExerciseSummary
import com.pedro.routine.model.WorkoutProgramPreview
import com.pedro.routine.model.WorkoutSession
import com.pedro.routine.model.WorkoutSessionDetail
import com.pedro.routine.model.WorkoutTemplate
import com.pedro.routine.model.extractChartSeries
import com.pedro.routine.model.formatLocalSessionDate
import com.pedro.routine.model.formatShortSessionDate
import com.pedro.routine.model.formatWeightKg
import com.pedro.routine.model.parseDecimalWeight
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.ExpressiveActionButton
import com.pedro.routine.ui.theme.HabitFrequencyDots
import com.pedro.routine.ui.theme.LocalRoutineColors
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.RoutineRadius
import com.pedro.routine.ui.theme.tactileCard
import com.pedro.routine.ui.theme.tabularMono
import kotlin.math.roundToInt

@Composable
fun WorkoutsTabContent(
    state: RoutineUiState,
    platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
    onPickWorkoutPdf: () -> Unit,
    onActivateProgram: (programId: String, startTemplateOrder: Int, linkedHabitId: String?) -> Unit,
    onDeleteProgram: (programId: String) -> Unit,
    onUpdateProgramSettings: (programId: String, currentTemplateOrder: Int?, updateLinkedHabit: Boolean, linkedHabitId: String?) -> Unit,
    onStartWorkout: (templateId: String) -> Unit,
    onResumeWorkout: (sessionId: String) -> Unit,
    onLoadExerciseHistory: (canonicalKey: String) -> Unit,
    onCloseExerciseHistory: () -> Unit,
    onOpenCompletedSession: (sessionId: String) -> Unit,
    onCloseEditingSession: () -> Unit,
    onUpsertCompletedSet: (sessionId: String, exerciseId: String, setNumber: Int, weightKg: Double?, reps: Int?, note: String, completed: Boolean) -> Unit,
    onDeleteCompletedSession: (sessionId: String) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val dash = state.workoutDashboard
    val activeProgram = dash?.activeProgram
    val draftProgram = dash?.draftProgram
    val templates = dash?.templates.orEmpty()
    val habits = state.overview?.habits.orEmpty().filter { it.active }

    val defaultWeek = remember(activeProgram?.currentTemplateOrder, templates) {
        if (activeProgram != null) {
            templates.firstOrNull { it.orderIndex == activeProgram.currentTemplateOrder }?.weekNumber
                ?: templates.firstOrNull()?.weekNumber ?: 1
        } else {
            1
        }
    }
    var selectedWeek by remember(activeProgram?.id, defaultWeek) { mutableIntStateOf(defaultWeek) }
    var exerciseFilter by remember { mutableStateOf("") }

    Box(modifier = Modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 6.dp, bottom = 120.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // Uploading indicator
            if (state.isUploadingWorkoutPdf) {
                item(key = "uploading_workout_pdf") {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
                            .padding(18.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(24.dp), strokeWidth = 2.5.dp)
                        Column {
                            Text(
                                "Lendo ficha PDF do Time Híbrido...",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Bold,
                            )
                            Text(
                                "Extraindo semanas, blocos, métodos e links do YouTube.",
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }
                }
            }

            // Active in-progress workout banner
            dash?.activeSession?.let { live ->
                item(key = "active_workout_banner") {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .tactileCard(
                                shape = RoundedCornerShape(RoutineRadius.BentoCard),
                                backgroundColor = cs.primaryContainer,
                            )
                            .clickable { onResumeWorkout(live.session.id) }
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
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Treino em andamento · ${live.session.completedBlocks}/${live.session.totalBlocks}",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Bold,
                                color = cs.onPrimaryContainer,
                            )
                            Text(
                                text = live.session.title,
                                style = MaterialTheme.typography.titleSmall,
                                color = cs.onPrimaryContainer,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        ExpressiveActionButton(
                            onClick = { onResumeWorkout(live.session.id) },
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
                        ) {
                            Text("Retomar", fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }

            // 1. Draft Review Card OR Empty Import CTA
            if (draftProgram != null) {
                item(key = "draft_program_review") {
                    DraftProgramReviewCard(
                        preview = draftProgram,
                        habits = habits,
                        onActivate = { startOrder, habitId ->
                            onActivateProgram(draftProgram.program.id, startOrder, habitId)
                        },
                        onDiscard = { onDeleteProgram(draftProgram.program.id) },
                    )
                }
            } else if (activeProgram == null) {
                item(key = "empty_workout_program") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL))
                            .padding(22.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Icon(
                                imageVector = RoutineIcons.Dumbbell,
                                contentDescription = null,
                                tint = cs.primary,
                                modifier = Modifier.size(24.dp),
                            )
                            Text(
                                text = "Importe sua ficha da academia",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Bold,
                                color = cs.onSurface,
                            )
                        }
                        Text(
                            text = "Envie o PDF do Time Híbrido para extrair automaticamente todas as 12 semanas, blocos, métodos e vídeos do YouTube — sem preencher nada manualmente.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = cs.onSurfaceVariant,
                        )
                        ExpressiveActionButton(
                            onClick = onPickWorkoutPdf,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Importar PDF do Time Híbrido", fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }

            // 2. Consistência Bento Row (2 columns)
            if (dash != null && (activeProgram != null || dash.consistency.totalCompletedSessions > 0)) {
                val c = dash.consistency
                item(key = "consistency_bento") {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        // Left card: Weekly + 30d completion
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
                                .padding(15.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                "Esta semana",
                                style = MaterialTheme.typography.labelMedium,
                                color = cs.onSurfaceVariant,
                            )
                            Text(
                                text = "${c.workoutsThisWeek}/${c.weeklyTarget}",
                                style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                fontWeight = FontWeight.Bold,
                                color = cs.onSurface,
                            )
                            HabitFrequencyDots(
                                completedCount = c.workoutsThisWeek,
                                targetCount = c.weeklyTarget,
                            )
                            Text(
                                text = "Conclusão 30d: ${(c.completionRate30d * 100.0).roundToInt()}%",
                                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                                color = cs.onSurfaceVariant,
                            )
                        }

                        // Right card: 100% Streak + Last Volume
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
                                .padding(15.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                "Sequência 100%",
                                style = MaterialTheme.typography.labelMedium,
                                color = cs.onSurfaceVariant,
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Icon(
                                    imageVector = RoutineIcons.Trophy,
                                    contentDescription = null,
                                    tint = if (c.fullCompletionStreak > 0) ext.success else cs.onSurfaceVariant,
                                    modifier = Modifier.size(20.dp),
                                )
                                Text(
                                    text = "${c.fullCompletionStreak}",
                                    style = MaterialTheme.typography.headlineSmall.tabularMono(ext.monoFont),
                                    fontWeight = FontWeight.Bold,
                                    color = cs.onSurface,
                                )
                            }
                            Text(
                                text = if (c.fullCompletionStreak == 1) "treino sem pular" else "treinos sem pular",
                                style = MaterialTheme.typography.labelSmall,
                                color = cs.onSurfaceVariant,
                            )
                            Text(
                                text = "Último vol.: ${c.lastSessionVolumeKg.roundToInt()} kg",
                                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                                color = cs.onSurfaceVariant,
                            )
                        }
                    }
                }
            }

            // 3. Programa Atual (Semanas 1..N)
            if (activeProgram != null && templates.isNotEmpty()) {
                val weeks = templates.map { it.weekNumber }.distinct().sorted()
                val weekTemplates = templates.filter { it.weekNumber == selectedWeek }
                val stageHeader = weekTemplates.firstOrNull()?.stageLabel.orEmpty()

                item(key = "program_header") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = activeProgram.name,
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Bold,
                                color = cs.onSurface,
                            )
                            if (stageHeader.isNotBlank()) {
                                Text(
                                    text = stageHeader,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = cs.primary,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        }

                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(weeks, key = { it }) { wk ->
                                val isSel = wk == selectedWeek
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(RoutineRadius.Full))
                                        .background(if (isSel) cs.primary else cs.surfaceContainerHigh)
                                        .clickable { selectedWeek = wk }
                                        .padding(horizontal = 13.dp, vertical = 7.dp),
                                ) {
                                    Text(
                                        text = "Sem $wk",
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.SemiBold,
                                        color = if (isSel) cs.onPrimary else cs.onSurface,
                                    )
                                }
                            }
                        }
                    }
                }

                items(weekTemplates, key = { "tpl_${it.id}" }) { tpl ->
                    val isNext = tpl.orderIndex == activeProgram.currentTemplateOrder
                    TemplateRowCard(
                        template = tpl,
                        isNext = isNext,
                        onStart = { onStartWorkout(tpl.id) },
                        onSetAsNext = {
                            onUpdateProgramSettings(activeProgram.id, tpl.orderIndex, false, null)
                        },
                    )
                }
            }

            // 4. Evolução de Carga
            val tracked = dash?.trackedExercises.orEmpty()
            if (tracked.isNotEmpty()) {
                val filtered = if (exerciseFilter.isBlank()) {
                    tracked
                } else {
                    val q = exerciseFilter.trim().lowercase()
                    tracked.filter { it.displayName.lowercase().contains(q) || it.canonicalKey.contains(q) }
                }

                item(key = "progression_header") {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = RoutineIcons.TrendingUp,
                                contentDescription = null,
                                tint = cs.primary,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                text = "Evolução de Carga",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Bold,
                                color = cs.onSurface,
                            )
                        }
                        if (tracked.size > 5) {
                            OutlinedTextField(
                                value = exerciseFilter,
                                onValueChange = { exerciseFilter = it },
                                placeholder = { Text("Filtrar exercício...") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }

                items(filtered, key = { "ex_${it.canonicalKey}" }) { item ->
                    TrackedExerciseCard(
                        summary = item,
                        onClick = { onLoadExerciseHistory(item.canonicalKey) },
                    )
                }
            }

            // 5. Histórico Recente
            val recent = dash?.recentSessions.orEmpty()
            if (recent.isNotEmpty()) {
                item(key = "recent_header") {
                    Text(
                        text = "Histórico Recente",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface,
                    )
                }

                items(recent, key = { "hist_${it.id}" }) { session ->
                    RecentSessionCard(
                        session = session,
                        onClick = { onOpenCompletedSession(session.id) },
                    )
                }
            }

            // 6. Gerenciar Ficha
            if (activeProgram != null) {
                item(key = "manage_program") {
                    ManageProgramFooterCard(
                        linkedHabitId = activeProgram.linkedHabitId,
                        habits = habits,
                        onImportNewPdf = onPickWorkoutPdf,
                        onSelectHabit = { hid ->
                            onUpdateProgramSettings(activeProgram.id, null, true, hid)
                        },
                    )
                }
            }
        }

        // Exercise Progression Bottom Sheet Overlay
        state.selectedExerciseHistory?.let { hist ->
            platformBackHandler(true) { onCloseExerciseHistory() }
            ExerciseProgressionSheetOverlay(
                history = hist,
                onDismiss = onCloseExerciseHistory,
            )
        }

        // Completed Session Detail / Edit / Delete Sheet Overlay
        state.editingCompletedSession?.let { editing ->
            platformBackHandler(true) { onCloseEditingSession() }
            CompletedSessionEditSheetOverlay(
                sessionDetail = editing,
                onDismiss = onCloseEditingSession,
                onSaveSet = { exId, setNum, w, r, note, done ->
                    onUpsertCompletedSet(editing.session.id, exId, setNum, w, r, note, done)
                },
                onDeleteSession = { onDeleteCompletedSession(editing.session.id) },
            )
        }
    }
}

@Composable
private fun DraftProgramReviewCard(
    preview: WorkoutProgramPreview,
    habits: List<RecurringHabit>,
    onActivate: (startTemplateOrder: Int, linkedHabitId: String?) -> Unit,
    onDiscard: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val weeks = remember(preview.templates) { preview.templates.map { it.weekNumber }.distinct().sorted() }
    var startWeek by remember(preview.program.id) { mutableIntStateOf(weeks.firstOrNull() ?: 1) }
    var selectedHabitId by remember(preview.program.id, preview.suggestedHabitId) {
        mutableStateOf(preview.suggestedHabitId)
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL))
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "Revisar ficha importada",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold,
            color = cs.onSurface,
        )
        Text(
            text = "${preview.program.totalWeeks} semanas · ${preview.totalTemplates} treinos · ${preview.totalBlocks} blocos · ${preview.youtubeLinksCount} vídeos do YouTube",
            style = MaterialTheme.typography.bodyMedium.tabularMono(ext.monoFont),
            color = cs.primary,
            fontWeight = FontWeight.SemiBold,
        )
        if (preview.warnings.isNotEmpty()) {
            Text(
                text = "Avisos: ${preview.warnings.joinToString("; ")}",
                style = MaterialTheme.typography.bodySmall,
                color = cs.tertiary,
            )
        }

        if (weeks.size > 1) {
            Text("Começar na semana:", style = MaterialTheme.typography.labelMedium, color = cs.onSurfaceVariant)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                weeks.forEach { wk ->
                    val sel = wk == startWeek
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(RoutineRadius.Full))
                            .background(if (sel) cs.primary else cs.surfaceContainerHigh)
                            .clickable { startWeek = wk }
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                    ) {
                        Text(
                            "Sem $wk",
                            style = MaterialTheme.typography.labelSmall,
                            color = if (sel) cs.onPrimary else cs.onSurface,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }
            }
        }

        if (habits.isNotEmpty()) {
            Text("Vincular hábito na agenda:", style = MaterialTheme.typography.labelMedium, color = cs.onSurfaceVariant)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                val noneSel = selectedHabitId == null
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoutineRadius.Full))
                        .background(if (noneSel) cs.secondaryContainer else cs.surfaceContainerHigh)
                        .clickable { selectedHabitId = null }
                        .padding(horizontal = 11.dp, vertical = 6.dp),
                ) {
                    Text(
                        "Sem vínculo",
                        style = MaterialTheme.typography.labelSmall,
                        color = if (noneSel) cs.onSecondaryContainer else cs.onSurfaceVariant,
                    )
                }
                habits.forEach { h ->
                    val sel = selectedHabitId == h.id
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(RoutineRadius.Full))
                            .background(if (sel) cs.secondaryContainer else cs.surfaceContainerHigh)
                            .clickable { selectedHabitId = h.id }
                            .padding(horizontal = 11.dp, vertical = 6.dp),
                    ) {
                        Text(
                            h.name,
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = if (sel) FontWeight.Bold else FontWeight.Normal,
                            color = if (sel) cs.onSecondaryContainer else cs.onSurface,
                        )
                    }
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            TextButton(onClick = onDiscard, modifier = Modifier.weight(1f)) {
                Text("Descartar", color = cs.error)
            }
            ExpressiveActionButton(
                onClick = {
                    val startOrder = preview.templates
                        .firstOrNull { it.weekNumber == startWeek }
                        ?.orderIndex ?: 0
                    onActivate(startOrder, selectedHabitId)
                },
                modifier = Modifier.weight(1.4f),
            ) {
                Text("Ativar Ficha", fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun TemplateRowCard(
    template: WorkoutTemplate,
    isNext: Boolean,
    onStart: () -> Unit,
    onSetAsNext: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.ScheduleCard))
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .size(42.dp)
                .clip(RoundedCornerShape(RoutineRadius.MD))
                .background(if (isNext) cs.primaryContainer else cs.surfaceContainerHigh),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = template.code,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.ExtraBold,
                color = if (isNext) cs.onPrimaryContainer else cs.onSurface,
            )
        }

        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "Treino ${template.code}",
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold,
                    color = cs.onSurface,
                )
                if (isNext) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(RoutineRadius.Full))
                            .background(ext.successContainer)
                            .padding(horizontal = 7.dp, vertical = 2.dp),
                    ) {
                        Text(
                            "Próximo",
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.Bold,
                            color = ext.onSuccessContainer,
                        )
                    }
                }
            }
            Text(
                text = template.title,
                style = MaterialTheme.typography.bodySmall,
                color = cs.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "${template.blockCount} blocos",
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                )
                if (!isNext) {
                    Text(
                        text = "Definir próximo",
                        style = MaterialTheme.typography.labelSmall,
                        color = cs.primary,
                        modifier = Modifier.clickable(onClick = onSetAsNext),
                    )
                }
            }
        }

        ExpressiveActionButton(
            onClick = onStart,
            containerColor = if (isNext) cs.primary else cs.surfaceContainerHighest,
            contentColor = if (isNext) cs.onPrimary else cs.onSurface,
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
        ) {
            Text("Iniciar", style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold)
        }
    }
}

@Composable
private fun TrackedExerciseCard(
    summary: TrackedExerciseSummary,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.ScheduleCard))
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = summary.displayName,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = FontWeight.SemiBold,
                color = cs.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            val lastStr = summary.lastWeightKg?.let { w ->
                val reps = summary.lastReps?.let { " × $it" }.orEmpty()
                "Última: ${formatWeightKg(w)} kg$reps"
            } ?: "${summary.sessionsCount} sessões"
            Text(
                text = lastStr,
                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                color = cs.onSurfaceVariant,
            )
        }

        Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(2.dp)) {
            summary.bestWeightKg?.let { best ->
                Text(
                    text = "PR ${formatWeightKg(best)} kg",
                    style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                    fontWeight = FontWeight.Bold,
                    color = cs.primary,
                )
            }
            summary.deltaWeightKg?.let { d ->
                if (d != 0.0) {
                    val sign = if (d > 0) "+" else ""
                    Text(
                        text = "$sign${formatWeightKg(d)} kg",
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        fontWeight = FontWeight.Bold,
                        color = if (d > 0) ext.success else cs.tertiary,
                    )
                }
            }
        }
    }
}

@Composable
private fun RecentSessionCard(
    session: WorkoutSession,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    val full = session.totalBlocks > 0 && session.skippedBlocks == 0 && session.completedBlocks == session.totalBlocks
    val dateShort = formatLocalSessionDate(session.startedAt)

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.ScheduleCard))
            .clickable(onClick = onClick)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            val header = buildString {
                append(dateShort)
                session.weekNumber?.let { append(" · Sem $it") }
                session.workoutCode?.let { append(" · Treino $it") }
            }
            Text(
                text = header,
                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                color = cs.onSurfaceVariant,
            )
            Text(
                text = session.title,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = FontWeight.SemiBold,
                color = cs.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = "${session.totalVolumeKg.roundToInt()} kg vol." +
                    if (session.prCount > 0) " · ${session.prCount} PR" else "",
                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                color = cs.onSurfaceVariant,
            )
        }

        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(RoutineRadius.Full))
                .background(if (full) ext.successContainer else cs.tertiaryContainer)
                .padding(horizontal = 9.dp, vertical = 5.dp),
        ) {
            Text(
                text = if (full) {
                    "${session.completedBlocks}/${session.totalBlocks} · 100%"
                } else {
                    "${session.completedBlocks}/${session.totalBlocks} · ${session.skippedBlocks} pul."
                },
                style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                fontWeight = FontWeight.Bold,
                color = if (full) ext.onSuccessContainer else cs.onTertiaryContainer,
            )
        }
    }
}

@Composable
private fun ManageProgramFooterCard(
    linkedHabitId: String?,
    habits: List<RecurringHabit>,
    onImportNewPdf: () -> Unit,
    onSelectHabit: (String?) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .tactileCard(shape = RoundedCornerShape(RoutineRadius.BentoCard))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Gerenciar Ficha", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
        if (habits.isNotEmpty()) {
            Text("Hábito vinculado na rotina:", style = MaterialTheme.typography.labelSmall, color = cs.onSurfaceVariant)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                val noneSel = linkedHabitId == null
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoutineRadius.Full))
                        .background(if (noneSel) cs.secondaryContainer else cs.surfaceContainerHigh)
                        .clickable { onSelectHabit(null) }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    Text(
                        "Sem vínculo",
                        style = MaterialTheme.typography.labelSmall,
                        color = if (noneSel) cs.onSecondaryContainer else cs.onSurfaceVariant,
                    )
                }
                habits.forEach { h ->
                    val sel = linkedHabitId == h.id
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(RoutineRadius.Full))
                            .background(if (sel) cs.secondaryContainer else cs.surfaceContainerHigh)
                            .clickable { onSelectHabit(h.id) }
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Text(
                            h.name,
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = if (sel) FontWeight.Bold else FontWeight.Normal,
                            color = if (sel) cs.onSecondaryContainer else cs.onSurface,
                        )
                    }
                }
            }
        }
        TextButton(
            onClick = onImportNewPdf,
            contentPadding = PaddingValues(horizontal = 4.dp, vertical = 2.dp),
        ) {
            Text("Importar nova ficha PDF do Time Híbrido", color = cs.primary, fontWeight = FontWeight.SemiBold)
        }
    }
}

@Composable
private fun ExerciseProgressionSheetOverlay(
    history: ExerciseHistoryResponse,
    onDismiss: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    var metric by remember(history.canonicalKey) { mutableStateOf(ExerciseChartMetric.MAX_WEIGHT) }
    val series = remember(history.points, metric) { extractChartSeries(history.points, metric) }
    var selectedIdx by remember(history.canonicalKey, metric) {
        mutableIntStateOf((series.lastIndex).coerceAtLeast(0))
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(cs.scrim.copy(alpha = 0.55f))
            .clickable(onClick = onDismiss),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(enabled = false) {}
                .padding(12.dp)
                .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL))
                .padding(18.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = history.displayName,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface,
                    )
                    val prText = buildString {
                        history.bestWeightKg?.let { append("PR ${formatWeightKg(it)} kg") }
                        history.bestEstimated1rmKg?.let {
                            if (isNotEmpty()) append(" · ")
                            append("1RM est. ${formatWeightKg(it)} kg")
                        }
                    }
                    if (prText.isNotEmpty()) {
                        Text(
                            text = prText,
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = cs.primary,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
                TextButton(onClick = onDismiss) { Text("Fechar") }
            }

            // Metric toggle pills
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ExerciseChartMetric.entries.forEach { m ->
                    val sel = m == metric
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(RoutineRadius.Full))
                            .background(if (sel) cs.primary else cs.surfaceContainerHigh)
                            .clickable { metric = m }
                            .padding(vertical = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = m.labelPt,
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.Bold,
                            color = if (sel) cs.onPrimary else cs.onSurface,
                        )
                    }
                }
            }

            // Custom Compose Canvas Load Progression Chart
            LoadProgressionLineChart(
                series = series,
                unit = metric.unitPt,
                selectedIndex = selectedIdx.coerceIn(0, (series.size - 1).coerceAtLeast(0)),
                onSelectIndex = { selectedIdx = it },
            )

            HorizontalDivider(color = ext.divider)

            // Past sessions set-by-set list
            Text(
                text = "Sessões registradas (${history.points.size})",
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.Bold,
                color = cs.onSurface,
            )
            history.points.reversed().forEach { pt ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(cs.surfaceContainerLow)
                        .padding(10.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = formatShortSessionDate(pt.sessionDate),
                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                            fontWeight = FontWeight.Bold,
                            color = cs.onSurface,
                        )
                        Text(
                            text = "Máx ${formatWeightKg(pt.maxWeightKg)} kg",
                            style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                            color = cs.primary,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    val setsLine = pt.sets.joinToString("  ·  ") { s ->
                        val w = s.weightKg?.let { formatWeightKg(it) } ?: "—"
                        val r = s.reps?.toString() ?: "—"
                        val pr = if (s.isPr) " ★" else ""
                        "${w}×$r$pr"
                    }
                    Text(
                        text = setsLine,
                        style = MaterialTheme.typography.bodySmall.tabularMono(ext.monoFont),
                        color = cs.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun LoadProgressionLineChart(
    series: List<Pair<String, Double>>,
    unit: String,
    selectedIndex: Int,
    onSelectIndex: (Int) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    if (series.isEmpty()) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(140.dp)
                .clip(RoundedCornerShape(RoutineRadius.MD))
                .background(cs.surfaceContainerLow),
            contentAlignment = Alignment.Center,
        ) {
            Text("Sem dados suficientes para gráfico.", color = cs.onSurfaceVariant)
        }
        return
    }

    val minVal = series.minOf { it.second }
    val maxVal = series.maxOf { it.second }
    val span = (maxVal - minVal).let { if (it < 1e-6) 1.0 else it }
    val lineColor = cs.primary
    val gridColor = ext.divider
    val pointFill = cs.surface
    val selectedPt = series.getOrNull(selectedIndex)

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // Selected point callout
        selectedPt?.let { (dateLabel, value) ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "$dateLabel · ${formatWeightKg(value)} $unit",
                    style = MaterialTheme.typography.labelLarge.tabularMono(ext.monoFont),
                    fontWeight = FontWeight.Bold,
                    color = cs.primary,
                )
                Text(
                    text = "Min ${formatWeightKg(minVal)} · Máx ${formatWeightKg(maxVal)}",
                    style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                    color = cs.onSurfaceVariant,
                )
            }
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(160.dp)
                .clip(RoundedCornerShape(RoutineRadius.MD))
                .background(cs.surfaceContainerLow)
                .padding(horizontal = 14.dp, vertical = 14.dp),
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val w = size.width
                val h = size.height
                val topPad = 10f
                val botPad = 10f
                val usableH = (h - topPad - botPad).coerceAtLeast(1f)

                // Subtle horizontal reference gridlines
                for (g in 0..2) {
                    val gy = topPad + usableH * (g / 2f)
                    drawLine(
                        color = gridColor,
                        start = Offset(0f, gy),
                        end = Offset(w, gy),
                        strokeWidth = 1.5f,
                    )
                }

                val coords = series.mapIndexed { idx, (_, v) ->
                    val x = if (series.size == 1) w * 0.5f else w * (idx.toFloat() / (series.size - 1).toFloat())
                    val norm = if (maxVal - minVal < 1e-6) 0.5f else ((v - minVal) / span).toFloat()
                    val y = topPad + usableH * (1f - norm)
                    Offset(x, y)
                }

                if (coords.size >= 2) {
                    val areaPath = Path().apply {
                        moveTo(coords.first().x, h)
                        coords.forEach { pt -> lineTo(pt.x, pt.y) }
                        lineTo(coords.last().x, h)
                        close()
                    }
                    drawPath(
                        path = areaPath,
                        brush = Brush.verticalGradient(
                            colors = listOf(lineColor.copy(alpha = 0.28f), Color.Transparent),
                        ),
                    )

                    val linePath = Path().apply {
                        moveTo(coords.first().x, coords.first().y)
                        coords.drop(1).forEach { pt -> lineTo(pt.x, pt.y) }
                    }
                    drawPath(
                        path = linePath,
                        color = lineColor,
                        style = Stroke(width = 4.5f, cap = StrokeCap.Round, join = StrokeJoin.Round),
                    )
                }

                coords.forEachIndexed { idx, pt ->
                    val isSel = idx == selectedIndex
                    drawCircle(
                        color = lineColor,
                        radius = if (isSel) 9f else 6f,
                        center = pt,
                    )
                    drawCircle(
                        color = pointFill,
                        radius = if (isSel) 4.5f else 2.5f,
                        center = pt,
                    )
                }
            }
        }

        // Tappable date chips along bottom to inspect exact session point
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            series.forEachIndexed { idx, (label, _) ->
                val sel = idx == selectedIndex
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(RoutineRadius.Full))
                        .background(if (sel) cs.primaryContainer else cs.surfaceContainerHigh)
                        .clickable { onSelectIndex(idx) }
                        .padding(horizontal = 9.dp, vertical = 4.dp),
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelSmall.tabularMono(ext.monoFont),
                        fontWeight = if (sel) FontWeight.Bold else FontWeight.Normal,
                        color = if (sel) cs.onPrimaryContainer else cs.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun CompletedSessionEditSheetOverlay(
    sessionDetail: WorkoutSessionDetail,
    onDismiss: () -> Unit,
    onSaveSet: (exerciseId: String, setNumber: Int, weightKg: Double?, reps: Int?, note: String, completed: Boolean) -> Unit,
    onDeleteSession: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalRoutineColors.current
    var showDeleteConfirm by remember(sessionDetail.session.id) { mutableStateOf(false) }
    var feedbackError by remember(sessionDetail.session.id) { mutableStateOf<String?>(null) }

    val weightInputs = remember(sessionDetail.session.id) { mutableStateMapOf<String, String>() }
    val repsInputs = remember(sessionDetail.session.id) { mutableStateMapOf<String, String>() }
    val noteInputs = remember(sessionDetail.session.id) { mutableStateMapOf<String, String>() }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(cs.scrim.copy(alpha = 0.55f))
            .clickable(onClick = onDismiss),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(enabled = false) {}
                .padding(12.dp)
                .tactileCard(shape = RoundedCornerShape(RoutineRadius.XL))
                .padding(18.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Editar treino concluído",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = "${formatLocalSessionDate(sessionDetail.session.startedAt)} · ${sessionDetail.session.title}",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                    )
                }
                TextButton(onClick = onDismiss) { Text("Fechar") }
            }

            feedbackError?.let { err ->
                Text(err, style = MaterialTheme.typography.bodySmall, color = cs.error)
            }

            sessionDetail.blocks.forEach { bd ->
                bd.exercises.forEach { ed ->
                    if (ed.sets.isNotEmpty()) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(RoutineRadius.MD))
                                .background(cs.surfaceContainerLow)
                                .padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = ed.exercise.displayName,
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = FontWeight.Bold,
                                color = cs.onSurface,
                            )
                            ed.sets.forEach { set ->
                                val key = "${ed.exercise.id}:${set.setNumber}"
                                val wVal = weightInputs[key] ?: set.weightKg?.let { formatWeightKg(it) }.orEmpty()
                                val rVal = repsInputs[key] ?: set.reps?.toString().orEmpty()
                                val nVal = noteInputs[key] ?: set.note
                                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Text(
                                            text = "#${set.setNumber}",
                                            style = MaterialTheme.typography.labelMedium.tabularMono(ext.monoFont),
                                            modifier = Modifier.width(24.dp),
                                        )
                                        EditMiniBox(
                                            value = wVal,
                                            onValueChange = { weightInputs[key] = it },
                                            placeholder = "kg",
                                            keyboardType = KeyboardType.Decimal,
                                            modifier = Modifier.weight(1f),
                                        )
                                        EditMiniBox(
                                            value = rVal,
                                            onValueChange = { repsInputs[key] = it.filter { ch -> ch.isDigit() } },
                                            placeholder = "reps",
                                            keyboardType = KeyboardType.Number,
                                            modifier = Modifier.weight(0.8f),
                                        )
                                        TextButton(
                                            onClick = {
                                                val pw = if (wVal.isBlank()) {
                                                    null
                                                } else {
                                                    parseDecimalWeight(wVal) ?: run {
                                                        feedbackError = "Peso inválido em ${ed.exercise.displayName} #${set.setNumber}."
                                                        return@TextButton
                                                    }
                                                }
                                                val rawR = rVal.trim()
                                                val pr = if (rawR.isEmpty()) {
                                                    null
                                                } else {
                                                    rawR.toIntOrNull()?.takeIf { it > 0 } ?: run {
                                                        feedbackError = "Repetições inválidas em ${ed.exercise.displayName} #${set.setNumber} (deve ser > 0)."
                                                        return@TextButton
                                                    }
                                                }
                                                feedbackError = null
                                                onSaveSet(ed.exercise.id, set.setNumber, pw, pr, nVal.trim(), set.completed)
                                            },
                                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                        ) {
                                            Text("Salvar", color = cs.primary, fontWeight = FontWeight.Bold)
                                        }
                                    }
                                    EditMiniBox(
                                        value = nVal,
                                        onValueChange = { noteInputs[key] = it },
                                        placeholder = "Nota opcional...",
                                        keyboardType = KeyboardType.Text,
                                        modifier = Modifier.fillMaxWidth().padding(start = 32.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }

            if (showDeleteConfirm) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(RoutineRadius.MD))
                        .background(cs.errorContainer)
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Excluir este treino? Recordes (PR) e o bloco de hábito vinculado na agenda serão recalculados.",
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onErrorContainer,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        TextButton(onClick = { showDeleteConfirm = false }, modifier = Modifier.weight(1f)) {
                            Text("Cancelar", color = cs.onErrorContainer)
                        }
                        ExpressiveActionButton(
                            onClick = onDeleteSession,
                            containerColor = cs.error,
                            contentColor = cs.onError,
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Confirmar exclusão", fontWeight = FontWeight.Bold)
                        }
                    }
                }
            } else {
                TextButton(
                    onClick = { showDeleteConfirm = true },
                    modifier = Modifier.align(Alignment.CenterHorizontally),
                ) {
                    Text("Excluir treino", color = cs.error, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun EditMiniBox(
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
            .height(34.dp)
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
            textStyle = MaterialTheme.typography.bodySmall
                .tabularMono(ext.monoFont)
                .copy(color = cs.onSurface, textAlign = TextAlign.Center),
            cursorBrush = SolidColor(cs.primary),
            modifier = Modifier.fillMaxWidth(),
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.Center, modifier = Modifier.fillMaxWidth()) {
                    if (value.isEmpty()) {
                        Text(placeholder, style = MaterialTheme.typography.labelSmall, color = cs.onSurfaceVariant)
                    }
                    inner()
                }
            },
        )
    }
}
