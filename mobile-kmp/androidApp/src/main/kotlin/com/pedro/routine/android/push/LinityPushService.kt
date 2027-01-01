package com.pedro.routine.android.push

import android.util.Log
import com.pedro.routine.model.parsePushNotificationPayload
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.unifiedpush.android.connector.FailedReason
import org.unifiedpush.android.connector.PushService
import org.unifiedpush.android.connector.data.PushEndpoint
import org.unifiedpush.android.connector.data.PushMessage

class LinityPushService : PushService() {

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onNewEndpoint(endpoint: PushEndpoint, instance: String) {
        Log.i(TAG, "UnifiedPush onNewEndpoint ($instance): ${endpoint.url}")
        serviceScope.launch {
            UnifiedPushManager.syncEndpointToServer(applicationContext, endpoint.url)
        }
    }

    override fun onMessage(message: PushMessage, instance: String) {
        val raw = message.content.decodeToString()
        Log.d(TAG, "UnifiedPush onMessage ($instance): ${raw.take(120)}")
        val payload = parsePushNotificationPayload(raw)
        LinityNotificationHelper.showNotification(applicationContext, payload)
    }

    override fun onRegistrationFailed(reason: FailedReason, instance: String) {
        Log.w(TAG, "UnifiedPush onRegistrationFailed ($instance): $reason")
        UnifiedPushPrefs(applicationContext).update {
            it.copy(
                enabled = false,
                statusMessage = null,
                errorMessage = "Registro UnifiedPush falhou ($reason). Verifique se o app ntfy está conectado ao servidor.",
            )
        }
    }

    override fun onUnregistered(instance: String) {
        Log.i(TAG, "UnifiedPush onUnregistered ($instance)")
        val prefs = UnifiedPushPrefs(applicationContext)
        val previous = prefs.load().endpoint
        prefs.update {
            it.copy(
                enabled = false,
                endpoint = null,
                syncedServerUrl = null,
                statusMessage = "Registro removido pelo distribuidor.",
                errorMessage = null,
            )
        }
        if (!previous.isNullOrBlank()) {
            serviceScope.launch {
                UnifiedPushManager.unregisterFromServer(applicationContext, previous)
            }
        }
    }

    override fun onTempUnavailable(instance: String) {
        Log.w(TAG, "UnifiedPush onTempUnavailable ($instance)")
        UnifiedPushPrefs(applicationContext).update {
            it.copy(
                statusMessage = "Distribuidor temporariamente indisponível; tentando novamente.",
            )
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        serviceScope.cancel()
    }

    companion object {
        private const val TAG = "LinityPushService"
    }
}
