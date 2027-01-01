# Design Spec: Sincronização Bidirecional com Google Agenda

**Data:** 2027-01-01  
**Status:** Pronto para aprovação do usuário (revisado por builder check)  
**Escopo:** `routine-core`, `routine-server`, `mobile-kmp` (`shared`, `composeApp`, `androidApp`), `.env.example`, `.env.p2.example`, `docs/deployment-home-server.md`

---

## 1. Intenção e Motivação

O Linity já organiza aulas, tarefas de projetos, hábitos flexíveis e compromissos fixos em containers isolados por pessoa (`routine-server` na `:8080` e `routine-server-2` na `:8081`), mas hoje não sincroniza automaticamente com o Google Agenda.

O usuário quer conectar o Linity nativamente ao Google Agenda com **sincronização nos dois sentidos**, perguntando já na **tela de boas-vindas (onboarding)** se deseja conectar (em vez de esconder a função), com total controle sobre:
- **Quais calendários puxar** do Google para o Linity (como compromissos fixos travados, com suporte a edição/exclusão no Linity refletida de volta no Google);
- **Como separar os projetos** ao enviar do Linity para o Google (modo configurável: calendário único `"Linity"` com cores/prefixos **ou** calendários separados por projeto / mapeamento para calendários já existentes no Google);
- **Quais tipos de blocos enviar** para o Google (Tarefas, Aulas, Hábitos e Compromissos ligados por padrão; Sono desligado por padrão).

---

## 2. Objetivos, Não-Objetivos e Anti-Objetivos

### Objetivos
1. **Conexão OAuth 2.0 server-side por instância:** cada container (`Pessoa 1` e `Pessoa 2`) conecta sua própria conta Google e persiste tokens e preferências no seu próprio SQLite, compartilhando uma única credencial gratuita do Google Cloud Console (`GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET`) e reaproveitando as rotas `/oauth` já expostas no Tailscale Funnel (`:443` e `:8443`).
2. **Pull configurável (Google → Linity):**
   - O usuário escolhe via checkboxes quais calendários da conta Google entram no Linity.
   - Eventos com horário definido entram como `TimeBlock` fixos travados (`is_locked = true`, `ref_id = None`, `kind = Personal`), impedindo o agendador determinístico de alocar tarefas por cima.
   - Eventos de "dia inteiro" (sem hora de início/fim, como feriados e aniversários) são ignorados por padrão para não travar 24h da agenda.
   - Sync incremental via `syncToken` no daemon a cada ~3 minutos + ação manual **"Sincronizar agora"**.
3. **Edição bidirecional de blocos vindos do Google:**
   - Editar título, data ou horário (`PATCH /api/v1/blocks/{id}` / ferramenta `update_fixed_event` / modal de edição no app) ou apagar (`DELETE /api/v1/blocks/{id}`) um bloco fixo avulso (`ref_id == None`, incluindo todos os blocos puxados do Google e compromissos fixos manuais) propaga `PATCH` ou `DELETE` para o evento original no Google Agenda.
   - *(Decisão proposta)* Blocos materializados de rotinas fixas, aulas, tarefas e hábitos (`ref_id != None`) continuam sendo editados pelas suas próprias telas (Rotinas, Grade, Tarefas, Hábitos) para preservar o funcionamento determinístico do agendador.
   - *(Decisão proposta)* Eventos puxados de calendários Google **somente leitura** (`access_role` = `reader` ou `freeBusyReader`, ex.: feriados ou agendas compartilhadas sem permissão de escrita) ficam somente leitura no Linity (edição/exclusão bloqueadas com erro `403` e ações ocultadas no card).
4. **Push configurável (Linity → Google):**
   - Modo configurável:
     - **`single_calendar` (padrão):** envia blocos do Linity para um calendário dedicado (auto-criado como `"Linity"`, ou escolhido pelo usuário), usando cores distintas por projeto/tipo.
     - **`per_project`:** cria automaticamente um calendário `"Linity · <Nome do Projeto>"` para cada projeto ativo com tarefas agendadas (enquanto Aulas/Hábitos/Compromissos sem projeto vão para o calendário padrão `"Linity"`).
   - **Mapeamento por projeto (override explícito):** em qualquer modo, o usuário pode vincular um projeto específico a um calendário já existente da sua conta Google (ou criar um novo).
   - **Filtro por tipo de bloco:** chaves independentes para `Tarefas` (ON), `Aulas` (ON), `Hábitos` (ON), `Compromissos fixos/Trabalho` (ON) e `Sono` (OFF).
5. **Onboarding e Ajustes:**
   - A tela de boas-vindas passa a incluir um passo dedicado **"Google Agenda"** (entre *Funções & Agenda* e *Notificações & Resumo*), perguntando se o usuário deseja conectar agora ou pular para depois. Ao conectar, o passo exibe imediatamente os calendários encontrados, o modo de separação de projetos e os filtros antes de concluir.
   - A tela de **Ajustes** inclui uma seção completa de Google Agenda: status da conta, último sync/erro, botão **"Sincronizar agora"**, escolha de calendários para puxar, modo de separação de projetos + mapeamento por projeto, filtros por tipo e botão **Desconectar**.

### Não-Objetivos
- **Webhooks em tempo real (`events.watch`):** ficam fora desta entrega (Abordagem A usa `syncToken` incremental no daemon + push imediato em mutações do Linity).
- **Google Tasks / Lembretes:** apenas Google Calendar Events API v3.
- **Convites, participantes, Google Meet ou edição de regras `RRULE`:** eventos recorrentes do Google são puxados como instâncias expandidas (`singleEvents=true`) dentro da janela de sync; editar uma ocorrência no Linity altera aquela ocorrência específica no Google.
- **UI de configuração do Google Agenda no app Desktop Rust:** o Desktop já exibe e manipula todos os blocos via `/overview` e SSE automaticamente; a tela de conexão/configuração fica no app Mobile e na API REST.

### Anti-Objetivos
- **Zero loops infinitos e zero duplicatas:** eventos criados pelo Linity nunca devem ser reimportados como blocos fixos duplicados, mesmo que o usuário marque o mesmo calendário para pull e push.
- **Não destruir vínculos no `reschedule()`:** `apply_schedule_with_changeset` executa `DELETE FROM time_blocks` antes de reinserir blocos; portanto `google_event_links` **nunca** pode ter `ON DELETE CASCADE` para `time_blocks`.
- **Não apagar e recriar toda a agenda no Google a cada `reschedule()`:** blocos flexíveis (`Task`, `Habit`, `Class`, `FixedRoutine`) recebem novos UUIDs a cada `reschedule()`; o sincronizador deve reconciliar por chave lógica estável (`reconcile_key`) e enviar `PATCH` apenas quando horário/título/calendário mudar de fato.
- **Não travar o onboarding nem requisições HTTP:** se o servidor não tiver `GOOGLE_CLIENT_ID` configurado ou o usuário pular a etapa do servidor, o passo do Google Agenda exibe estado informativo e permite avançar sem bloqueio.

---

## 3. Abordagens Consideradas

| Abordagem | Como funciona | Trade-off |
| --- | --- | --- |
| **A — OAuth 2.0 no `routine-server` + Sync incremental (`syncToken`) *(Escolhida)*** | Servidor autentica com Google via `/oauth/google/callback` (já no Funnel), puxa incrementalmente no daemon (~3 min) e envia alterações do Linity imediatamente em background serializado. | Exige 1 credencial gratuita no Google Cloud Console (compartilhada entre os 2 containers) e latência de até ~3 min no sentido Google → Linity (ou imediato via "Sincronizar agora"). |
| **B — Abordagem A + Webhooks `events.watch`** | Mesma base da A + canais push do Google avisando mudanças em ~5s. | Canais expiram a cada ~7 dias exigindo renovação contínua, obrigam HTTPS público permanente e aumentam risco de corrida; desnecessário para começar. |
| **C — Sync pelo `CalendarContract` do Android** | App Android lê/escreve no calendário local do celular sem credencial Google Cloud. | Quebra arquitetura server-first (falha com celular dormindo/offline, dessincroniza Desktop/MCP, não cria calendários secundários por projeto com confiabilidade). |

**Decisão do usuário:** **Abordagem A**.

---

## 4. Arquitetura Técnica

### 4.1 Configuração de Ambiente (`crates/routine-server/src/config.rs`)
Novas variáveis opcionais (compatíveis com instâncias que não usam Google Agenda):
- `GOOGLE_CLIENT_ID`: Client ID OAuth 2.0 (tipo Web Application no Google Cloud Console).
- `GOOGLE_CLIENT_SECRET`: Client Secret OAuth 2.0.
- `GOOGLE_REDIRECT_URI`: opcional; se vazio e `MCP_PUBLIC_BASE_URL` estiver preenchido, deriva automaticamente `{MCP_PUBLIC_BASE_URL}/oauth/google/callback`.
- `GOOGLE_SYNC_INTERVAL_SECONDS`: padrão `180` (mínimo `30`).
- `GOOGLE_SYNC_PAST_DAYS`: padrão `7`.
- `GOOGLE_SYNC_FUTURE_DAYS`: padrão `30`.

> **Nota operacional para 2 pessoas:** Uma única credencial OAuth no Google Cloud Console atende os dois containers, cadastrando duas Redirect URIs autorizadas:
> - `https://<host>.ts.net/oauth/google/callback` (Pessoa 1)
> - `https://<host>.ts.net:8443/oauth/google/callback` (Pessoa 2)
>
> Como `/oauth` já está exposto no Tailscale Funnel de ambas as pessoas, **não é necessário abrir nenhuma nova rota no Funnel**. Recomenda-se publicar a tela de consentimento OAuth em modo *Production* (sem submeter para verificação formal; cada pessoa clica em *"Avançado → Continuar"* uma única vez) para evitar expiração de `refresh_token` em 7 dias do modo *Testing*.

### 4.2 Modelos Compartilhados (`crates/routine-core/src/google_calendar.rs`)
- `GooglePushMode`: `SingleCalendar` (`"single_calendar"`) | `PerProject` (`"per_project"`).
- `GoogleCalendarEntry`: `{ calendar_id, summary, background_color, is_primary, access_role, linity_owned, pull_enabled }`.
- `GoogleProjectCalendarMap`: `{ project_id, google_calendar_id, auto_created, is_explicit_override }`.
- `GoogleCalendarSettings`:
  - `enabled: bool` (true quando conectado e sync ativo)
  - `pull_enabled: bool` (default `true`)
  - `push_enabled: bool` (default `true`)
  - `push_mode: GooglePushMode` (default `SingleCalendar`)
  - `default_push_calendar_id: Option<String>` (null → cria `"Linity"` automaticamente no primeiro push)
  - `push_tasks: bool` (`true`)
  - `push_courses: bool` (`true`)
  - `push_habits: bool` (`true`)
  - `push_fixed: bool` (`true`)
  - `push_sleep: bool` (`false`)
- `GoogleCalendarStatus`:
  - `configured_on_server: bool` (`GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` e `redirect_uri` preenchidos)
  - `connected: bool`
  - `account_email: Option<String>`
  - `settings: GoogleCalendarSettings`
  - `calendars: Vec<GoogleCalendarEntry>`
  - `project_maps: Vec<GoogleProjectCalendarMap>`
  - `read_only_block_ids: Vec<Uuid>` (IDs de blocos locais vinculados a calendários Google somente leitura, mantendo `TimeBlock` e `ScheduleOverview` 100% retrocompatíveis)
  - `last_sync_at: Option<DateTime<Utc>>`
  - `last_sync_error: Option<String>`
- `UpdateGoogleCalendarSettingsRequest` (PATCH parcial, incluindo `pull_calendar_ids: Option<Vec<String>>` e `project_maps: Option<Vec<ProjectCalendarAssignment>>` onde cada item pode apontar para um `google_calendar_id` existente, `"__auto__"` para criar `"Linity · <Projeto>"`, ou `null` para herdar o padrão).
- `GoogleSyncSummary`: `{ pulled_upserted, pulled_deleted, pushed_created, pushed_updated, pushed_deleted, calendar_count, synced_at }`.
- `UpdateTimeBlockRequest`: `{ title: Option<String>, date_local: Option<String>, start_hhmm: Option<String>, end_hhmm: Option<String>, kind: Option<BlockKind> }`.
- `SseEvent::GoogleCalendarUpdated { connected: bool, account_email: Option<String>, last_sync_at: Option<DateTime<Utc>>, last_sync_error: Option<String> }` em `crates/routine-core/src/api.rs`.

### 4.3 Migração SQLite (`crates/routine-server/migrations/0008_google_calendar.sql`)

```sql
CREATE TABLE IF NOT EXISTS google_calendar_account (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    account_email TEXT NOT NULL,
    access_token TEXT NOT NULL,
    refresh_token TEXT NOT NULL,
    token_expires_at TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    pull_enabled INTEGER NOT NULL DEFAULT 1,
    push_enabled INTEGER NOT NULL DEFAULT 1,
    push_mode TEXT NOT NULL DEFAULT 'single_calendar',
    default_push_calendar_id TEXT NULL,
    push_tasks INTEGER NOT NULL DEFAULT 1,
    push_courses INTEGER NOT NULL DEFAULT 1,
    push_habits INTEGER NOT NULL DEFAULT 1,
    push_fixed INTEGER NOT NULL DEFAULT 1,
    push_sleep INTEGER NOT NULL DEFAULT 0,
    last_sync_at TEXT NULL,
    last_sync_error TEXT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS google_oauth_states (
    state TEXT PRIMARY KEY NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS google_calendars (
    calendar_id TEXT PRIMARY KEY NOT NULL,
    summary TEXT NOT NULL,
    background_color TEXT NULL,
    is_primary INTEGER NOT NULL DEFAULT 0,
    access_role TEXT NOT NULL DEFAULT 'reader',
    linity_owned INTEGER NOT NULL DEFAULT 0,
    pull_enabled INTEGER NOT NULL DEFAULT 0,
    sync_token TEXT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS google_project_calendar_maps (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    google_calendar_id TEXT NOT NULL,
    auto_created INTEGER NOT NULL DEFAULT 0,
    is_explicit_override INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

-- Sem FOREIGN KEY ON DELETE CASCADE para time_blocks porque apply_schedule_with_changeset
-- recria linhas de time_blocks a cada reschedule.
CREATE TABLE IF NOT EXISTS google_event_links (
    id TEXT PRIMARY KEY NOT NULL,
    block_id TEXT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('google', 'linity')),
    reconcile_key TEXT NULL,
    google_calendar_id TEXT NOT NULL,
    google_event_id TEXT NOT NULL,
    google_etag TEXT NULL,
    google_updated_at TEXT NULL,
    local_payload_hash TEXT NOT NULL,
    local_updated_at TEXT NULL,
    pending_remote_update INTEGER NOT NULL DEFAULT 0,
    pending_remote_delete INTEGER NOT NULL DEFAULT 0,
    last_synced_at TEXT NOT NULL,
    UNIQUE(google_calendar_id, google_event_id)
);

CREATE INDEX IF NOT EXISTS idx_google_event_links_block_id ON google_event_links(block_id);
CREATE INDEX IF NOT EXISTS idx_google_event_links_reconcile_key ON google_event_links(reconcile_key);
```

### 4.4 Fluxo OAuth 2.0 e Deep Link Android
1. App chama `POST /api/v1/integrations/google/auth-url` (autenticado via Bearer).
2. Servidor gera `state` criptograficamente aleatório (32 bytes hex), grava em `google_oauth_states` com TTL de 15 minutos, e retorna `{ auth_url, redirect_uri }`.
   - Escopos: `https://www.googleapis.com/auth/calendar openid email`.
   - Parâmetros: `response_type=code`, `access_type=offline`, `prompt=consent`, `include_granted_scopes=true`.
3. App Android abre `auth_url` no navegador (`Intent.ACTION_VIEW`).
4. Após o usuário autorizar no Google, o Google redireciona para `GET /oauth/google/callback?code=...&state=...`.
5. Servidor valida e consome `state` (rejeita ausente/expirado/reutilizado), troca `code` por tokens em `https://oauth2.googleapis.com/token`, busca `email` e `calendarList.list`, salva a conta em `google_calendar_account` e os calendários em `google_calendars` (marcando `primary` como `pull_enabled = 1` inicialmente caso ainda não haja preferência salva, e **não** rodando push automático ainda para o usuário poder ajustar separação de projetos antes no onboarding — apenas emite `SseEvent::GoogleCalendarUpdated`).
6. O callback retorna uma página HTML limpa de sucesso com redirecionamento automático e botão para `linity://oauth/google?status=ok` (ou `?status=error&reason=...`), e instrução textual amigável caso aberto no desktop.
7. `AndroidManifest.xml` registra `<intent-filter>` para o scheme `linity` / host `oauth` / pathPrefix `/google` na `MainActivity` (`singleTop`), que chama `store.refreshGoogleCalendarStatus()` ao receber o retorno (complementando o SSE).

### 4.5 Motor de Sincronização Bidirecional (`crates/routine-server/src/google_calendar/`)

#### Abstração testável
- Trait `GoogleCalendarApi` com métodos: `exchange_code`, `refresh_access_token`, `get_userinfo_email`, `list_calendars`, `create_calendar`, `list_events`, `create_event`, `patch_event`, `delete_event`.
- Implementação real `ReqwestGoogleCalendarClient` + mock em memória nos testes unitários/integração.
- Serialização via `Arc<tokio::sync::Mutex<()>>` no `GoogleCalendarSyncer` para impedir corridas entre daemon, botão "Sincronizar agora" e gatilhos de mutação.

#### Refresh automático de token
- Antes de qualquer operação, se `token_expires_at <= now + 120s`, renova `access_token` usando `refresh_token`.
- Se o Google retornar `invalid_grant` (token revogado ou expirado), grava mensagem clara em `last_sync_error` (*"Autorização do Google expirou — reconecte em Ajustes"*), emite `SseEvent::GoogleCalendarUpdated` e aborta o ciclo sem derrubar o daemon.

#### Fase 0 — Drenar mutações remotas pendentes (deletes e updates offline)
- **Exclusões pendentes (`pending_remote_delete = 1`):** chama `delete_event(google_calendar_id, google_event_id)` (tratando `404`/`410` como sucesso) e remove o registro de link. Isso garante que apagar um evento no Linity enquanto sem internet não o faça ressuscitar no próximo pull.
- **Edições pendentes (`pending_remote_update = 1`, `origin = 'google'`):** busca o `TimeBlock` local (`block_id`) e envia `patch_event` para o Google usando `local_updated_at` vs `google_updated_at` *(resolução de conflito: last-write-wins — se o evento no Google foi modificado mais recentemente enquanto o Linity estava offline, limpa `pending_remote_update` e deixa a Fase 1 aplicar a versão mais nova do Google; caso contrário aplica o `PATCH` local, atualiza `google_etag`/`google_updated_at`/`local_payload_hash` e limpa `pending_remote_update`)*.

#### Fase 1 — Pull incremental (Google → Linity)
- Executa apenas se `account.enabled && account.pull_enabled`.
- Itera sobre `google_calendars` com `pull_enabled = 1` e `linity_owned = 0` *(calendários criados pelo Linity são exclusivamente de saída e não aparecem na lista de checkboxes de pull)*.
  - **Incremental:** se `sync_token` existe, chama `events.list(calendar_id, syncToken)`. Se a API responder `410 Gone`, limpa `sync_token` e refaz sync completo da janela.
  - **Full window:** `singleEvents=true`, `timeMin = now - past_days`, `timeMax = now + future_days`.
  - Para cada evento retornado:
    1. **Filtro anti-loop *(Decisão proposta)*:** se `extendedProperties.private.linity_managed == "1"`, ignora completamente no pull — o Linity é a fonte de verdade para eventos `origin = 'linity'` (o próximo push garante consistência se alguém alterar manualmente no Google). Apenas eventos `origin = 'google'` são editáveis nos dois lados.
    2. **Cancelado (`status == "cancelled"`):** busca em `google_event_links` por `(calendar_id, event_id)`; se existir e `origin == 'google'`, remove o `TimeBlock` local (`block_id`) e apaga o link.
    3. **Dia inteiro (`start.date` sem `start.dateTime`):** ignora para não bloquear 24h da agenda.
    4. **Evento com horário:** converte `start.dateTime`/`end.dateTime` para UTC; calcula `local_payload_hash`.
       - Se já vinculado em `google_event_links`: se `pending_remote_delete == 1` ou `pending_remote_update == 1`, pula (tratado na Fase 0). Se `block_id` ainda existe em `time_blocks` e o hash/etag mudou, atualiza `title`, `start_at`, `end_at` do `TimeBlock` local e atualiza o link.
       - Se não vinculado: cria novo `TimeBlock` (`id = Uuid::new_v4()`, `kind = BlockKind::Personal`, `ref_id = None`, `course_id = None`, `is_locked = true`, `status = Planned`) e insere `google_event_links` com `origin = 'google'`.
  - Persiste o novo `nextSyncToken` em `google_calendars`.
- Se o pull alterou qualquer bloco local (`pulled_upserted + pulled_deleted > 0`):
  - Chama `service.maybe_auto_reschedule("google_sync", 14)` (respeitando `auto_reschedule_enabled`).
  - Emite `SseEvent::ScheduleUpdated`.

#### Fase 2 — Push reconciliado (Linity → Google)
- Executa apenas se `account.enabled && account.push_enabled`.
- Carrega todos os `time_blocks` na janela `[now - past_days, now + future_days]` excluindo `is_skipped == true` ou `status == Skipped`.
- Exclui blocos cujo link existente tenha `origin == 'google'` (esses vivem no calendário original do Google, não no calendário do Linity).
- Filtra por tipo conforme `GoogleCalendarSettings`:
  - `BlockKind::Task` → `push_tasks`
  - `BlockKind::Class` → `push_courses`
  - `BlockKind::Habit` → `push_habits`
  - `BlockKind::Work | BlockKind::Personal` → `push_fixed`
  - `BlockKind::Sleep` → `push_sleep`
- **Resolução do calendário destino:**
  - `default_push_calendar_id`: se `None`, cria automaticamente calendário `"Linity"` na conta Google, salva em `google_calendars (linity_owned = 1)` e `google_calendar_account.default_push_calendar_id`.
  - Para `BlockKind::Task` (resolvendo `project_id` via `tasks`):
    1. Se existe linha em `google_project_calendar_maps` para `project_id` com **`is_explicit_override = 1`**: usa `google_calendar_id` (em qualquer `push_mode`).
    2. Senão, se `push_mode == PerProject`:
       - Se já existe linha em `google_project_calendar_maps` (`auto_created = 1`, `is_explicit_override = 0`), reutiliza `google_calendar_id`.
       - Senão, cria automaticamente `"Linity · {project.name}"`, salva em `google_calendars (linity_owned = 1)` e `google_project_calendar_maps (auto_created = 1, is_explicit_override = 0)`.
    3. Senão (`push_mode == SingleCalendar`): usa `default_push_calendar_id` (assim, voltar de `PerProject` para `SingleCalendar` move automaticamente projetos sem override explícito de volta para `"Linity"`, sem perder overrides manuais e sem criar calendários duplicados se voltar para `PerProject` depois).
  - Para demais tipos (`Class`, `Habit`, `Work`, `Personal`, `Sleep`): usa `default_push_calendar_id`.
- **Ciclo de vida de calendários `linity_owned` *(Decisão proposta)*:** ao trocar modo, remapear projeto ou desconectar com `delete_pushed_events = true`, o Linity apaga apenas os **eventos** criados por ele (`delete_event`) e **nunca chama `calendars.delete`** automaticamente, evitando risco de apagar calendários que o usuário tenha compartilhado ou usado manualmente no Google.
- **Cor do evento no Google (`colorId` 1..11):** mapeada deterministicamente a partir do `project.color_token` (ou do `BlockKind` para aulas/hábitos/trabalho/pessoal), garantindo leitura visual clara no modo `single_calendar`.
- **Reconciliação estável (evitando delete+create no `reschedule()`):**
  - Ordena blocos por `start_at` e calcula `reconcile_key`:
    - Bloco fixo sem `ref_id`: `fixed:{block.id}`
    - `Class` com `ref_id`: `class:{ref_id}:{start_at_rfc3339}`
    - `Work`/`Sleep`/`Personal` com `ref_id`: `routine:{ref_id}:{local_date}`
    - `Task` com `ref_id`: `task:{ref_id}:{occurrence_index}` (índice 0, 1, 2... ordenado por `start_at`)
    - `Habit` com `ref_id`: `habit:{ref_id}:{iso_year}-W{iso_week}:{occurrence_index}`
  - Faz matching dos links existentes `origin = 'linity'` primeiro por `block_id`, depois por `reconcile_key`.
  - Calcula `local_payload_hash` sobre `(target_calendar_id, title, start_at, end_at, color_id, status)`.
  - Se matched e hash igual → apenas atualiza `block_id` no link (0 chamadas à API Google).
  - Se matched, mesmo calendário e hash diferente → `patch_event`.
  - Se matched e calendário mudou (usuário mudou `push_mode` ou mapeamento do projeto) → `create_event` no novo calendário + `delete_event` no antigo e atualiza link.
  - Se não matched → `create_event` com `extendedProperties.private = { "linity_managed": "1", "linity_origin": "linity", "linity_block_id": "<uuid>" }`.
  - Links `origin = 'linity'` que sobraram sem bloco correspondente (bloco removido, desmarcado, ou tipo desligado pelo usuário) → `delete_event` (tratando `404`/`410` como ok) e apaga link.

#### Propagação imediata em mutações do Linity
- **`PATCH /api/v1/blocks/{id}`** (e tool `update_fixed_event`): aceita apenas blocos fixos avulsos (`ref_id == None`; retorna `400 Bad Request` para ocorrências de rotinas/aulas/tarefas/hábitos). Se o bloco estiver vinculado a um calendário Google somente leitura (`access_role` fora de `owner`/`writer`), retorna `403 Forbidden`. Caso contrário, atualiza `time_blocks` no SQLite (respeitando `maybe_auto_reschedule`); se tiver link `origin = 'google'`, marca `pending_remote_update = 1` + `local_updated_at = now` e tenta `patch_event` imediatamente (se falhar por rede, a Fase 0 reenvia no próximo tick). Se tiver link `origin = 'linity'`, dispara o push assíncrono.
- **`DELETE /api/v1/blocks/{id}`** (e tool `delete_fixed_event`): se o bloco estiver vinculado a um calendário Google somente leitura, retorna `403 Forbidden`. Caso contrário, antes de apagar o bloco, marca `pending_remote_delete = 1` no `google_event_links` correspondente (se existir) e tenta `delete_event` imediatamente em background.
- **`POST /api/v1/blocks/fixed`**, `reschedule()`, `undo_last()` e alteração de configurações de push: disparam um push assíncrono debounced/coalescido (`tokio::sync::Notify`) para não atrasar a resposta HTTP.

### 4.6 Endpoints HTTP (`crates/routine-server/src/http/google_calendar.rs`)

**Sob `/api/v1/integrations/google` (autenticado via Bearer):**
- `GET /status` → retorna `GoogleCalendarStatus`.
- `POST /auth-url` → gera `state` e retorna `{ auth_url, redirect_uri }`.
- `PATCH /settings` → atualiza `enabled`, `pull_enabled`, `push_enabled`, `push_mode`, `default_push_calendar_id`, `push_*`, `pull_calendar_ids` e `project_maps`:
  - Se `pull_calendar_ids` **adicionar** um calendário novo, limpa o `sync_token` dele para fazer backfill inicial.
  - *(Decisão proposta)* Se `pull_calendar_ids` **desmarcar** um calendário previamente sincronizado, executa limpeza **somente local** (sem `pending_remote_delete`, sem apagar nada no Google) dos `time_blocks` futuros (`start_at >= now`) e `google_event_links` `origin = 'google'` daquele calendário, limpa seu `sync_token` e chama `maybe_auto_reschedule("google_sync", 14)`. Já desligar o switch global `pull_enabled = false` apenas pausa novos pulls sem remover os blocos já importados.
  - Dispara sync assíncrono e retorna `GoogleCalendarStatus`.
- `POST /calendars/refresh` → reconsulta `calendarList.list` no Google e retorna `GoogleCalendarStatus`.
- `POST /sync` → executa um ciclo completo (drenar deletes + pull + push) imediatamente e retorna `GoogleSyncSummary` + status atualizado.
- `POST /disconnect` → corpo `{ delete_pushed_events?: bool, remove_pulled_blocks?: bool }` (ambos `false` por padrão); remove conta/tokens/states/links e opcionalmente limpa eventos criados pelo Linity no Google e/ou blocos futuros puxados do Google; emite `SseEvent::GoogleCalendarUpdated`.

**Sob `/api/v1` (autenticado via Bearer):**
- `PATCH /blocks/{id}` → edita `title`, `date_local`, `start_hhmm`, `end_hhmm`, `kind` de um bloco (propaga para Google se vinculado + `maybe_auto_reschedule`).

**Sob `/oauth` (público, já no Tailscale Funnel):**
- `GET /oauth/google/callback` → conclui OAuth e redireciona via página HTML + deep link `linity://oauth/google`.

**Ferramenta de Agente / MCP (`crates/routine-server/src/agent/mod.rs`):**
- `update_fixed_event` → permite ao usuário pedir via chat/MCP para remarcar ou renomear um compromisso fixo (inclusive vindo do Google Agenda), propagando para o Google.

### 4.7 Mobile KMP (`shared`, `composeApp`, `androidApp`)

1. **Welcome Onboarding (`WelcomeOnboardingScreen.kt`):**
   - Evolui de 4 para **5 passos**:
     1. **Servidor** (URL + Token + teste)
     2. **Aparência** (Tema claro/escuro + ocultar sono na semana)
     3. **Funções & Agenda** (Reorganização automática + 7 módulos)
     4. **Google Agenda** *(novo)*:
        - Se o usuário pulou o servidor no passo 1: explica que basta conectar o servidor depois em Ajustes para ligar o Google Agenda.
        - Se o servidor não tem `GOOGLE_CLIENT_ID` configurado: explica de forma simples como ativar no `.env` e permite continuar sem bloqueio.
        - Se pronto e desconectado: apresenta um card M3 Expressive com pergunta direta *"Deseja conectar seu Google Agenda?"*, explicando o sync nos dois sentidos, botão principal **"Conectar Google Agenda"** (abre o OAuth no navegador) e ação secundária **"Configurar depois"**.
        - Assim que conectado (via SSE ou retorno do deep link `linity://oauth/google`): mostra chip verde *"Conectado · email@gmail.com"*, checkboxes dos **calendários para puxar**, seletor segmentado de **separação de projetos** (*Calendário único "Linity"* vs *Separado por projeto*) e switches rápidos dos **tipos de blocos para enviar** (Tarefas, Aulas, Hábitos, Compromissos, Sono). Ao avançar, salva essas preferências e dispara a primeira sincronização.
     5. **Notificações & Resumo** (UnifiedPush + resumo incluindo status do Google Agenda).
2. **Ajustes (`SettingsScreen.kt`):**
   - Nova seção **Google Agenda**:
     - Estado da conexão (e-mail, última sincronização, erro se houver) + botões **Conectar / Sincronizar agora / Atualizar calendários / Desconectar** (com diálogo perguntando se quer manter ou apagar os eventos já enviados ao Google).
     - Lista de calendários da conta Google com switches de **Puxar para o Linity** (mostrando a cor original do calendário).
     - Seletor **Separar projetos no Google**: *Calendário único ("Linity")* vs *Um calendário por projeto*, escolha do calendário padrão do Linity, e lista de **Mapeamento por projeto** (cada projeto ativo pode ficar em *Padrão*, *Criar calendário próprio "Linity · Projeto"*, ou *Calendário existente...*).
     - Toggles de envio por tipo: Tarefas, Aulas, Hábitos, Compromissos fixos e Sono.
3. **Edição e exclusão de blocos fixos (`TodayScreen.kt` / `WeekScreen.kt` / `BlockDetailBottomSheet`):**
   - Ao tocar em um bloco fixo avulso (`ref_id == null`, incluindo compromissos manuais e eventos puxados do Google) na tela Hoje/Semana, adicionar ações **Editar** (título, data, início, fim via `PATCH /api/v1/blocks/{id}`) e **Excluir** (`DELETE /api/v1/blocks/{id}`), respeitando `read_only_block_ids` (exibindo selo *"Somente leitura no Google"* e ocultando Editar/Excluir quando vier de um calendário sem permissão de escrita).

---

## 5. Decisões Deixadas ao Implementador (Builder)

- Detalhes exatos do algoritmo de hash (`SHA-256` hex via crate `sha2` já presente) e formatação da página HTML do callback OAuth.
- Mapeamento específico entre os tokens de cor do Linity e os `colorId` `"1"`–`"11"` da API do Google Calendar.
- Layout visual fino (espaçamentos, ícones vetoriais em `RoutineIcons.kt` e springs M3 Expressive) dos componentes do passo 4 do onboarding, da seção em Ajustes e do modal de edição de bloco.
- Estrutura interna dos testes unitários e de integração com mock de `GoogleCalendarApi` (garantindo cobertura de: pull incremental + `410 Gone`, anti-loop, edição/exclusão bidirecional, reconciliação sem duplicar após `reschedule()`, modo `single_calendar` vs `per_project` + override manual, e tombstones offline).
