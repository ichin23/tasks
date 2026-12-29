package com.pedro.routine.android

import android.content.Intent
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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import com.pedro.routine.android.widget.LinityTasksWidget
import com.pedro.routine.android.widget.SharedPrefsWidgetCacheStore
import com.pedro.routine.state.ConnectionStatus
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
    private var openQuickAddRequestId by mutableIntStateOf(0)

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

        consumeQuickAddIntent(intent)

        val storage = AndroidConfigStorage(applicationContext)
        store = RoutineStore(storage = storage, scope = appScope)
        val widgetCache = SharedPrefsWidgetCacheStore(applicationContext)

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

            LaunchedEffect(state.overview, state.connectionStatus) {
                val freshOverview = state.overview
                if (freshOverview != null &&
                    state.config.isConfigured &&
                    state.connectionStatus == ConnectionStatus.ONLINE
                ) {
                    withContext(Dispatchers.IO) {
                        widgetCache.saveFromApp(
                            overview = freshOverview,
                            serverUrl = state.config.serverUrl,
                        )
                        runCatching {
                            LinityTasksWidget.triggerRender(applicationContext)
                        }
                    }
                }
            }

            LaunchedEffect(
                state.config.darkTheme,
                state.config.serverUrl,
                state.config.authToken,
            ) {
                withContext(Dispatchers.IO) {
                    val normalizedUrl = state.config.serverUrl.trim().trimEnd('/')
                    val cachedServerUrl = widgetCache.load().serverUrl
                    if (!state.config.isConfigured ||
                        (cachedServerUrl != null && cachedServerUrl != normalizedUrl)
                    ) {
                        widgetCache.clear()
                    }
                    runCatching {
                        LinityTasksWidget.triggerRender(applicationContext)
                    }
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
                openQuickAddRequestId = openQuickAddRequestId,
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        consumeQuickAddIntent(intent)
    }

    private fun consumeQuickAddIntent(intent: Intent?) {
        if (intent?.getBooleanExtra(EXTRA_OPEN_QUICK_ADD, false) == true) {
            intent.removeExtra(EXTRA_OPEN_QUICK_ADD)
            openQuickAddRequestId++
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
    companion object {
        const val EXTRA_OPEN_QUICK_ADD = "com.pedro.routine.android.EXTRA_OPEN_QUICK_ADD"
    }
}
