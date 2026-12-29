package com.pedro.routine.android

import android.content.Context
import android.graphics.Color as AndroidColor
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.pedro.routine.state.ConfigStorage
import com.pedro.routine.state.RoutineAppConfig
import com.pedro.routine.state.RoutineStore
import com.pedro.routine.ui.PdfPickTarget
import com.pedro.routine.ui.RoutineApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {

    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var store: RoutineStore
    private var pendingPdfTarget: PdfPickTarget = PdfPickTarget.TIMETABLE
    private var pendingPdfHint: String? = null

    private val pdfPickerLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri != null) {
            handlePickedPdf(uri, pendingPdfTarget, pendingPdfHint)
        }
        pendingPdfTarget = PdfPickTarget.TIMETABLE
        pendingPdfHint = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        val storage = SharedPreferencesConfigStorage(applicationContext)
        store = RoutineStore(storage = storage, scope = appScope)

        setContent {
            val state by store.state.collectAsState()
            val darkTheme = state.config.darkTheme
            LaunchedEffect(darkTheme) {
                if (darkTheme) {
                    enableEdgeToEdge(
                        statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
                        navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
                    )
                } else {
                    enableEdgeToEdge(
                        statusBarStyle = SystemBarStyle.light(AndroidColor.TRANSPARENT, AndroidColor.TRANSPARENT),
                        navigationBarStyle = SystemBarStyle.light(AndroidColor.TRANSPARENT, AndroidColor.TRANSPARENT),
                    )
                }
            }

            RoutineApp(
                store = store,
                onRequestPdfPick = { target, hint ->
                    pendingPdfTarget = target
                    pendingPdfHint = hint
                    pdfPickerLauncher.launch(arrayOf("application/pdf"))
                },
                platformBackHandler = { enabled, onBack ->
                    BackHandler(enabled = enabled, onBack = onBack)
                },
            )
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        if (::store.isInitialized) {
            store.close()
        }
        appScope.cancel()
    }

    private fun handlePickedPdf(uri: Uri, target: PdfPickTarget, hint: String?) {
        val defaultName = if (target == PdfPickTarget.WORKOUT) "ficha-treino.pdf" else "horario.pdf"
        appScope.launch {
            val loaded = withContext(Dispatchers.IO) {
                runCatching {
                    val fileName = resolveFileName(uri) ?: defaultName
                    val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: throw IllegalStateException("Arquivo PDF vazio ou inacessível.")
                    fileName to bytes
                }
            }
            loaded.onSuccess { (fileName, bytes) ->
                when (target) {
                    PdfPickTarget.TIMETABLE -> store.uploadPdfTimetable(
                        pdfBytes = bytes,
                        fileName = fileName,
                        hint = hint,
                    )

                    PdfPickTarget.WORKOUT -> store.uploadWorkoutPdf(
                        pdfBytes = bytes,
                        fileName = fileName,
                    )
                }
            }.onFailure { err ->
                store.showError("Não foi possível ler o PDF selecionado: ${err.message ?: "erro de leitura"}")
            }
        }
    }

    private fun resolveFileName(uri: Uri): String? {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) return cursor.getString(idx)
            }
        }
        return null
    }
}

private class SharedPreferencesConfigStorage(context: Context) : ConfigStorage {
    private val prefs = context.getSharedPreferences("routine_mobile_prefs", Context.MODE_PRIVATE)

    override fun load(): RoutineAppConfig = RoutineAppConfig(
        serverUrl = prefs.getString(KEY_SERVER_URL, "http://100.64.0.1:8080").orEmpty(),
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
        private const val KEY_SERVER_URL = "server_url"
        private const val KEY_AUTH_TOKEN = "auth_token"
        private const val KEY_DARK_THEME = "dark_theme"
        private const val KEY_HIDE_SLEEP = "hide_sleep_in_week"
    }
}
