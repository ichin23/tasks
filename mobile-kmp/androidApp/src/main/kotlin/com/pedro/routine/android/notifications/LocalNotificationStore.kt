package com.pedro.routine.android.notifications

import android.content.Context
import com.pedro.routine.model.FeatureModules
import com.pedro.routine.model.HydrationStatus
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.WorkoutDashboardResponse
import com.pedro.routine.notifications.LocalNotificationKind
import com.pedro.routine.notifications.LocalNotificationPrefs
import com.pedro.routine.notifications.PlannedNotification
import com.pedro.routine.notifications.planLocalNotifications
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.datetime.TimeZone
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString

private const val FIRED_ID_TTL_MS = 48L * 3_600_000L

@Serializable
data class LocalNotificationRuntimeState(
    val prefs: LocalNotificationPrefs = LocalNotificationPrefs(),
    val activeAlarms: List<PlannedNotification> = emptyList(),
    val lastHydrationFiredAtEpochMs: Long? = null,
    val lastSyncEpochMs: Long? = null,
    val lastSyncError: String? = null,
    val statusMessage: String? = null,
    val lastCanScheduleExact: Boolean? = null,
) {
    val nextHydrationReminderEpochMs: Long?
        get() = activeAlarms
            .asSequence()
            .filter { it.kind == LocalNotificationKind.HYDRATION }
            .minOfOrNull { it.fireAtEpochMs }
}

data class CachedNotificationData(
    val overview: ScheduleOverview? = null,
    val hydration: HydrationStatus? = null,
    val workoutDashboard: WorkoutDashboardResponse? = null,
    val modules: FeatureModules = FeatureModules(),
)

interface AlarmBackend {
    fun canScheduleExact(): Boolean
    fun scheduleExact(requestCode: Int, notificationId: String, fireAtEpochMs: Long)
    fun scheduleInexact(requestCode: Int, notificationId: String, fireAtEpochMs: Long)
    fun cancel(requestCode: Int, notificationId: String)
}

interface NotificationPersistence {
    fun loadState(): LocalNotificationRuntimeState
    fun saveState(state: LocalNotificationRuntimeState)
    fun loadCachedSnapshot(): CachedNotificationData
    fun saveCachedSnapshot(data: CachedNotificationData)
    fun loadFiredIds(): Map<String, Long>
    fun saveFiredIds(fired: Map<String, Long>)
    fun hasInitializedPrefs(): Boolean
    fun consumeLegacyUnifiedPushEnabled(): Boolean
}

class SharedPrefsNotificationPersistence(context: Context) : NotificationPersistence {
    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun loadState(): LocalNotificationRuntimeState {
        val rawPrefs = prefs.getString(KEY_PREFS_JSON, null)
        val parsedPrefs = rawPrefs?.let {
            runCatching { RoutineJson.decodeFromString<LocalNotificationPrefs>(it) }.getOrNull()
        } ?: LocalNotificationPrefs()

        val rawAlarms = prefs.getString(KEY_ACTIVE_ALARMS_JSON, null)
        val parsedAlarms = rawAlarms?.let {
            runCatching { RoutineJson.decodeFromString<List<PlannedNotification>>(it) }.getOrNull()
        }.orEmpty()

        val lastHydration = if (prefs.contains(KEY_LAST_HYDRATION_FIRED_MS)) {
            prefs.getLong(KEY_LAST_HYDRATION_FIRED_MS, 0L).takeIf { it > 0L }
        } else {
            null
        }
        val lastSync = if (prefs.contains(KEY_LAST_SYNC_MS)) {
            prefs.getLong(KEY_LAST_SYNC_MS, 0L).takeIf { it > 0L }
        } else {
            null
        }

        val lastCanExact = if (prefs.contains(KEY_LAST_CAN_SCHEDULE_EXACT)) {
            prefs.getBoolean(KEY_LAST_CAN_SCHEDULE_EXACT, false)
        } else {
            null
        }

        return LocalNotificationRuntimeState(
            prefs = parsedPrefs,
            activeAlarms = parsedAlarms,
            lastHydrationFiredAtEpochMs = lastHydration,
            lastSyncEpochMs = lastSync,
            lastSyncError = prefs.getString(KEY_LAST_SYNC_ERROR, null),
            statusMessage = prefs.getString(KEY_STATUS_MESSAGE, null),
            lastCanScheduleExact = lastCanExact,
        )
    }

    override fun saveState(state: LocalNotificationRuntimeState) {
        val editor = prefs.edit()
            .putString(KEY_PREFS_JSON, RoutineJson.encodeToString(state.prefs))
            .putString(KEY_ACTIVE_ALARMS_JSON, RoutineJson.encodeToString(state.activeAlarms))
            .putString(KEY_LAST_SYNC_ERROR, state.lastSyncError)
            .putString(KEY_STATUS_MESSAGE, state.statusMessage)
        if (state.lastHydrationFiredAtEpochMs != null) {
            editor.putLong(KEY_LAST_HYDRATION_FIRED_MS, state.lastHydrationFiredAtEpochMs)
        } else {
            editor.remove(KEY_LAST_HYDRATION_FIRED_MS)
        }
        if (state.lastSyncEpochMs != null) {
            editor.putLong(KEY_LAST_SYNC_MS, state.lastSyncEpochMs)
        } else {
            editor.remove(KEY_LAST_SYNC_MS)
        }
        if (state.lastCanScheduleExact != null) {
            editor.putBoolean(KEY_LAST_CAN_SCHEDULE_EXACT, state.lastCanScheduleExact)
        } else {
            editor.remove(KEY_LAST_CAN_SCHEDULE_EXACT)
        }
        editor.apply()
    }

    override fun loadCachedSnapshot(): CachedNotificationData {
        val overview = prefs.getString(KEY_CACHED_OVERVIEW_JSON, null)?.let {
            runCatching { RoutineJson.decodeFromString<ScheduleOverview>(it) }.getOrNull()
        }
        val hydration = prefs.getString(KEY_CACHED_HYDRATION_JSON, null)?.let {
            runCatching { RoutineJson.decodeFromString<HydrationStatus>(it) }.getOrNull()
        }
        val workout = prefs.getString(KEY_CACHED_WORKOUT_JSON, null)?.let {
            runCatching { RoutineJson.decodeFromString<WorkoutDashboardResponse>(it) }.getOrNull()
        }
        val modules = prefs.getString(KEY_CACHED_MODULES_JSON, null)?.let {
            runCatching { RoutineJson.decodeFromString<FeatureModules>(it) }.getOrNull()
        } ?: FeatureModules()
        return CachedNotificationData(
            overview = overview,
            hydration = hydration,
            workoutDashboard = workout,
            modules = modules,
        )
    }

    override fun saveCachedSnapshot(data: CachedNotificationData) {
        val editor = prefs.edit()
            .putString(KEY_CACHED_MODULES_JSON, RoutineJson.encodeToString(data.modules))
        if (data.overview != null) {
            editor.putString(KEY_CACHED_OVERVIEW_JSON, RoutineJson.encodeToString(data.overview))
        } else {
            editor.remove(KEY_CACHED_OVERVIEW_JSON)
        }
        if (data.hydration != null) {
            editor.putString(KEY_CACHED_HYDRATION_JSON, RoutineJson.encodeToString(data.hydration))
        } else {
            editor.remove(KEY_CACHED_HYDRATION_JSON)
        }
        if (data.workoutDashboard != null) {
            editor.putString(KEY_CACHED_WORKOUT_JSON, RoutineJson.encodeToString(data.workoutDashboard))
        } else {
            editor.remove(KEY_CACHED_WORKOUT_JSON)
        }
        editor.apply()
    }

    override fun loadFiredIds(): Map<String, Long> {
        val raw = prefs.getString(KEY_FIRED_IDS_JSON, null) ?: return emptyMap()
        return runCatching { RoutineJson.decodeFromString<Map<String, Long>>(raw) }
            .getOrDefault(emptyMap())
    }

    override fun saveFiredIds(fired: Map<String, Long>) {
        prefs.edit()
            .putString(KEY_FIRED_IDS_JSON, RoutineJson.encodeToString(fired))
            .apply()
    }

    override fun hasInitializedPrefs(): Boolean = prefs.contains(KEY_PREFS_JSON)

    override fun consumeLegacyUnifiedPushEnabled(): Boolean {
        val legacy = appContext.getSharedPreferences(LEGACY_UNIFIEDPUSH_PREFS, Context.MODE_PRIVATE)
        val wasEnabled = legacy.getBoolean(LEGACY_KEY_ENABLED, false)
        if (legacy.all.isNotEmpty()) {
            legacy.edit().clear().apply()
        }
        return wasEnabled
    }

    companion object {
        const val PREFS_NAME = "linity_local_notifications"
        private const val LEGACY_UNIFIEDPUSH_PREFS = "routine_unifiedpush_prefs"
        private const val LEGACY_KEY_ENABLED = "enabled"

        private const val KEY_PREFS_JSON = "prefs_json"
        private const val KEY_ACTIVE_ALARMS_JSON = "active_alarms_json"
        private const val KEY_CACHED_OVERVIEW_JSON = "cached_overview_json"
        private const val KEY_CACHED_HYDRATION_JSON = "cached_hydration_json"
        private const val KEY_CACHED_WORKOUT_JSON = "cached_workout_json"
        private const val KEY_CACHED_MODULES_JSON = "cached_modules_json"
        private const val KEY_LAST_HYDRATION_FIRED_MS = "last_hydration_fired_epoch_ms"
        private const val KEY_LAST_SYNC_MS = "last_sync_epoch_ms"
        private const val KEY_LAST_SYNC_ERROR = "last_sync_error"
        private const val KEY_STATUS_MESSAGE = "status_message"
        private const val KEY_FIRED_IDS_JSON = "fired_ids_json"
        private const val KEY_LAST_CAN_SCHEDULE_EXACT = "last_can_schedule_exact"
    }
}

class LocalNotificationCoordinator(
    private val persistence: NotificationPersistence,
    private val alarmBackend: AlarmBackend,
    private val hasNotificationPermission: () -> Boolean,
    private val clockMs: () -> Long = { System.currentTimeMillis() },
    private val timeZone: () -> TimeZone = { TimeZone.currentSystemDefault() },
    private val onStateChanged: (LocalNotificationRuntimeState) -> Unit = {},
) {
    private val lock = Any()

    fun migrateLegacyIfNeeded(): Boolean = synchronized(lock) {
        if (persistence.hasInitializedPrefs()) return false
        val legacyWasEnabled = persistence.consumeLegacyUnifiedPushEnabled()
        val shouldEnable = legacyWasEnabled && hasNotificationPermission()
        val initial = persistence.loadState().copy(
            prefs = LocalNotificationPrefs(enabled = shouldEnable),
            statusMessage = if (shouldEnable) {
                "Notificações migradas automaticamente para lembretes locais."
            } else {
                null
            },
        )
        persistence.saveState(initial)
        onStateChanged(initial)
        shouldEnable
    }

    fun rescheduleFromData(
        overview: ScheduleOverview?,
        hydration: HydrationStatus?,
        workoutDashboard: WorkoutDashboardResponse?,
        modules: FeatureModules,
        syncedNow: Boolean = false,
        forceReapply: Boolean = false,
    ): LocalNotificationRuntimeState = synchronized(lock) {
        val snapshot = CachedNotificationData(
            overview = overview,
            hydration = hydration,
            workoutDashboard = workoutDashboard,
            modules = modules,
        )
        persistence.saveCachedSnapshot(snapshot)
        applyPlanLocked(snapshot = snapshot, syncedNow = syncedNow, forceReapply = forceReapply)
    }

    fun rescheduleFromCache(forceReapply: Boolean = false): LocalNotificationRuntimeState = synchronized(lock) {
        val snapshot = persistence.loadCachedSnapshot()
        applyPlanLocked(snapshot = snapshot, syncedNow = false, forceReapply = forceReapply)
    }

    fun updatePrefs(
        transform: (LocalNotificationPrefs) -> LocalNotificationPrefs,
    ): LocalNotificationRuntimeState = synchronized(lock) {
        val current = persistence.loadState()
        val nextPrefs = transform(current.prefs)
        val updated = current.copy(
            prefs = nextPrefs,
            lastSyncError = null,
            statusMessage = if (nextPrefs.enabled) {
                "Preferências de notificação atualizadas."
            } else {
                "Notificações locais desativadas neste aparelho."
            },
        )
        persistence.saveState(updated)
        if (!nextPrefs.enabled) {
            cancelAlarmsLocked(updated.activeAlarms)
            val cleared = updated.copy(activeAlarms = emptyList())
            persistence.saveState(cleared)
            onStateChanged(cleared)
            cleared
        } else {
            val snapshot = persistence.loadCachedSnapshot()
            applyPlanLocked(snapshot = snapshot, syncedNow = false, forceReapply = false)
        }
    }

    fun cancelAll(clearCache: Boolean = false): LocalNotificationRuntimeState = synchronized(lock) {
        val current = persistence.loadState()
        cancelAlarmsLocked(current.activeAlarms)
        if (clearCache) {
            persistence.saveCachedSnapshot(CachedNotificationData())
            persistence.saveFiredIds(emptyMap())
        }
        val cleared = current.copy(
            activeAlarms = emptyList(),
            lastHydrationFiredAtEpochMs = if (clearCache) null else current.lastHydrationFiredAtEpochMs,
            lastCanScheduleExact = if (clearCache) null else current.lastCanScheduleExact,
            lastSyncError = null,
            statusMessage = if (clearCache) null else "Notificações locais canceladas.",
        )
        persistence.saveState(cleared)
        onStateChanged(cleared)
        cleared
    }

    fun markFired(notificationId: String, kind: LocalNotificationKind) = synchronized(lock) {
        val now = clockMs()
        val pruned = pruneFiredIds(persistence.loadFiredIds(), now).toMutableMap()
        pruned[notificationId] = now
        persistence.saveFiredIds(pruned)

        val current = persistence.loadState()
        val remaining = current.activeAlarms.filterNot { it.id == notificationId }
        val nextState = current.copy(
            activeAlarms = remaining,
            lastHydrationFiredAtEpochMs = if (kind == LocalNotificationKind.HYDRATION) {
                now
            } else {
                current.lastHydrationFiredAtEpochMs
            },
        )
        persistence.saveState(nextState)
        onStateChanged(nextState)
    }

    fun isAlreadyFired(notificationId: String): Boolean = synchronized(lock) {
        val now = clockMs()
        val fired = pruneFiredIds(persistence.loadFiredIds(), now)
        fired.containsKey(notificationId)
    }

    fun findActiveAlarm(notificationId: String): PlannedNotification? = synchronized(lock) {
        persistence.loadState().activeAlarms.firstOrNull { it.id == notificationId }
    }

    fun recordSyncError(message: String?): LocalNotificationRuntimeState = synchronized(lock) {
        val next = persistence.loadState().copy(
            lastSyncError = message,
            statusMessage = if (message == null) "Sincronizado." else null,
        )
        persistence.saveState(next)
        onStateChanged(next)
        next
    }

    private fun applyPlanLocked(
        snapshot: CachedNotificationData,
        syncedNow: Boolean,
        forceReapply: Boolean,
    ): LocalNotificationRuntimeState {
        val now = clockMs()
        val prunedFired = pruneFiredIds(persistence.loadFiredIds(), now)
        persistence.saveFiredIds(prunedFired)

        val current = persistence.loadState()
        if (!current.prefs.enabled) {
            cancelAlarmsLocked(current.activeAlarms)
            val disabledState = current.copy(
                activeAlarms = emptyList(),
                lastSyncEpochMs = if (syncedNow) now else current.lastSyncEpochMs,
            )
            persistence.saveState(disabledState)
            onStateChanged(disabledState)
            return disabledState
        }

        val planned = planLocalNotifications(
            nowEpochMs = now,
            timeZone = timeZone(),
            prefs = current.prefs,
            modules = snapshot.modules,
            overview = snapshot.overview,
            hydration = snapshot.hydration,
            workoutDashboard = snapshot.workoutDashboard,
            lastHydrationFiredAtEpochMs = current.lastHydrationFiredAtEpochMs,
        ).filterNot { prunedFired.containsKey(it.id) }

        val canExact = alarmBackend.canScheduleExact()
        val exactModeChanged = current.lastCanScheduleExact != null && current.lastCanScheduleExact != canExact
        val effectiveForce = forceReapply || exactModeChanged

        val prevById = current.activeAlarms.associateBy { it.id }
        val nextById = planned.associateBy { it.id }

        // Cancel alarms removed from the new plan or whose timing/requestCode changed
        for (old in current.activeAlarms) {
            val replacement = nextById[old.id]
            if (
                replacement == null ||
                replacement.fireAtEpochMs != old.fireAtEpochMs ||
                replacement.requestCode != old.requestCode
            ) {
                alarmBackend.cancel(old.requestCode, old.id)
            }
        }

        // Schedule new, changed, or force-reapplied alarms (including after exact-alarm revocation/grant)
        for (item in planned) {
            val previous = prevById[item.id]
            val unchanged = previous != null &&
                previous.fireAtEpochMs == item.fireAtEpochMs &&
                previous.requestCode == item.requestCode
            if (effectiveForce || !unchanged) {
                scheduleWithGracefulFallback(item)
            }
        }

        val nextState = current.copy(
            activeAlarms = planned,
            lastSyncEpochMs = if (syncedNow) now else current.lastSyncEpochMs,
            lastSyncError = if (syncedNow) null else current.lastSyncError,
            lastCanScheduleExact = canExact,
        )
        persistence.saveState(nextState)
        onStateChanged(nextState)
        return nextState
    }

    private fun scheduleWithGracefulFallback(item: PlannedNotification) {
        if (alarmBackend.canScheduleExact()) {
            try {
                alarmBackend.scheduleExact(item.requestCode, item.id, item.fireAtEpochMs)
                return
            } catch (_: SecurityException) {
                // Exact alarm permission revoked at runtime; degrade safely
            }
        }
        alarmBackend.scheduleInexact(item.requestCode, item.id, item.fireAtEpochMs)
    }

    private fun cancelAlarmsLocked(alarms: List<PlannedNotification>) {
        for (alarm in alarms) {
            alarmBackend.cancel(alarm.requestCode, alarm.id)
        }
    }

    private fun pruneFiredIds(fired: Map<String, Long>, nowMs: Long): Map<String, Long> {
        val cutoff = nowMs - FIRED_ID_TTL_MS
        return fired.filterValues { it >= cutoff }
    }
}

object LocalNotificationStateBus {
    private val _state = MutableStateFlow(LocalNotificationRuntimeState())
    val state: StateFlow<LocalNotificationRuntimeState> = _state.asStateFlow()

    fun emit(newState: LocalNotificationRuntimeState) {
        _state.value = newState
    }

    fun refreshFrom(context: Context) {
        _state.value = SharedPrefsNotificationPersistence(context.applicationContext).loadState()
    }
}
