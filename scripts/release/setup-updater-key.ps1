# One-time setup for automatic app updates. Run once on the Windows PC that owns releases.
#
# What it does:
#   1. Creates the updater signing key in %USERPROFILE%\.tauri (you choose its password).
#   2. Puts the public key in src-tauri/tauri.conf.json. The public key is safe to share.
#   3. Stores the private key and its password as GitHub Actions secrets, using the GitHub CLI.
#
# What it never does: print the private key or password, write them into the repository, or send
# them anywhere except GitHub's secret store.
#
# Usage, from the repository root in PowerShell:
#   powershell -ExecutionPolicy Bypass -File scripts\release\setup-updater-key.ps1
param(
  [string]$Repo = "jacobmarch/coaching-tool"
)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..\..")

function Require-Command($name) {
  if (-not (Get-Command $name -ErrorAction SilentlyContinue)) {
    throw "$name is not installed or not on PATH. Install it, then run this script again."
  }
}

Require-Command node
Require-Command npm
Require-Command gh

cmd /c "gh auth status >nul 2>&1"
if ($LASTEXITCODE -ne 0) {
  throw "The GitHub CLI is not signed in. Run 'gh auth login' with an account that can manage secrets on $Repo, then run this script again."
}

$keyDir = Join-Path $env:USERPROFILE ".tauri"
$keyPath = Join-Path $keyDir "coaching-workspace.key"
$pubPath = "$keyPath.pub"

if (Test-Path $keyPath) {
  throw "A signing key already exists at $keyPath. Keep it, because replacing it would stop installed apps from updating. Delete it only if you have never released a signed build."
}

if (-not (Test-Path "node_modules")) {
  npm ci
  if ($LASTEXITCODE -ne 0) { throw "npm ci failed." }
}

New-Item -ItemType Directory -Force -Path $keyDir | Out-Null
Write-Host ""
Write-Host "Creating the signing key. Choose a password when asked, and keep it: you will need it for the backup." -ForegroundColor Yellow
npm run tauri -- signer generate -w $keyPath | Out-Null
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $pubPath)) { throw "Key generation failed." }

node scripts/release/set-public-key.mjs $pubPath
if ($LASTEXITCODE -ne 0) { throw "Could not write the public key into the app config." }

# Secrets are written to temporary files with no trailing newline, because the signer rejects a
# trailing newline in the key. gh reads each file with --body-file and never prints it.
$tmp = Join-Path $env:TEMP ("tauri-secret-" + [guid]::NewGuid().ToString("N") + ".txt")
try {
  [IO.File]::WriteAllText($tmp, (Get-Content -Raw $keyPath).Trim())
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo $Repo --body-file $tmp | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "Could not store TAURI_SIGNING_PRIVATE_KEY." }
  Remove-Item $tmp -Force
  $secure = Read-Host "Enter the key password again" -AsSecureString
  $bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
  try {
    [IO.File]::WriteAllText($tmp, [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr))
  } finally {
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
  }
  gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo $Repo --body-file $tmp | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "Could not store TAURI_SIGNING_PRIVATE_KEY_PASSWORD." }
} finally {
  Remove-Item $tmp -Force -ErrorAction SilentlyContinue
}

Write-Host ""
Write-Host "Done. Two secrets are stored in $Repo, and the public key is in src-tauri/tauri.conf.json." -ForegroundColor Green
Write-Host ""
Write-Host "Next steps:" -ForegroundColor Yellow
Write-Host "  1. Back up these two items now, in a password manager: the file $keyPath and the password you chose."
Write-Host "     If you lose them, installed copies can no longer be updated, and you must reinstall by hand."
Write-Host "     Never commit the key file."
Write-Host "  2. Commit and push the public key change to the branch that releases come from:"
Write-Host "       git add src-tauri/tauri.conf.json"
Write-Host "       git commit -m ""Add updater public key"""
Write-Host "       git push"
Write-Host "  3. The next merge into main publishes the first signed release. Install its .exe once by hand; after that, updates arrive in the app."
