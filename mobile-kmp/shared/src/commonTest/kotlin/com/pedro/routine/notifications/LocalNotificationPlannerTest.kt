package com.pedro.routine.notifications

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.HydrationSettings
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.WorkoutConsistency
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.model.WorkoutProgram
import com.pedro.routine.model.WorkoutProgramStatus
import com.pedro.routine.model.WorkoutTemplate
import com.pedro.routine.model.WorkoutTemplateDetail
import kotlinx.datetime.Instant
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toInstant
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

class LocalNotificationPlannerTest {

    private val tz = TimeZone.of("America/Sao_Paulo") // UTC-3

    private fun isoUtc(localDateTime: String): String {
        val dt = LocalDateTime.parse("$localDateTime:00")
        return dt.toInstant(tz).toString()
    }

    private fun epochMs(localDateTime: String): Long =
        Instant.parse(isoUtc(localDateTime)).toEpochMilliseconds()

    private fun sampleWorkoutDashboard(
        linkedHabitId: String = "habit-gym",
        trainedToday: Boolean = false,
        workoutsThisWeek: Int = 1,
        weeklyTarget: Int = 3,
    ): WorkoutDashboardResponse = WorkoutDashboardResponse(
        activeProgram = WorkoutProgram(
            id = "prog-1",
            name = "Hipertrofia",
            linkedHabitId = linkedHabitId,
            status = WorkoutProgramStatus.ACTIVE,
        ),
        nextWorkout = WorkoutTemplateDetail(
            template = WorkoutTemplate(
                id = "tpl-1",
                programId = "prog-1",
                weekNumber = 2,
                code = "B",
                title = "Costas e Bíceps",
                orderIndex = 1,
            ),
        ),
        consistency = WorkoutConsistency(
            workoutsThisWeek = workoutsThisWeek,
            weeklyTarget = weeklyTarget,
            trainedToday = trainedToday,
        ),
    )

    @Test
    fun returns_empty_when_master_enabled_is_false() {
        val now = epochMs("2027-01-02T07:00")
        val overview = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "b1",
                    kind = BlockKind.TASK,
                    refId = "t1",
                    title = "Estudar Rust",
                    startAt = isoUtc("2027-01-02T09:00"),
                    endAt = isoUtc("2027-01-02T10:00"),
                ),
            ),
        )
        val planned = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = LocalNotificationPrefs(enabled = false),
            modules = FeatureModules(),
            overview = overview,
            hydration = HydrationStatus(todayTotalMl = 0, remainingMl = 2500),
            workoutDashboard = sampleWorkoutDashboard(),
        )
        assertTrue(planned.isEmpty())
    }

    @Test
    fun plans_block_reminders_skipping_sleep_completed_skipped_and_trained_today_gym_habit() {
        val now = epochMs("2027-01-02T08:00")
        val blocks = listOf(
            TimeBlock(
                id = "task-blk",
                kind = BlockKind.TASK,
                refId = "task-42",
                title = "Entrega TCC",
                startAt = isoUtc("2027-01-02T10:00"),
                endAt = isoUtc("2027-01-02T11:30"),
            ),
            TimeBlock(
                id = "sleep-blk",
                kind = BlockKind.SLEEP,
                title = "Sono",
                startAt = isoUtc("2027-01-02T23:00"),
                endAt = isoUtc("2027-01-03T07:00"),
            ),
            TimeBlock(
                id = "done-blk",
                kind = BlockKind.PERSONAL,
                title = "Já concluído",
                startAt = isoUtc("2027-01-02T12:00"),
                endAt = isoUtc("2027-01-02T12:30"),
                status = BlockStatus.COMPLETED,
            ),
            TimeBlock(
                id = "skip-blk",
                kind = BlockKind.CLASS,
                title = "Aula pulada",
                startAt = isoUtc("2027-01-02T14:00"),
                endAt = isoUtc("2027-01-02T15:00"),
                isSkipped = true,
            ),
            TimeBlock(
                id = "gym-blk",
                kind = BlockKind.HABIT,
                refId = "habit-gym",
                title = "Academia",
                startAt = isoUtc("2027-01-02T18:00"),
                endAt = isoUtc("2027-01-02T19:00"),
            ),
        )
        val prefs = LocalNotificationPrefs(
            enabled = true,
            blockRemindersEnabled = true,
            blockLeadMinutes = 15,
            morningBriefingEnabled = false,
            eveningCheckinEnabled = false,
        )

        val notTrained = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = false),
            overview = ScheduleOverview(generatedAt = "", blocks = blocks),
            hydration = null,
            workoutDashboard = sampleWorkoutDashboard(trainedToday = false),
        )
        assertEquals(2, notTrained.size)
        val taskAlert = notTrained.first { it.blockId == "task-blk" }
        assertEquals(epochMs("2027-01-02T09:45"), taskAlert.fireAtEpochMs)
        assertEquals("task-42", taskAlert.taskId)
        assertEquals(90, taskAlert.blockDurationMinutes)
        assertEquals(4, taskAlert.priority)

        val gymAlert = notTrained.first { it.blockId == "gym-blk" }
        assertEquals(epochMs("2027-01-02T17:45"), gymAlert.fireAtEpochMs)
        assertTrue(gymAlert.body.contains("Semana 2"))
        assertTrue(gymAlert.body.contains("Treino B"))

        val trained = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = false),
            overview = ScheduleOverview(generatedAt = "", blocks = blocks),
            hydration = null,
            workoutDashboard = sampleWorkoutDashboard(trainedToday = true),
        )
        assertEquals(1, trained.size)
        assertEquals("task-blk", trained.single().blockId)
    }

    @Test
    fun plans_morning_briefing_and_evening_checkin_within_36h_with_invalid_time_fallback() {
        val now = epochMs("2027-01-02T06:00")
        val overview = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "b1",
                    kind = BlockKind.WORK,
                    title = "Standup",
                    startAt = isoUtc("2027-01-02T09:00"),
                    endAt = isoUtc("2027-01-02T09:30"),
                ),
            ),
        )
        val planned = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = LocalNotificationPrefs(
                enabled = true,
                blockRemindersEnabled = false,
                morningBriefingEnabled = true,
                morningBriefingTime = "invalid", // falls back to 07:30
                eveningCheckinEnabled = true,
                eveningCheckinTime = "99:99", // falls back to 21:30
            ),
            modules = FeatureModules(hydration = false),
            overview = overview,
            hydration = null,
            workoutDashboard = sampleWorkoutDashboard(),
            horizonHours = 36,
        )

        val mornings = planned.filter { it.kind == LocalNotificationKind.MORNING_BRIEFING }
        val evenings = planned.filter { it.kind == LocalNotificationKind.EVENING_CHECKIN }
        assertEquals(2, mornings.size)
        assertEquals(epochMs("2027-01-02T07:30"), mornings[0].fireAtEpochMs)
        assertEquals(epochMs("2027-01-03T07:30"), mornings[1].fireAtEpochMs)
        assertTrue(mornings[0].body.contains("Standup"))
        assertTrue(mornings[0].body.contains("Treino B"))

        assertEquals(1, evenings.size) // 2027-01-03 21:30 is > 36h from 06:00
        assertEquals(epochMs("2027-01-02T21:30"), evenings[0].fireAtEpochMs)
        assertFalse(isValidHhMm("99:99"))
        assertTrue(isValidHhMm("07:30"))
    }

    @Test
    fun hydration_grid_is_stable_across_repeated_syncs_and_ignores_stale_server_next_reminder() {
        val hydrationSettings = HydrationSettings(
            enabled = true,
            dailyGoalMl = 2500,
            defaultCupMl = 250,
            reminderIntervalMinutes = 90,
            activeStartMinute = 8 * 60, // 08:00
            activeEndMinute = 22 * 60,  // 22:00
            respectSleepBlocks = true,
        )
        // Server clock slightly ahead claiming next_reminder_at = now + 1s (must be ignored!)
        val sync1Now = epochMs("2027-01-02T10:00")
        val status1 = HydrationStatus(
            date = "2027-01-02",
            settings = hydrationSettings,
            todayTotalMl = 0,
            remainingMl = 2500,
            goalReached = false,
            lastLoggedAt = null,
            nextReminderAt = Instant.fromEpochMilliseconds(sync1Now + 1_000L).toString(),
        )
        val prefs = LocalNotificationPrefs(
            enabled = true,
            blockRemindersEnabled = false,
            morningBriefingEnabled = false,
            eveningCheckinEnabled = false,
        )

        val plan1 = planLocalNotifications(
            nowEpochMs = sync1Now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = status1,
            workoutDashboard = null,
            lastHydrationFiredAtEpochMs = null,
        ).filter { it.kind == LocalNotificationKind.HYDRATION }

        // Deterministic grid from 08:00 every 90 min -> 08:00, 09:30, 11:00, 12:30...
        assertEquals(epochMs("2027-01-02T11:00"), plan1.first().fireAtEpochMs)
        assertEquals(250, plan1.first().hydrationCupMl)

        // Repeated 30-min WorkManager sync at 10:30 still produces the exact same 11:00 slot (no starvation!)
        val sync2Now = epochMs("2027-01-02T10:30")
        val plan2 = planLocalNotifications(
            nowEpochMs = sync2Now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = status1.copy(nextReminderAt = Instant.fromEpochMilliseconds(sync2Now + 2_000L).toString()),
            workoutDashboard = null,
            lastHydrationFiredAtEpochMs = null,
        ).filter { it.kind == LocalNotificationKind.HYDRATION }
        assertEquals(epochMs("2027-01-02T11:00"), plan2.first().fireAtEpochMs)

        // Once fired at 11:00, next reminder cleanly shifts to 12:30
        val afterFire = planLocalNotifications(
            nowEpochMs = epochMs("2027-01-02T11:01"),
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = status1,
            workoutDashboard = null,
            lastHydrationFiredAtEpochMs = epochMs("2027-01-02T11:00"),
        ).filter { it.kind == LocalNotificationKind.HYDRATION }
        assertEquals(epochMs("2027-01-02T12:30"), afterFire.first().fireAtEpochMs)

        // Once user logs water at 11:20, next reminder shifts to 12:50
        val afterLog = planLocalNotifications(
            nowEpochMs = epochMs("2027-01-02T11:21"),
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = status1.copy(
                todayTotalMl = 250,
                remainingMl = 2250,
                lastLoggedAt = isoUtc("2027-01-02T11:20"),
            ),
            workoutDashboard = null,
            lastHydrationFiredAtEpochMs = epochMs("2027-01-02T11:00"),
        ).filter { it.kind == LocalNotificationKind.HYDRATION }
        assertEquals(epochMs("2027-01-02T12:50"), afterLog.first().fireAtEpochMs)
    }

    @Test
    fun hydration_skips_sleep_blocks_and_schedules_tomorrow_when_today_goal_reached() {
        val settings = HydrationSettings(
            enabled = true,
            dailyGoalMl = 2000,
            defaultCupMl = 250,
            reminderIntervalMinutes = 60,
            activeStartMinute = 8 * 60,
            activeEndMinute = 20 * 60,
            respectSleepBlocks = true,
        )
        val sleepOverview = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "nap",
                    kind = BlockKind.SLEEP,
                    title = "Cochilo",
                    startAt = isoUtc("2027-01-02T12:30"),
                    endAt = isoUtc("2027-01-02T14:15"),
                ),
            ),
        )
        val prefs = LocalNotificationPrefs(
            enabled = true,
            blockRemindersEnabled = false,
            morningBriefingEnabled = false,
            eveningCheckinEnabled = false,
        )

        // At 12:10, 13:00 and 14:00 fall inside nap (12:30..14:15) -> next slot jumps to 14:15
        val duringDay = planLocalNotifications(
            nowEpochMs = epochMs("2027-01-02T12:10"),
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = sleepOverview,
            hydration = HydrationStatus(
                date = "2027-01-02",
                settings = settings,
                todayTotalMl = 500,
                remainingMl = 1500,
                goalReached = false,
            ),
            workoutDashboard = null,
        ).filter { it.kind == LocalNotificationKind.HYDRATION }
        assertEquals(epochMs("2027-01-02T14:15"), duringDay.first().fireAtEpochMs)

        // Goal reached today -> skips rest of today and schedules tomorrow starting 08:00
        val goalReached = planLocalNotifications(
            nowEpochMs = epochMs("2027-01-02T12:10"),
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = sleepOverview,
            hydration = HydrationStatus(
                date = "2027-01-02",
                settings = settings,
                todayTotalMl = 2000,
                remainingMl = 0,
                goalReached = true,
            ),
            workoutDashboard = null,
        ).filter { it.kind == LocalNotificationKind.HYDRATION }
        assertTrue(goalReached.isNotEmpty())
        assertEquals(epochMs("2027-01-03T08:00"), goalReached.first().fireAtEpochMs)
        assertTrue(goalReached.first().body.contains("Comece sua hidratação"))
    }

    @Test
    fun hydration_disabled_when_module_off_or_server_setting_off() {
        val now = epochMs("2027-01-02T09:00")
        val prefs = LocalNotificationPrefs(
            enabled = true,
            blockRemindersEnabled = false,
            morningBriefingEnabled = false,
            eveningCheckinEnabled = false,
        )
        val moduleOff = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = false),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = HydrationStatus(settings = HydrationSettings(enabled = true), todayTotalMl = 0, remainingMl = 2500),
            workoutDashboard = null,
        )
        assertTrue(moduleOff.isEmpty())

        val settingOff = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = HydrationStatus(settings = HydrationSettings(enabled = false), todayTotalMl = 0, remainingMl = 2500),
            workoutDashboard = null,
        )
        assertTrue(settingOff.isEmpty())
    }

    @Test
    fun respects_max_alarms_and_assigns_unique_positive_request_codes() {
        val now = epochMs("2027-01-02T06:00")
        val blocks = (1..25).map { i ->
            val h = 7 + (i / 2)
            val m = if (i % 2 == 0) "30" else "00"
            val start = "2027-01-02T${h.toString().padStart(2, '0')}:$m"
            val endH = if (m == "30") h + 1 else h
            val endM = if (m == "30") "00" else "30"
            val end = "2027-01-02T${endH.toString().padStart(2, '0')}:$endM"
            TimeBlock(
                id = "b-$i",
                kind = BlockKind.PERSONAL,
                title = "Bloco $i",
                startAt = isoUtc(start),
                endAt = isoUtc(end),
            )
        }
        val planned = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = LocalNotificationPrefs(enabled = true, blockLeadMinutes = 10),
            modules = FeatureModules(hydration = false),
            overview = ScheduleOverview(generatedAt = "", blocks = blocks),
            hydration = null,
            workoutDashboard = null,
            maxAlarms = 10,
        )
        assertEquals(10, planned.size)
        assertEquals(planned.size, planned.map { it.requestCode }.toSet().size)
        assertTrue(planned.all { it.requestCode > 0 })
        // Verify sorted ascending
        assertTrue(planned.zipWithNext().all { (a, b) -> a.fireAtEpochMs <= b.fireAtEpochMs })
        // Verify collision resolution helper
        val used = mutableSetOf<Int>()
        val c1 = deterministicRequestCode("same-id", used)
        val c2 = deterministicRequestCode("same-id", used)
        assertNotEquals(c1, c2)
        assertTrue(c1 > 0 && c2 > 0)
    }

    @Test
    fun block_and_hydration_freshness_decisions_skip_stale_and_fire_when_valid() {
        val now = epochMs("2027-01-02T09:45")
        val plannedBlock = PlannedNotification(
            id = "block:b1:${epochMs("2027-01-02T10:00")}",
            requestCode = 1001,
            kind = LocalNotificationKind.BLOCK_REMINDER,
            fireAtEpochMs = now,
            title = "Em 15 min: Reunião",
            body = "⏰ 10:00–11:00: Reunião",
            blockId = "b1",
            blockKind = BlockKind.WORK,
            blockStartEpochMs = epochMs("2027-01-02T10:00"),
            blockDurationMinutes = 60,
            priority = 4,
        )

        // Still planned at exact start -> Fire
        val validOv = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "b1",
                    kind = BlockKind.WORK,
                    title = "Reunião",
                    startAt = isoUtc("2027-01-02T10:00"),
                    endAt = isoUtc("2027-01-02T11:00"),
                ),
            ),
        )
        assertIs<PreFireDecision.Fire>(
            evaluateBlockPreFire(plannedBlock, now, tz, validOv, null, FeatureModules()),
        )

        // Completed on desktop -> Skip
        val completedOv = validOv.copy(blocks = listOf(validOv.blocks.first().copy(status = BlockStatus.COMPLETED)))
        assertIs<PreFireDecision.SkipAndReschedule>(
            evaluateBlockPreFire(plannedBlock, now, tz, completedOv, null, FeatureModules()),
        )

        // Moved by 30 minutes -> Skip
        val movedOv = validOv.copy(
            blocks = listOf(
                validOv.blocks.first().copy(
                    startAt = isoUtc("2027-01-02T10:30"),
                    endAt = isoUtc("2027-01-02T11:30"),
                ),
            ),
        )
        assertIs<PreFireDecision.SkipAndReschedule>(
            evaluateBlockPreFire(plannedBlock, now, tz, movedOv, null, FeatureModules()),
        )

        // Hydration pre-fire
        val plannedHydration = PlannedNotification(
            id = "hydration:$now",
            requestCode = 2002,
            kind = LocalNotificationKind.HYDRATION,
            fireAtEpochMs = now,
            title = "💧 Hora de beber água",
            body = "old copy",
            hydrationCupMl = 250,
            priority = 3,
        )
        val freshHydrationDue = HydrationStatus(
            date = "2027-01-02",
            settings = HydrationSettings(enabled = true, dailyGoalMl = 2500, defaultCupMl = 300, reminderIntervalMinutes = 90),
            todayTotalMl = 1000,
            remainingMl = 1500,
            progressFraction = 0.4f,
            goalReached = false,
            lastLoggedAt = isoUtc("2027-01-02T07:30"), // > 90 min ago
        )
        val hydFire = evaluateHydrationPreFire(plannedHydration, now, freshHydrationDue, ScheduleOverview(generatedAt = ""), FeatureModules())
        assertIs<PreFireDecision.Fire>(hydFire)
        assertTrue(hydFire.notification.body.contains("1000 / 2500 ml"))
        assertEquals(300, hydFire.notification.hydrationCupMl)

        // Logged 20 min ago -> Skip
        val recentlyDrank = freshHydrationDue.copy(lastLoggedAt = isoUtc("2027-01-02T09:25"))
        assertIs<PreFireDecision.SkipAndReschedule>(
            evaluateHydrationPreFire(plannedHydration, now, recentlyDrank, ScheduleOverview(generatedAt = ""), FeatureModules()),
        )

        // Goal reached -> Skip
        val goalDone = freshHydrationDue.copy(todayTotalMl = 2500, remainingMl = 0, goalReached = true)
        assertIs<PreFireDecision.SkipAndReschedule>(
            evaluateHydrationPreFire(plannedHydration, now, goalDone, ScheduleOverview(generatedAt = ""), FeatureModules()),
        )

        // Currently sleeping -> Skip
        val sleepingOv = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "s1",
                    kind = BlockKind.SLEEP,
                    title = "Sono",
                    startAt = isoUtc("2027-01-02T09:00"),
                    endAt = isoUtc("2027-01-02T10:30"),
                ),
            ),
        )
        assertIs<PreFireDecision.SkipAndReschedule>(
            evaluateHydrationPreFire(plannedHydration, now, freshHydrationDue, sleepingOv, FeatureModules()),
        )
    }

    @Test
    fun stale_previous_day_hydration_date_does_not_suppress_today_or_leak_yesterday_total() {
        val now = epochMs("2027-01-02T09:00")
        val prefs = LocalNotificationPrefs(
            enabled = true,
            blockRemindersEnabled = false,
            morningBriefingEnabled = false,
            eveningCheckinEnabled = false,
        )
        val yesterdaysCompleted = HydrationStatus(
            date = "2027-01-01",
            settings = HydrationSettings(
                enabled = true,
                dailyGoalMl = 2500,
                defaultCupMl = 250,
                reminderIntervalMinutes = 90,
                activeStartMinute = 8 * 60,
                activeEndMinute = 22 * 60,
            ),
            todayTotalMl = 2500,
            remainingMl = 0,
            goalReached = true,
            lastLoggedAt = isoUtc("2027-01-01T21:00"),
        )

        val planned = planLocalNotifications(
            nowEpochMs = now,
            timeZone = tz,
            prefs = prefs,
            modules = FeatureModules(hydration = true),
            overview = ScheduleOverview(generatedAt = ""),
            hydration = yesterdaysCompleted,
            workoutDashboard = null,
        ).filter { it.kind == LocalNotificationKind.HYDRATION }

        assertTrue(planned.isNotEmpty())
        assertEquals(epochMs("2027-01-02T09:30"), planned.first().fireAtEpochMs)
        assertTrue(planned.first().body.contains("Comece sua hidratação"))
    }

    @Test
    fun hydration_pre_fire_suppresses_recent_log_with_minor_server_ahead_clock_skew() {
        val now = epochMs("2027-01-02T11:00")
        val planned = PlannedNotification(
            id = "hydration:$now",
            requestCode = 3003,
            kind = LocalNotificationKind.HYDRATION,
            fireAtEpochMs = now,
            title = "💧 Hora de beber água",
            body = "old",
            hydrationCupMl = 250,
        )
        // Server clock 3s ahead of device clock right after desktop water log
        val slightSkew = HydrationStatus(
            date = "2027-01-02",
            settings = HydrationSettings(enabled = true, dailyGoalMl = 2500, defaultCupMl = 250, reminderIntervalMinutes = 90),
            todayTotalMl = 500,
            remainingMl = 2000,
            goalReached = false,
            lastLoggedAt = Instant.fromEpochMilliseconds(now + 3_000L).toString(),
        )
        assertIs<PreFireDecision.SkipAndReschedule>(
            evaluateHydrationPreFire(planned, now, slightSkew, ScheduleOverview(generatedAt = ""), FeatureModules()),
        )

        // Far-future bogus timestamp (> 5 min ahead) should NOT permanently mute hydration
        val farFuture = slightSkew.copy(lastLoggedAt = Instant.fromEpochMilliseconds(now + 10 * 60_000L).toString())
        assertIs<PreFireDecision.Fire>(
            evaluateHydrationPreFire(planned, now, farFuture, ScheduleOverview(generatedAt = ""), FeatureModules()),
        )
    }

    @Test
    fun blocked_notification_banner_hidden_on_fresh_unprompted_install_and_shown_when_denied_or_enabled() {
        // Fresh Android 13+ install before user ever toggles or gets prompted -> do NOT show red "blocked"
        assertFalse(
            shouldShowBlockedNotificationBanner(
                hasNotificationPermission = false,
                permanentlyDenied = false,
                notificationsEnabled = false,
            ),
        )
        // Permanently denied after user prompt -> show blocked banner
        assertTrue(
            shouldShowBlockedNotificationBanner(
                hasNotificationPermission = false,
                permanentlyDenied = true,
                notificationsEnabled = false,
            ),
        )
        // Enabled previously, then revoked in OS Settings -> show blocked banner
        assertTrue(
            shouldShowBlockedNotificationBanner(
                hasNotificationPermission = false,
                permanentlyDenied = false,
                notificationsEnabled = true,
            ),
        )
        // Permission granted -> never show blocked banner
        assertFalse(
            shouldShowBlockedNotificationBanner(
                hasNotificationPermission = true,
                permanentlyDenied = true,
                notificationsEnabled = true,
            ),
        )
    }
}
