package com.pedro.routine.android.widget

import android.content.Context
import com.pedro.routine.model.RoutineJson
import com.pedro.routine.model.ScheduleOverview
import kotlinx.serialization.encodeToString

data class WidgetCacheState(
    val overview: ScheduleOverview? = null,
    val lastSyncedEpochMs: Long? = null,
    val isOffline: Boolean = false,
    val lastError: String? = null,
    val serverUrl: String? = null,
)

interface WidgetCacheStore {
    fun load(): WidgetCacheState
    fun save(state: WidgetCacheState)
}

class SharedPrefsWidgetCacheStore(context: Context) : WidgetCacheStore {
    private val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun load(): WidgetCacheState {
        val rawOverview = prefs.getString(KEY_OVERVIEW_JSON, null)
        val overview = rawOverview?.let { json ->
            runCatching { RoutineJson.decodeFromString<ScheduleOverview>(json) }.getOrNull()
        }
        val lastSynced = if (prefs.contains(KEY_LAST_SYNCED_MS)) {
            prefs.getLong(KEY_LAST_SYNCED_MS, 0L).takeIf { it > 0L }
        } else {
            null
        }
        return WidgetCacheState(
            overview = overview,
            lastSyncedEpochMs = lastSynced,
            isOffline = prefs.getBoolean(KEY_IS_OFFLINE, false),
            lastError = prefs.getString(KEY_LAST_ERROR, null),
            serverUrl = prefs.getString(KEY_SERVER_URL, null),
        )
    }

    override fun save(state: WidgetCacheState) {
        val editor = prefs.edit()
        val encoded = state.overview?.let { runCatching { RoutineJson.encodeToString(it) }.getOrNull() }
        if (encoded != null) {
            editor.putString(KEY_OVERVIEW_JSON, encoded)
        } else {
            editor.remove(KEY_OVERVIEW_JSON)
        }
        if (state.lastSyncedEpochMs != null) {
            editor.putLong(KEY_LAST_SYNCED_MS, state.lastSyncedEpochMs)
        } else {
            editor.remove(KEY_LAST_SYNCED_MS)
        }
        editor.putBoolean(KEY_IS_OFFLINE, state.isOffline)
        if (state.lastError != null) {
            editor.putString(KEY_LAST_ERROR, state.lastError)
        } else {
            editor.remove(KEY_LAST_ERROR)
        }
        if (state.serverUrl != null) {
            editor.putString(KEY_SERVER_URL, state.serverUrl)
        } else {
            editor.remove(KEY_SERVER_URL)
        }
        editor.apply()
    }

    fun saveFromApp(
        overview: ScheduleOverview,
        serverUrl: String,
        syncedAtEpochMs: Long = System.currentTimeMillis(),
    ) {
        save(
            WidgetCacheState(
                overview = overview,
                lastSyncedEpochMs = syncedAtEpochMs,
                isOffline = false,
                lastError = null,
                serverUrl = serverUrl.trim().trimEnd('/'),
            ),
        )
    }

    fun clear() {
        save(WidgetCacheState())
    }

    companion object {
        private const val PREFS_NAME = "linity_widget_cache"
        private const val KEY_OVERVIEW_JSON = "overview_json"
        private const val KEY_LAST_SYNCED_MS = "last_synced_epoch_ms"
        private const val KEY_IS_OFFLINE = "is_offline"
        private const val KEY_LAST_ERROR = "last_error"
        private const val KEY_SERVER_URL = "server_url"
    }
}
