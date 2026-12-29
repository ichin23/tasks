# Design: Autenticação OAuth 2.1 Self-Hosted para MCP (`routine-server`)

Data: 2026-12-29  
Escopo: `crates/routine-server`, `.env.example`, `docs/deployment-home-server.md`

---

## 1. Intenção e Motivação

O `routine-server` expõe um endpoint MCP Streamable HTTP (`POST /mcp`) para controlar o motor determinístico de rotina, agenda, tarefas, hábitos e faltas universitárias sem gastar API de LLM por token. Hoje [`crates/routine-server/src/mcp/mod.rs`](../../../crates/routine-server/src/mcp/mod.rs) aceita apenas um Bearer token estático (`MCP_AUTH_TOKEN`).

Os conectores de serviço tanto do **Gemini** quanto do **ChatGPT** exigem autenticação **OAuth** (seguindo a especificação MCP Authorization) para adicionar um servidor MCP remoto. Por isso, o `/mcp` deve passar a usar autenticação OAuth 2.1 compatível com ambos os conectores.

---

## 2. Objetivos, Não-Objetivos e Anti-Objetivos

### Objetivos
- Implementar no próprio `routine-server` um Authorization Server OAuth 2.1 autocontido, compatível com os conectores MCP do ChatGPT e do Gemini (além de CLIs MCP padrão como Gemini CLI e Claude Code).
- Suportar descoberta automática via `.well-known` (RFC 9728 Protected Resource Metadata + RFC 8414 Authorization Server Metadata + alias `openid-configuration`), `401 Unauthorized` com header `WWW-Authenticate`, Dynamic Client Registration (RFC 7591), Authorization Code + PKCE (`S256`), parâmetro `resource` (RFC 8707), parâmetro `iss` no redirect (RFC 9207), Refresh Tokens com rotação e revogação (RFC 7009).
- Suportar opcionalmente credenciais estáticas pré-configuradas (`client_id`/`client_secret`) via `.env` caso algum conector solicite cadastro manual em vez de DCR.
- Persistir clientes registrados, códigos de autorização e tokens (sempre em formato hash) no SQLite existente para que reinícios do container Docker não desconectem ChatGPT/Gemini.
- Prover uma tela HTML simples de login/autorização no `/oauth/authorize` validando uma senha do dono definida no `.env`.
- Atualizar a documentação do Tailscale Funnel para expor exclusivamente `/mcp`, `/.well-known` e `/oauth`, mantendo `/api/v1` e `/webhooks/waha` privados na tailnet.

### Não-Objetivos
- Multi-usuário, cadastro de usuários, RBAC ou escopos granulares por ferramenta MCP.
- Integração com IdPs externos (Auth0, Clerk, WorkOS, Keycloak) ou login social upstream (Google/GitHub).
- Alterar a autenticação de `/api/v1/*` (continua `API_AUTH_TOKEN` para Desktop Rust e Mobile KMP) ou `/webhooks/waha` (continua `WAHA_WEBHOOK_SECRET`).
- Assinatura assimétrica JWT/JWKS: tokens opacos de alta entropia persistidos como hash SHA-256 no SQLite são mais simples, revogáveis instantaneamente e totalmente conformes à spec OAuth 2.1 quando o mesmo servidor atua como Authorization Server e Resource Server.
- Client ID Metadata Documents (CIMD) com fetch outbound arbitrário de URLs externas — ambos os conectores (ChatGPT e Gemini) fazem fallback automático para Dynamic Client Registration (RFC 7591) quando `client_id_metadata_document_supported` não é anunciado e `registration_endpoint` está presente.

### Anti-Objetivos
- Expor `/api/v1` ou `/webhooks/waha` na internet pública pelo Tailscale Funnel.
- Armazenar tokens de acesso, refresh tokens, códigos de autorização ou client secrets em texto puro no banco SQLite.
- Permitir open redirect (redirecionar para `redirect_uri` não registrado) ou CSRF no formulário `/oauth/authorize`.
- Quebrar o funcionamento existente das rotas `/api/v1/*`, `/webhooks/waha` ou `/health`.

---

## 3. Restrições do Ambiente

- **Stack:** Rust (edition 2024), Axum 0.8, SQLx 0.8 + SQLite WAL (`crates/routine-server`).
- **Deploy:** Notebook-servidor Linux single-user rodando Docker Compose atrás de **Tailscale Funnel** (HTTPS público terminando no Tailscale e fazendo proxy reverso para `http://127.0.0.1:8080`).
- **URL Pública vs. Bind Local:** O servidor escuta em `0.0.0.0:8080` via HTTP puro dentro da máquina/container, mas os metadados OAuth (`issuer`, `authorization_endpoint`, `token_endpoint`, `registration_endpoint`, `resource`) precisam anunciar a URL pública HTTPS (ex: `https://<node>.<tailnet>.ts.net`).
  - Regra de resolução da URL base pública:
    1. Se `MCP_PUBLIC_BASE_URL` estiver definido e não vazio no `.env`, usar exatamente esse valor (sem `/` final).
    2. Caso contrário, derivar dos headers da requisição (`X-Forwarded-Proto` + `X-Forwarded-Host`, ou `Host` assumindo `http` para `localhost`/`127.0.0.1` e `https` nos demais casos).

---

## 4. Abordagens Consideradas

| Abordagem | Resumo | Trade-offs |
|---|---|---|
| **1. OAuth 2.1 embutido no `routine-server` (Escolhida)** | O próprio servidor Rust implementa discovery `.well-known`, DCR, PKCE `S256`, consent screen com senha do `.env`, tokens opacos + refresh rotation em SQLite. | Zero dependência externa, zero custo, controle total sobre DCR/RFC 8707/RFC 9207 exigidos por ChatGPT e Gemini; mantém o código OAuth dentro do próprio servidor. |
| **2. Provedor externo (Auth0 / WorkOS / Clerk / Keycloak)** | `routine-server` só serve RFC 9728 e valida JWTs via JWKS do IdP externo. | Menos código OAuth em Rust, porém adiciona conta externa ou container pesado (Keycloak) no notebook e esbarra em restrições de DCR e `resource` em planos gratuitos. |
| **3. OAuth embutido com login upstream Google/GitHub** | `routine-server` gerencia DCR/tokens MCP, mas delega o login da tela de consentimento para Google/GitHub. | Dispensa senha própria no `.env`, mas exige criar/manter OAuth App externo e encadear dois fluxos OAuth completos para um servidor pessoal de 1 usuário. |

**Decisão:** Abordagem 1, escolhida pelo usuário por ser autocontida no notebook-servidor e alinhada diretamente aos requisitos de ChatGPT e Gemini.

---

## 5. Especificação do Comportamento

### 5.1 Configuração (`.env` / `AppConfig`)
Novas variáveis de ambiente em `crates/routine-server/src/config.rs` (todas com defaults seguros para não quebrar instalações existentes):
- `MCP_PUBLIC_BASE_URL`: string opcional (ex: `https://meu-notebook.tail1234.ts.net`). Quando vazia, deriva dos headers da requisição.
- `MCP_OAUTH_PASSWORD`: senha usada pelo dono na tela `/oauth/authorize` para aprovar conectores. Se vazia, faz fallback para `MCP_AUTH_TOKEN` (que por sua vez faz fallback para `API_AUTH_TOKEN`).
- `MCP_ALLOW_STATIC_TOKEN`: booleano, default `false` *(decisão proposta pelo agente)*.
  - `false`: `/mcp` aceita **apenas** tokens OAuth emitidos pelo servidor.
  - `true`: `/mcp` aceita tokens OAuth e, como fallback, o Bearer estático `MCP_AUTH_TOKEN` (útil para CLIs ou scripts locais).
- Credenciais de cliente pré-registrado opcional *(decisão proposta pelo agente para conectores que exijam Client ID/Secret manual)*:
  - `MCP_OAUTH_STATIC_CLIENT_ID`: string opcional.
  - `MCP_OAUTH_STATIC_CLIENT_SECRET`: string opcional.
  - `MCP_OAUTH_STATIC_REDIRECT_URIS`: lista separada por vírgula de redirect URIs permitidos para esse cliente estático (obrigatória para usar o cliente estático, evitando open redirect).

### 5.2 Endpoints de Descoberta (`.well-known`)
Rotas públicas (`GET`, sem autenticação):

1. `GET /.well-known/oauth-protected-resource` e `GET /.well-known/oauth-protected-resource/mcp` (RFC 9728):
```json
{
  "resource": "<base>/mcp",
  "authorization_servers": ["<base>"],
  "bearer_methods_supported": ["header"],
  "scopes_supported": ["mcp:tools", "offline_access"]
}
```
2. `GET /.well-known/oauth-authorization-server` e `GET /.well-known/openid-configuration` (RFC 8414 + alias OIDC):
```json
{
  "issuer": "<base>",
  "authorization_endpoint": "<base>/oauth/authorize",
  "token_endpoint": "<base>/oauth/token",
  "registration_endpoint": "<base>/oauth/register",
  "revocation_endpoint": "<base>/oauth/revoke",
  "response_types_supported": ["code"],
  "response_modes_supported": ["query"],
  "grant_types_supported": ["authorization_code", "refresh_token"],
  "token_endpoint_auth_methods_supported": ["none", "client_secret_post", "client_secret_basic"],
  "code_challenge_methods_supported": ["S256"],
  "scopes_supported": ["mcp:tools", "offline_access"],
  "authorization_response_iss_parameter_supported": true
}
```

### 5.3 Dynamic Client Registration (`POST /oauth/register`, RFC 7591)
- Recebe JSON com:
  - `redirect_uris`: array obrigatório e não-vazio de URLs válidas. Aceitar apenas `https://...` ou loopback (`http://localhost...`, `http://127.0.0.1...`, `http://[::1]...`). Rejeitar outros esquemas (`javascript:`, `http://` remoto, etc.) com `400 invalid_redirect_uri`.
  - `client_name`: opcional (default `"MCP Client"`).
  - `grant_types`: opcional (default `["authorization_code", "refresh_token"]`); validar que contém apenas valores suportados.
  - `response_types`: opcional (default `["code"]`); validar que contém apenas `"code"`.
  - `token_endpoint_auth_method`: opcional (default `"none"`); aceitar `"none"`, `"client_secret_post"`, `"client_secret_basic"`.
- Gera `client_id` (`mcp_<32 hex chars>`). Se `token_endpoint_auth_method != "none"`, gera `client_secret` (32 bytes aleatórios em base64url) e grava apenas `SHA-256(client_secret)` no SQLite.
- Limite anti-abuso *(decisão proposta pelo agente)*: teto de 200 clientes dinâmicos armazenados; ao atingir o limite, remove os clientes mais antigos sem tokens ativos (ou rejeita com `429` se todos estiverem ativos).
- Retorna `201 Created` com os metadados RFC 7591 (`client_id`, `client_id_issued_at`, `client_secret` quando aplicável, `client_secret_expires_at: 0`, `redirect_uris`, `client_name`, `grant_types`, `response_types`, `token_endpoint_auth_method`).

### 5.4 Autorização (`GET /oauth/authorize` e `POST /oauth/authorize`)
- Parâmetros esperados na query (`GET`) e revalidados no `POST`:
  - `response_type=code` (obrigatório).
  - `client_id` (obrigatório; consultado no SQLite ou no cliente estático do `.env`).
  - `redirect_uri` (obrigatório; deve bater **exatamente** com uma das `redirect_uris` registradas do cliente).
  - `code_challenge` e `code_challenge_method`:
    - Se `code_challenge` for informado, `code_challenge_method` deve ser `"S256"` (rejeitar `"plain"`).
    - Obrigatório para clientes públicos (`token_endpoint_auth_method == "none"`).
  - `state` (opcional, preservado exatamente no redirect).
  - `scope` (opcional; escopos desconhecidos enviados por conectores como `openid` ou `mcp` são ignorados sem erro `invalid_scope` — nunca rejeitar conector por escopo extra; o escopo concedido sempre inclui `mcp:tools` e também `offline_access` quando o cliente suportar `refresh_token`, *decisão proposta pelo agente* para evitar desconexões horárias ou falhas de handshake no ChatGPT/Gemini).
  - `resource` (opcional, RFC 8707; se presente, validar que corresponde a `<base>/mcp` ou `<base>` após normalização de barra final; se inválido, rejeitar com `invalid_target`).
- **Erro de `client_id` ou `redirect_uri` inválido:** nunca redirecionar — responder `400 Bad Request` com página HTML simples explicando o erro.
- **Tela de Consentimento (`GET /oauth/authorize`):**
  - Gera nonce CSRF aleatório (32 bytes base64url), envia no cookie `mcp_oauth_csrf` (`HttpOnly; SameSite=Lax; Path=/oauth/authorize; Max-Age=600`, com `Secure` quando a URL base for `https://`) e no input hidden do formulário.
  - Renderiza HTML simples e autocontido (sem assets externos, PT-BR) exibindo: nome do cliente (escapado contra XSS), `redirect_uri` (host), escopos solicitados, campo de senha (`type="password"`) e botões **"Autorizar"** (`decision=approve`) e **"Negar"** (`decision=deny`).
  - Headers de segurança na resposta HTML: `Cache-Control: no-store`, `X-Frame-Options: DENY`, `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self' <origem-do-redirect_uri-validado>` (incluir dinamicamente a origem `scheme://host[:port]` do `redirect_uri` já validado no `form-action` é essencial porque navegadores Chromium aplicam `form-action` sobre a cadeia de redirect `302` do `POST /oauth/authorize`, *decisão proposta pelo agente*).
- **Submissão (`POST /oauth/authorize`, `application/x-www-form-urlencoded`):**
  - Valida correspondência em tempo constante entre o cookie `mcp_oauth_csrf` e o campo hidden `csrf_token`.
  - Revalida `client_id`, `redirect_uri`, `code_challenge`, `resource` e `scope`.
  - Se `decision=deny`: redireciona `302 Found` para `redirect_uri` com `error=access_denied`, `state` (se presente) e `iss=<base>`.
  - Valida `password` contra `MCP_OAUTH_PASSWORD` em tempo constante. Se incorreta, aguarda breve atraso fixo (ex: 500ms, mitigação simples de força bruta) e re-renderiza o formulário com `401` e mensagem de senha incorreta (renovando o nonce CSRF).
  - Se válida:
    - Gera `code` aleatório (32 bytes base64url), TTL de 5 minutos, uso único.
    - Salva `SHA-256(code)` na tabela `oauth_auth_codes`.
    - Redireciona `302 Found` para `redirect_uri` preservando query existente e anexando `code`, `state` (se presente) e `iss=<base>` (RFC 9207).

### 5.5 Troca e Renovação de Tokens (`POST /oauth/token`)
- Aceita `application/x-www-form-urlencoded`.
- Autenticação de cliente:
  - Extrai `client_id` e `client_secret` via HTTP Basic (`Authorization: Basic ...`, URL-decoded conforme RFC 6749 §2.3.1) ou via body (`client_id`, `client_secret`).
  - Para clientes confidenciais (`client_secret_post` / `client_secret_basic`), exige `client_secret` válido (comparação em tempo constante contra `SHA-256`).
- **`grant_type=authorization_code`:**
  - Busca `SHA-256(code)` em `oauth_auth_codes` e marca `used_at` de forma atômica (`UPDATE ... WHERE code_hash = ? AND used_at IS NULL AND expires_at > ?`).
  - Se o código já tiver sido usado anteriormente, retorna `400 invalid_grant` (e opcionalmente revoga tokens emitidos para esse código).
  - Valida `client_id`, `redirect_uri` exato, `resource` (se informado, compatível com o gravado no código) e PKCE `S256` (`BASE64URL_NOPAD(SHA256(code_verifier)) == code_challenge` em tempo constante).
  - Gera `access_token` (32 bytes base64url, TTL **1 hora / 3600s**). Sempre que `"refresh_token"` estiver presente nos `grant_types` registrados do cliente (default de DCR e do cliente estático), emite também `refresh_token` (32 bytes base64url, TTL **30 dias**), mesmo que o conector não tenha solicitado explicitamente `offline_access` no `scope`; caso o cliente tenha registrado explicitamente apenas `["authorization_code"]`, omite `refresh_token` (colunas `refresh_token_hash`/`refresh_expires_at` ficam `NULL`). *(Decisão proposta pelo agente.)*
  - Grava hashes SHA-256 em `oauth_tokens`.
  - Responde `200 OK` com `Cache-Control: no-store`, `Pragma: no-cache`:
    ```json
    {
      "access_token": "...",
      "token_type": "Bearer",
      "expires_in": 3600,
      "refresh_token": "...",
      "scope": "mcp:tools offline_access"
    }
    ```
- **`grant_type=refresh_token`:**
  - Busca `SHA-256(refresh_token)` em `oauth_tokens` verificando `revoked_at IS NULL`, `refresh_expires_at > now` e `client_id` correspondente.
  - Em transação: revoga o registro anterior (`revoked_at = now`) e emite novo par `access_token` + `refresh_token` (rotação de refresh token).
  - Retorna `200 OK` no mesmo formato acima.
- Erros de token retornam `400 Bad Request` (ou `401 Unauthorized` para `invalid_client`) no formato JSON padrão OAuth `{"error": "...", "error_description": "..."}`.

### 5.6 Revogação (`POST /oauth/revoke`, RFC 7009)
- Aceita `application/x-www-form-urlencoded` com `token` (e opcionalmente `token_type_hint`).
- Valida credenciais de cliente se fornecidas (ou se o cliente dono do token for confidencial).
- Marca `revoked_at = now` em `oauth_tokens` onde `access_token_hash = hash` ou `refresh_token_hash = hash`.
- Retorna sempre `200 OK` para tokens inexistentes/já revogados (conforme RFC 7009).

### 5.7 Autenticação e Métodos do `/mcp`
- O endpoint `/mcp` passa a responder `POST`, `GET` e `DELETE`:
  - **Qualquer requisição não autenticada** (`POST`, `GET`, `DELETE`) retorna `401 Unauthorized` com o header:
    `WWW-Authenticate: Bearer realm="routine-mcp", resource_metadata="<base>/.well-known/oauth-protected-resource/mcp"`
  - **Validação de Bearer Token:**
    1. Extrai `Authorization: Bearer <token>`.
    2. Calcula `SHA-256(token)` e consulta `oauth_tokens` onde `access_token_hash = ?`, `revoked_at IS NULL` e `access_expires_at > now`. Se `resource` estiver preenchido no token, valida compatibilidade com `<base>/mcp` (ou `<base>`).
    3. Se não encontrar token OAuth válido e `MCP_ALLOW_STATIC_TOKEN=true`, compara `<token>` em tempo constante com `MCP_AUTH_TOKEN`.
  - **Requisições autenticadas:**
    - `POST /mcp`: mantém exatamente o comportamento JSON-RPC 2.0 atual (`initialize`, `ping`, `tools/list`, `tools/call`, notificações `202 Accepted`).
    - `GET /mcp`: retorna `405 Method Not Allowed` (servidor não abre stream SSE não solicitado em `/mcp`, comportamento permitido pela spec Streamable HTTP).
    - `DELETE /mcp`: retorna `204 No Content`.

### 5.8 Esquema SQLite (`crates/routine-server/migrations/0002_mcp_oauth.sql`)
- `oauth_clients`: `client_id TEXT PRIMARY KEY`, `client_secret_hash TEXT NULL`, `client_name TEXT NOT NULL`, `redirect_uris_json TEXT NOT NULL`, `grant_types_json TEXT NOT NULL`, `token_endpoint_auth_method TEXT NOT NULL`, `created_at TEXT NOT NULL`.
- `oauth_auth_codes`: `code_hash TEXT PRIMARY KEY`, `client_id TEXT NOT NULL`, `redirect_uri TEXT NOT NULL`, `code_challenge TEXT NULL`, `code_challenge_method TEXT NULL`, `scope TEXT NOT NULL`, `resource TEXT NULL`, `expires_at TEXT NOT NULL`, `used_at TEXT NULL`, `created_at TEXT NOT NULL`.
- `oauth_tokens`: `id TEXT PRIMARY KEY`, `client_id TEXT NOT NULL`, `access_token_hash TEXT NOT NULL UNIQUE`, `refresh_token_hash TEXT NULL UNIQUE`, `scope TEXT NOT NULL`, `resource TEXT NULL`, `access_expires_at TEXT NOT NULL`, `refresh_expires_at TEXT NULL`, `revoked_at TEXT NULL`, `created_at TEXT NOT NULL`.
- Índices em `oauth_tokens(client_id)`, `oauth_auth_codes(expires_at)` e limpeza periódica/oportunista de registros expirados.

### 5.9 Exposição via Tailscale Funnel (`docs/deployment-home-server.md`)
Atualizar a seção 6 do guia de deploy com os três mapeamentos isolados:
```bash
tailscale funnel --bg --set-path=/mcp http://127.0.0.1:8080/mcp
tailscale funnel --bg --set-path=/.well-known http://127.0.0.1:8080/.well-known
tailscale funnel --bg --set-path=/oauth http://127.0.0.1:8080/oauth
```
E configurar `MCP_PUBLIC_BASE_URL=https://<seu-notebook>.<sua-tailnet>.ts.net` e `MCP_OAUTH_PASSWORD=<senha-forte>` no `.env`.

---

## 6. O Que Fica a Cargo do Implementador

- Escolha exata das crates auxiliares no `Cargo.toml` (sugestão: `sha2`, `rand`, `subtle`, `url`; `base64` já está no workspace).
- Estrutura interna de arquivos dentro de `crates/routine-server/src/mcp/` (ex: `mcp/mod.rs` + `mcp/oauth.rs` e métodos de banco em `db/mod.rs` ou `db/oauth.rs`).
- Estilo visual exato da página HTML mínima de autorização em `/oauth/authorize` (desde que legível em desktop/mobile, autocontida e protegida contra XSS/CSRF).
- Organização dos testes de integração em `crates/routine-server/tests/` cobrindo: discovery `.well-known`, `401` + `WWW-Authenticate`, DCR, `GET/POST /oauth/authorize` (incluindo CSRF, senha errada, negação e aprovação com `iss`), PKCE `S256` (válido e inválido), uso único de auth code, refresh token com rotação, revogação, acesso autenticado ao `/mcp`, cliente estático opcional e flag `MCP_ALLOW_STATIC_TOKEN`.
