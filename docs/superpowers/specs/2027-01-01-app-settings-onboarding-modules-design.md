# Design: Preferências do App, Desativação de Auto-Reorganização, Módulos Opcionais e Tela de Boas-Vindas

**Data:** 2027-01-01  
**Escopo:** `routine-core`, `routine-server`, `routine-desktop` (SSE), `mobile-kmp` (`shared`, `composeApp`, `androidApp`)  
**Abordagem escolhida:** Abordagem A — Dashboard limpo + convite *"Deseja ativar essa função?"* nas telas desativadas + preferências sincronizadas no servidor.

---

## 1. Intenção e Motivação

O Linity passou a atender mais de uma pessoa (um container isolado por usuário). Pessoas diferentes têm rotinas diferentes:
- Algumas preferem controlar manualmente quando a agenda é recalculada, sem que cada tarefa criada, atraso registrado ou alteração feita pelo agente embaralhe os blocos automaticamente.
- Nem todo usuário cursa faculdade (grade/faltas), acompanha treinos de academia, mantém listas de mídia, quer lembretes de hidratação ou usa o agente de IA.
- Na primeira abertura do app, um usuário novo atualmente cai direto na tela **Hoje** com um card genérico de erro/configuração, em vez de passar por uma experiência guiada de boas-vindas com as configurações principais.

---

## 2. Objetivos, Não-Objetivos e Anti-Objetivos

### Objetivos
1. **Desativar reorganização automática da agenda** via preferência persistida no servidor (`auto_reschedule_enabled`), respeitada em todas as mutações automáticas (HTTP, aprovação de propostas, agente/MCP e app mobile), mantendo sempre disponível o replanejamento manual sob demanda.
2. **Módulos opcionais (7 funções)** persistidos no servidor e cacheados localmente:
   - `projects` — Projetos & Tarefas
   - `habits` — Hábitos
   - `courses` — Aulas / Faculdade
   - `workouts` — Academia (Treinos)
   - `lists` — Listas (Ler · Ouvir · Assistir)
   - `hydration` — Hidratação (Água e lembretes)
   - `agent` — Agente IA
3. **UX de funções desativadas (Abordagem A):**
   - Na tela **Hoje** e no botão **`+` (QuickAdd)**, cards e atalhos de funções desativadas ficam **escondidos**, mantendo a tela principal limpa.
   - Na navegação (**barra inferior**, **menu lateral** e **abas de Planos**), os itens permanecem acessíveis (com visual mais discreto/badge `"Off"`). Ao abrir qualquer tela/aba cuja função esteja desativada, é exibida uma tela limpa com a mensagem **"Deseja ativar essa função?"** e um botão de 1 toque **"Ativar função"**.
   - Quando `hydration` está desativada, o daemon de notificações pausa automaticamente os lembretes de água.
4. **Tela de Boas-Vindas (Onboarding)** na primeira abertura do app (fluxo curto em 4 passos com M3 Expressive motion), cobrindo conexão com o servidor, seleção de funções, tema + reorganização automática + ocultar sono, e notificações push — além de botão em **Ajustes** para reabrir o assistente quando quiser.
5. **Painel completo em Ajustes** para alternar `auto_reschedule_enabled` e os 7 módulos a qualquer momento.

### Não-Objetivos
- Não apagar nem perder dados existentes (projetos, tarefas, treinos, listas, histórico de água) ao desativar uma função; desativar é 100% reversível e não-destrutivo.
- Não bloquear rotas de API/MCP/WhatsApp (`/api/v1/chat`, `/webhooks/waha`, `/mcp`) quando o módulo `agent` estiver desligado na UI mobile — desligar um módulo esconde a experiência no app sem quebrar integrações externas.
- Não excluir blocos já existentes na timeline de `Hoje`/`Semana` nem alterar o `SchedulerInput` quando `projects`, `habits` ou `courses` forem desativados (desativar oculta a gestão/cards do módulo de forma não-destrutiva, preservando compromissos já agendados).
- Não implementar multi-tenant dentro de um único container (a arquitetura permanece 1 container por usuário).
- Não redesenhar a UI do app desktop (`routine-desktop`) — apenas sincronizar `AppSettings` (via `GET /api/v1/settings` + `SseEvent::SettingsUpdated`) para respeitar `auto_reschedule_enabled` nas 3 mutações automáticas existentes (`UpdateProjectPriority`, `SubmitTask`, `SubmitHabit`).

### Anti-Objetivos
- Nunca reorganizar a agenda silenciosamente quando `auto_reschedule_enabled == false` (nem pelo app, nem por rotas HTTP, nem por tools de mutação do agente/MCP).
- Nunca bloquear ou resetar usuários já configurados ao atualizar o app: quem já tem `serverUrl` + `authToken` salvos não é jogado à força no onboarding.
- Nunca travar a navegação quando o usuário abre uma tela desativada (o botão do menu lateral / barra inferior continua funcionando normalmente).

---

## 3. Abordagens Consideradas

| Abordagem | Resumo | Trade-offs |
|---|---|---|
| **A (Escolhida)** | Preferências (`auto_reschedule_enabled` + 7 módulos) no SQLite do servidor (`GET/PATCH /api/v1/settings`). Dashboard (`Hoje` e `+`) oculta módulos desativados; navegação mantém acesso com convite **"Deseja ativar essa função?"**. | Envolve backend + mobile, mas garante consistência com agente/MCP/daemon, sobrevive à reinstalação do app e permite reativação em 1 toque sem esconder recursos para sempre. |
| **B** | Igual à A no backend, mas remove áreas (`Academia`, `Listas`, `Hidratação`) completamente do menu lateral, deixando o convite apenas nas abas fixas (`Agente` e `Planos`). | Cria duas regras de navegação diferentes e dificulta redescobrir módulos desativados sem abrir Ajustes. |
| **C** | Apenas `auto_reschedule_enabled` no servidor; módulos salvos só no `SharedPreferences` local. | Menos mudanças no backend, porém perde escolhas ao reinstalar e não pausa lembretes de hidratação no daemon automaticamente. |

---

## 4. Arquitetura e Comportamento Detalhado

### 4.1 Modelo Compartilhado (`crates/routine-core`)

Novo módulo `crates/routine-core/src/settings.rs` (exportado em `lib.rs`):

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureModules {
    #[serde(default = "default_true")]
    pub agent: bool,
    #[serde(default = "default_true")]
    pub projects: bool,
    #[serde(default = "default_true")]
    pub habits: bool,
    #[serde(default = "default_true")]
    pub courses: bool,
    #[serde(default = "default_true")]
    pub workouts: bool,
    #[serde(default = "default_true")]
    pub lists: bool,
    #[serde(default = "default_true")]
    pub hydration: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_true")]
    pub auto_reschedule_enabled: bool,
    #[serde(default)]
    pub modules: FeatureModules,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateFeatureModules {
    pub agent: Option<bool>,
    pub projects: Option<bool>,
    pub habits: Option<bool>,
    pub courses: Option<bool>,
    pub workouts: Option<bool>,
    pub lists: Option<bool>,
    pub hydration: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateAppSettingsRequest {
    pub auto_reschedule_enabled: Option<bool>,
    pub modules: Option<UpdateFeatureModules>,
}
```

Em `crates/routine-core/src/api.rs`:
- Adicionar variante `SseEvent::SettingsUpdated { settings: AppSettings }`.
- **Decisão de compatibilidade:** manter `ScheduleOverview` inalterado e servir `AppSettings` em endpoint dedicado `GET/PATCH /api/v1/settings` (mesmo padrão usado por `/api/v1/hydration`), evitando quebrar deserialização em clientes antigos.

### 4.2 Persistência SQLite (`crates/routine-server`)

Nova migration `crates/routine-server/migrations/0007_app_settings.sql`:
- Tabela singleton `app_settings` (`id INTEGER PRIMARY KEY CHECK (id = 1)`):
  - `auto_reschedule_enabled INTEGER NOT NULL DEFAULT 1`
  - `module_agent INTEGER NOT NULL DEFAULT 1`
  - `module_projects INTEGER NOT NULL DEFAULT 1`
  - `module_habits INTEGER NOT NULL DEFAULT 1`
  - `module_courses INTEGER NOT NULL DEFAULT 1`
  - `module_workouts INTEGER NOT NULL DEFAULT 1`
  - `module_lists INTEGER NOT NULL DEFAULT 1`
  - `module_hydration INTEGER NOT NULL DEFAULT 1`
  - `updated_at TEXT NOT NULL`
- Seed inicial (`INSERT OR IGNORE INTO app_settings (id, updated_at) VALUES (1, datetime('now'))`) garantindo que instâncias existentes comecem com tudo ligado (100% retrocompatível).

Novo módulo `crates/routine-server/src/db/settings.rs`:
- `get_app_settings(&self) -> Result<AppSettings>`
- `update_app_settings(&self, req: &UpdateAppSettingsRequest) -> Result<AppSettings>` (lê atual, aplica apenas campos `Some(...)`, grava `updated_at = Utc::now()`, retorna estado atualizado).

### 4.3 Serviço e Trava de Auto-Reorganização (`crates/routine-server/src/service.rs`)

Adicionar em `RoutineService`:
- `pub async fn app_settings(&self) -> Result<AppSettings>`
- `pub async fn update_app_settings(&self, req: UpdateAppSettingsRequest) -> Result<AppSettings>`: atualiza no banco e emite `SseEvent::SettingsUpdated { settings }`.
- `pub async fn maybe_auto_reschedule(&self, source: &str, horizon_days: u32) -> Result<Option<(ChangeSet, Option<PendingProposal>, SchedulerOutput)>>`:
  - Lê `self.db.get_app_settings().await?.auto_reschedule_enabled`.
  - Se `false`, retorna `Ok(None)` imediatamente sem alterar `time_blocks` nem gravar `changeset`.
  - Se `true`, delega para `self.reschedule(source, horizon_days).await`.

**Mapeamento exato de todos os call sites:**

| Origem | Ação | Comportamento com `auto_reschedule_enabled = false` |
|---|---|---|
| `POST /api/v1/reschedule` | Replanejamento **manual** | **Sempre executa** `service.reschedule(...)`. |
| Tool `reschedule_horizon` / comando `replanejar` | Replanejamento **explícito** | **Sempre executa** `service.reschedule(...)`. |
| `POST /api/v1/tasks/{id}/progress` | Progresso/atraso/conclusão | Só chama `maybe_auto_reschedule` se `req.auto_reschedule == true`. Retorna `auto_rescheduled: bool`. |
| `POST /api/v1/blocks/fixed` | Criar evento fixo | Chama `maybe_auto_reschedule`. Retorna `changeset_id: Option<Uuid>`, `summary_pt`, `auto_rescheduled: bool`. |
| `DELETE /api/v1/blocks/{id}` | Excluir bloco | Chama `maybe_auto_reschedule`. Retorna `changeset_id: Option<Uuid>`, `summary_pt`, `auto_rescheduled: bool`. |
| `DELETE /api/v1/tasks/{id}` | Excluir tarefa | Chama `maybe_auto_reschedule`. Retorna `changeset_id: Option<Uuid>`, `summary_pt`, `auto_rescheduled: bool`. |
| `service.approve_proposal` (`ClassSkip`, `PdfImport`) | Aprovar proposta | Chama `maybe_auto_reschedule`. Quando `None`, informa que a aprovação foi aplicada sem reorganizar a agenda automaticamente. |
| `service.approve_proposal` (`MajorReschedule`) | Aprovar replanejamento | **Sempre executa** `self.reschedule(...)` (é um pedido explícito de replanejamento). |
| `agent/mod.rs` — **apenas as 8 tools de mutação que hoje já chamam `reschedule`** (`upsert_fixed_routine`, `delete_fixed_routine`, `update_course_sessions`, `delete_course`, `schedule_fixed_event`, `delete_fixed_event`, `delete_task`, `import_timetable` com `auto_confirm=true`) | Mutações via agente/MCP | Todas trocam `reschedule` por `maybe_auto_reschedule` e retornam `auto_rescheduled: bool` + `changeset_id: Option<Uuid>` no JSON da tool. *(Obs.: `create_tasks_batch`, `upsert_recurring_habit` e `report_task_progress` continuam sem chamar `reschedule` diretamente, mantendo o comportamento atual de batching.)* |

**Prompt do Agente (`agent/mod.rs`) e MCP (`mcp/mod.rs`):**
- `build_system_prompt()` lê `AppSettings` e injeta:
  - Estado da reorganização automática: quando desativada, instrui explicitamente o LLM a **não** chamar `reschedule_horizon` automaticamente após mutações — só se o usuário pedir explicitamente para reorganizar/replanejar.
  - Lista de módulos desativados (se houver) para o agente não sugerir/empurrar recursos que o usuário optou por desligar.
- Em `mcp/mod.rs`, atualizar `instructions` do `initialize` para orientar clientes MCP externos a respeitarem a preferência de auto-reorganização do usuário (não chamando `reschedule_horizon` automaticamente sem pedido explícito quando o usuário desativou a reorganização automática).
- Novas tools de leitura/escrita de settings no agente/MCP não são obrigatórias neste escopo (fica a critério do builder omiti-las para manter o escopo enxuto).

**Rotas HTTP (`crates/routine-server/src/http/mod.rs`):**
- `GET /api/v1/settings` -> `AppSettings`
- `PATCH /api/v1/settings` -> `AppSettings` (com `UpdateAppSettingsRequest`)

**Daemon (`crates/routine-server/src/daemon/mod.rs`):**
- Consultar `app_settings` no início de `tick_once`:
  - **Passo 4 (hidratação):** se `!app_settings.modules.hydration`, pular o envio de notificações de hidratação sem alterar `hydration_settings`.
  - **Passos 1–2 (lembretes e briefing matinal):** se `!app_settings.modules.workouts`, omitir o trecho `"🏋️ Na fila da academia..."` das notificações.

**Desktop (`crates/routine-desktop/src/app.rs`):** *(decisão técnica para garantir o anti-objetivo)*
- Buscar `GET /api/v1/settings` junto com o `overview`, manter `app_settings: AppSettings` em memória e atualizar ao receber `SseEvent::SettingsUpdated`.
- Nos 3 handlers automáticos (`UpdateProjectPriority`, `SubmitTask`, `SubmitHabit`), só chamar `client.reschedule(14)` quando `app_settings.auto_reschedule_enabled == true`. O botão manual de replanejar no desktop continua funcionando sempre.

---

### 4.4 Camada Compartilhada Mobile (`mobile-kmp/shared`)

1. **Novos modelos (`AppSettingsModels.kt`):**
   - `enum class AppModule(val key: String, val titlePt: String, val shortDescriptionPt: String, val disabledHeadlinePt: String)` com as 7 entradas:
     - `PROJECTS` — Projetos & Tarefas
     - `HABITS` — Hábitos
     - `COURSES` — Aulas e Faltas
     - `WORKOUTS` — Academia
     - `LISTS` — Listas (Ler · Ouvir · Assistir)
     - `HYDRATION` — Hidratação
     - `AGENT` — Agente IA
   - `FeatureModules` (`@Serializable`) com helper `isEnabled(module: AppModule): Boolean` e `withModule(module: AppModule, enabled: Boolean): FeatureModules`.
   - `AppSettings` (`@Serializable`): `autoRescheduleEnabled`, `modules`, `updatedAt`.
   - `UpdateAppSettingsRequest` / `UpdateFeatureModules` (`@Serializable`, campos nullable omitidos quando null ou serializados explicitamente).
   - Decodificação de `SseEvent.SettingsUpdated` em `Models.kt`.

2. **Configuração local (`RoutineConfig.kt` + `AndroidConfigStorage.kt`):**
   - Expandir `RoutineAppConfig`:
     - `onboardingCompleted: Boolean = false`
     - `autoRescheduleEnabled: Boolean = true` (cache local)
     - `modules: FeatureModules = FeatureModules()` (cache local)
     - `pendingSettingsSync: Boolean = false` (sinaliza escolhas feitas offline no onboarding ainda não enviadas ao servidor)
   - **Regra de migração para instalações já existentes (`AndroidConfigStorage.load()`):**
     - Se a chave `onboarding_completed` **não** existir no `SharedPreferences` e `authToken.isNotBlank()`, retornar `onboardingCompleted = true` (usuário já configurado não é interrompido).
     - Instalação nova (`authToken` vazio e chave ausente) retorna `onboardingCompleted = false` -> abre a Tela de Boas-Vindas.
   - **Regra de sincronização Onboarding ↔ Servidor (evita sobrescrita acidental):** *(decisão técnica)*
     - **Usuário com credenciais no Passo 1:** ao tocar em **"Testar conexão"** OU ao tocar em **"Próximo"** com `serverUrl` + `authToken` preenchidos (se ainda não consultou para aquelas credenciais), o app busca `GET /api/v1/settings` do servidor e pré-preenche os Passos 2 e 3 com o estado atual do servidor. Assim, quem reinstala o app nunca sobrescreve suas preferências antigas por engano. Ao concluir o Passo 4, envia `PATCH /api/v1/settings` com o que o usuário confirmou/ajustou e grava `pendingSettingsSync = false`.
     - **Usuário offline ("Configurar depois"):** grava as escolhas dos Passos 2 e 3 localmente com `pendingSettingsSync = true`. Quando ele conectar pela primeira vez em **Ajustes**, o `RoutineStore` envia `PATCH /api/v1/settings` com essas escolhas pendentes e limpa `pendingSettingsSync = false` — a partir daí, em reconexões futuras (`refreshAll()`), o servidor é a fonte de verdade.

3. **Cliente HTTP (`RoutineApiClient.kt`):**
   - `suspend fun appSettings(): AppSettings` (`GET /api/v1/settings`)
   - `suspend fun updateAppSettings(request: UpdateAppSettingsRequest): AppSettings` (`PATCH /api/v1/settings`)
   - Novo método `suspend fun probeConnection(serverUrl: String, authToken: String): Pair<HealthResponse, AppSettings?>` (ou reutilizar client temporário no `RoutineStore`) para o passo 1 do Onboarding testar a conexão e já pré-carregar as preferências atuais do servidor antes de finalizar o assistente.

4. **Estado e Ações (`RoutineRepository.kt`):**
   - Em `RoutineUiState`:
     - `val appSettings: AppSettings? = null`
     - Propriedades derivadas úteis: `val effectiveAutoReschedule: Boolean` (`appSettings?.autoRescheduleEnabled ?: config.autoRescheduleEnabled`) e `val effectiveModules: FeatureModules` (`appSettings?.modules ?: config.modules`).
   - Em `refreshAll()`: buscar `client.appSettings()` junto com os demais recursos e sincronizar o cache local em `storage` (`autoRescheduleEnabled`, `modules`).
   - **Respeitar `effectiveAutoReschedule` no app:**
     - `createTask(...)`: só chama `client.reschedule(14)` se `state.value.effectiveAutoReschedule == true`. Banner reflete o modo (`"Tarefa criada e encaixada na agenda."` vs `"Tarefa criada."`).
     - `createHabit(...)`: só chama `client.reschedule(14)` se `state.value.effectiveAutoReschedule == true`.
     - `completeBlockSession(...)`, `saveTaskPartialFocus(...)`, `reportTaskDone(...)`, `reportTaskDelay(...)`: passam `autoReschedule = state.value.effectiveAutoReschedule` para `client.reportTaskProgress(...)` e ajustam o texto do banner quando auto-reorganização está desligada.
   - **Novos métodos em `RoutineStore`:**
     - `setAutoRescheduleEnabled(enabled: Boolean)` (otimista + `PATCH /api/v1/settings` se conectado + persiste no `storage`).
     - `setModuleEnabled(module: AppModule, enabled: Boolean)` (otimista + `PATCH /api/v1/settings` se conectado + persiste no `storage`; ao ativar `HYDRATION`, chama `refreshHydration()`; ao ativar `WORKOUTS`, chama `refreshWorkouts()`; ao ativar `LISTS`, chama `refreshMediaItems()`).
     - `completeOnboarding(serverUrl, authToken, darkTheme, hideSleepInWeek, autoRescheduleEnabled, modules)`: salva `RoutineAppConfig(..., onboardingCompleted = true)` no `storage`; se `serverUrl` e `authToken` forem válidos, reconecta e envia `PATCH /api/v1/settings` com as preferências escolhidas no assistente.
     - `testOnboardingConnection(serverUrl, authToken)` -> testa `/health` e lê `/api/v1/settings` para feedback imediato no Passo 1 do onboarding (e para pré-preencher Passos 2 e 3 caso o servidor já tenha preferências salvas).
   - No listener SSE: ao receber `SseEvent.SettingsUpdated`, atualiza `state.appSettings` e o cache local em `storage`.

---

### 4.5 Interface Mobile (`mobile-kmp/composeApp`)

#### A. Componente Reutilizável `ModuleDisabledGate`
Arquivo dedicado (ex: `ui/components/ModuleDisabledGate.kt`):
- Exibe card centralizado (estética tátil/M3 Expressive do app) com:
  - Ícone do módulo dentro de container tonal suave
  - Nome do módulo (ex.: `"Academia"`, `"Hidratação"`, `"Aulas e Faltas"`)
  - Descrição curta do que a função oferece
  - Pergunta em destaque: **"Deseja ativar essa função?"**
  - Botão primário pill (`ExpressiveActionButton`): **"Ativar função"** -> chama `onEnable()`, animando suavemente (`AnimatedContent` com `ExpressiveSprings.defaultSpatial()`) para o conteúdo real do módulo.
- Em telas top-level (`WorkoutsScreen`, `MediaListsScreen`, `HydrationScreen`, `AgentChatScreen`), mantém o cabeçalho com o botão de abrir o menu lateral (`RoutineIcons.Menu`) visível para o usuário nunca ficar preso.

#### B. Comportamento por Tela quando Módulos Estão Desativados
1. **`TodayScreen` (Dashboard limpo):**
   - `workouts == false`: oculta banner `"Treino em andamento"` e card `"Próximo Treino"`.
   - `lists == false`: oculta card `"Listas"`.
   - `hydration == false`: oculta `HydrationTodayCard`.
   - `projects == false`: oculta seção `"Projetos ativos"` (header + `LazyRow`).
   - `habits == false`: não exibe hábito no tile direito da linha Bento.
   - `courses == false`: não exibe `"Faltas seguras"` no tile direito da linha Bento.
   - Se `projects`, `habits` e `courses` estiverem todos desativados, o tile de conclusão do dia (`Hoje`) ocupa a largura total sem deixar espaço vazio.
   - `agent == false`: oculta o pill `"Indicar"` no card de `Listas`.
2. **`QuickAddSheet` (`+`):**
   - Monta dinamicamente apenas as abas ativas:
     - `Tarefa` (se `projects`)
     - `Lista` (se `lists`)
     - `Agente` (se `agent`)
     - `Mais` (se `projects || habits || courses || currentFocusBlock != null`, ocultando internamente seções desativadas: criar projeto, criar hábito, importar PDF de aulas).
   - Se todas as abas estiverem desativadas, exibe uma mensagem curta com botão para abrir Ajustes e ativar funções.
3. **`ProjectsAndCoursesScreen` (`Planos`):**
   - Mantém as 3 abas (`Projetos`, `Hábitos`, `Aulas`).
   - Cada aba verifica sua flag (`projects`, `habits`, `courses`): se desligada, renderiza `ModuleDisabledGate` no corpo da aba.
   - Em `ProjectsTab`, oculta o botão `"Quebrar com agente"` se `agent == false`.
4. **`WorkoutsScreen`, `MediaListsScreen`, `HydrationScreen`, `AgentChatScreen`:**
   - Se a respectiva flag for `false`, exibem topo com botão de menu + `ModuleDisabledGate`.
   - Em `MediaListsScreen`, oculta ações de recomendação do agente quando `agent == false`.
5. **`RoutineDrawerMenu` (Menu Lateral):**
   - Mantém todas as áreas visíveis (`Planos`, `Academia`, `Listas`, `Hidratação`).
   - Áreas desativadas aparecem com opacidade discreta (`alpha = 0.55f`) e badge `"Off"` em vez dos contadores ao vivo.
   - `Planos` adapta o subtítulo para listar apenas sub-módulos ativos (ou mostra `"Off"` se os 3 estiverem desativados).
6. **`FloatingDockBar` (Barra Inferior):**
   - Mantém os 3 itens (`Hoje`, `Semana`, `Agente`).
   - Quando `agent == false`, o item `Agente` aparece com opacidade reduzida (`0.55f`); ao tocar, navega para `AppDestination.AGENT`, onde aparece o `ModuleDisabledGate`.
7. **Deep links (ex.: notificação de hidratação):**
   - Se abrir `AppDestination.HYDRATION` com o módulo desativado, o usuário cai de forma segura no `ModuleDisabledGate` podendo reativar em 1 toque.

#### C. Tela de Boas-Vindas (`WelcomeOnboardingScreen.kt`)
Exibida como camada fullscreen no `RoutineApp` quando `!state.config.onboardingCompleted || showOnboarding`:
- Indicador de progresso em 4 passos no topo + navegação `Voltar` / `Próximo` com animações `ExpressiveSprings`.
- **Passo 1 — Boas-vindas e Servidor:**
  - Apresentação acolhedora do Linity.
  - Campos `URL do servidor (Tailscale ou LAN)` e `API Bearer Token` (com ver/ocultar).
  - Botão `"Testar conexão"` com status inline (`Online`, `Conectando`, `Erro`). Ao conectar com sucesso, carrega automaticamente o `AppSettings` do servidor para pré-preencher os passos 2 e 3 (evitando sobrescrever configurações de um servidor que já estava em uso!).
  - Botão secundário `"Configurar depois"` para avançar mesmo offline.
- **Passo 2 — Escolha suas funções:**
  - Lista/grade interativa de cards selecionáveis para os 7 módulos (com ícone, título, descrição curta e estado ligado/desligado com shape-morphing/check).
  - Nota clara: *"Funções desativadas somem da tela Hoje, mas podem ser reativadas com 1 toque quando você quiser."*
- **Passo 3 — Agenda e Estilo:**
  - Seletor de tema (`Escuro` / `Claro`) com efeito ao vivo imediato no app!
  - Switch **"Reorganizar agenda automaticamente"** (com explicação clara de que o botão manual continua disponível).
  - Switch **"Ocultar blocos de sono"**.
- **Passo 4 — Notificações e Conclusão:**
  - Se `pushUiState != null` (Android): card interativo para ativar **UnifiedPush** (dispara o pedido de permissão `POST_NOTIFICATIONS` + registro UnifiedPush reutilizando os callbacks já existentes de `MainActivity`).
  - Resumo compacto das escolhas (servidor, quantos módulos ativos, auto-reorganização ligada/desligada).
  - Botão principal **"Começar a usar"** -> chama `store.completeOnboarding(...)` e entra na tela **Hoje**.

#### D. Atualizações na `SettingsScreen`
- No card **"Aparência e agenda"**:
  - Adicionar switch **"Reorganizar agenda automaticamente"** com subtítulo explicativo.
- Novo card **"Funções do app"**:
  - Lista dos 7 módulos com ícone, nome, descrição curta e `Switch` individual sincronizado em tempo real com o servidor.
- No final da tela (card ou botão discreto):
  - Botão **"Reabrir tela de boas-vindas"** para rever ou refazer a configuração inicial quando quiser.

---

## 5. Decisões Deixadas ao Builder

- Layout exato de espaçamentos, tamanhos de ícones e animações de transição dos passos do onboarding (seguindo os tokens existentes em `RoutineTheme`, `RoutineRadius`, `ExpressiveSprings` e `tactileCard`).
- Detalhes de implementação dos testes unitários e de integração em Rust (`settings_integration_test.rs`) e Kotlin (`AppSettingsModelsTest.kt`), garantindo cobertura de:
  - `GET/PATCH /api/v1/settings` + persistência SQLite
  - `auto_reschedule_enabled = false` impedindo reorganização em HTTP (`tasks/{id}/progress`, `blocks/fixed`, `DELETE`), `approve_proposal` (`ClassSkip`/`PdfImport`) e tools do agente, enquanto `POST /api/v1/reschedule` e `reschedule_horizon` continuam funcionando
  - Daemon pulando lembretes de hidratação quando `modules.hydration == false`
  - Serialização/deserialização KMP de `AppSettings`, `UpdateAppSettingsRequest` e `SseEvent.SettingsUpdated`
  - Migração `onboardingCompleted` para usuários existentes vs novos
