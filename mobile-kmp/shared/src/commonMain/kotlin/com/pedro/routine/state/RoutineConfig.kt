package com.pedro.routine.state

import com.pedro.routine.model.FeatureModules

data class RoutineAppConfig(
    val serverUrl: String = "http://100.64.0.1:8080",
    val authToken: String = "",
    val darkTheme: Boolean = true,
    val hideSleepInWeek: Boolean = true,
    val onboardingCompleted: Boolean = false,
    val autoRescheduleEnabled: Boolean = true,
    val modules: FeatureModules = FeatureModules(),
    val pendingSettingsSync: Boolean = false,
) {
    val isConfigured: Boolean
        get() = serverUrl.isNotBlank() && authToken.isNotBlank()
}

interface ConfigStorage {
    fun load(): RoutineAppConfig
    fun save(config: RoutineAppConfig)
}

class InMemoryConfigStorage(
    private var current: RoutineAppConfig = RoutineAppConfig(),
) : ConfigStorage {
    override fun load(): RoutineAppConfig = current
    override fun save(config: RoutineAppConfig) {
        current = config
    }
}
