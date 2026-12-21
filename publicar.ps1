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

# La misma version en los tres archivos. Se escriben en UTF-8 sin BOM:
# Set-Content -Encoding utf8 de Windows PowerShell agrega un BOM que rompe la compilacion.
$utf8 = New-Object System.Text.UTF8Encoding($false)
function Set-Version($File, $Pattern, $Value) {
	$path = Join-Path $PSScriptRoot $File
	$text = [IO.File]::ReadAllText($path) -replace $Pattern, $Value
	[IO.File]::WriteAllText($path, $text, $utf8)
}
Set-Version 'package.json' '(?m)^  "version": "[^"]+"' "  `"version`": `"$Version`""
Set-Version 'src-tauri\tauri.conf.json' '(?m)^  "version": "[^"]+"' "  `"version`": `"$Version`""
Set-Version 'src-tauri\Cargo.toml' '(?m)^version = "[^"]+"' "version = `"$Version`""

if (-not (Test-Path node_modules)) { npm install --no-package-lock }
npm install --no-save --no-package-lock @tauri-apps/plugin-dialog@2.8.4

# Windows PowerShell rompe las comillas del JSON en la linea de comandos, asi que va en un archivo
$cfg = Join-Path $PSScriptRoot "src-tauri\target\publicar.json"
New-Item -ItemType Directory -Force (Split-Path $cfg) | Out-Null
Set-Content $cfg '{"build":{"beforeBuildCommand":"npm run build"}}' -Encoding ascii
npx tauri build --no-bundle -c $cfg
if ($LASTEXITCODE -ne 0) { throw "La compilacion fallo" }
$exe = 'src-tauri\target\release\bloom.exe'

git add -A
git commit -m "release: v$Version" -m $Notas
git tag "v$Version"
git push origin HEAD
git push origin "v$Version"
gh release create "v$Version" $exe --title "Bloom $Version" --notes $Notas
Write-Host "Listo: v$Version publicada."
