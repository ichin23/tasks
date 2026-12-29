package com.pedro.routine

import com.pedro.routine.model.ExerciseChartMetric
import com.pedro.routine.model.ExerciseHistoryPoint
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.WorkoutBlockStatus
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.model.WorkoutMethod
import com.pedro.routine.model.WorkoutProgramStatus
import com.pedro.routine.model.WorkoutSessionBlock
import com.pedro.routine.model.WorkoutSessionBlockDetail
import com.pedro.routine.model.WorkoutSessionExercise
import com.pedro.routine.model.WorkoutSessionExerciseDetail
import com.pedro.routine.model.WorkoutSetLog
import com.pedro.routine.model.canCompleteBlock
import com.pedro.routine.model.computeRestRemainingSeconds
import com.pedro.routine.model.extractChartSeries
import com.pedro.routine.model.formatWeightKg
import com.pedro.routine.model.isPartialWeightedBlock
import com.pedro.routine.model.parseDecimalWeight
import com.pedro.routine.model.selectActiveBlockIndex
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class WorkoutHelpersTest {

    @Test
    fun parseDecimalWeightHandlesCommaDotAndInvalid() {
        assertEquals(27.5, parseDecimalWeight("27,5"))
        assertEquals(40.25, parseDecimalWeight(" 40.25 "))
        assertEquals(0.0, parseDecimalWeight("0"))
        assertNull(parseDecimalWeight(""))
        assertNull(parseDecimalWeight("   "))
        assertNull(parseDecimalWeight("-10"))
        assertNull(parseDecimalWeight("-0"))
        assertNull(parseDecimalWeight("1f"))
        assertNull(parseDecimalWeight("40d"))
        assertNull(parseDecimalWeight("1e5"))
        assertNull(parseDecimalWeight("0x1p4"))
        assertNull(parseDecimalWeight("abc"))
        assertNull(parseDecimalWeight("12,3,4"))
    }

    @Test
    fun formatWeightKgFormatsCleanPtBr() {
        assertEquals("40", formatWeightKg(40.0))
        assertEquals("27,5", formatWeightKg(27.5))
        assertEquals("12,25", formatWeightKg(12.25))
    }

    @Test
    fun restTimerWallClockSurvivesBackgrounding() {
        assertEquals(45L, computeRestRemainingSeconds(endsAtEpochMs = 100_000L, nowEpochMs = 55_000L))
        assertEquals(0L, computeRestRemainingSeconds(endsAtEpochMs = 100_000L, nowEpochMs = 105_000L))
        assertEquals(0L, computeRestRemainingSeconds(endsAtEpochMs = null, nowEpochMs = 55_000L))
    }

    @Test
    fun blockCompletionGateAndPartialDetection() {
        val baseBlock = WorkoutSessionBlock(
            id = "b1",
            sessionId = "s1",
            blockNumber = 1,
            method = WorkoutMethod.REP_TARGET,
            methodLabel = "META DE REPETIÇÕES",
            queuePosition = 0,
            status = WorkoutBlockStatus.PENDING,
        )
        val ex = WorkoutSessionExercise(
            id = "e1",
            sessionBlockId = "b1",
            orderIndex = 0,
            displayName = "Supino",
            canonicalKey = "supino",
            targetSets = 4,
            targetRepsText = "12",
            prescriptionRaw = "4 X 12 SUPINO",
            isWeighted = true,
        )

        val emptyBlock = WorkoutSessionBlockDetail(
            block = baseBlock,
            exercises = listOf(WorkoutSessionExerciseDetail(ex, emptyList(), emptyList())),
        )
        assertFalse(canCompleteBlock(emptyBlock))
        assertFalse(isPartialWeightedBlock(emptyBlock))

        val twoSets = (1..2).map { n ->
            WorkoutSetLog(
                id = "set-$n",
                sessionId = "s1",
                sessionBlockId = "b1",
                sessionExerciseId = "e1",
                exerciseCanonicalKey = "supino",
                exerciseDisplayName = "Supino",
                setNumber = n,
                weightKg = 40.0,
                reps = 12,
                completed = true,
                loggedAt = "2026-12-29T12:00:00Z",
            )
        }
        val partialBlock = WorkoutSessionBlockDetail(
            block = baseBlock,
            exercises = listOf(WorkoutSessionExerciseDetail(ex, twoSets, emptyList())),
        )
        assertTrue(canCompleteBlock(partialBlock))
        assertTrue(isPartialWeightedBlock(partialBlock))

        val fourSets = (1..4).map { n ->
            twoSets.first().copy(id = "set-$n", setNumber = n)
        }
        val fullBlock = WorkoutSessionBlockDetail(
            block = baseBlock,
            exercises = listOf(WorkoutSessionExerciseDetail(ex, fourSets, emptyList())),
        )
        assertTrue(canCompleteBlock(fullBlock))
        assertFalse(isPartialWeightedBlock(fullBlock))

        // Active block index picks first pending block
        val completedBlock = fullBlock.copy(block = baseBlock.copy(id = "b0", status = WorkoutBlockStatus.COMPLETED))
        assertEquals(1, selectActiveBlockIndex(listOf(completedBlock, partialBlock)))
    }

    @Test
    fun extractChartSeriesMapsMetrics() {
        val points = listOf(
            ExerciseHistoryPoint(
                sessionId = "s1",
                sessionDate = "2026-12-20",
                startedAt = "2026-12-20T12:00:00Z",
                maxWeightKg = 40.0,
                estimated1rmKg = 53.3,
                totalVolumeKg = 1600.0,
                sets = emptyList(),
            ),
            ExerciseHistoryPoint(
                sessionId = "s2",
                sessionDate = "2026-12-27",
                startedAt = "2026-12-27T12:00:00Z",
                maxWeightKg = 45.0,
                estimated1rmKg = 60.0,
                totalVolumeKg = 1800.0,
                sets = emptyList(),
            ),
        )
        assertEquals(listOf("20/12" to 40.0, "27/12" to 45.0), extractChartSeries(points, ExerciseChartMetric.MAX_WEIGHT))
        assertEquals(listOf("20/12" to 53.3, "27/12" to 60.0), extractChartSeries(points, ExerciseChartMetric.ESTIMATED_1RM))
        assertEquals(listOf("20/12" to 1600.0, "27/12" to 1800.0), extractChartSeries(points, ExerciseChartMetric.VOLUME))
    }

    @Test
    fun dashboardJsonRoundTripDeserialization() {
        val sampleJson = """
            {
              "active_program": {
                "id": "p1",
                "name": "Time Híbrido (12 semanas)",
                "source_filename": "ficha.pdf",
                "total_weeks": 12,
                "linked_habit_id": "h1",
                "current_template_order": 0,
                "status": "active",
                "created_at": "2026-12-29T12:00:00Z"
              },
              "draft_program": null,
              "next_workout": null,
              "active_session": null,
              "templates": [],
              "recent_sessions": [],
              "consistency": {
                "workouts_this_week": 2,
                "weekly_target": 3,
                "trained_today": true,
                "full_completion_streak": 4,
                "completion_rate_30d": 0.92,
                "total_completed_sessions": 8,
                "last_session_volume_kg": 4200.5
              },
              "tracked_exercises": []
            }
        """.trimIndent()
        val decoded = RoutineJson.decodeFromString<WorkoutDashboardResponse>(sampleJson)
        assertEquals(WorkoutProgramStatus.ACTIVE, decoded.activeProgram?.status)
        assertEquals(12, decoded.activeProgram?.totalWeeks)
        assertEquals(2, decoded.consistency.workoutsThisWeek)
        assertEquals(4, decoded.consistency.fullCompletionStreak)
        assertTrue(decoded.consistency.trainedToday)
    }
}
