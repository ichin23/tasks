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

## 6. Conectar Claude Duet / OpenAI Dots / CLIs via MCP (R$ 0 de API!)

Para usar **Claude Duet**, **OpenAI Dots**, **Claude Code** ou **Gemini CLI** controlando diretamente o motor determinístico do seu notebook sem pagar API por token:

1. No `.env`, defina um token forte em `MCP_AUTH_TOKEN` (ou reutilize o `API_AUTH_TOKEN`).
2. Exponha **exclusivamente a rota `/mcp`** com HTTPS válido via **Tailscale Funnel** (sem abrir porta no roteador, funciona atrás de CGNAT):
   ```bash
   tailscale funnel --bg --set-path=/mcp http://127.0.0.1:8080/mcp
   ```
3. No **Claude Duet** ou **OpenAI Dots** (menu *Connectors / Custom MCP Server*), configure:
   - **URL:** `https://<seu-notebook>.<sua-tailnet>.ts.net/mcp`
   - **Header:** `Authorization: Bearer <MCP_AUTH_TOKEN>`
4. Pronto! O Duet/Dots descobrirá automaticamente as 13 ferramentas do `routine-server` (incluindo `import_timetable`, `create_project`, `create_tasks_batch`, `upsert_recurring_habit`, `reschedule_horizon`, `approve_proposal` e `undo_last_changeset`).

> Para desativar a exposição pública do `/mcp` a qualquer momento:
> ```bash
> tailscale funnel --set-path=/mcp off
> ```

## 7. Backup Diário do SQLite (Seguro com WAL)

Adicione ao `crontab -e` do notebook (roda todo dia às 03:00):

```cron
0 3 * * * sqlite3 /caminho/para/tasks/data/routine.db ".backup '/caminho/para/backups/routine-$(date +\%F).db'"
```
