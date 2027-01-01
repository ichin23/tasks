package com.pedro.routine.android

import android.Manifest
import android.content.Intent
import android.graphics.Color as AndroidColor
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.provider.Settings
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.pedro.routine.android.push.LinityNotificationHelper
import com.pedro.routine.android.push.UnifiedPushManager
import com.pedro.routine.android.push.UnifiedPushStateBus
import com.pedro.routine.android.widget.LinityTasksWidget
import com.pedro.routine.android.widget.SharedPrefsWidgetCacheStore
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineStore
import com.pedro.routine.ui.PdfPickTarget
import com.pedro.routine.ui.RoutineApp
import com.pedro.routine.ui.screens.UnifiedPushUiState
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
    private var openHydrationRequestId by mutableIntStateOf(0)
    private var googleOAuthReturnId by mutableIntStateOf(0)
    private var pendingGoogleOAuthError: String? = null
    private var hasNotifPermission by mutableStateOf(true)
    private var isTestingPush by mutableStateOf(false)
    private var pendingEnableUnifiedPush = false

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasNotifPermission = granted || LinityNotificationHelper.hasNotificationPermission(applicationContext)
        if (granted && pendingEnableUnifiedPush) {
            pendingEnableUnifiedPush = false
            UnifiedPushManager.enable(applicationContext)
        } else {
            pendingEnableUnifiedPush = false
        }
    }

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
        pendingGoogleOAuthError?.let { err ->
            store.showError(err)
            pendingGoogleOAuthError = null
        }
        val widgetCache = SharedPrefsWidgetCacheStore(applicationContext)
        LinityNotificationHelper.ensureChannels(applicationContext)
        UnifiedPushStateBus.refreshFrom(applicationContext)
        hasNotifPermission = LinityNotificationHelper.hasNotificationPermission(applicationContext)

        setContent {
            val state by store.state.collectAsState()
            val storedPush by UnifiedPushStateBus.state.collectAsState()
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
                    UnifiedPushManager.syncIfServerChanged(applicationContext)
                }
            }

            val normalizedServerUrl = state.config.serverUrl.trim().trimEnd('/')
            val detectedDistributor = storedPush.distributor
                ?: UnifiedPushManager.chooseDistributor(applicationContext)
            val pushUiState = UnifiedPushUiState(
                enabled = storedPush.enabled,
                hasNotificationPermission = hasNotifPermission,
                distributor = detectedDistributor,
                endpoint = storedPush.endpoint,
                syncedWithCurrentServer = storedPush.syncedServerUrl != null &&
                    storedPush.syncedServerUrl == normalizedServerUrl,
                statusMessage = storedPush.statusMessage,
                errorMessage = storedPush.errorMessage,
                isTesting = isTestingPush,
            )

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
                openHydrationRequestId = openHydrationRequestId,
                googleOAuthReturnId = googleOAuthReturnId,
                onOpenExternalUrl = { url ->
                    runCatching {
                        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                    }.onFailure {
                        store.showError("Nenhum navegador encontrado para abrir o login do Google.")
                    }
                },
                pushUiState = pushUiState,
                onToggleUnifiedPush = { enable ->
                    if (enable) {
                        enableUnifiedPushWithPermissionCheck()
                    } else {
                        appScope.launch(Dispatchers.IO) {
                            UnifiedPushManager.disable(applicationContext)
                        }
                    }
                },
                onSendTestPush = {
                    if (!isTestingPush) {
                        isTestingPush = true
                        appScope.launch {
                            withContext(Dispatchers.IO) {
                                UnifiedPushManager.sendTestPush(applicationContext)
                            }
                            isTestingPush = false
                        }
                    }
                },
                onOpenNotificationSettings = {
                    openAppNotificationSettings()
                },
            )
        }
    }

    override fun onResume() {
        super.onResume()
        hasNotifPermission = LinityNotificationHelper.hasNotificationPermission(applicationContext)
        UnifiedPushStateBus.refreshFrom(applicationContext)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        consumeQuickAddIntent(intent)
    }

    private fun enableUnifiedPushWithPermissionCheck() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            !LinityNotificationHelper.hasNotificationPermission(applicationContext)
        ) {
            pendingEnableUnifiedPush = true
            notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            hasNotifPermission = true
            UnifiedPushManager.enable(applicationContext)
        }
    }

    private fun openAppNotificationSettings() {
        val intent = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).apply {
            putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
        }
        runCatching { startActivity(intent) }.onFailure {
            val fallback = Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.fromParts("package", packageName, null),
            )
            startActivity(fallback)
        }
    }

    private fun consumeQuickAddIntent(intent: Intent?) {
        if (intent?.getBooleanExtra(EXTRA_OPEN_QUICK_ADD, false) == true) {
            intent.removeExtra(EXTRA_OPEN_QUICK_ADD)
            openQuickAddRequestId++
        }
        if (intent?.getBooleanExtra(EXTRA_OPEN_HYDRATION, false) == true) {
            intent.removeExtra(EXTRA_OPEN_HYDRATION)
            openHydrationRequestId++
        }
        val data = intent?.data
        if (data != null &&
            data.scheme == "linity" &&
            data.host == "oauth" &&
            data.path?.startsWith("/google") == true
        ) {
            val status = data.getQueryParameter("status")
            val reason = data.getQueryParameter("reason")
            intent.data = null
            googleOAuthReturnId++
            if (status == "error") {
                val msg = "Conexão com Google Agenda falhou: ${reason ?: "cancelada pelo usuário"}."
                if (::store.isInitialized) {
                    store.showError(msg)
                } else {
                    pendingGoogleOAuthError = msg
                }
            } else if (::store.isInitialized) {
                store.refreshGoogleCalendarStatus()
                if (store.state.value.config.isConfigured) {
                    store.refreshAll()
                }
            }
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
        const val EXTRA_OPEN_HYDRATION = "com.pedro.routine.android.EXTRA_OPEN_HYDRATION"
    }
}
