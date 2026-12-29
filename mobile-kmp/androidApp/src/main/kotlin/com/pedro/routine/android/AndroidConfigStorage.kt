package com.pedro.routine.android

import android.content.Context
import com.pedro.routine.state.ConfigStorage
import com.pedro.routine.state.RoutineAppConfig

/**
 * Shared preference storage for Linity server URL, bearer token, and UI theme.
 * Used by both [MainActivity] and the home screen widget so credentials and theme never drift.
 */
class AndroidConfigStorage(context: Context) : ConfigStorage {
    private val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun load(): RoutineAppConfig = RoutineAppConfig(
        serverUrl = prefs.getString(KEY_SERVER_URL, DEFAULT_SERVER_URL).orEmpty(),
        authToken = prefs.getString(KEY_AUTH_TOKEN, "").orEmpty(),
        darkTheme = prefs.getBoolean(KEY_DARK_THEME, true),
        hideSleepInWeek = prefs.getBoolean(KEY_HIDE_SLEEP, true),
    )

    override fun save(config: RoutineAppConfig) {
        prefs.edit()
            .putString(KEY_SERVER_URL, config.serverUrl)
            .putString(KEY_AUTH_TOKEN, config.authToken)
            .putBoolean(KEY_DARK_THEME, config.darkTheme)
            .putBoolean(KEY_HIDE_SLEEP, config.hideSleepInWeek)
            .apply()
    }

    companion object {
        const val PREFS_NAME = "routine_mobile_prefs"
        private const val DEFAULT_SERVER_URL = "http://100.64.0.1:8080"
        private const val KEY_SERVER_URL = "server_url"
        private const val KEY_AUTH_TOKEN = "auth_token"
        private const val KEY_DARK_THEME = "dark_theme"
        private const val KEY_HIDE_SLEEP = "hide_sleep_in_week"
    }
}
