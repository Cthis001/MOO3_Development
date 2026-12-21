# Builds the player's package (plan 7.6): the client and the headless
# runner in the `dist` profile, with README.txt, zipped into dist\.
# Usage, from the repository root:  powershell -File tools\package\package.ps1
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Set-Location $root
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
cargo build --profile dist -p moo3-client -p moo3-headless
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$name = "MOO3-$version-windows-x64"
$out = Join-Path $root "dist\$name"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item target\dist\moo3-client.exe, target\dist\moo3-headless.exe $out
Copy-Item tools\package\README.txt $out
# Which commit the exes are, next to them and in the zip.
$commit = git rev-parse HEAD
git diff --quiet HEAD --; if ($LASTEXITCODE -ne 0) { $commit += ' (with uncommitted changes)' }
$stamp = @(
    "commit $commit",
    "subject $(git log -1 --format=%s)",
    "built $(Get-Date -Format 'yyyy-MM-dd HH:mm') (cargo build --profile dist -p moo3-client -p moo3-headless)"
)
$stamp | Set-Content -Encoding utf8 target\dist\BUILD_COMMIT.txt
$stamp | Set-Content -Encoding utf8 (Join-Path $out BUILD_COMMIT.txt)
$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Output "packaged $zip"
