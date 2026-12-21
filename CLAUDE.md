# Este Bloom es una versión propia

Es una copia modificada de [little-systems/bloom](https://github.com/little-systems/bloom) v3.11.0 (GPL-3.0). Vive en su propio repo, `djtechcool-create/bloom`, y no se sincroniza con el original. Las reglas técnicas de `AGENTS.md` siguen valiendo, salvo lo que se dice aquí.

## Reglas del dueño
- Responde en español, simple y sin tecnicismos.
- **Todo va en el disco D, nada en el C:** toolchain, cachés, descargas y la instalación.
- No hagas push ni publiques versiones sin que el dueño lo pida.

## Compilar (sin bun: se usa npm, sin lockfile)
```powershell
$env:RUSTUP_HOME='D:\Rust\rustup'; $env:CARGO_HOME='D:\Rust\cargo'; $env:npm_config_cache='D:\npm-cache'; $env:PATH="D:\Rust\cargo\bin;$env:PATH"
npm install --no-package-lock
npm install --no-save --no-package-lock @tauri-apps/plugin-dialog@2.8.4   # tiene que coincidir con el crate, si no falla la compilación
npx tauri build --no-bundle -c '{\"build\":{\"beforeBuildCommand\":\"npm run build\"}}'
```
- El resultado queda en `src-tauri\target\release\bloom.exe`.
- Para instalarlo a mano: cierra Bloom y copia ese exe encima del instalado.

## Publicar una versión
```powershell
.\publicar.ps1 3.11.2 "Qué cambió"
```
- Cambia la versión, compila, hace commit, tag y push, y crea el release con `bloom.exe`.
- El botón **Ajustes → Acerca de → Buscar actualizaciones** de cada PC baja ese exe desde `releases/latest` y se reinicia solo (`src-tauri/src/updater.rs`).
- El release debe llevar un archivo que se llame exactamente `bloom.exe`.
- La versión tiene que ser mayor que la instalada.

## Qué se agregó (ver CAMBIOS.md)
- `src/components/ClaudePanel.*` y `src-tauri/src/claude_usage.rs`: pestaña Claude del notch.
- `src/components/AudioPanel.*` y `src-tauri/src/audio_output.rs`: pestaña Sonido del notch.
- `src/Dock.tsx` y `.css` (`dock-desktop-sliver`), más `commands.rs` (`ShowDesktop`): botón para ir al escritorio.
- `src-tauri/src/services.rs` (`side_edge_*`): espera antes de mostrar volumen y brillo en los bordes.
- `src-tauri/src/updater.rs`: actualizador propio desde GitHub Releases.
