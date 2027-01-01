package com.pedro.routine.android.push

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

data class StoredPushState(
    val enabled: Boolean = false,
    val endpoint: String? = null,
    val syncedServerUrl: String? = null,
    val distributor: String? = null,
    val statusMessage: String? = null,
    val errorMessage: String? = null,
)

class UnifiedPushPrefs(context: Context) {
    private val prefs = context.applicationContext
        .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun load(): StoredPushState = StoredPushState(
        enabled = prefs.getBoolean(KEY_ENABLED, false),
        endpoint = prefs.getString(KEY_ENDPOINT, null)?.takeIf { it.isNotBlank() },
        syncedServerUrl = prefs.getString(KEY_SYNCED_SERVER_URL, null)?.takeIf { it.isNotBlank() },
        distributor = prefs.getString(KEY_DISTRIBUTOR, null)?.takeIf { it.isNotBlank() },
        statusMessage = prefs.getString(KEY_STATUS, null)?.takeIf { it.isNotBlank() },
        errorMessage = prefs.getString(KEY_ERROR, null)?.takeIf { it.isNotBlank() },
    )

    fun update(transform: (StoredPushState) -> StoredPushState): StoredPushState {
        val next = transform(load())
        prefs.edit()
            .putBoolean(KEY_ENABLED, next.enabled)
            .putString(KEY_ENDPOINT, next.endpoint)
            .putString(KEY_SYNCED_SERVER_URL, next.syncedServerUrl)
            .putString(KEY_DISTRIBUTOR, next.distributor)
            .putString(KEY_STATUS, next.statusMessage)
            .putString(KEY_ERROR, next.errorMessage)
            .apply()
        UnifiedPushStateBus.emit(next)
        return next
    }

    companion object {
        private const val PREFS_NAME = "routine_unifiedpush_prefs"
        private const val KEY_ENABLED = "enabled"
        private const val KEY_ENDPOINT = "endpoint"
        private const val KEY_SYNCED_SERVER_URL = "synced_server_url"
        private const val KEY_DISTRIBUTOR = "distributor"
        private const val KEY_STATUS = "status_message"
        private const val KEY_ERROR = "error_message"
    }
}

object UnifiedPushStateBus {
    private val _state = MutableStateFlow(StoredPushState())
    val state: StateFlow<StoredPushState> = _state.asStateFlow()

    fun refreshFrom(context: Context) {
        _state.value = UnifiedPushPrefs(context).load()
    }

    internal fun emit(value: StoredPushState) {
        _state.value = value
    }
}
