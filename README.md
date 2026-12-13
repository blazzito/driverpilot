# DriverPilot

[English](README.en.md) | **Español**

Actualizador de drivers para Windows 10 y 11, ligero y sin cuentas. Busca en Windows Update y en el Catalog de Microsoft, compara con lo que tienes e instala solo lo que marcas.

![DriverPilot, tema oscuro](docs/screenshots/escaneo-oscuro.png)

![DriverPilot, tema claro](docs/screenshots/escaneo-claro.png)

> **Versión de prueba.** Hasta ahora se ha usado en un solo PC. Deja activado el punto de restauración y actualiza pocos drivers a la vez. Si algo falla, cuéntalo en [Issues](https://github.com/blazzito/driverpilot/issues).

## Funciones

- **Dos fuentes oficiales**: Windows Update y el Catalog de Microsoft, en el mismo escaneo.
- **Solo mejoras reales**: nunca recomienda un driver más antiguo que el tuyo, ni cambia uno del fabricante por uno genérico de Microsoft.
- **Tú eliges**: nada viene marcado. Antes de instalar comprueba que Windows no vaya a cambiar ningún otro dispositivo; si lo haría, no instala.
- **Punto de restauración** antes de cada actualización (se puede quitar) y **respaldo** de los drivers actuales.
- **Historial** de lo actualizado, con **Revertir** para volver al driver anterior.
- **Exclusiones** por tipo, proveedor o dispositivo. Gráficos y audio HDMI de NVIDIA, firmware y BIOS vienen excluidos.
- **Windows Update deshabilitado**: si lo tienes así, busca solo en el Catalog. Si aceptas, lo activa mientras haga falta y lo deja como estaba, aunque la app se cierre de golpe.
- **Reiniciar ahora**, cuando un driver lo pida.
- **Actualizaciones firmadas**: al abrirse avisa si hay una versión nueva de la app (se apaga en Ajustes). Solo la descarga e instala si tú lo aceptas.
- **Tema oscuro y claro**, en español e inglés.

![Historial y respaldos](docs/screenshots/historial.png)

## Instalación

1. Descarga `DriverPilot_<versión>_x64-setup.exe` de [GitHub Releases](https://github.com/blazzito/driverpilot/releases/latest).
2. Ejecútalo. Pide permiso de administrador para instalarse y cada vez que se abre, porque sin él Windows no deja cambiar drivers.

El instalador no está firmado con un certificado de código, así que Windows SmartScreen puede mostrar un aviso. Para continuar: **Más información → Ejecutar de todas formas**.

**Requisitos:** Windows 10 u 11 de 64 bits. Para crear puntos de restauración, Protección del sistema tiene que estar activada; la app te lleva a ese ajuste de Windows.

## Cómo se usa

1. Pulsa **Escanear**. La primera vez puede tardar más de 10 minutos, porque Microsoft limita la frecuencia de las búsquedas.
2. Marca los drivers que quieras y pulsa **Actualizar**.
3. Si algo empieza a fallar, ve a **Historial y respaldos** y pulsa **Revertir**.

## Privacidad y seguridad

- **Sin telemetría** ni cuentas. Los drivers se buscan y descargan solo de servidores de Microsoft.
- **Única excepción, GitHub**, para las versiones nuevas de la app: al abrirse (se apaga en Ajustes) y cuando pulsas «Buscar actualizaciones» lee `latest.json` del último release. No envía datos tuyos; GitHub ve tu dirección IP, como en cualquier visita. La app comprueba la firma del instalador antes de abrirlo.
- **Cada descarga se comprueba**: viene de un dominio de Microsoft, coincide con el SHA-256 que publica el Catalog y está firmada y aprobada por Microsoft.
- **Solo drivers**: nunca instala otras actualizaciones de Windows.
- **Qué guarda en tu equipo:**
  - `%LOCALAPPDATA%\DriverPilot`: registros (`logs`), exclusiones y una memoria de búsquedas.
  - `%ProgramData%\DriverPilot`: respaldos e historial. Solo los administradores pueden escribir ahí. Desinstalar la app no lo borra.

**Límites:** una instalación ya empezada no se puede cancelar. Si un dispositivo que excluiste está desconectado, Windows podría ponerle un driver instalado para otro igual al conectarlo.

## Compilar desde el código

Requisitos: [Node.js](https://nodejs.org/) (LTS) y [Rust](https://rustup.rs/) estable con el toolchain MSVC y las Build Tools de Visual Studio (C++).

```powershell
npm ci
npm run tauri dev      # sin administrador: se ve todo, pero no instala
npm run tauri build -- --no-bundle   # el ejecutable; el instalador lo firma release.ps1
```

Comprobaciones:

```powershell
npm run check
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo audit            # cargo install cargo-audit
cargo deny check       # cargo install cargo-deny
```

`crates/core` tiene toda la lógica, `src-tauri` la ventana y los comandos, y `src` la interfaz en Svelte. Para diagnosticar sin interfaz: `cargo run -p driverpilot-core --example probe -- devices`.

## Publicar una versión (mantenedor)

1. Sube la versión en `Cargo.toml` y `package.json` (las dos iguales) y escribe sus notas en `CHANGELOG.md` y `CHANGELOG.en.md`.
2. Haz commit y push a `main`.
3. Ejecuta `powershell -ExecutionPolicy Bypass -File .\scripts\release.ps1`

El script firma el instalador con `%USERPROFILE%\.tauri\driverpilot.key`, que nunca entra en git, y genera `latest.json`, que es lo que lee la app.

## Licencia

MIT.
