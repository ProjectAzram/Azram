# No game files needed. Tests native delegation and measurement baseline handling.
# Supply a built executable to also exercise its real config --graphics JSON interface:
#   powershell -File scripts\test-graphics-settings.ps1 -Exe target\release\azram.exe
param([string]$Exe = '')

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'azram-settings.ps1')

function Assert-Graphics($Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
}

function Assert-GraphicsThrows([scriptblock]$Action, [string]$Pattern) {
    try { & $Action | Out-Null }
    catch {
        Assert-Graphics ("$_" -match $Pattern) "unexpected error: $_"
        return
    }
    throw "expected an error matching: $Pattern"
}

# This command stands in for the native executable. It deliberately provides profile and
# TOML values absent from Env:, so reading only the PowerShell environment cannot pass.
function Invoke-SyntheticAzram {
    Assert-Graphics (($args -join ' ') -eq 'config --graphics') 'wrong native command'
    Set-Variable -Name LASTEXITCODE -Value 0 -Scope 1
    if ($script:queryMode -eq 'invalid') { 'not JSON'; return }
    if ($script:queryMode -eq 'failure') {
        Write-Error 'synthetic configuration error' -ErrorAction Continue
        Set-Variable -Name LASTEXITCODE -Value 19 -Scope 1
        return
    }
    if ($script:queryMode -eq 'stderr') {
        Write-Error 'synthetic native warning' -ErrorAction Continue
    }
    $settings = [ordered]@{}
    $sources = [ordered]@{}
    $profiles = @()
    if ($env:AZRAM_GRAPHICS_OFF -ne '1') {
        $profiles = @('base', 'synthetic')
        $settings['AZRAM_COPY_PLAIN'] = '1'
        $sources['AZRAM_COPY_PLAIN'] = 'profile:base'
        $settings['AZRAM_JOIN_PARTS'] = '0'
        $sources['AZRAM_JOIN_PARTS'] = 'config'
    }
    if (Test-Path Env:AZRAM_ASYNC_SUBMIT) {
        $settings['AZRAM_ASYNC_SUBMIT'] = $env:AZRAM_ASYNC_SUBMIT
        $sources['AZRAM_ASYNC_SUBMIT'] = 'environment'
    }
    [ordered]@{ gpu = $null; profiles = $profiles; settings = $settings; sources = $sources } |
        ConvertTo-Json -Depth 4
}

$saved = Save-AzramEnvironment
$temporary = Join-Path ([IO.Path]::GetTempPath()) ('azram-graphics-test-' + [guid]::NewGuid())
try {
    Restore-AzramEnvironment @{}
    Assert-Graphics ((Save-AzramEnvironment).Count -eq 0) 'cleanup left empty environment values'
    $script:queryMode = 'valid'
    $env:AZRAM_ASYNC_SUBMIT = '0'
    $encodingBefore = [Console]::OutputEncoding.CodePage
    $plan = Get-AzramGraphics 'Invoke-SyntheticAzram'
    Assert-Graphics ([Console]::OutputEncoding.CodePage -eq $encodingBefore) `
        'native query changed the caller console encoding'
    Assert-Graphics ($plan.profiles -join ',' -eq 'base,synthetic') 'native profiles were lost'
    Assert-Graphics ($env:AZRAM_ASYNC_SUBMIT -eq '0') 'explicit override was changed'
    Assert-Graphics (-not (Test-Path Env:AZRAM_COPY_PLAIN)) 'profile leaked into the shell'
    $switches = @(Get-AzramGraphicsSwitches $plan)
    Assert-Graphics ($switches -contains 'AZRAM_COPY_PLAIN=1') 'profile missing from report'
    Assert-Graphics ($switches -contains 'AZRAM_JOIN_PARTS=0') 'TOML setting missing from report'
    Assert-Graphics ($switches -contains 'AZRAM_ASYNC_SUBMIT=0') 'override missing from report'
    Assert-Graphics (@(Get-AzramGraphicsSwitches $plan -Short) -contains 'JOIN_PARTS=0') `
        'short measurement report is wrong'
    $shown = (Show-AzramGraphics $plan 6>&1 | ForEach-Object { "$_" }) -join ' '
    Assert-Graphics ($shown -match 'graphics card: unknown') 'missing adapter is not handled'
    Assert-Graphics ($shown -match 'base, synthetic') 'selected profiles are not displayed'
    Assert-Graphics ($shown -match 'AZRAM_ASYNC_SUBMIT') 'explicit overrides are not displayed'

    $private = 'C:\Users\Private\captures\frame.png'
    $plan.settings | Add-Member -NotePropertyName AZRAM_CAPTURE -NotePropertyValue $private
    $reported = (Get-AzramGraphicsSwitches $plan) -join ' '
    Assert-Graphics ($reported -match 'AZRAM_CAPTURE=<set>') 'capture path was not redacted'
    Assert-Graphics ($reported -notmatch 'Private|captures|frame.png') 'report contains a path'
    foreach ($value in @($private, 'private-name', '0123456789abcdef0123456789abcdef', '1,2,3')) {
        Assert-Graphics ((Format-AzramGraphicsSwitch 'AZRAM_SHOT' $value) -eq
            'AZRAM_SHOT=<set>') 'direct report value was not redacted'
    }
    Assert-Graphics ((Format-AzramGraphicsSwitch $private '1') -notmatch 'Private') `
        'an invalid switch name leaked into the report'
    foreach ($value in '0', '1', '3072', '0x10', 'alt', 'on', 'off') {
        Assert-Graphics ((Format-AzramGraphicsSwitch 'AZRAM_QUEUE2' $value) -eq
            "AZRAM_QUEUE2=$value") 'safe switch value was lost'
    }

    $prior = Save-AzramEnvironment
    $env:AZRAM_ASYNC_SUBMIT = '1'
    $env:AZRAM_FRAME_LOG = '1'
    Restore-AzramEnvironment $prior
    Assert-Graphics ($env:AZRAM_ASYNC_SUBMIT -eq '0') 'caller override was not restored'
    Assert-Graphics (-not (Test-Path Env:AZRAM_FRAME_LOG)) `
        'diagnostic switch leaked after restore'

    if ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT) {
        Set-AzramEmptyEnvironment 'AZRAM_EMPTY_TEST'
        # Leave ERROR_ENVVAR_NOT_FOUND behind, which makes Framework's single-variable
        # getter unreliable for empty values. Check the complete environment block instead.
        $null = [Environment]::GetEnvironmentVariable('AZRAM_NO_SUCH_EMPTY_TEST')
        $prior = Save-AzramEnvironment
        Assert-Graphics ($prior.Contains('AZRAM_EMPTY_TEST')) 'snapshot lost an empty override'
        Assert-Graphics ($prior['AZRAM_EMPTY_TEST'] -ceq '') 'snapshot changed an empty override'
        Disable-AzramGraphics
        $actual = [Environment]::GetEnvironmentVariables()
        Assert-Graphics (-not $actual.Contains('AZRAM_EMPTY_TEST')) `
            'baseline kept an empty runtime override'
        Restore-AzramEnvironment $prior
        $actual = [Environment]::GetEnvironmentVariables()
        Assert-Graphics ($actual.Contains('AZRAM_EMPTY_TEST')) 'empty caller override was deleted'
        Assert-Graphics ($actual['AZRAM_EMPTY_TEST'] -ceq '') `
            'empty caller override changed value'
        Set-AzramEmptyEnvironment 'AZRAM_NEW_EMPTY_TEST'
        Restore-AzramEnvironment $prior
        $actual = [Environment]::GetEnvironmentVariables()
        Assert-Graphics (-not $actual.Contains('AZRAM_NEW_EMPTY_TEST')) `
            'new empty override survived restoration'
        [Environment]::SetEnvironmentVariable('AZRAM_EMPTY_TEST', [NullString]::Value)
    }

    $script:queryMode = 'stderr'
    $plan = Get-AzramGraphics 'Invoke-SyntheticAzram' -WarningAction SilentlyContinue
    Assert-Graphics ($plan.settings.AZRAM_COPY_PLAIN -eq '1') 'stderr corrupted native JSON'
    $script:queryMode = 'invalid'
    Assert-GraphicsThrows { Get-AzramGraphics 'Invoke-SyntheticAzram' } 'invalid JSON'
    $script:queryMode = 'failure'
    Assert-GraphicsThrows { Get-AzramGraphics 'Invoke-SyntheticAzram' } 'exit 19'
    $script:queryMode = 'valid'

    $controls = 'CONFIG', 'GAME_DIR', 'CACHE_DIR', 'DATA_DIR', 'TEST_TITLES', 'PROFILE',
        'LOG', 'KEEP_WINDOW', 'D3D12_WARP', 'RELAUNCHED_FROM', 'AUDIO_CAPTURE_OF',
        'RENDERDOC', 'RENDERDOC_OUT', 'RENDERDOC_AT', 'RENDERDOC_FUTURE_OPTION'
    foreach ($name in $controls) { Set-Item -LiteralPath "Env:AZRAM_$name" "preserved-$name" }
    $env:AZRAM_UNLISTED_RUNTIME_SWITCH = '1'
    $prior = Save-AzramEnvironment
    Disable-AzramGraphics
    Assert-Graphics ($env:AZRAM_GRAPHICS_OFF -eq '1') 'baseline did not disable native profiles'
    Assert-Graphics (-not (Test-Path Env:AZRAM_ASYNC_SUBMIT)) 'baseline kept an override'
    Assert-Graphics (-not (Test-Path Env:AZRAM_UNLISTED_RUNTIME_SWITCH)) `
        'baseline kept a runtime switch'
    foreach ($name in $controls) {
        Assert-Graphics ((Get-Item -LiteralPath "Env:AZRAM_$name").Value -eq "preserved-$name") `
            "baseline removed control $name"
    }
    $plan = Get-AzramGraphics 'Invoke-SyntheticAzram'
    Assert-Graphics (@($plan.profiles).Count -eq 0) 'baseline still selected profiles'
    Assert-Graphics (@(Get-AzramGraphicsSwitches $plan).Count -eq 0) `
        'baseline report is not empty'

    Restore-AzramEnvironment $prior
    Assert-Graphics ($env:AZRAM_ASYNC_SUBMIT -eq '0') 'baseline lost the caller override'
    Assert-Graphics (-not (Test-Path Env:AZRAM_GRAPHICS_OFF)) 'baseline leaked into the next run'

    if ($Exe) {
        $Exe = (Resolve-Path -LiteralPath $Exe).Path
        Restore-AzramEnvironment @{}
        [IO.Directory]::CreateDirectory($temporary) | Out-Null
        $env:AZRAM_CONFIG = Join-Path $temporary 'azram.toml'
        [IO.File]::WriteAllText($env:AZRAM_CONFIG, '')
        $env:AZRAM_CACHE_DIR = Join-Path $temporary 'cache'
        $env:AZRAM_DATA_DIR = Join-Path $temporary 'data'
        $env:AZRAM_PROFILE = 'none'
        $env:AZRAM_ASYNC_SUBMIT = '0'
        Push-Location $temporary
        try {
            $plan = Get-AzramGraphics $Exe
            Assert-Graphics (@($plan.profiles).Count -eq 0) 'native profile=none was ignored'
            Assert-Graphics ($plan.settings.AZRAM_ASYNC_SUBMIT -eq '0') 'native override was lost'
            Assert-Graphics ($plan.sources.AZRAM_ASYNC_SUBMIT -eq 'environment') `
                'wrong native source'
            # Construct non-ASCII text without requiring a BOM in this PowerShell 5.1 script.
            $unicodeName = 'test-' + [char]0x6e2c + [char]0x5b9a
            $catalog = @{ profiles = @(@{
                name = $unicodeName; opt_in = $true; env = @{ AZRAM_QUEUE2 = '2' }
            }) } | ConvertTo-Json -Depth 4
            [IO.File]::WriteAllText((Join-Path $temporary 'gpu-profiles.local.json'), $catalog)
            $env:AZRAM_PROFILE = $unicodeName
            $plan = Get-AzramGraphics $Exe
            Assert-Graphics ($plan.profiles -contains $unicodeName) `
                'native Unicode profile was corrupted'
            Assert-Graphics ($plan.sources.AZRAM_QUEUE2 -ceq "profile:$unicodeName") `
                'native Unicode source was corrupted'
            if ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT) {
                Set-AzramEmptyEnvironment 'AZRAM_ASYNC_SUBMIT'
                $prior = Save-AzramEnvironment
                Disable-AzramGraphics
                Restore-AzramEnvironment $prior
                $plan = Get-AzramGraphics $Exe
                $names = $plan.settings.PSObject.Properties.Name
                Assert-Graphics ('AZRAM_ASYNC_SUBMIT' -in $names) `
                    'native child did not inherit the restored empty override'
                Assert-Graphics ($plan.settings.AZRAM_ASYNC_SUBMIT -ceq '') `
                    'native child inherited the wrong empty override value'
                Assert-Graphics ($plan.sources.AZRAM_ASYNC_SUBMIT -eq 'environment') `
                    'native child did not treat the empty override as explicit'
            }
            Remove-Item Env:AZRAM_PROFILE
            Disable-AzramGraphics
            $plan = Get-AzramGraphics $Exe
            Assert-Graphics (@($plan.profiles).Count -eq 0) 'native baseline enabled a profile'
            Assert-Graphics (@(Get-AzramGraphicsSwitches $plan).Count -eq 0) `
                'native baseline is not empty'
        } finally { Pop-Location }
        Write-Host 'real native graphics query: passed'
    }
    Write-Host 'graphics launcher checks: passed'
} finally {
    Restore-AzramEnvironment $saved
    if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Recurse -Force }
}
