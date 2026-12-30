package com.pedro.routine.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.pedro.routine.state.RoutineUiState
import com.pedro.routine.ui.theme.RoutineIcons
import com.pedro.routine.ui.theme.TactileCircleIconButton

@Composable
fun WorkoutsScreen(
    state: RoutineUiState,
    platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
    onOpenDrawer: () -> Unit,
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

    Column(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            TactileCircleIconButton(
                icon = RoutineIcons.Menu,
                contentDescription = "Abrir menu",
                onClick = onOpenDrawer,
            )
            Text(
                text = "Academia",
                style = MaterialTheme.typography.headlineSmall,
                color = cs.onSurface,
            )
        }

        WorkoutsTabContent(
            state = state,
            platformBackHandler = platformBackHandler,
            onPickWorkoutPdf = onPickWorkoutPdf,
            onActivateProgram = onActivateProgram,
            onDeleteProgram = onDeleteProgram,
            onUpdateProgramSettings = onUpdateProgramSettings,
            onStartWorkout = onStartWorkout,
            onResumeWorkout = onResumeWorkout,
            onLoadExerciseHistory = onLoadExerciseHistory,
            onCloseExerciseHistory = onCloseExerciseHistory,
            onOpenCompletedSession = onOpenCompletedSession,
            onCloseEditingSession = onCloseEditingSession,
            onUpsertCompletedSet = onUpsertCompletedSet,
            onDeleteCompletedSession = onDeleteCompletedSession,
        )
    }
}
