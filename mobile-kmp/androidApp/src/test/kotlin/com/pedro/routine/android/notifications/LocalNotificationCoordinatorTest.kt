package com.pedro.routine.android.notifications

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.HydrationSettings
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.notifications.LocalNotificationKind
import com.pedro.routine.notifications.LocalNotificationPrefs
import kotlinx.datetime.Instant
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toInstant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LocalNotificationCoordinatorTest {

    private val tz = TimeZone.of("America/Sao_Paulo")

    private fun isoUtc(localDateTime: String): String =
        LocalDateTime.parse("$localDateTime:00").toInstant(tz).toString()

    private fun epochMs(localDateTime: String): Long =
        Instant.parse(isoUtc(localDateTime)).toEpochMilliseconds()

    private class FakePersistence(
        var initialized: Boolean = false,
        var legacyUnifiedPushEnabled: Boolean = false,
        var state: LocalNotificationRuntimeState = LocalNotificationRuntimeState(),
        var snapshot: CachedNotificationData = CachedNotificationData(),
        var fired: Map<String, Long> = emptyMap(),
    ) : NotificationPersistence {
        var legacyConsumedCount = 0

        override fun loadState(): LocalNotificationRuntimeState = state

        override fun saveState(state: LocalNotificationRuntimeState) {
            this.state = state
            this.initialized = true
        }

        override fun loadCachedSnapshot(): CachedNotificationData = snapshot

        override fun saveCachedSnapshot(data: CachedNotificationData) {
            this.snapshot = data
        }

        override fun loadFiredIds(): Map<String, Long> = fired

        override fun saveFiredIds(fired: Map<String, Long>) {
            this.fired = fired
        }

        override fun hasInitializedPrefs(): Boolean = initialized

        override fun consumeLegacyUnifiedPushEnabled(): Boolean {
            legacyConsumedCount++
            val was = legacyUnifiedPushEnabled
            legacyUnifiedPushEnabled = false
            return was
        }
    }

    private class FakeAlarmBackend(
        var allowExact: Boolean = true,
        var throwSecurityOnExact: Boolean = false,
    ) : AlarmBackend {
        val exactScheduled = mutableListOf<Triple<Int, String, Long>>()
        val inexactScheduled = mutableListOf<Triple<Int, String, Long>>()
        val cancelled = mutableListOf<Pair<Int, String>>()

        override fun canScheduleExact(): Boolean = allowExact

        override fun scheduleExact(requestCode: Int, notificationId: String, fireAtEpochMs: Long) {
            if (throwSecurityOnExact) {
                throw SecurityException("exact alarm revoked")
            }
            exactScheduled += Triple(requestCode, notificationId, fireAtEpochMs)
        }

        override fun scheduleInexact(requestCode: Int, notificationId: String, fireAtEpochMs: Long) {
            inexactScheduled += Triple(requestCode, notificationId, fireAtEpochMs)
        }

        override fun cancel(requestCode: Int, notificationId: String) {
            cancelled += requestCode to notificationId
        }
    }

    @Test
    fun store_migrates_legacy_unifiedpush_only_when_enabled_and_permission_granted() {
        // Case 1: Legacy enabled + permission granted -> migrates to enabled = true, runs once
        val p1 = FakePersistence(initialized = false, legacyUnifiedPushEnabled = true)
        val c1 = LocalNotificationCoordinator(
            persistence = p1,
            alarmBackend = FakeAlarmBackend(),
            hasNotificationPermission = { true },
            clockMs = { epochMs("2027-01-02T08:00") },
            timeZone = { tz },
        )
        assertTrue(c1.migrateLegacyIfNeeded())
        assertTrue(p1.loadState().prefs.enabled)
        assertEquals(1, p1.legacyConsumedCount)
        // Second call is a no-op
        assertFalse(c1.migrateLegacyIfNeeded())
        assertEquals(1, p1.legacyConsumedCount)

        // Case 2: Legacy enabled + NO permission -> stays disabled
        val p2 = FakePersistence(initialized = false, legacyUnifiedPushEnabled = true)
        val c2 = LocalNotificationCoordinator(
            persistence = p2,
            alarmBackend = FakeAlarmBackend(),
            hasNotificationPermission = { false },
            clockMs = { epochMs("2027-01-02T08:00") },
            timeZone = { tz },
        )
        assertFalse(c2.migrateLegacyIfNeeded())
        assertFalse(p2.loadState().prefs.enabled)

        // Case 3: Fresh install (legacy false) -> stays disabled
        val p3 = FakePersistence(initialized = false, legacyUnifiedPushEnabled = false)
        val c3 = LocalNotificationCoordinator(
            persistence = p3,
            alarmBackend = FakeAlarmBackend(),
            hasNotificationPermission = { true },
            clockMs = { epochMs("2027-01-02T08:00") },
            timeZone = { tz },
        )
        assertFalse(c3.migrateLegacyIfNeeded())
        assertFalse(p3.loadState().prefs.enabled)
    }

    @Test
    fun scheduler_falls_back_to_inexact_alarm_when_exact_denied_or_throws_security_exception() {
        val now = epochMs("2027-01-02T08:00")
        val overview = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "b1",
                    kind = BlockKind.WORK,
                    title = "Daily",
                    startAt = isoUtc("2027-01-02T09:00"),
                    endAt = isoUtc("2027-01-02T09:30"),
                ),
            ),
        )
        val enabledPrefs = LocalNotificationPrefs(
            enabled = true,
            blockRemindersEnabled = true,
            morningBriefingEnabled = false,
            eveningCheckinEnabled = false,
        )

        // Case A: canScheduleExact() == false
        val bDenied = FakeAlarmBackend(allowExact = false)
        val pDenied = FakePersistence(
            initialized = true,
            state = LocalNotificationRuntimeState(prefs = enabledPrefs),
        )
        val cDenied = LocalNotificationCoordinator(
            persistence = pDenied,
            alarmBackend = bDenied,
            hasNotificationPermission = { true },
            clockMs = { now },
            timeZone = { tz },
        )
        val sDenied = cDenied.rescheduleFromData(overview, null, null, FeatureModules(hydration = false))
        assertEquals(1, sDenied.activeAlarms.size)
        assertEquals(0, bDenied.exactScheduled.size)
        assertEquals(1, bDenied.inexactScheduled.size)

        // Case B: canScheduleExact() == true but scheduleExact throws SecurityException
        val bRevoked = FakeAlarmBackend(allowExact = true, throwSecurityOnExact = true)
        val pRevoked = FakePersistence(
            initialized = true,
            state = LocalNotificationRuntimeState(prefs = enabledPrefs),
        )
        val cRevoked = LocalNotificationCoordinator(
            persistence = pRevoked,
            alarmBackend = bRevoked,
            hasNotificationPermission = { true },
            clockMs = { now },
            timeZone = { tz },
        )
        val sRevoked = cRevoked.rescheduleFromData(overview, null, null, FeatureModules(hydration = false))
        assertEquals(1, sRevoked.activeAlarms.size)
        assertEquals(0, bRevoked.exactScheduled.size)
        assertEquals(1, bRevoked.inexactScheduled.size)
    }

    @Test
    fun reschedule_cancels_removed_alarms_skips_fired_ids_and_cancel_all_clears_everything() {
        var now = epochMs("2027-01-02T08:00")
        val backend = FakeAlarmBackend(allowExact = true)
        val persistence = FakePersistence(
            initialized = true,
            state = LocalNotificationRuntimeState(
                prefs = LocalNotificationPrefs(
                    enabled = true,
                    blockRemindersEnabled = true,
                    morningBriefingEnabled = false,
                    eveningCheckinEnabled = false,
                ),
            ),
            // Pre-populate an old fired ID (> 48h ago) that must be pruned
            fired = mapOf("old-fired" to (now - 49 * 3_600_000L)),
        )
        val coordinator = LocalNotificationCoordinator(
            persistence = persistence,
            alarmBackend = backend,
            hasNotificationPermission = { true },
            clockMs = { now },
            timeZone = { tz },
        )

        val b1 = TimeBlock(
            id = "b1",
            kind = BlockKind.WORK,
            title = "Reunião 1",
            startAt = isoUtc("2027-01-02T09:00"),
            endAt = isoUtc("2027-01-02T09:30"),
        )
        val b2 = TimeBlock(
            id = "b2",
            kind = BlockKind.WORK,
            title = "Reunião 2",
            startAt = isoUtc("2027-01-02T11:00"),
            endAt = isoUtc("2027-01-02T11:30"),
        )
        val s1 = coordinator.rescheduleFromData(
            ScheduleOverview(generatedAt = "", blocks = listOf(b1, b2)),
            null,
            null,
            FeatureModules(hydration = false),
        )
        assertEquals(2, s1.activeAlarms.size)
        assertFalse(persistence.loadFiredIds().containsKey("old-fired"))

        // Mark b1 fired
        val b1Alarm = s1.activeAlarms.first { it.blockId == "b1" }
        val b2Alarm = s1.activeAlarms.first { it.blockId == "b2" }
        coordinator.markFired(b1Alarm.id, LocalNotificationKind.BLOCK_REMINDER)
        assertTrue(coordinator.isAlreadyFired(b1Alarm.id))

        // Reschedule with b1 still present (must be skipped since fired), b2 removed (must be cancelled), b3 added
        val b3 = TimeBlock(
            id = "b3",
            kind = BlockKind.WORK,
            title = "Reunião 3",
            startAt = isoUtc("2027-01-02T14:00"),
            endAt = isoUtc("2027-01-02T14:30"),
        )
        val s2 = coordinator.rescheduleFromData(
            ScheduleOverview(generatedAt = "", blocks = listOf(b1, b3)),
            null,
            null,
            FeatureModules(hydration = false),
        )
        assertEquals(1, s2.activeAlarms.size)
        assertEquals("b3", s2.activeAlarms.single().blockId)
        assertTrue(backend.cancelled.any { it.second == b2Alarm.id })

        // cancelAll cancels b3 and clears activeAlarms
        val s3 = coordinator.cancelAll(clearCache = true)
        assertTrue(s3.activeAlarms.isEmpty())
        assertTrue(backend.cancelled.any { it.second == s2.activeAlarms.single().id })
        assertEquals(null, persistence.loadCachedSnapshot().overview)
    }

    @Test
    fun mark_fired_for_hydration_updates_last_hydration_fired_anchor_for_next_plan() {
        var now = epochMs("2027-01-02T09:00")
        val backend = FakeAlarmBackend(allowExact = true)
        val persistence = FakePersistence(
            initialized = true,
            state = LocalNotificationRuntimeState(
                prefs = LocalNotificationPrefs(
                    enabled = true,
                    blockRemindersEnabled = false,
                    morningBriefingEnabled = false,
                    eveningCheckinEnabled = false,
                ),
            ),
        )
        val coordinator = LocalNotificationCoordinator(
            persistence = persistence,
            alarmBackend = backend,
            hasNotificationPermission = { true },
            clockMs = { now },
            timeZone = { tz },
        )
        val hydration = HydrationStatus(
            date = "2027-01-02",
            settings = HydrationSettings(
                enabled = true,
                dailyGoalMl = 2500,
                defaultCupMl = 250,
                reminderIntervalMinutes = 90,
                activeStartMinute = 8 * 60,
                activeEndMinute = 22 * 60,
                respectSleepBlocks = true,
            ),
            todayTotalMl = 0,
            remainingMl = 2500,
        )

        val initial = coordinator.rescheduleFromData(
            ScheduleOverview(generatedAt = ""),
            hydration,
            null,
            FeatureModules(hydration = true),
        )
        val firstHydration = initial.activeAlarms.first { it.kind == LocalNotificationKind.HYDRATION }
        assertEquals(epochMs("2027-01-02T09:30"), firstHydration.fireAtEpochMs)

        // Simulate alarm firing slightly late at 09:35
        now = epochMs("2027-01-02T09:35")
        coordinator.markFired(firstHydration.id, LocalNotificationKind.HYDRATION)
        assertEquals(now, persistence.loadState().lastHydrationFiredAtEpochMs)

        // Reschedule at 09:36 -> anchored on 09:35 + 90min = 11:05
        now = epochMs("2027-01-02T09:36")
        val afterFire = coordinator.rescheduleFromCache()
        val nextHydration = afterFire.activeAlarms.first { it.kind == LocalNotificationKind.HYDRATION }
        assertEquals(epochMs("2027-01-02T11:05"), nextHydration.fireAtEpochMs)
    }

    @Test
    fun exact_alarm_revocation_forces_reapply_with_inexact_backend_even_when_ids_unchanged() {
        val now = epochMs("2027-01-02T08:00")
        val backend = FakeAlarmBackend(allowExact = true)
        val persistence = FakePersistence(
            initialized = true,
            state = LocalNotificationRuntimeState(
                prefs = LocalNotificationPrefs(
                    enabled = true,
                    blockRemindersEnabled = true,
                    morningBriefingEnabled = false,
                    eveningCheckinEnabled = false,
                ),
            ),
        )
        val coordinator = LocalNotificationCoordinator(
            persistence = persistence,
            alarmBackend = backend,
            hasNotificationPermission = { true },
            clockMs = { now },
            timeZone = { tz },
        )
        val overview = ScheduleOverview(
            generatedAt = "",
            blocks = listOf(
                TimeBlock(
                    id = "b1",
                    kind = BlockKind.WORK,
                    title = "Daily",
                    startAt = isoUtc("2027-01-02T09:00"),
                    endAt = isoUtc("2027-01-02T09:30"),
                ),
            ),
        )
        coordinator.rescheduleFromData(overview, null, null, FeatureModules(hydration = false))
        assertEquals(1, backend.exactScheduled.size)
        assertEquals(0, backend.inexactScheduled.size)

        // OS revokes SCHEDULE_EXACT_ALARM (wiping exact alarms); next sync/resume runs with forceReapply=false
        backend.allowExact = false
        coordinator.rescheduleFromCache(forceReapply = false)
        assertEquals(1, backend.inexactScheduled.size)
        assertEquals(false, persistence.loadState().lastCanScheduleExact)
    }

    @Test
    fun cancel_all_with_clear_cache_resets_fired_ids_and_hydration_anchor() {
        val now = epochMs("2027-01-02T09:00")
        val backend = FakeAlarmBackend(allowExact = true)
        val persistence = FakePersistence(
            initialized = true,
            state = LocalNotificationRuntimeState(
                prefs = LocalNotificationPrefs(
                    enabled = true,
                    blockRemindersEnabled = false,
                    morningBriefingEnabled = false,
                    eveningCheckinEnabled = false,
                ),
            ),
        )
        val coordinator = LocalNotificationCoordinator(
            persistence = persistence,
            alarmBackend = backend,
            hasNotificationPermission = { true },
            clockMs = { now },
            timeZone = { tz },
        )
        coordinator.markFired("hydration:123", LocalNotificationKind.HYDRATION)
        assertEquals(now, persistence.loadState().lastHydrationFiredAtEpochMs)
        assertTrue(persistence.loadFiredIds().containsKey("hydration:123"))

        coordinator.cancelAll(clearCache = true)
        assertEquals(null, persistence.loadState().lastHydrationFiredAtEpochMs)
        assertTrue(persistence.loadFiredIds().isEmpty())
    }
}
