# Notificações Locais no Android & Remoção do ntfy/UnifiedPush

**Data:** 2027-01-01  
**Status:** Pronto para aprovação do usuário (revisado via Builder Check)

---

## 1. Intenção e Motivação

O fluxo anterior de notificações exigia instalar e configurar um app externo (`ntfy` / distribuidor UnifiedPush) no celular e manter um container `ntfy` rodando no servidor doméstico. Isso gerava atrito na configuração inicial e dependia de um segundo aplicativo apenas para entregar alertas cuja programação já é conhecida pelo próprio app Linity.

O objetivo desta mudança é **remover completamente o `ntfy` e o UnifiedPush** (Docker, servidor Rust e aplicativo Android) e substituí-los por **notificações 100% locais no Android** (Abordagem A), mantendo a base limpa e preparada caso o usuário decida adicionar Firebase Cloud Messaging (FCM) no futuro.

---

## 2. Objetivos, Não-Objetivos e Anti-Objetivos

### Objetivos
1. **Remoção limpa do `ntfy` / UnifiedPush:**
   - Remover o serviço `ntfy` e suas referências em `docker-compose.yml`, `.env.example`, `.env.p2.example`, `docs/deployment-home-server.md`, servidor Rust e app Android.
   - Preservar a integridade de bancos SQLite já existentes (manter `0005_push_subscriptions.sql` no diretório de migrations para não quebrar checksums do `sqlx`, removendo apenas o código de runtime que a utilizava).
   - Preservar o canal opcional legado `waha` (profile `waha`) e a emissão de `SseEvent::Reminder` pelo daemon do servidor para desktop/app aberto.
2. **Planejamento local testável (`mobile-kmp/shared`):**
   - Calcular todos os alertas das próximas **36 horas** em uma função pura Kotlin em `shared` (coberta por testes JVM) cobrindo os 4 tipos de lembrete do Linity:
     1. **Lembretes de blocos** (X minutos antes do início).
     2. **Briefing matinal** (resumo dos blocos do dia + próximo treino pendente).
     3. **Check-in noturno** (convite para fechar o dia / ajustar amanhã).
     4. **Hidratação inteligente** (janela ativa, intervalo configurável, meta diária e respeito a blocos de sono).
3. **Entrega pontual e offline-first no Android (`AlarmManager` + `WorkManager`):**
   - Agendar alarmes no `AlarmManager` usando `setExactAndAllowWhileIdle` quando disponível (API 31+ com `canScheduleExactAlarms()`), com fallback automático para `setAndAllowWhileIdle` sem nunca bloquear o app.
   - Reagendar automaticamente após mudanças no app, após reinício/mudança de hora/fuso (`BOOT_COMPLETED`, `TIME_SET`, `TIMEZONE_CHANGED`, `MY_PACKAGE_REPLACED`, mudança da permissão de alarme exato) e via `WorkManager` periódico a cada **30 minutos** para capturar alterações feitas pelo PC/MCP/Google Agenda.
   - Fazer uma checagem rápida *best-effort* (~3 s) no servidor no momento do disparo (para blocos, hidratação e briefing) para cancelar silenciosamente lembretes obsoletos (ex.: água já registrada ou bloco já concluído pelo PC/MCP) e atualizar o texto com dados frescos — mantendo disparo normal caso esteja offline.
4. **Ações rápidas direto na notificação:**
   - **Hidratação:** botão **`+<defaultCupMl> ml`** (ex.: `+250 ml`) que registra o consumo na API, atualiza o snapshot local e desloca o próximo lembrete de hidratação.
   - **Lembrete de bloco:** botão **`Concluir`** que marca o bloco como `COMPLETED` (e, para `BlockKind.TASK`, também registra o progresso via `reportTaskProgress` seguindo a mesma regra de `completeBlockSession`), atualiza o snapshot e o widget.
5. **Controles no App (Ajustes + Onboarding) e segurança Android:**
   - Substituir o card de UnifiedPush nos Ajustes e na etapa final do Onboarding por **Notificações Locais** com: toggle geral, toggles por categoria, antecedência de blocos, horários de briefing e check-in, botão de testar localmente na hora, botão de sincronizar agora, contagem de alertas agendados e atalhos não bloqueantes para permissões.
   - Seguir boas práticas de segurança Android: receivers internos `android:exported="false"`, validação estrita de `intent.action` no receiver de boot, checagem dinâmica de `POST_NOTIFICATIONS` com fluxo em 3 estados (checar → rationale → contrato / ajustes do app em negação permanente), `SecurityException` guards e explicit intents nos `PendingIntent`s.

### Não-Objetivos
- Não implementar FCM / Firebase nesta etapa.
- Não implementar agendamento nativo iOS (`UNUserNotificationCenter`) nesta etapa; em alvos não-Android, `localNotificationUiState == null` continua ocultando o card sem quebrar a compilação multiplataforma.
- Não criar novos endpoints de notificação no servidor Rust (o app usa os endpoints já existentes: `/api/v1/overview`, `/api/v1/hydration`, `/api/v1/workouts/dashboard`, `/api/v1/settings`, `/api/v1/blocks/{id}/status`, `/api/v1/tasks/{id}/progress`, `/api/v1/hydration/log`).
- Não alterar notificações do cliente Desktop (`SseEvent::Reminder` continua funcionando como hoje).

### Anti-Objetivos
- **Nunca** exigir permissão de alarme exato para o recurso funcionar — sem ela, o app agenda com `setAndAllowWhileIdle` e exibe apenas uma sugestão discreta nos Ajustes.
- **Nunca** disparar notificações duplicadas após reagendamentos, reinícios ou conclusão rápida.
- **Nunca** disparar lembretes de sono ou lembretes de água durante blocos de sono (quando `respectSleepBlocks = true`) ou quando o módulo Hidratação estiver desativado.
- **Nunca** deixar alarmes órfãos ativos quando o usuário desativa as notificações, desativa uma categoria, desativa um módulo ou limpa as credenciais do servidor.

---

## 3. Abordagens Consideradas

| Abordagem | Descrição | Trade-offs | Decisão |
|---|---|---|---|
| **A — Planejador local (`shared`) + `AlarmManager` + `WorkManager`** | O próprio app calcula os próximos alertas (36h), agenda no `AlarmManager` com fallback seguro, sincroniza a cada 30 min via `WorkManager` e faz validação rápida opcional no disparo. | Mais código nativo de receivers/alarmes no `androidApp`, mas entrega pontual em Doze, funciona offline, suporta ações rápidas e é 100% testável no `shared`. | **Escolhida pelo usuário** |
| **B — Somente `WorkManager`** | Tudo agendado via `WorkManager` sem `AlarmManager`. | Menos código no manifest, porém `WorkManager` sofre atrasos severos em Doze mode (10–20+ min), inviável para lembretes de horários fixos. | Descartada |
| **C — Novo endpoint `/notifications/upcoming` no servidor + `AlarmManager`** | Servidor calcula os alertas prontos e o Android apenas agenda. | Perde autonomia para recalcular offline ao editar preferências/beber água e adiciona acoplamento desnecessário ao servidor. | Descartada |

---

## 4. Arquitetura Detalhada

### 4.1 Remoção do `ntfy` e UnifiedPush

#### Docker e Documentação
- [`docker-compose.yml`](file:///home/pedro/projetos/tasks/docker-compose.yml):
  - Remover o serviço `ntfy`.
  - Remover `depends_on: [ntfy]` de `routine-server` e `routine-server-2`.
- [`.env.example`](file:///home/pedro/projetos/tasks/.env.example) e [`.env.p2.example`](file:///home/pedro/projetos/tasks/.env.p2.example):
  - Remover `NTFY_BASE_URL`, `NTFY_PUBLIC_BASE_URL`, `NTFY_TOPIC`, `NTFY_TOKEN`, `NTFY_UPSTREAM_BASE_URL`.
  - Definir `NOTIFICATION_PROVIDER=none` como padrão documentado (com comentário indicando que notificações mobile agora são locais no app Android e `waha` continua opcional via profile).
- [`docs/deployment-home-server.md`](file:///home/pedro/projetos/tasks/docs/deployment-home-server.md):
  - Substituir as seções de `ntfy` e UnifiedPush por uma nota curta explicando as notificações locais no app Android e a ausência de container extra.

#### Servidor Rust (`crates/routine-server`)
- **Remover arquivos:**
  - `crates/routine-server/src/messaging/ntfy.rs`
  - `crates/routine-server/src/messaging/unifiedpush.rs`
  - `crates/routine-server/src/db/push.rs`
- **Manter intacta:** `crates/routine-server/migrations/0005_push_subscriptions.sql` (para compatibilidade com bancos SQLite existentes).
- [`crates/routine-server/src/db/mod.rs`](file:///home/pedro/projetos/tasks/crates/routine-server/src/db/mod.rs): remover `mod push;`.
- [`crates/routine-server/src/messaging/mod.rs`](file:///home/pedro/projetos/tasks/crates/routine-server/src/messaging/mod.rs):
  - Remover `pub mod ntfy;` e `pub mod unifiedpush;`.
  - `build_messaging_channel`: `"waha"` -> `WahaClient`; qualquer outro valor (incluindo `"none"` / vazio) -> `NoopMessenger`.
- [`crates/routine-server/src/config.rs`](file:///home/pedro/projetos/tasks/crates/routine-server/src/config.rs):
  - Remover `ntfy_base_url`, `ntfy_public_base_url`, `ntfy_topic`, `ntfy_token`.
  - Default de `notification_provider`: `"waha"` se `WHATSAPP_PRIMARY_CHAT_ID` não vazio; caso contrário `"none"`.
  - `primary_notification_target()`: retorna `&self.whatsapp_primary_chat_id` quando `notification_provider == "waha"`, senão `""`.
- [`crates/routine-server/src/http/mod.rs`](file:///home/pedro/projetos/tasks/crates/routine-server/src/http/mod.rs):
  - Remover rotas e handlers `/push/subscriptions`, `/push/register` e `/push/test`.
- [`crates/routine-server/src/daemon/mod.rs`](file:///home/pedro/projetos/tasks/crates/routine-server/src/daemon/mod.rs):
  - Remover toda lógica de `unifiedpush` e `list_push_subscriptions`.
  - Manter emissão de `SseEvent::Reminder` para blocos próximos independentemente de existir canal externo.
  - Manter envio via `messenger.send_notification(...)` apenas quando `!primary_target.is_empty()` (WhatsApp/WAHA legado opcional).
- **Testes Rust (`crates/routine-server/tests/*.rs`):**
  - Remover campos `ntfy_*` das structs `AppConfig` de teste e remover testes exclusivos de `/api/v1/push/*`, mantendo cobertura de `SseEvent::Reminder` e daemon.

#### Limpeza Mobile (`mobile-kmp`)
- [`mobile-kmp/gradle/libs.versions.toml`](file:///home/pedro/projetos/tasks/mobile-kmp/gradle/libs.versions.toml) e [`mobile-kmp/androidApp/build.gradle.kts`](file:///home/pedro/projetos/tasks/mobile-kmp/androidApp/build.gradle.kts): remover dependência `unifiedpush` / `unifiedpush-connector`.
- **Remover arquivos:**
  - `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/LinityPushService.kt`
  - `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/UnifiedPushManager.kt`
  - `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/UnifiedPushPrefs.kt`
  - `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/PushModels.kt`
  - `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/PushPayloadTest.kt`
- [`mobile-kmp/androidApp/src/main/AndroidManifest.xml`](file:///home/pedro/projetos/tasks/mobile-kmp/androidApp/src/main/AndroidManifest.xml): remover `<service android:name=".push.LinityPushService" ... />`.
- [`mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt`](file:///home/pedro/projetos/tasks/mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt): remover `registerPushEndpoint`, `unregisterPushEndpoint`, `sendTestPush` e seus DTOs privados.
- [`mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/HydrationScreen.kt`](file:///home/pedro/projetos/tasks/mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/HydrationScreen.kt): atualizar texto da linha de lembretes de `"Dispara via UnifiedPush/ntfy quando passar o intervalo sem beber."` para `"Dispara uma notificação local neste aparelho quando passar o intervalo sem beber."`.

---

### 4.2 Planejador Puro em Kotlin (`mobile-kmp/shared`)

Novo pacote `com.pedro.routine.notifications` em `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/notifications/`:

#### Modelos (`LocalNotificationModels.kt`)
```kotlin
@Serializable
enum class LocalNotificationKind {
    BLOCK_REMINDER,
    MORNING_BRIEFING,
    EVENING_CHECKIN,
    HYDRATION,
    TEST,
}

@Serializable
data class LocalNotificationPrefs(
    val enabled: Boolean = false,
    val blockRemindersEnabled: Boolean = true,
    val blockLeadMinutes: Int = 15, // presets na UI: 5, 10, 15, 30
    val morningBriefingEnabled: Boolean = true,
    val morningBriefingTime: String = "07:30", // HH:MM
    val eveningCheckinEnabled: Boolean = true,
    val eveningCheckinTime: String = "21:30", // HH:MM
)

@Serializable
data class PlannedNotification(
    val id: String,
    val requestCode: Int,
    val kind: LocalNotificationKind,
    val fireAtEpochMs: Long,
    val title: String,
    val body: String,
    val blockId: String? = null,
    val blockKind: BlockKind? = null,
    val blockStartEpochMs: Long? = null,
    val blockDurationMinutes: Int? = null,
    val taskId: String? = null,
    val hydrationCupMl: Int? = null,
    val priority: Int = 3,
)
```

#### Regras do Planejador (`LocalNotificationPlanner.kt`)
Função pura:
```kotlin
fun planLocalNotifications(
    nowEpochMs: Long,
    timeZone: TimeZone,
    prefs: LocalNotificationPrefs,
    modules: FeatureModules,
    overview: ScheduleOverview?,
    hydration: HydrationStatus?,
    workoutDashboard: WorkoutDashboardResponse?,
    lastHydrationFiredAtEpochMs: Long? = null,
    horizonHours: Int = 36,
    maxAlarms: Int = 64,
): List<PlannedNotification>
```

Regras determinísticas:
1. Se `!prefs.enabled`, retorna `emptyList()`.
2. `horizonEndMs = nowEpochMs + horizonHours * 3_600_000L`. Todos os alertas gerados obedecem estritamente `fireAtEpochMs > nowEpochMs && fireAtEpochMs <= horizonEndMs` (evita re-disparo em loop de janelas já vencidas).
3. **Lembretes de blocos (`prefs.blockRemindersEnabled && overview != null`):**
   - Considera `overview.blocks` com `!isSkipped && status == BlockStatus.PLANNED && kind != BlockKind.SLEEP`.
   - `leadMin = prefs.blockLeadMinutes.coerceIn(1, 120)`.
   - `fireAt = startEpochMs - leadMin * 60_000L`.
   - Se `modules.workouts` ativo e o bloco for o hábito vinculado à academia (`kind == BlockKind.HABIT && refId != null && refId == activeProgram?.linkedHabitId`) e `blockLocalDate == todayLocal && consistency.trainedToday`, pula o bloco.
   - ID estável: `"block:${block.id}:${startEpochMs}"`.
   - Título: `"Em $leadMin min: ${block.title}"`.
   - Corpo: `"⏰ ${startHHMM}–${endHHMM}: ${block.title}"` + linha do próximo treino se for o hábito de academia e houver `nextWorkout`.
   - Popula `blockId`, `blockKind`, `blockStartEpochMs`, `blockDurationMinutes` e `taskId = if (block.kind == BlockKind.TASK) block.refId else null` (para a ação rápida `Concluir`).
   - `priority = 4` (canal `CHANNEL_REMINDERS`, importância alta).
4. **Briefing matinal (`prefs.morningBriefingEnabled`):**
   - Valida `morningBriefingTime` (`HH:MM`); se inválido, usa `"07:30"`.
   - Avalia `today` e `today + 1 dia` no `timeZone`; inclui se `fireAt in (nowEpochMs + 1)..horizonEndMs`.
   - ID estável: `"morning:${dateIso}"`.
   - Corpo gerado a partir dos blocos não pulados e não-sono daquela data em `overview?.blocks` (ou fallback `"☀️ Bom dia! Abra o Linity para conferir sua agenda de hoje."` se `overview == null`), acrescentando o próximo treino quando `modules.workouts` ativo e `workoutsThisWeek < weeklyTarget`.
   - `priority = 3` (canal `CHANNEL_BRIEFINGS`).
5. **Check-in noturno (`prefs.eveningCheckinEnabled`):**
   - Valida `eveningCheckinTime` (`HH:MM`); se inválido, usa `"21:30"`.
   - Avalia `today` e `today + 1 dia`; inclui se `fireAt in (nowEpochMs + 1)..horizonEndMs`.
   - ID estável: `"evening:${dateIso}"`.
   - Título: `"Check-in do fim do dia"`.
   - Corpo: `"🌙 Conseguiu fechar os blocos de hoje ou algo atrasou? Conte no app para ajustar amanhã."`.
   - `priority = 3` (canal `CHANNEL_BRIEFINGS`).
6. **Hidratação inteligente (`modules.hydration && hydration != null && hydration.settings.enabled`) — *(decisão de design: fonte única e âncora local determinística)*:**
   - **Fonte única do toggle de hidratação:** `hydration.settings.enabled` (servidor) é a única chave para ligar/desligar lembretes de hidratação — tanto o switch na `HydrationScreen` quanto o switch `"Lembretes de hidratação"` em `SettingsScreen` leem e atualizam esse mesmo campo (evitando toggles duplicados e contraditórios). Quando o switch mestre local (`prefs.enabled`) estiver desligado, a `HydrationScreen` exibe um aviso claro indicando que as notificações locais estão desativadas nos Ajustes.
   - **Âncora local (ignora `hydration.nextReminderAt` do servidor):** como o servidor deixa de atualizar `last_reminded_at` com `NOTIFICATION_PROVIDER=none`, o planejador **não depende** de `hydration.nextReminderAt` (evitando loops por clock skew ou atraso por starvation a cada sync de 30 min). Em vez disso:
     - Intervalo: `intervalMs = hydration.settings.reminderIntervalMinutes.coerceAtLeast(15) * 60_000L`.
     - Extrai intervalos de blocos `BlockKind.SLEEP` (`!isSkipped`) de `overview?.blocks` quando `hydration.settings.respectSleepBlocks == true`.
     - **Hoje:**
       - Se `!hydration.goalReached`: calcula `lastActivityToday = maxOfNotNull(lastLoggedAtToday, lastHydrationFiredAtToday)` (considerando apenas timestamps pertencentes à data local de hoje).
       - Se `lastActivityToday != null`: inicia em `candidate = max(windowStartToday, lastActivityToday + intervalMs)`. Se `candidate <= nowEpochMs`, avança em passos fixos de `intervalMs` até `candidate > nowEpochMs`.
       - Se `lastActivityToday == null` (nem bebeu nem recebeu lembrete hoje): inicia na grade determinística a partir de `windowStartToday` (`windowStartToday`, `+interval`, `+2*interval`, ...) avançando até `candidate > nowEpochMs`.
       - Avança por `intervalMs` até `windowEndToday`. Se um horário cair dentro de um bloco de sono, avança para `sleepBlock.endAt` (e continua a grade a partir dali enquanto `< windowEndToday`).
       - Copy reflete `todayTotalMl / dailyGoalMl` e `defaultCupMl`.
     - **Amanhã (dentro do horizonte de 36h):**
       - Agenda slots a partir de `windowStartTomorrow` a cada `intervalMs` até `min(windowEndTomorrow, horizonEndMs)`, respeitando blocos de sono de amanhã.
       - Copy de início do dia: `"Comece sua hidratação de hoje! Que tal +${cupMl} ml agora? Meta: ${dailyGoalMl} ml."`.
   - ID estável: `"hydration:${fireAtEpochMs}"`, `hydrationCupMl = hydration.settings.defaultCupMl`, `priority = 3` (canal `CHANNEL_HYDRATION`).
   - **Label `"Próximo lembrete"` na UI Android:** `LocalNotificationUiState` expõe `nextHydrationReminderEpochMs: Long?` (o menor `fireAtEpochMs` entre os alarmes `HYDRATION` agendados). No Android, `HydrationScreen` e o card de hidratação da `TodayScreen` usam esse valor local quando `localNotificationUiState != null` (em vez de `status.nextReminderAt` do servidor), garantindo consistência total com sono, toggle mestre e horário real do alarme.
7. **Ordenação, requestCode e limite:**
   - Ordena por `fireAtEpochMs` crescente e limita a `maxAlarms` (64).
   - `requestCode` determinístico via hash FNV-1a de `id` mascarado em `1..0x7FFFFFFE` (com resolução de colisão sequencial dentro do lote planejado).

---

### 4.3 Motor Nativo no Android (`mobile-kmp/androidApp/.../notifications/`)

Substitui o pacote `push/` por um pacote limpo `notifications/` (mantendo e evoluindo `LinityNotificationHelper.kt`):

#### 1. Persistência e Estado Reativo (`LocalNotificationStore.kt`)
- `SharedPreferences` privado (`"linity_local_notifications"`):
  - `prefs_json`: `LocalNotificationPrefs`
  - `active_alarms_json`: `List<PlannedNotification>` atualmente agendados no `AlarmManager`
  - `cached_overview_json`, `cached_hydration_json`, `cached_workout_json`, `cached_modules_json`: snapshot offline para reagendamento após reboot/edição de preferências
  - `last_hydration_fired_epoch_ms`: timestamp do último lembrete `HYDRATION` efetivamente exibido neste aparelho (usado como âncora determinística pelo planejador)
  - `last_sync_epoch_ms`, `last_sync_error`
  - `fired_ids_json`: mapa `id -> firedAtEpochMs` (limpo automaticamente para entradas com mais de 48h)
  - **Migração única de upgrade *(decisão de design)*:** na primeira inicialização de `LocalNotificationStore` (enquanto `prefs_json` ainda não existir), se `SharedPreferences("routine_unifiedpush_prefs")` contiver `enabled == true` e `POST_NOTIFICATIONS` já estiver concedida, inicializa `LocalNotificationPrefs(enabled = true)` automaticamente e limpa o arquivo legado `routine_unifiedpush_prefs` — garantindo transição sem perda de alertas para instalações existentes que usavam UnifiedPush.
- `LocalNotificationStateBus` expõe `StateFlow<LocalNotificationRuntimeState>` observado pela `MainActivity`.

#### 2. Agendador (`LocalNotificationScheduler.kt`)
- `rescheduleFromData(context, overview, hydration, workoutDashboard, modules)`:
  - Atualiza snapshot em `LocalNotificationStore`, filtra qualquer `id` já presente em `fired_ids` (evita re-disparo), calcula novo plano via `planLocalNotifications(...)`.
  - Cancela `PendingIntent`s antigos que saíram do plano ou mudaram de horário.
  - Agenda os alarmes ativos usando explicit `Intent(context, NotificationAlarmReceiver::class.java).apply { action = ACTION_FIRE_ALARM; putExtra(EXTRA_NOTIFICATION_ID, item.id) }` com `PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE`.
  - Estratégia de exatidão:
    - API 31+: verifica `alarmManager.canScheduleExactAlarms()`. Se `true`, tenta `setExactAndAllowWhileIdle(RTC_WAKEUP, fireAt, pi)` dentro de `try { ... } catch (_: SecurityException) { setAndAllowWhileIdle(...) }`. Se `false`, chama `setAndAllowWhileIdle(...)`.
    - API 26–30: chama `setExactAndAllowWhileIdle(...)` com fallback `setAndAllowWhileIdle(...)`.
  - Persiste `active_alarms_json` e atualiza `LocalNotificationStateBus`.
- `rescheduleFromCache(context)`: lê o snapshot salvo e re-executa o planejamento (usado em reboot, troca de horário/fuso e alterações locais de prefs).
- `cancelAll(context)`: cancela todos os `PendingIntent`s rastreados, limpa `active_alarms_json`, cancela o `WorkManager` periódico.
- `ensurePeriodicSyncScheduled(context)`: enfileira `PeriodicWorkRequestBuilder<NotificationSyncWorker>(30, TimeUnit.MINUTES)` com constraint `NetworkType.CONNECTED` e nome único `"linity_notification_sync"` (`ExistingPeriodicWorkPolicy.KEEP` quando já ativo, ou `CANCEL` quando desativado).
- `syncNow(context)`: dispara sync imediato (usado pelo botão "Sincronizar agora" nos Ajustes e ao ativar notificações).

#### 3. Sync Periódico em Segundo Plano (`NotificationSyncWorker.kt`)
- `CoroutineWorker` que roda a cada 30 min com rede disponível (apenas se `prefs.enabled && config.isConfigured`).
- Busca em paralelo/sequência com timeout de 10 s: `/api/v1/overview`, `/api/v1/settings`, e (se módulos habilitados) `/api/v1/hydration` e `/api/v1/workouts/dashboard`.
- Atualiza `LocalNotificationScheduler.rescheduleFromData(...)` e, como bônus barato, atualiza o cache do widget (`SharedPrefsWidgetCacheStore` + `LinityTasksWidget.triggerRender`) se o overview vier fresco.
- Sempre retorna `Result.success()` em erros transitórios de rede (o próximo ciclo de 30 min tenta de novo sem backoff agressivo) e registra `lastSyncError` no store.

#### 4. Disparo com Pré-Checagem Rápida (`NotificationAlarmReceiver.kt`)
- `<receiver android:name=".notifications.NotificationAlarmReceiver" android:exported="false" />`.
- Ao receber o alarme:
  1. Chama `goAsync()` e executa em `CoroutineScope(Dispatchers.IO)` com timeout global de **4 segundos** (margem folgada contra o limite de 10 s de `BroadcastReceiver`).
  2. Busca `PlannedNotification` pelo `notification_id` em `LocalNotificationStore`. Se não existir, já estiver em `fired_ids`, `!prefs.enabled`, categoria desativada ou sem `POST_NOTIFICATIONS`, encerra silenciosamente.
  3. **Pré-checagem *best-effort* no servidor (timeout de 3 s, se configurado):**
     - `BLOCK_REMINDER`: busca `/api/v1/overview` (+ `/api/v1/workouts/dashboard` se for hábito). Se o bloco não existir mais, estiver `isSkipped`, não estiver `PLANNED`, ou se o horário de início tiver mudado mais de 5 min (ou se for hábito de academia e `trainedToday`), **cancela silenciosamente** o disparo e chama `rescheduleFromData(...)` com os dados frescos!
     - `HYDRATION`: busca `/api/v1/hydration`. Se `!settings.enabled`, `goalReached`, ou se `lastLoggedAt` ocorreu há menos de `reminderIntervalMinutes` (usuário já bebeu água no PC/MCP), **cancela silenciosamente** e chama `rescheduleFromData(...)`! Se ainda for devido, atualiza o corpo da notificação com `todayTotalMl / dailyGoalMl` mais recentes.
     - `MORNING_BRIEFING`: tenta buscar `/api/v1/overview` (3 s) para montar o resumo do dia mais atualizado (capturando eventos sincronizados do Google Agenda durante a madrugada).
     - Em caso de falha de rede ou timeout, ignora o erro e dispara o alerta com os dados cacheados (**offline-first**).
  4. Marca `id` em `fired_ids` (e, se `kind == HYDRATION`, atualiza `last_hydration_fired_epoch_ms = nowEpochMs`), remove dos `active_alarms`, e chama `LinityNotificationHelper.showPlannedNotification(context, finalNotification)`.

#### 5. Ações Rápidas na Notificação (`NotificationActionReceiver.kt`)
- `<receiver android:name=".notifications.NotificationActionReceiver" android:exported="false" />`.
- Todas as intents são explícitas (`Intent(context, NotificationActionReceiver::class.java)`) e imutáveis (`FLAG_IMMUTABLE`).
- **Ação `ACTION_LOG_WATER`** (exibida em notificações `HYDRATION` com rótulo `"+${cupMl} ml"`):
  - Cancela imediatamente a notificação na bandeja (`NotificationManagerCompat.cancel(androidNotifId)`).
  - Usa `goAsync()` com timeout de 8 s: chama `api.logWater(LogWaterRequest(amountMl = cupMl))`, busca `/api/v1/hydration` atualizado e chama `rescheduleFromData(...)` (empurrando o próximo lembrete para `agora + intervalo`).
  - Se falhar por falta de rede/erro HTTP, posta uma notificação discreta de feedback (`"Não foi possível registrar +${cupMl} ml (offline). Abra o app para tentar novamente."`) para não dar falso positivo.
- **Ação `ACTION_COMPLETE_BLOCK`** (exibida em notificações `BLOCK_REMINDER` com rótulo `"Concluir"`):
  - Cancela imediatamente a notificação na bandeja.
  - Usa `goAsync()` com timeout de 8 s:
    1. Chama `api.setBlockStatus(blockId, BlockStatus.COMPLETED)`.
    2. Se `blockKind == BlockKind.TASK && taskId != null`, lê o snapshot/overview para resolver `linkedTask` e `autoReschedule`, calcula `markDone = shouldCompleteWholeTask(linkedTask, durationMinutes.coerceAtLeast(1), null)` e chama `api.reportTaskProgress(taskId, addActualMinutes = durationMinutes.coerceAtLeast(1), markDone = markDone, autoReschedule = autoReschedule)`.
    3. Atualiza overview + `rescheduleFromData(...)` + widget.
  - Em caso de falha/offline, posta notificação discreta informando que não foi possível concluir offline.

#### 6. Receiver de Sistema (`NotificationBootReceiver.kt`)
- `<receiver android:name=".notifications.NotificationBootReceiver" android:exported="true">` com `<intent-filter>` para:
  - `android.intent.action.BOOT_COMPLETED`
  - `android.intent.action.TIME_SET`
  - `android.intent.action.TIMEZONE_CHANGED`
  - `android.intent.action.MY_PACKAGE_REPLACED`
  - `android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED`
- Valida `intent.action` contra allowlist exata antes de executar qualquer ação.
- Chama `LocalNotificationScheduler.rescheduleFromCache(context)` (acionando também a migração única do `routine_unifiedpush_prefs` quando aplicável) e enfileira `NotificationSyncWorker` (com sync imediato em `MY_PACKAGE_REPLACED` se habilitado e sem cache local ainda).

#### 7. Permissões e Segurança (`AndroidManifest.xml` & `MainActivity.kt`)
- Permissões no Manifest:
  - Manter `POST_NOTIFICATIONS`, `INTERNET`, `ACCESS_NETWORK_STATE`.
  - Adicionar `RECEIVE_BOOT_COMPLETED` e `SCHEDULE_EXACT_ALARM`.
- Fluxo de `POST_NOTIFICATIONS` em 3 estados (sem cachear permissão em campo imutável — sempre checar `LinityNotificationHelper.hasNotificationPermission(context)`):
  1. Se já concedida → ativa imediatamente.
  2. Se `shouldShowRequestPermissionRationale(POST_NOTIFICATIONS)` → exibe `AlertDialog` explicando por que o Linity precisa da permissão e só lança o contrato ao tocar "Continuar".
  3. Caso contrário → lança `ActivityResultContracts.RequestPermission()`. Se negada e `!shouldShowRequestPermissionRationale(...)`, mostra banner/botão direcionando para `Settings.ACTION_APP_NOTIFICATION_SETTINGS`.
- Reagendamento em foreground na `MainActivity`:
  - `LaunchedEffect(state.overview, state.hydration, state.workoutDashboard, state.appSettings, localNotifState.prefs)` dispara `LocalNotificationScheduler.rescheduleFromData(...)` em `Dispatchers.IO` sempre que `prefs.enabled` e houver dados frescos.
  - Quando o usuário limpa/troca a URL do servidor ou desabilita notificações, cancela alarmes antigos e limpa cache obsoleto.

---

### 4.4 Interface (Ajustes e Onboarding)

Substituir `UnifiedPushUiState` por `LocalNotificationUiState` em `SettingsScreen.kt`, `WelcomeOnboardingScreen.kt`, `RoutineApp.kt` e `MainActivity.kt`:

```kotlin
data class LocalNotificationUiState(
    val prefs: LocalNotificationPrefs = LocalNotificationPrefs(),
    val hasNotificationPermission: Boolean = true,
    val canScheduleExactAlarms: Boolean = true,
    val scheduledCount: Int = 0,
    val nextHydrationReminderEpochMs: Long? = null,
    val lastSyncEpochMs: Long? = null,
    val isSyncing: Boolean = false,
    val statusMessage: String? = null,
    val errorMessage: String? = null,
)
```

#### Card nos Ajustes (`SettingsScreen.kt`)
- Título: **"Notificações Locais"** + pílula de status (`"Ativo (N)"` / `"Sem permissão"` / `"Desativado"`).
- Switch principal: **"Ativar notificações neste aparelho"** (subtítulo: *"Agenda lembretes direto no Android — funciona sem app externo e até offline."*).
- Se `!hasNotificationPermission`: aviso vermelho + botão `"Abrir ajustes"`.
- Se `prefs.enabled && !canScheduleExactAlarms`: aviso discreto + botão `"Permitir exato"` (abre `Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM` no Android 12+).
- Quando `prefs.enabled`:
  - **Lembretes de blocos:** Switch + chips de antecedência (`5 min`, `10 min`, `15 min`, `30 min`).
  - **Briefing matinal:** Switch + botão/pill mostrando horário (`07:30`) que abre diálogo simples para editar `HH:MM` (com presets rápidos `06:30`, `07:00`, `07:30`, `08:00`, `08:30` + campo `HH:MM`).
  - **Check-in noturno:** Switch + botão/pill mostrando horário (`21:30`) que abre diálogo simples para editar `HH:MM` (presets `20:30`, `21:00`, `21:30`, `22:00` + campo `HH:MM`).
  - **Lembretes de hidratação:** Switch sincronizado com `hydration.settings.enabled` (mesma fonte única da tela de Hidratação; quando o módulo Hidratação está ativo, exibe subtítulo com o intervalo/janela atual; quando o módulo está desativado, exibe nota explicativa).
  - Linha de status: `"N alertas agendados nas próximas 36h · Último sync: HH:MM"`.
  - Botões lado a lado: `"Testar notificação"` (dispara notificação local imediata) e `"Sincronizar agora"`.

#### Etapa Final do Onboarding (`WelcomeOnboardingScreen.kt`)
- Substitui o card de UnifiedPush por um card simples **"Notificações Locais"** com o switch principal `"Ativar lembretes neste aparelho"`, explicando que não precisa de nenhum app externo (`ntfy` removido) e que os horários podem ser ajustados depois em Ajustes.

---

## 5. Decisões Deixadas ao Implementador

- Detalhes exatos de layout dos chips de antecedência e do diálogo de edição `HH:MM` nos Ajustes (mantendo o design system M3 Expressive / `tactileCard` / `SegmentedPillTabs` já usado em `SettingsScreen.kt`).
- Organização interna de arquivos no pacote `com.pedro.routine.android.notifications` e chaves exatas das `SharedPreferences`.
- Estratégia de debounce curto (ex.: 300–500 ms) no `LaunchedEffect` de reagendamento da `MainActivity` para evitar reagendar múltiplas vezes durante o carregamento inicial.
- Cobertura detalhada de casos de borda nos testes unitários do `LocalNotificationPlanner` (virada de dia/meia-noite, blocos de sono cruzando janela de hidratação, meta batida no dia, colisão de `requestCode`, gym block pulado quando `trainedToday = true`, horário inválido de briefing/check-in, limite `maxAlarms`).
