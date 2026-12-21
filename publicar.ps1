# Publica una version nueva de este Bloom en GitHub.
# Uso:  .\publicar.ps1 3.11.2 "Que cambio"
# Compila, sube el codigo y crea el release con bloom.exe. Las PCs con Bloom
# lo ven en Ajustes > Acerca de > Buscar actualizaciones.
param(
	[Parameter(Mandatory = $true)][string]$Version,
	[string]$Notas = "Mejoras"
)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "La version debe ser como 3.11.2" }

# Todo en el disco D
$env:RUSTUP_HOME = 'D:\Rust\rustup'
$env:CARGO_HOME = 'D:\Rust\cargo'
$env:npm_config_cache = 'D:\npm-cache'
$env:PATH = "D:\Rust\cargo\bin;$env:PATH"

# La misma version en los tres archivos
(Get-Content package.json -Raw) -replace '"version": "[^"]+"', "`"version`": `"$Version`"" | Set-Content package.json -NoNewline -Encoding utf8
$conf = 'src-tauri\tauri.conf.json'
(Get-Content $conf -Raw) -replace '(?m)^  "version": "[^"]+"', "  `"version`": `"$Version`"" | Set-Content $conf -NoNewline -Encoding utf8
$cargo = 'src-tauri\Cargo.toml'
(Get-Content $cargo -Raw) -replace '(?m)^version = "[^"]+"', "version = `"$Version`"" | Set-Content $cargo -NoNewline -Encoding utf8

if (-not (Test-Path node_modules)) { npm install --no-package-lock }
npm install --no-save --no-package-lock @tauri-apps/plugin-dialog@2.8.4

npx tauri build --no-bundle -c '{\"build\":{\"beforeBuildCommand\":\"npm run build\"}}'
if ($LASTEXITCODE -ne 0) { throw "La compilacion fallo" }
$exe = 'src-tauri\target\release\bloom.exe'

git add -A
git commit -m "release: v$Version" -m $Notas
git tag "v$Version"
git push origin HEAD
git push origin "v$Version"
gh release create "v$Version" $exe --title "Bloom $Version" --notes $Notas
Write-Host "Listo: v$Version publicada."
