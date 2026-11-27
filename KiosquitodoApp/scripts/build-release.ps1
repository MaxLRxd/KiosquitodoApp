# Build de release firmado + manifiesto de actualización.
#
# Uso:
#   npm run release
#   npm run release -- -Notes "Correcciones de noviembre" -BaseUrl "https://.../download"
#
# La clave privada de firma NO vive en el repo. Si no se pasa por variable de
# entorno, se usa `%USERPROFILE%\.tauri\kiosco.key` (generada con `tauri signer
# generate`). Sin clave, el build de release falla a propósito: una actualización
# sin firmar es rechazada por la app instalada.

[CmdletBinding()]
param(
    [string]$Notes = "",
    [string]$BaseUrl = "https://github.com/MaxLRxd/KiosquitodoApp/releases/latest/download"
)

$ErrorActionPreference = "Stop"
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

if (-not $env:TAURI_SIGNING_PRIVATE_KEY -and -not $env:TAURI_SIGNING_PRIVATE_KEY_PATH) {
    $claveLocal = Join-Path $env:USERPROFILE ".tauri\kiosco.key"
    if (Test-Path $claveLocal) {
        $env:TAURI_SIGNING_PRIVATE_KEY_PATH = $claveLocal
        Write-Host "Usando clave de firma: $claveLocal"
    } else {
        throw "Falta la clave de firma. Definí TAURI_SIGNING_PRIVATE_KEY(_PATH) o generá $claveLocal con 'npx tauri signer generate'."
    }
}

# La clave local se generó sin contraseña; evita que el CLI pida una.
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
}

npm run tauri:build
if ($LASTEXITCODE -ne 0) { throw "El build de Tauri falló (exit $LASTEXITCODE)." }

$argumentos = @()
if ($Notes) { $argumentos += @("--notes", $Notes) }
$argumentos += @("--base-url", $BaseUrl)
node scripts/generar-latest.mjs @argumentos
if ($LASTEXITCODE -ne 0) { throw "No se pudo generar latest.json (exit $LASTEXITCODE)." }
