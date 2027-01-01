package com.pedro.routine.android

import android.Manifest
import android.app.AlertDialog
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
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.ApiException
import com.google.android.gms.common.api.CommonStatusCodes
import com.google.android.gms.common.api.Scope
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.pedro.routine.android.notifications.LinityNotificationHelper
import com.pedro.routine.android.notifications.LocalNotificationScheduler
import com.pedro.routine.android.notifications.LocalNotificationStateBus
import com.pedro.routine.android.widget.LinityTasksWidget
import com.pedro.routine.android.widget.SharedPrefsWidgetCacheStore
import com.pedro.routine.state.ConnectionStatus
import com.pedro.routine.state.RoutineStore
import com.pedro.routine.ui.PdfPickTarget
import com.pedro.routine.ui.RoutineApp
import com.pedro.routine.ui.screens.LocalNotificationUiState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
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
    private var notifPermissionPermanentlyDenied by mutableStateOf(false)
    private var canScheduleExactAlarms by mutableStateOf(true)
    private var isSyncingNotifications by mutableStateOf(false)
    private var pendingEnableNotifications = false
    private var lastConfiguredServerUrl: String? = null
    private var pendingGoogleAuthCodeCallback: ((String) -> Unit)? = null
    private var pendingGoogleAuthWebFallback: (() -> Unit)? = null

    private val googleAuthLauncher = registerForActivityResult(
        ActivityResultContracts.StartIntentSenderForResult(),
    ) { activityResult ->
        val onCode = pendingGoogleAuthCodeCallback
        val onFallback = pendingGoogleAuthWebFallback
        pendingGoogleAuthCodeCallback = null
        pendingGoogleAuthWebFallback = null

        if (activityResult.resultCode != RESULT_OK) {
            return@registerForActivityResult
        }
        try {
            val authResult = Identity.getAuthorizationClient(this)
                .getAuthorizationResultFromIntent(activityResult.data)
            val code = authResult.serverAuthCode
            if (!code.isNullOrBlank()) {
                onCode?.invoke(code)
            } else {
                store.showError("O Google não retornou um código de autorização. Tente novamente.")
            }
        } catch (e: ApiException) {
            if (e.statusCode == CommonStatusCodes.CANCELED) return@registerForActivityResult
            if (e.statusCode == CommonStatusCodes.DEVELOPER_ERROR) {
                store.showError(
                    "Erro de configuração OAuth Android (SHA-1 ou pacote não cadastrado no Google Cloud).",
                )
            } else {
                onFallback?.invoke() ?: store.showError("Falha ao autorizar conta Google (${e.statusCode}).")
            }
        } catch (t: Throwable) {
            store.showError("Falha ao autorizar conta Google: ${t.message ?: "erro desconhecido"}")
        }
    }

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        val actuallyGranted = granted || LinityNotificationHelper.hasNotificationPermission(applicationContext)
        hasNotifPermission = actuallyGranted
        if (actuallyGranted) {
            notifPermissionPermanentlyDenied = false
            if (pendingEnableNotifications) {
                pendingEnableNotifications = false
                activateLocalNotifications()
            }
        } else {
            pendingEnableNotifications = false
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                notifPermissionPermanentlyDenied = !shouldShowRequestPermissionRationale(
                    Manifest.permission.POST_NOTIFICATIONS,
                )
            }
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
        lastConfiguredServerUrl = storage.load().takeIf { it.isConfigured }
            ?.serverUrl?.trim()?.trimEnd('/')
        store = RoutineStore(storage = storage, scope = appScope)
        pendingGoogleOAuthError?.let { err ->
            store.showError(err)
            pendingGoogleOAuthError = null
        }
        val widgetCache = SharedPrefsWidgetCacheStore(applicationContext)
        LinityNotificationHelper.ensureChannels(applicationContext)
        LocalNotificationScheduler.migrateLegacyIfNeeded(applicationContext)
        LocalNotificationStateBus.refreshFrom(applicationContext)
        LocalNotificationScheduler.ensurePeriodicSync(applicationContext)
        refreshPermissionStates()

        setContent {
            val state by store.state.collectAsState()
            val notifRuntime by LocalNotificationStateBus.state.collectAsState()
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

            // Refresh widget cache when fresh overview arrives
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

            // Debounced foreground reschedule of local notifications whenever data or prefs change
            LaunchedEffect(
                state.overview,
                state.hydration,
                state.workoutDashboard,
                state.effectiveModules,
                notifRuntime.prefs,
                state.config.isConfigured,
            ) {
                if (notifRuntime.prefs.enabled && state.config.isConfigured) {
                    val hasAnyData = state.overview != null || state.hydration != null
                    if (hasAnyData) {
                        delay(400L)
                        withContext(Dispatchers.IO) {
                            LocalNotificationScheduler.rescheduleFromData(
                                context = applicationContext,
                                overview = state.overview,
                                hydration = state.hydration,
                                workoutDashboard = state.workoutDashboard,
                                modules = state.effectiveModules,
                                syncedNow = state.connectionStatus == ConnectionStatus.ONLINE,
                            )
                        }
                    }
                }
            }

            // Reset widget & local notification cache when server config is cleared or changed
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
                    if (!state.config.isConfigured ||
                        (lastConfiguredServerUrl != null && lastConfiguredServerUrl != normalizedUrl)
                    ) {
                        LocalNotificationScheduler.cancelAll(applicationContext, clearCache = true)
                    }
                    lastConfiguredServerUrl = if (state.config.isConfigured) normalizedUrl else null
                    runCatching {
                        LinityTasksWidget.triggerRender(applicationContext)
                    }
                }
            }

            val localNotifUiState = LocalNotificationUiState(
                prefs = notifRuntime.prefs,
                hasNotificationPermission = hasNotifPermission,
                notificationPermissionPermanentlyDenied = notifPermissionPermanentlyDenied,
                canScheduleExactAlarms = canScheduleExactAlarms,
                scheduledCount = notifRuntime.activeAlarms.size,
                nextHydrationReminderEpochMs = notifRuntime.nextHydrationReminderEpochMs,
                lastSyncEpochMs = notifRuntime.lastSyncEpochMs,
                isSyncing = isSyncingNotifications,
                statusMessage = notifRuntime.statusMessage,
                errorMessage = notifRuntime.lastSyncError,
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
                onRequestNativeGoogleSignIn = { serverClientId, onAuthCode, onFallbackWeb ->
                    launchNativeGoogleAuthorization(serverClientId, onAuthCode, onFallbackWeb)
                },
                localNotificationUiState = localNotifUiState,
                onToggleLocalNotifications = { enable ->
                    if (enable) {
                        enableLocalNotificationsWithPermissionFlow()
                    } else {
                        appScope.launch(Dispatchers.IO) {
                            LocalNotificationScheduler.updatePrefs(applicationContext) {
                                it.copy(enabled = false)
                            }
                        }
                    }
                },
                onUpdateLocalNotificationPrefs = { transform ->
                    appScope.launch(Dispatchers.IO) {
                        LocalNotificationScheduler.updatePrefs(applicationContext, transform)
                    }
                },
                onSendTestNotification = {
                    val granted = LinityNotificationHelper.hasNotificationPermission(applicationContext)
                    hasNotifPermission = granted
                    if (!granted) {
                        enableLocalNotificationsWithPermissionFlow()
                    } else {
                        LinityNotificationHelper.showTestNotification(applicationContext)
                    }
                },
                onSyncNotificationsNow = {
                    if (!isSyncingNotifications) {
                        isSyncingNotifications = true
                        appScope.launch {
                            withContext(Dispatchers.IO) {
                                LocalNotificationScheduler.syncNow(applicationContext)
                            }
                            isSyncingNotifications = false
                        }
                    }
                },
                onOpenNotificationSettings = {
                    openAppNotificationSettings()
                },
                onOpenExactAlarmSettings = {
                    openExactAlarmSettings()
                },
            )
        }
    }

    override fun onResume() {
        super.onResume()
        val prevExact = canScheduleExactAlarms
        refreshPermissionStates()
        LocalNotificationStateBus.refreshFrom(applicationContext)
        if (canScheduleExactAlarms != prevExact) {
            appScope.launch(Dispatchers.IO) {
                LocalNotificationScheduler.rescheduleFromCache(applicationContext)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        consumeQuickAddIntent(intent)
    }

    private fun refreshPermissionStates() {
        val granted = LinityNotificationHelper.hasNotificationPermission(applicationContext)
        hasNotifPermission = granted
        if (granted) {
            notifPermissionPermanentlyDenied = false
        }
        canScheduleExactAlarms = LocalNotificationScheduler.canScheduleExactAlarms(applicationContext)
    }

    private fun enableLocalNotificationsWithPermissionFlow() {
        val granted = LinityNotificationHelper.hasNotificationPermission(applicationContext)
        hasNotifPermission = granted
        if (granted) {
            activateLocalNotifications()
            return
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pendingEnableNotifications = true
            if (shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS)) {
                showNotificationPermissionRationaleDialog()
            } else {
                notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        } else {
            activateLocalNotifications()
        }
    }

    private fun showNotificationPermissionRationaleDialog() {
        AlertDialog.Builder(this)
            .setTitle("Permitir notificações do Linity")
            .setMessage(
                "O Linity precisa da permissão de notificações para avisar sobre seus blocos, briefing matinal e hidratação direto neste aparelho.",
            )
            .setPositiveButton("Continuar") { _, _ ->
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
            }
            .setNegativeButton("Agora não") { _, _ ->
                pendingEnableNotifications = false
            }
            .setOnCancelListener {
                pendingEnableNotifications = false
            }
            .show()
    }

    private fun activateLocalNotifications() {
        appScope.launch(Dispatchers.IO) {
            val currentState = store.state.value
            LocalNotificationScheduler.updatePrefs(applicationContext) {
                it.copy(enabled = true)
            }
            if (currentState.overview != null || currentState.hydration != null) {
                LocalNotificationScheduler.rescheduleFromData(
                    context = applicationContext,
                    overview = currentState.overview,
                    hydration = currentState.hydration,
                    workoutDashboard = currentState.workoutDashboard,
                    modules = currentState.effectiveModules,
                    syncedNow = currentState.connectionStatus == ConnectionStatus.ONLINE,
                )
            } else if (currentState.config.isConfigured) {
                LocalNotificationScheduler.syncNow(applicationContext)
            }
        }
    }

    private fun launchNativeGoogleAuthorization(
        serverClientId: String,
        onAuthCode: (String) -> Unit,
        onFallbackWeb: () -> Unit,
    ) {
        val request = AuthorizationRequest.Builder()
            .setRequestedScopes(
                listOf(
                    Scope("https://www.googleapis.com/auth/calendar"),
                    Scope("openid"),
                    Scope("email"),
                ),
            )
            .requestOfflineAccess(serverClientId, /* forceCodeForRefreshToken = */ true)
            .build()

        Identity.getAuthorizationClient(this)
            .authorize(request)
            .addOnSuccessListener { result ->
                if (result.hasResolution()) {
                    val pendingIntent = result.pendingIntent
                    if (pendingIntent != null) {
                        pendingGoogleAuthCodeCallback = onAuthCode
                        pendingGoogleAuthWebFallback = onFallbackWeb
                        googleAuthLauncher.launch(
                            IntentSenderRequest.Builder(pendingIntent.intentSender).build(),
                        )
                    } else {
                        onFallbackWeb()
                    }
                } else {
                    val code = result.serverAuthCode
                    if (!code.isNullOrBlank()) {
                        onAuthCode(code)
                    } else {
                        onFallbackWeb()
                    }
                }
            }
            .addOnFailureListener { err ->
                val apiEx = err as? ApiException
                if (apiEx?.statusCode == CommonStatusCodes.CANCELED) {
                    return@addOnFailureListener
                }
                if (apiEx?.statusCode == CommonStatusCodes.DEVELOPER_ERROR) {
                    store.showError(
                        "Erro OAuth Android (código 10): confirme o cliente Android com pacote com.pedro.routine.android e SHA-1 no mesmo projeto do Google Cloud.",
                    )
                } else {
                    onFallbackWeb()
                }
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

    private fun openExactAlarmSettings() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val intent = Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM).apply {
                data = Uri.fromParts("package", packageName, null)
            }
            runCatching { startActivity(intent) }.onFailure {
                openAppNotificationSettings()
            }
        } else {
            openAppNotificationSettings()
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
