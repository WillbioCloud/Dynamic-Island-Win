# Dynamic Island Win

Aplicativo flutuante estilo **Dynamic Island** para Windows 10/11 focado em ultra-baixo consumo (~0% CPU em repouso), construído com **Tauri v2 + Rust + React + Tailwind + Framer Motion (`LazyMotion`)**.

## Destaques da Arquitetura
- **Visual sólido adaptativo:** pílula **preta sólida (`#000000`)** no modo escuro (igual ao da Apple) ou **branca sólida (`#FFFFFF`)** no modo claro, lendo automaticamente o tema do Windows (com alternância manual rápida no topo). Apenas a área externa da janela permanece transparente.
- **Click Pass-Through + Hover sem Polling:** hook nativo `WH_MOUSE_LL` em Rust alterna `set_ignore_cursor_events` em O(1) apenas quando o cursor cruza o retângulo da pílula, mantendo `WS_EX_NOACTIVATE` e `WS_EX_TOOLWINDOW`.
- **Notificações do Windows + Chamadas Interativas (Motor Híbrido):**
  - **Camada 1 (`WinRT UserNotificationListener`):** integração oficial com a Central de Ações do Windows quando o pacote Sparse MSIX está registrado (`scripts/register-sparse-package.ps1`), incluindo logos nativos dos apps (`AppInfo`).
  - **Camada 2 (`SetWinEventHook` + `IUIAutomation`):** fallback automático 100% orientado a eventos (funciona imediatamente em `npm run tauri dev` sem MSIX) que também permite acionar botões nativos **Atender / Recusar** de toasts de chamada de apps de terceiros (Teams, WhatsApp, Discord, Vincular ao Celular) e focar o app ao clicar na notificação.
- **Integração Bidirecional com cbsHUB (`127.0.0.1:47821`):** exibe chamadas recebidas/efetuadas com botões **Atender / Recusar / Cancelar** direto no modo expandido da Ilha, participantes falando em tempo real e mensagens recebidas (com deduplicação automática de toasts).
- **Detecção de Tela Cheia:** usa `SHQueryUserNotificationState` para ignorar hover/expansão durante jogos D3D ou apresentações em tela cheia.
- **Clipboard Zero Polling:** janela `HWND_MESSAGE` com `AddClipboardFormatListener` / `WM_CLIPBOARDUPDATE`, respeitando `ExcludeClipboardContentFromMonitorProcessing` e `CanIncludeInClipboardHistory` (Bitwarden/1Password/KeePass).
- **GSMTC Nativo:** integração direta com `GlobalSystemMediaTransportControlsSessionManager` para capa, título, artista e controles de mídia.
- **Monitor de Sistema Sob Demanda:** `GetSystemTimes` + `GlobalMemoryStatusEx` consultados apenas quando a aba **Sistema** está aberta.

## Como Rodar Localmente
```bash
npm install
npm run tauri dev
```

### (Opcional) Ativar `UserNotificationListener` WinRT via Sparse Package
Mesmo sem este passo, as notificações ao vivo e botões de chamada já funcionam via `Windows UI Automation`. Para habilitar também o acesso completo à Central de Ações e logos nativos via WinRT:
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\register-sparse-package.ps1
```

## Como Gerar o Build Otimizado
```bash
npm run tauri build
```
