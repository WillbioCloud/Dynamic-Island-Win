<#
.SYNOPSIS
  Registra (ou remove) a identidade Sparse Package do Dynamic Island Win no Windows 10/11
  para habilitar a API oficial WinRT `UserNotificationListener` com logos nativos de apps.

.DESCRIPTION
  Mesmo SEM executar este script, o Dynamic Island Win já captura notificações e botões de chamada
  automaticamente via fallback `Windows UI Automation` (`SetWinEventHook` + `IUIAutomation`).
  Execute este script caso queira ativar também a camada primária `UserNotificationListener`
  (acesso completo à Central de Ações do Windows e ícones nativos `AppInfo`).

.PARAMETER ExternalLocation
  Pasta onde está o executável `dynamic-island-win.exe` (ex.: `src-tauri\target\debug` ou `src-tauri\target\release`).

.PARAMETER Unregister
  Remove o pacote Sparse registrado anteriormente.
#>
param(
  [string]$ExternalLocation = "",
  [switch]$Unregister
)

$ErrorActionPreference = "Stop"
$PackageName = "WillbioCloud.DynamicIslandWin"

if ($Unregister) {
  $existing = Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue
  if ($existing) {
    Remove-AppxPackage -Package $existing.PackageFullName
    Write-Host "[Dynamic Island Win] Sparse Package removido com sucesso." -ForegroundColor Green
  } else {
    Write-Host "[Dynamic Island Win] Nenhum Sparse Package registrado encontrado." -ForegroundColor Yellow
  }
  exit 0
}

$RepoRoot = Split-Path -Parent $PSScriptRoot
$ManifestPath = Join-Path $RepoRoot "src-tauri\msix\AppxManifest.sparse.xml"

if ([string]::IsNullOrWhiteSpace($ExternalLocation)) {
  $ReleaseDir = Join-Path $RepoRoot "src-tauri\target\release"
  $DebugDir = Join-Path $RepoRoot "src-tauri\target\debug"
  if (Test-Path (Join-Path $ReleaseDir "dynamic-island-win.exe")) {
    $ExternalLocation = $ReleaseDir
  } elseif (Test-Path (Join-Path $DebugDir "dynamic-island-win.exe")) {
    $ExternalLocation = $DebugDir
  } else {
    throw "Executável dynamic-island-win.exe não encontrado em target\debug ou target\release. Rode 'npm run tauri dev' ou 'npm run tauri build' primeiro, ou informe -ExternalLocation."
  }
}

$ExternalLocation = (Resolve-Path $ExternalLocation).Path

# Garante assets mínimos exigidos pelo manifesto MSIX Sparse
$AssetsDir = Join-Path $RepoRoot "src-tauri\msix\Assets"
if (-not (Test-Path $AssetsDir)) {
  New-Item -ItemType Directory -Path $AssetsDir -Force | Out-Null
}
$Png1x1 = [Convert]::FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
foreach ($logo in @("Square44x44Logo.png", "Square150x150Logo.png")) {
  $targetLogo = Join-Path $AssetsDir $logo
  if (-not (Test-Path $targetLogo)) {
    [IO.File]::WriteAllBytes($targetLogo, $Png1x1)
  }
}

Write-Host "[Dynamic Island Win] Registrando Sparse Package apontando para: $ExternalLocation" -ForegroundColor Cyan
Add-AppxPackage -Register $ManifestPath -ExternalLocation $ExternalLocation

Write-Host "[Dynamic Island Win] Sparse Package registrado! Ative o acesso a notificações em Configurações do Windows > Privacidade e segurança > Notificações se solicitado." -ForegroundColor Green
