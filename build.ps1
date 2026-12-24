#requires -Version 7.3
[CmdletBinding(DefaultParameterSetName = 'Dev')]
param(
    [switch]$LiveTests,
    [Parameter(ParameterSetName = 'Check')][switch]$CheckOnly,
    [Parameter(ParameterSetName = 'Release')][switch]$Release
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Push-Location $PSScriptRoot
try {
    if (Test-Path '.build\env.ps1') { . .\.build\env.ps1 }
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets --all-features -- -D warnings
    cargo test --locked
    if ($LiveTests) { & .\scripts\live-tests.ps1 }
    if ($CheckOnly) { return }

    if ($Release) {
        cargo build --locked --release
        & .\scripts\package.ps1
    } else {
        cargo build --locked
        New-Item -ItemType Directory -Force dist | Out-Null
        Copy-Item -LiteralPath 'target\debug\arthas-fox.exe' -Destination 'dist\ArthasFox.exe'
    }
} finally {
    Pop-Location
}
