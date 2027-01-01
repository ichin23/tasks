package com.pedro.routine

import com.pedro.routine.model.HydrationSettings
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.SseEvent
import com.pedro.routine.model.formatWaterVolume
import com.pedro.routine.model.hydrationMotivationCopyPt
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

class HydrationModelsTest {

    @Test
    fun decodesHydrationStatusFromServerJson() {
        val raw = """
            {
              "date": "2026-05-10",
              "settings": {
                "enabled": true,
                "daily_goal_ml": 2500,
                "default_cup_ml": 250,
                "reminder_interval_minutes": 90,
                "active_start_minute": 480,
                "active_end_minute": 1320,
                "respect_sleep_blocks": true,
                "updated_at": "2026-05-10T10:00:00Z"
              },
              "today_total_ml": 1250,
              "remaining_ml": 1250,
              "progress_fraction": 0.5,
              "goal_reached": false,
              "current_streak_days": 3,
              "last_logged_at": "2026-05-10T12:30:00Z",
              "next_reminder_at": "2026-05-10T14:00:00Z",
              "today_entries": [
                {
                  "id": "11111111-1111-1111-1111-111111111111",
                  "amount_ml": 250,
                  "logged_at": "2026-05-10T12:30:00Z",
                  "note": null
                }
              ],
              "recent_days": [
                {
                  "date": "2026-05-10",
                  "total_ml": 1250,
                  "goal_ml": 2500,
                  "goal_reached": false,
                  "entry_count": 5
                }
              ]
            }
        """.trimIndent()

        val status = RoutineJson.decodeFromString<HydrationStatus>(raw)
        assertEquals(1250, status.todayTotalMl)
        assertEquals(2500, status.settings.dailyGoalMl)
        assertEquals(3, status.currentStreakDays)
        assertEquals(1, status.todayEntries.size)
        assertEquals(1, status.recentDays.size)
    }

    @Test
    fun decodesHydrationUpdatedSseEvent() {
        val raw = """{"event":"hydration_updated","data":{"today_total_ml":2500,"daily_goal_ml":2500,"goal_reached":true}}"""
        val ev = SseEvent.decodeFromJson(raw)
        val updated = assertIs<SseEvent.HydrationUpdated>(ev)
        assertEquals(2500, updated.todayTotalMl)
        assertTrue(updated.goalReached)
    }

    @Test
    fun formatsWaterVolumesAndMotivationCopy() {
        assertEquals("250 ml", formatWaterVolume(250))
        assertEquals("1 L", formatWaterVolume(1000))
        assertEquals("2,5 L", formatWaterVolume(2500))
        assertEquals("1,75 L", formatWaterVolume(1750))

        val reached = HydrationStatus(
            settings = HydrationSettings(dailyGoalMl = 2000),
            todayTotalMl = 2000,
            remainingMl = 0,
            progressFraction = 1f,
            goalReached = true,
            currentStreakDays = 4,
        )
        assertTrue(hydrationMotivationCopyPt(reached).contains("4 dias"))
    }
}
