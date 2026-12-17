# Dynamic Island Win (MVP v1.0)

Aplicativo flutuante estilo **Dynamic Island** para Windows 10/11 focado em ultra-baixo consumo (~0% CPU em repouso), construído com **Tauri v2 + Rust + React + Tailwind + Framer Motion (`LazyMotion`)**.

## Destaques da Arquitetura
- **Visual sólido adaptativo:** pílula **preta sólida (`#000000`)** no modo escuro (igual ao da Apple) ou **branca sólida (`#FFFFFF`)** no modo claro, lendo automaticamente o tema do Windows (com alternância manual rápida no topo). Apenas a área externa da janela permanece transparente.
- **Click Pass-Through + Hover sem Polling:** hook nativo `WH_MOUSE_LL` em Rust alterna `set_ignore_cursor_events` em O(1) apenas quando o cursor cruza o retângulo da pílula, mantendo `WS_EX_NOACTIVATE` e `WS_EX_TOOLWINDOW`.
- **Detecção de Tela Cheia:** usa `SHQueryUserNotificationState` para ignorar hover durante jogos D3D ou vídeos em tela cheia exclusiva.
- **Clipboard Zero Polling:** janela `HWND_MESSAGE` com `AddClipboardFormatListener` / `WM_CLIPBOARDUPDATE`, respeitando `ExcludeClipboardContentFromMonitorProcessing` e `CanIncludeInClipboardHistory` (Bitwarden/1Password/KeePass).
- **GSMTC Nativo:** integração direta com `GlobalSystemMediaTransportControlsSessionManager` para capa, título, artista e controles de mídia.
- **Monitor de Sistema Sob Demanda:** `GetSystemTimes` + `GlobalMemoryStatusEx` consultados apenas quando a aba **Sistema** está aberta.

## Como Rodar Localmente
```bash
npm install
npm run tauri dev
```

## Como Gerar o Build Otimizado
```bash
npm run tauri build
```
