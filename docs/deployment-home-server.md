# Guia de Deploy no Notebook-Servidor (Docker + ntfy + Tailscale — 2 Usuários)

Este guia configura **dois containers isolados** do `routine-server` (um banco SQLite, um token de API, uma senha OAuth/MCP e um tópico de push para cada pessoa), compartilhando um container leve e 100% self-hosted do **ntfy** para notificações push.

| Serviço | Porta no Host | Banco SQLite | Arquivo `.env` | MCP Funnel |
| --- | --- | --- | --- | --- |
| `routine-server` (Pessoa 1) | `8080` | `./data/routine.db` | `.env` | `https://<host>.ts.net/mcp` (porta `443`) |
| `routine-server-2` (Pessoa 2) | `8081` | `./data-p2/routine.db` | `.env.p2` | `https://<host>.ts.net:8443/mcp` (porta `8443`) |
| `ntfy` (Push self-hosted) | `2586` | `./ntfy-cache/cache.db` | lê do `.env` | *(opcional: porta `10000` para iOS)* |

---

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

## 2. Configurar Variáveis de Ambiente (Pessoa 1 e Pessoa 2)

Crie os dois arquivos `.env` a partir dos templates:

```bash
cp .env.example .env
cp .env.p2.example .env.p2
```

Preencha **segredos diferentes** em cada arquivo:
- `API_AUTH_TOKEN`: `openssl rand -hex 32` (usado nos apps Desktop Rust e Mobile KMP).
- `MCP_OAUTH_PASSWORD`: senha forte para aprovar conectores ChatGPT/Gemini no navegador.
- `MCP_PUBLIC_BASE_URL`:
  - Em `.env` (Pessoa 1): `https://<seu-notebook>.<sua-tailnet>.ts.net`
  - Em `.env.p2` (Pessoa 2): `https://<seu-notebook>.<sua-tailnet>.ts.net:8443`
- `NTFY_TOPIC`: um tópico aleatório secreto por pessoa:
  ```bash
  echo "routine-p1-$(openssl rand -hex 12)"
  echo "routine-p2-$(openssl rand -hex 12)"
  ```
- `GEMINI_API_KEY`: sua chave do Google AI Studio (pode compartilhar ou usar chaves separadas).

## 3. Subir os Containers (ntfy + 2x routine-server)

```bash
docker compose up -d --build
```

> Os dois serviços (`routine-server` e `routine-server-2`) compartilham a mesma imagem `routine-server:local`, então o Rust é compilado **uma única vez**.

Verifique se ambos subiram saudáveis:

```bash
curl http://127.0.0.1:8080/health
curl http://127.0.0.1:8081/health
```

## 4. Configurar Push Notifications com UnifiedPush + ntfy (Android / iOS)

### Android com notificações nativas no Linity (UnifiedPush — Recomendado)
Neste modo, o app `ntfy` fica apenas como entregador invisível em segundo plano e **as notificações aparecem com o ícone do Linity** (abrindo direto o app ao tocar):

1. Instale o app **ntfy** (Google Play ou F-Droid) no celular.
2. Abra o **ntfy** → **Configurações** → **Default server** → defina `http://<tailscale-ip-do-notebook>:2586`.
3. Nas configurações do **ntfy** no Android, ative **Instant delivery** e desative a otimização de bateria para o `ntfy`.
4. Abra o app **Linity** → **Ajustes** → **Notificações Push** → ative **"Receber lembretes via UnifiedPush"** (aceite a permissão de notificações do Android) e clique em **"Enviar notificação de teste"**.
5. *(Dica)* Se quiser receber **apenas** no Linity (sem duplicar no app do ntfy), deixe `NTFY_TOPIC=` vazio no `.env` / `.env.p2`. O `routine-server` envia automaticamente para todos os endpoints UnifiedPush registrados em `POST /api/v1/push/register`.

### Alternativa: receber direto no app ntfy (Web / fallback)
Se preferir receber direto no app `ntfy` sem UnifiedPush, preencha um `NTFY_TOPIC` aleatório no `.env` / `.env.p2`, abra o app `ntfy` → **+** → **"Use another server"** (`http://<tailscale-ip-do-notebook>:2586`) e assine o tópico.

Teste o envio direto no container:

```bash
curl -d "Teste de push do Routine Agent!" http://127.0.0.1:2586/<seu-NTFY_TOPIC>
```

### iOS (se alguma das pessoas usar iPhone)
O iOS não permite WebSocket em background indefinidamente sem APNs. Para o ntfy self-hosted acordar o iPhone via APNs:
1. No `.env`, descomente e preencha:
   ```dotenv
   NTFY_PUBLIC_BASE_URL=https://<seu-notebook>.<sua-tailnet>.ts.net:10000
   NTFY_UPSTREAM_BASE_URL=https://ntfy.sh
   ```
2. Exponha o container `ntfy` na porta `10000` do Tailscale Funnel:
   ```bash
   tailscale funnel --bg --https=10000 http://127.0.0.1:2586
   ```
3. *(Recomendado ao expor publicamente)* Habilite autenticação no `ntfy` (`ntfy user add` / `ntfy token add` dentro do container `routine-ntfy`) e preencha `NTFY_TOKEN` no `.env` / `.env.p2`.
4. No app ntfy do iOS, use `https://<seu-notebook>.<sua-tailnet>.ts.net:10000` como servidor.

## 5. Acesso Seguro Fora de Casa (Tailscale)

1. Instale Tailscale no notebook, no PC desktop e nos celulares:
   ```bash
   curl -fsSL https://tailscale.com/install.sh | sh
   sudo tailscale up
   ```
2. Pegue o IP Tailscale do notebook (`tailscale ip -4`).
3. Configure os apps:
   - **Pessoa 1:** `http://<tailscale-ip>:8080` + `API_AUTH_TOKEN` do `.env`
   - **Pessoa 2:** `http://<tailscale-ip>:8081` + `API_AUTH_TOKEN` do `.env.p2`

*(Opcional)* Se a Pessoa 2 usar outra conta Tailscale, você pode compartilhar apenas o nó do notebook via **Tailscale Share** ou restringir por **ACLs** para que o dispositivo dela só acesse as portas `8081` e `2586`.

## 6. Conectar ChatGPT / Gemini / CLIs via MCP com OAuth 2.1 (Ambas as Pessoas)

O Tailscale Funnel permite expor HTTPS nas portas `443`, `8443` e `10000` no mesmo domínio `.ts.net`. Assim, cada pessoa ganha seu próprio endpoint MCP + OAuth 2.1 totalmente isolado — mantendo `/api/v1` 100% privado na tailnet:

### Pessoa 1 (porta padrão `443` → `127.0.0.1:8080`)
```bash
tailscale funnel --bg --set-path=/mcp http://127.0.0.1:8080/mcp
tailscale funnel --bg --set-path=/.well-known http://127.0.0.1:8080/.well-known
tailscale funnel --bg --set-path=/oauth http://127.0.0.1:8080/oauth
```
- **URL do servidor MCP no ChatGPT / Gemini:** `https://<seu-notebook>.<sua-tailnet>.ts.net/mcp`
- **Senha na tela `/oauth/authorize`:** `MCP_OAUTH_PASSWORD` do `.env`.

### Pessoa 2 (porta `8443` → `127.0.0.1:8081`)
```bash
tailscale funnel --bg --https=8443 --set-path=/mcp http://127.0.0.1:8081/mcp
tailscale funnel --bg --https=8443 --set-path=/.well-known http://127.0.0.1:8081/.well-known
tailscale funnel --bg --https=8443 --set-path=/oauth http://127.0.0.1:8081/oauth
```
- **URL do servidor MCP no ChatGPT / Gemini:** `https://<seu-notebook>.<sua-tailnet>.ts.net:8443/mcp`
- **Senha na tela `/oauth/authorize`:** `MCP_OAUTH_PASSWORD` do `.env.p2`.

> Os tokens (com refresh automático por 30 dias) ficam salvos em hash no SQLite de cada instância — reinícios não derrubam as conexões.
>
> Para conferir as rotas ativas do Funnel: `tailscale funnel status`
> Para desativar a exposição pública de uma instância:
> ```bash
> tailscale funnel --https=8443 --set-path=/mcp off
> tailscale funnel --https=8443 --set-path=/.well-known off
> tailscale funnel --https=8443 --set-path=/oauth off
> ```

## 7. Backup Diário dos Dois SQLites (Seguro com WAL)

Adicione ao `crontab -e` do notebook (roda todo dia às 03:00):

```cron
0 3 * * * sqlite3 /caminho/para/tasks/data/routine.db ".backup '/caminho/para/backups/routine-p1-$(date +\%F).db'"
5 3 * * * sqlite3 /caminho/para/tasks/data-p2/routine.db ".backup '/caminho/para/backups/routine-p2-$(date +\%F).db'"
```

## 8. (Opcional) Reativar WhatsApp via WAHA

O WAHA fica desativado por padrão. Caso queira voltar a usar WhatsApp na Pessoa 1:
1. No `.env`, defina `NOTIFICATION_PROVIDER=waha` e preencha `WAHA_API_KEY`, `WAHA_WEBHOOK_SECRET`, `WHATSAPP_ALLOWED_CHAT_IDS` e `WHATSAPP_PRIMARY_CHAT_ID`.
2. Suba com o profile `waha`:
   ```bash
   docker compose --profile waha up -d
   ```
3. Pareie o QR Code em `http://127.0.0.1:3000/dashboard`.

## 9. Conectar Google Agenda (Sincronização Bidirecional — Ambas as Pessoas)

Cada container salva sua própria conta Google e preferências no próprio SQLite, mas **ambos podem compartilhar a mesma credencial OAuth gratuita** no Google Cloud Console (reaproveitando o caminho `/oauth` que já está exposto no Tailscale Funnel da seção 6 — nenhuma rota nova no Funnel é necessária):

1. No [Google Cloud Console](https://console.cloud.google.com/), crie um projeto (ex.: `linity-home`) e ative a **Google Calendar API**.
2. Em **OAuth consent screen**:
   - Escolha **External** e preencha nome do app (`Linity`) e seu e-mail.
   - *(Dica importante)* Clique em **Publish App** (modo **Production**, sem precisar submeter para verificação formal) para que o `refresh_token` **não expire a cada 7 dias** (no primeiro login cada pessoa clica em *"Avançado → Ir para Linity"* uma única vez).
3. Em **Credentials → Create Credentials → OAuth client ID → Web application**, adicione as duas **Authorized redirect URIs**:
   - Pessoa 1: `https://<seu-notebook>.<sua-tailnet>.ts.net/oauth/google/callback`
   - Pessoa 2: `https://<seu-notebook>.<sua-tailnet>.ts.net:8443/oauth/google/callback`
4. Coloque o `GOOGLE_CLIENT_ID` e o `GOOGLE_CLIENT_SECRET` no `.env` e no `.env.p2` (o `GOOGLE_REDIRECT_URI` é derivado automaticamente de `MCP_PUBLIC_BASE_URL` em cada container) e reinicie:
   ```bash
   docker compose up -d
   ```
5. No app Android (**Boas-vindas** ou **Ajustes → Google Agenda**), toque em **Conectar Google Agenda**, escolha quais calendários puxar e se deseja separar projetos em calendários próprios (`Linity · <Projeto>`) ou manter tudo em um único calendário `"Linity"`.
