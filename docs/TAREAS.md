# Tareas

Reproductor de música **Onda**: Rust + Slint, escritorio (Windows, Linux) y Android, bajo consumo de RAM.
Diseño en [DISENO.md](DISENO.md).

## Reglas

- Una tarea = una rama `tarea/NN-nombre` = un pull request. Tomar la primera tarea pendiente.
- El PR cita la tarea, lista lo hecho y adjunta captura si cambia la UI.
- CI en verde: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo build --release`.
- Versiones de crates: la última estable de crates.io. Verificar nombres de features en la
  documentación de esa versión, no de memoria.
- Sin dependencias pesadas: nada de webview, Electron ni Tauri. Preferir crates en Rust puro.
- Código, comentarios y commits en español; textos de interfaz según DISENO.md.
- Al terminar la tarea, marcarla `[x]` en este archivo dentro del mismo PR.

## Pendientes

### [x] 01 — Estructura del proyecto y CI

- Crate `onda` con `src/lib.rs` (`pub fn run()`) y `src/main.rs` que la llama.
- Entrada Android en `lib.rs` bajo `#[cfg(target_os = "android")]` con el backend
  android-activity de Slint (`crate-type = ["cdylib", "rlib"]`). Solo debe compilar; no se prueba aún.
- Slint con `renderer-software` y `backend-winit`, sin features por defecto que no se usen.
- UI en `ui/app.slint` (compilada con `slint-build` en `build.rs`). Ventana con las 4 regiones
  del layout vacías y los colores de DISENO.md, mínimo 800 × 600, título "Onda".
- `[profile.release]`: `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.
- `.github/workflows/ci.yml`: fmt, clippy y build release en `windows-latest` y `ubuntu-latest`;
  job extra `cargo check --target aarch64-linux-android` con NDK (cargo-ndk).
- `README.md` corto: qué es y cómo compilar.

**Terminado cuando:** CI en verde en los 3 jobs y la ventana abre con las 4 regiones.

### [ ] 02 — Interfaz estática con datos de muestra

- Implementar el layout completo de DISENO.md en Slint, en componentes separados
  (`ui/componentes/`): BarraSuperior, Biblioteca, Inicio, PanelReproduciendo, BarraReproduccion,
  Chip, TarjetaAcceso, TarjetaAlbum, BotonIcono (con tooltip).
- Íconos Lucide en `ui/iconos/*.svg` con su licencia en `ui/iconos/LICENSE`.
- Fuente Inter en `ui/fuentes/` con su licencia, cargada con `import "..."`.
- Datos de muestra en Rust (`src/muestra.rs`) pasados como modelos Slint: 8 accesos rápidos,
  8 álbumes recientes, 6 listas en la biblioteca. Portadas: degradados de color generados,
  sin imágenes de terceros. Nombres inventados verosímiles.
- Panel derecho oculto con ancho < 950 px.

**Terminado cuando:** captura a 1280 × 720 en el PR coincide con DISENO.md.

### [ ] 03 — Interacción de la interfaz

- Play/pausa alterna ícono y tooltip. Aleatorio y repetir alternan estado (acento + punto).
  Repetir cicla: apagado → lista → canción.
- Slider de progreso y de volumen arrastrables; tiempos `m:ss` y restante `-m:ss`.
- Chips seleccionables (uno activo). Hover en tarjetas y botones según DISENO.md.
- Barra de título propia: ventana sin marco, arrastre desde la barra superior, doble clic
  maximiza, botones minimizar, maximizar y cerrar funcionales (accessor de winit de Slint).
- Estado de UI en un struct Rust; la UI solo emite callbacks. Sin audio todavía.

**Terminado cuando:** todos los controles responden y la ventana se mueve y redimensiona.

## Siguientes (se detallan al llegar)

- 04 — Biblioteca local: escanear carpeta, leer etiquetas y portadas con `lofty` (MIT OR Apache-2.0), caché en disco.
- 05 — Reproducción: rodio + symphonia, cola, anterior/siguiente, aleatorio, repetir, volumen.
- 06 — Búsqueda en la biblioteca.
- 07 — Letras desde archivos `.lrc` junto al audio, con el crate `lrc` (MIT).
- 08 — Android: layout móvil, APK firmado en CI, permisos de lectura de audio. Base de build: [heng30/slint-template](https://github.com/heng30/slint-template) (MIT, cargo-apk).
