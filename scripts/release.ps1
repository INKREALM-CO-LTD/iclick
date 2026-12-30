# Purpose: check, build and pack iClick on this computer, and publish the zip as a GitHub release.
# Usage:   powershell -ExecutionPolicy Bypass -File scripts/release.ps1             (checks and zip only)
#          powershell -ExecutionPolicy Bypass -File scripts/release.ps1 -Publish    (main is pushed, notes are written)
# Output:  release/iClick-portable-win64.zip and its SHA-256. Exit 1 at the first check that fails.
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
function Stop-Release($why) { Write-Output "FAIL $why"; exit 1 }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$notes = '.github/RELEASE_NOTES.md'
if (-not (Select-String -Path CHANGELOG.md -SimpleMatch "## [$version]" -Quiet)) { Stop-Release "CHANGELOG.md has no $version" }
if ($Publish) {
  if (git status --porcelain) { Stop-Release 'there are changes without a commit' }
  git fetch --quiet origin main
  if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { Stop-Release 'HEAD is not origin/main' }
}

cargo fmt --check;                                    if ($LASTEXITCODE) { Stop-Release 'cargo fmt' }
cargo clippy --quiet --all-targets -- -D warnings;    if ($LASTEXITCODE) { Stop-Release 'cargo clippy' }
cargo test --quiet --locked;                          if ($LASTEXITCODE) { Stop-Release 'cargo test' }
# These flags replace those of .cargo/config.toml. The second one keeps the user folder out of the exe.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = '-Ctarget-feature=+crt-static', "--remap-path-prefix=$cargoHome=cargo" -join [char]0x1f
cargo build --quiet --release --locked;               if ($LASTEXITCODE) { Stop-Release 'cargo build' }
$env:CARGO_ENCODED_RUSTFLAGS = $null
& "$PSScriptRoot/window-test.ps1";                    if ($LASTEXITCODE) { Stop-Release 'window test' }

# The program must not name the user or the folders of this computer.
$exe = 'target/release/iClick.exe'
$bytes = [IO.File]::ReadAllBytes((Resolve-Path $exe))
foreach ($text in [Text.Encoding]::ASCII.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes)) {
  foreach ($private in $env:USERNAME, $env:USERPROFILE, (Get-Location).Path) {
    if ($text.IndexOf($private, [StringComparison]::OrdinalIgnoreCase) -ge 0) { Stop-Release 'the exe holds a path of this computer' }
  }
}

New-Item -ItemType Directory -Force release | Out-Null
$zip = 'release/iClick-portable-win64.zip'
Compress-Archive -Force -DestinationPath $zip -Path $exe, LICENSE, THIRD-PARTY-NOTICES.md, assets/fonts/OFL.txt
Write-Output "ok   iClick $version, $zip, SHA-256 $((Get-FileHash $zip).Hash.ToLower())"

if ($Publish) {
  gh release create "v$version" $zip --target (git rev-parse HEAD) --title "iClick $version" --notes-file $notes --latest
  if ($LASTEXITCODE) { Stop-Release 'gh release create' }
}
