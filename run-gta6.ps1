# Builds Azram Legacy and starts the game with the frame-rate switches measured to help
# for this PC's graphics card, resolved natively from profiles and azram.toml.
#
# The first time, it offers to look for your copy of the game (the folder with
# MicrosoftGame.config in it) or asks for that folder (scripts\game-dir.ps1), and offers to
# remember it in azram.toml, which git ignores.
#
#   powershell -ExecutionPolicy Bypass -File .\run-gta6.ps1
#   powershell -ExecutionPolicy Bypass -File .\run-gta6.ps1 -GameDir 'D:\Games\GTA VI'   # this run only
#   powershell -ExecutionPolicy Bypass -File .\run-gta6.ps1 -WarmUp yes   # warm up the shader cache without asking
#
# To change the remembered folder: target\release\azram.exe config --game-dir <folder>

param(
    [string]$GameDir = '',
    # yes: warm up the shader cache before starting, no: skip it, ask: ask (default).
    [ValidateSet('ask', 'yes', 'no')]
    [string]$WarmUp = 'ask'
)

$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot 'scripts\azram-settings.ps1')
$environmentBefore = Save-AzramEnvironment

function Test-GameDir([string]$dir) {
    $dir -ne '' -and (Test-Path -LiteralPath (Join-Path $dir 'MicrosoftGame.config') -PathType Leaf)
}

# azram.toml is read from the current folder.
Push-Location $PSScriptRoot
try {
    cargo build --release -p azram
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE); is azram.exe still running?" }
    $exe = Join-Path $PSScriptRoot 'target\release\azram.exe'

    if ($GameDir -ne '') {
        if (-not (Test-GameDir $GameDir)) { throw "no MicrosoftGame.config in $GameDir" }
        $dir = $GameDir
    } else {
        # What azram.toml or AZRAM_GAME_DIR already says.
        $out = & $exe config
        if ($LASTEXITCODE -ne 0) { throw "azram config failed (exit $LASTEXITCODE); check azram.toml" }
        $dir = ''
        $line = $out | Where-Object { $_ -match '^game_dir\s*:' } | Select-Object -First 1
        if ($line -match '^game_dir\s*:\s*(.+?)\s*$') { $dir = $Matches[1] -replace '\s+\(does not exist\)$', '' }

        if (-not (Test-GameDir $dir)) {
            if ($dir -ne '' -and $dir -ne '(not set)') { Write-Host "The saved game folder has no MicrosoftGame.config: $dir" }
            . (Join-Path $PSScriptRoot 'scripts\game-dir.ps1')
            $dir = Read-GameDir

            $answer = Read-Host 'Remember this folder for next time? [Y/n]'
            if ($answer.Trim() -match '^(y|yes)?$') {
                & $exe config --game-dir $dir | Out-Null
                if ($LASTEXITCODE -ne 0) { throw "saving the game folder failed (exit $LASTEXITCODE)" }
                Write-Host 'Saved to azram.toml.'
            }
        }
    }
    $env:AZRAM_GAME_DIR = $dir

    # Show the settings the program will resolve again when it starts.
    Show-AzramGraphics (Get-AzramGraphics $exe)

    # Shaders not in the cache are translated the first time the game uses them, mid-play.
    if ($WarmUp -eq 'ask') {
        Write-Host ''
        Write-Host 'Warm up the shader cache first? It translates every shader before the game starts:'
        Write-Host 'about 1 to 2 minutes the first time (and after an update), about 30 s when the cache is full.'
        Write-Host 'WARNING: without it, the game translates shaders while you play, so it stutters and runs'
        Write-Host 'slower until the cache fills up.'
        $answer = Read-Host 'Warm up now? [Y/n]'
        $WarmUp = if ($answer.Trim() -match '^(y|yes)?$') { 'yes' } else { 'no' }
    }
    if ($WarmUp -eq 'yes') {
        & $exe translate --warm all
        if ($LASTEXITCODE -ne 0) { Write-Warning "the warm-up failed (exit $LASTEXITCODE); starting anyway" }
    } else {
        Write-Warning 'starting without a warm-up: expect stutter until the shader cache fills up'
    }

    # Only warnings and errors in the console; set AZRAM_LOG=info to see the GPU layer's status lines.
    if (-not $env:AZRAM_LOG) { $env:AZRAM_LOG = 'warn' }

    & $exe run --execute
} finally {
    Restore-AzramEnvironment $environmentBefore
    Pop-Location
}
