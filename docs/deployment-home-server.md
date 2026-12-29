# Guia de Deploy no Notebook-Servidor (Docker + WAHA + Tailscale)

## 1. Preparar o Notebook Linux (24/7 com tampa fechada)

Para o notebook não suspender quando a tampa fechar, edite `/etc/systemd/logind.conf`:

```ini
HandleLidSwitch=ignore
HandleLidSwitchExternalPower=ignore
```

E reinicie o serviço:

```bash
sudo systemctl restart systemd-logind
```

## 2. Configurar Variáveis de Ambiente

Copie `.env.example` para `.env` e preencha:

```bash
cp .env.example .env
```

Campos obrigatórios:
- `API_AUTH_TOKEN`: gere um segredo forte (`openssl rand -hex 32`) — será usado no Desktop Linux e no Mobile KMP.
- `GEMINI_API_KEY`: sua chave do Google AI Studio.
- `WAHA_API_KEY` e `WAHA_WEBHOOK_SECRET`: segredos aleatórios.
- `WHATSAPP_ALLOWED_CHAT_IDS` e `WHATSAPP_PRIMARY_CHAT_ID`: seu número principal no formato `55DDD9XXXXXXXX@c.us` (somente esse número poderá dar comandos ao agente!).

## 3. Subir o Servidor e o WhatsApp (WAHA NOWEB)

```bash
docker compose up -d --build
```

## 4. Parear o 2º Número no WhatsApp

1. Acesse o dashboard local do WAHA no notebook: `http://127.0.0.1:3000/dashboard` (faça login com `WAHA_API_KEY`).
2. Inicie a sessão `default` e escaneie o **QR Code** usando o WhatsApp do seu **2º número**.
3. Envie `"oi"` do seu **número principal** para esse 2º número — o agente já deve responder!
4. Envie o **PDF da sua grade horária** direto na conversa para importar suas aulas.

## 5. Acesso Seguro Fora de Casa (Tailscale)

1. Instale Tailscale no notebook, no PC desktop Linux e no celular Android:
   ```bash
   curl -fsSL https://tailscale.com/install.sh | sh
   sudo tailscale up
   ```
2. Pegue o IP/hostname Tailscale do notebook (`tailscale ip -4`).
3. Aponte o app Desktop Rust e o app Mobile KMP para `http://<tailscale-ip>:8080` com o seu `API_AUTH_TOKEN`.

## 6. Conectar ChatGPT / Gemini / CLIs via MCP com OAuth 2.1 (R$ 0 de API!)

O `routine-server` implementa um servidor **OAuth 2.1** embutido compatível com a especificação MCP (descoberta `/.well-known/*`, Dynamic Client Registration, PKCE `S256`, refresh tokens persistidos no SQLite e tela de aprovação), exigido pelos conectores de serviço do **ChatGPT** e do **Gemini**:

1. No `.env`, configure:
   - `MCP_PUBLIC_BASE_URL=https://<seu-notebook>.<sua-tailnet>.ts.net`
   - `MCP_OAUTH_PASSWORD=<senha-forte>` (usada na tela de autorização no navegador)
   - `MCP_ALLOW_STATIC_TOKEN=false` (padrão seguro: `/mcp` aceita apenas tokens OAuth; defina `true` apenas se quiser usar Bearer fixo `MCP_AUTH_TOKEN` em CLIs/scripts locais)
   - *(Opcional — só se algum conector pedir Client ID/Secret manual em vez de DCR)*: preencha `MCP_OAUTH_STATIC_CLIENT_ID`, `MCP_OAUTH_STATIC_CLIENT_SECRET` e `MCP_OAUTH_STATIC_REDIRECT_URIS`.
2. Exponha **exclusivamente** os 3 prefixos do MCP/OAuth com HTTPS válido via **Tailscale Funnel** — mantendo `/api/v1` e `/webhooks/waha` 100% privados na tailnet:
   ```bash
   tailscale funnel --bg --set-path=/mcp http://127.0.0.1:8080/mcp
   tailscale funnel --bg --set-path=/.well-known http://127.0.0.1:8080/.well-known
   tailscale funnel --bg --set-path=/oauth http://127.0.0.1:8080/oauth
   ```
3. No **ChatGPT** ou **Gemini** (menu *Conectores / Custom MCP Server*), configure:
   - **URL do servidor MCP:** `https://<seu-notebook>.<sua-tailnet>.ts.net/mcp`
   - **Autenticação:** `OAuth` (o conector descobre `/.well-known/oauth-protected-resource/mcp` e registra o cliente automaticamente via `/oauth/register`).
4. O navegador abrirá a página `/oauth/authorize` do seu notebook: digite a senha configurada em `MCP_OAUTH_PASSWORD` e clique em **Autorizar**.
5. Pronto! Os tokens (com refresh automático por 30 dias) ficam salvos em hash no SQLite — reinícios do container não derrubam a conexão, e o conector descobrirá todas as ferramentas do `routine-server` (`import_timetable`, `create_project`, `create_tasks_batch`, `upsert_recurring_habit`, `reschedule_horizon`, `approve_proposal`, `undo_last_changeset`, etc.).

> Para desativar a exposição pública do MCP/OAuth a qualquer momento:
> ```bash
> tailscale funnel --set-path=/mcp off
> tailscale funnel --set-path=/.well-known off
> tailscale funnel --set-path=/oauth off
> ```

## 7. Backup Diário do SQLite (Seguro com WAL)

Adicione ao `crontab -e` do notebook (roda todo dia às 03:00):

```cron
0 3 * * * sqlite3 /caminho/para/tasks/data/routine.db ".backup '/caminho/para/backups/routine-$(date +\%F).db'"
```
