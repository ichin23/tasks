package com.pedro.routine.android.push

import android.content.Context
import android.os.Build
import android.util.Log
import com.pedro.routine.android.AndroidConfigStorage
import com.pedro.routine.network.RoutineApiClient
import org.unifiedpush.android.connector.UnifiedPush

object UnifiedPushManager {
    private const val TAG = "UnifiedPushManager"
    private const val NTFY_PACKAGE = "io.heckel.ntfy"

    fun availableDistributors(context: Context): List<String> =
        runCatching { UnifiedPush.getDistributors(context) }.getOrDefault(emptyList())

    fun chooseDistributor(context: Context): String? {
        val distributors = availableDistributors(context)
        if (distributors.isEmpty()) return null
        val saved = runCatching { UnifiedPush.getSavedDistributor(context) }.getOrNull()
        if (saved != null && saved in distributors) return saved
        return distributors.firstOrNull { it == NTFY_PACKAGE } ?: distributors.first()
    }

    fun enable(context: Context) {
        val appContext = context.applicationContext
        val prefs = UnifiedPushPrefs(appContext)
        LinityNotificationHelper.ensureChannels(appContext)

        val chosen = chooseDistributor(appContext)
        if (chosen == null) {
            prefs.update {
                it.copy(
                    enabled = false,
                    distributor = null,
                    statusMessage = null,
                    errorMessage = "Nenhum distribuidor UnifiedPush encontrado. Instale o app ntfy e configure seu servidor primeiro.",
                )
            }
            return
        }

        prefs.update {
            it.copy(
                enabled = true,
                distributor = chosen,
                statusMessage = "Registrando com $chosen...",
                errorMessage = null,
            )
        }

        runCatching {
            UnifiedPush.saveDistributor(appContext, chosen)
            UnifiedPush.register(
                context = appContext,
                messageForDistributor = "Linity",
            )
        }.onFailure { err ->
            Log.e(TAG, "UnifiedPush.register failed", err)
            prefs.update {
                it.copy(
                    enabled = false,
                    statusMessage = null,
                    errorMessage = "Falha ao registrar UnifiedPush: ${err.message ?: "erro desconhecido"}",
                )
            }
        }
    }

    suspend fun disable(context: Context) {
        val appContext = context.applicationContext
        val prefs = UnifiedPushPrefs(appContext)
        val previousEndpoint = prefs.load().endpoint

        if (!previousEndpoint.isNullOrBlank()) {
            unregisterFromServer(appContext, previousEndpoint)
        }

        runCatching {
            UnifiedPush.unregister(appContext)
        }.onFailure { err ->
            Log.w(TAG, "UnifiedPush.unregister failed", err)
        }

        prefs.update {
            StoredPushState(
                enabled = false,
                endpoint = null,
                syncedServerUrl = null,
                distributor = chooseDistributor(appContext),
                statusMessage = "Push desativado neste dispositivo.",
                errorMessage = null,
            )
        }
    }

    suspend fun syncEndpointToServer(context: Context, endpointUrl: String) {
        val appContext = context.applicationContext
        val prefs = UnifiedPushPrefs(appContext)
        val cfg = AndroidConfigStorage(appContext).load()

        if (!cfg.isConfigured) {
            prefs.update {
                it.copy(
                    enabled = true,
                    endpoint = endpointUrl,
                    syncedServerUrl = null,
                    statusMessage = "Endpoint recebido; configure o servidor para sincronizar.",
                    errorMessage = null,
                )
            }
            return
        }

        val normalizedServer = cfg.serverUrl.trim().trimEnd('/')
        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifBlank { "Android" }
        val api = RoutineApiClient(cfg.serverUrl, cfg.authToken)
        try {
            api.registerPushEndpoint(endpointUrl, deviceName)
            prefs.update {
                it.copy(
                    enabled = true,
                    endpoint = endpointUrl,
                    syncedServerUrl = normalizedServer,
                    distributor = UnifiedPush.getAckDistributor(appContext)
                        ?: UnifiedPush.getSavedDistributor(appContext)
                        ?: it.distributor,
                    statusMessage = "Sincronizado com o servidor.",
                    errorMessage = null,
                )
            }
        } catch (t: Throwable) {
            Log.e(TAG, "Failed registering UnifiedPush endpoint on server", t)
            prefs.update {
                it.copy(
                    enabled = true,
                    endpoint = endpointUrl,
                    statusMessage = null,
                    errorMessage = "Falha ao salvar endpoint no servidor: ${t.message ?: "erro de rede"}",
                )
            }
        } finally {
            api.close()
        }
    }

    suspend fun syncIfServerChanged(context: Context) {
        val appContext = context.applicationContext
        val stored = UnifiedPushPrefs(appContext).load()
        if (!stored.enabled) return
        val endpoint = stored.endpoint
        if (endpoint.isNullOrBlank()) return

        val cfg = AndroidConfigStorage(appContext).load()
        if (!cfg.isConfigured) return

        val normalizedServer = cfg.serverUrl.trim().trimEnd('/')
        if (stored.syncedServerUrl != normalizedServer) {
            syncEndpointToServer(appContext, endpoint)
        }
    }

    suspend fun unregisterFromServer(context: Context, endpointUrl: String) {
        val cfg = AndroidConfigStorage(context.applicationContext).load()
        if (!cfg.isConfigured) return
        val api = RoutineApiClient(cfg.serverUrl, cfg.authToken)
        try {
            api.unregisterPushEndpoint(endpointUrl)
        } catch (t: Throwable) {
            Log.w(TAG, "Failed removing endpoint on server", t)
        } finally {
            api.close()
        }
    }

    suspend fun sendTestPush(context: Context): String {
        val appContext = context.applicationContext
        val prefs = UnifiedPushPrefs(appContext)
        val stored = prefs.load()
        val cfg = AndroidConfigStorage(appContext).load()
        if (!cfg.isConfigured) {
            val msg = "Configure URL e token do servidor antes de testar o push."
            prefs.update { it.copy(errorMessage = msg) }
            return msg
        }

        val endpoint = stored.endpoint
        if (endpoint.isNullOrBlank()) {
            val msg = "Ative o UnifiedPush primeiro para gerar um endpoint."
            prefs.update { it.copy(errorMessage = msg) }
            return msg
        }

        val api = RoutineApiClient(cfg.serverUrl, cfg.authToken)
        return try {
            // Ensure current server has the endpoint before testing
            val normalizedServer = cfg.serverUrl.trim().trimEnd('/')
            if (stored.syncedServerUrl != normalizedServer) {
                val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifBlank { "Android" }
                api.registerPushEndpoint(endpoint, deviceName)
            }
            val resp = api.sendTestPush(endpoint)
            if (resp.sent > 0) {
                val msg = "Push de teste enviado! Deve aparecer na barra de notificações."
                prefs.update {
                    it.copy(
                        syncedServerUrl = normalizedServer,
                        statusMessage = msg,
                        errorMessage = null,
                    )
                }
                msg
            } else {
                val err = resp.errors.firstOrNull() ?: "Servidor não conseguiu entregar o push."
                prefs.update { it.copy(errorMessage = err) }
                err
            }
        } catch (t: Throwable) {
            val err = "Erro ao testar push: ${t.message ?: "falha de rede"}"
            prefs.update { it.copy(errorMessage = err) }
            err
        } finally {
            api.close()
        }
    }
}
