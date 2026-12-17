# Tareas

Reproductor de música **Onda**: Rust + Slint, escritorio (Windows, Linux) y Android, bajo consumo de RAM.
Diseño en [DISENO.md](DISENO.md).

## Reglas

- Una tarea = una rama `tarea/NN-nombre` = un pull request.
- Tareas en paralelo: cada una toca solo los archivos que nombra. Las tareas 04, 05, 07 y 08 no
  tocan `ui/`. Antes de pedir revisión, rebase sobre `main` y resolver conflictos
  (típicos: `Cargo.toml`, `Cargo.lock`, este archivo).
- Lógica pura separada del I/O y con tests unitarios (`cargo test` en CI). Sin tests que
  necesiten dispositivo de audio o pantalla.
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

### [x] 02 — Interfaz estática con datos de muestra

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

### [ ] 04 — Biblioteca local (paralela, sin UI)

- Módulo `src/biblioteca/`. Dependencias: `lofty`, `image` (solo jpeg y png), `serde`, `serde_json`.
- `escanear(raiz: &Path, cache: &Path) -> Biblioteca` recursivo. Extensiones: mp3, flac, ogg,
  opus, m4a, wav. Ignorar archivos ocultos y errores por archivo (registrarlos, no abortar).
- `Pista`: ruta, título, artista, álbum, artista del álbum, número de pista, disco, año, género,
  duración. Sin etiqueta: título = nombre del archivo; artista "Artista desconocido";
  álbum "Álbum desconocido".
- `Biblioteca`: pistas + índices de álbumes (ordenados por artista y año) y artistas.
- Portadas embebidas: guardar en `cache/portadas/` en 64 px y 300 px (una por álbum, por hash).
  Nunca mantener imágenes completas en memoria.
- Caché `cache/biblioteca.json`: reescanear solo archivos con tamaño o fecha distintos.
- Escaneo en hilo propio; progreso (`procesados`, `total`) por canal.
- Rutas de raíz y caché recibidas como parámetro (Android usa otras rutas).

**Terminado cuando:** tests de valores por defecto, agrupación por álbum y caché incremental en verde.

### [ ] 05 — Motor de reproducción (paralela, sin UI)

- Módulo `src/reproductor/`. Dependencia: `rodio` con decodificación symphonia
  (verificar features en la versión actual).
- `Cola` (lógica pura, testeable): pistas, índice, siguiente, anterior, aleatorio, repetir
  (`Apagado`, `Lista`, `Cancion`). Aleatorio mantiene la pista actual y mezcla el resto;
  al desactivarlo vuelve al orden original. Anterior reinicia la pista si van más de 3 s.
- `Reproductor`: hilo propio que recibe comandos por canal (`Cargar(cola, índice)`, `Reproducir`,
  `Pausar`, `Alternar`, `Siguiente`, `Anterior`, `Buscar(Duration)`, `Volumen(f32)`,
  `Aleatorio(bool)`, `Repetir(modo)`) y emite eventos (`PistaCambiada`, `Posicion`, `Fin`,
  `Error`). `Posicion` como máximo 4 veces por segundo.
- Archivo que falla al decodificar: emitir `Error` y pasar a la siguiente.
- Sin dispositivo de audio: `Reproductor::nuevo()` devuelve error, sin pánico.

**Terminado cuando:** tests de `Cola` (incluido aleatorio y repetir) en verde.

### [ ] 06 — Búsqueda en la biblioteca

Depende de 04. Se detalla al terminar la 04.

### [ ] 07 — Letras (paralela, sin UI)

- Módulo `src/letras.rs`. Dependencias: crate `lrc`; `lofty` para letra embebida.
- `cargar(ruta_audio) -> Option<Letra>`: primero `.lrc` con el mismo nombre; si no, letra
  embebida (USLT). Letra sin marcas de tiempo = texto plano sin sincronizar.
- `Letra::linea_en(posicion: Duration) -> Option<usize>` con búsqueda binaria.

**Terminado cuando:** tests de `.lrc` sincronizado, texto plano y `linea_en` en verde.

### [ ] 08 — APK de Android en CI (paralela, sin UI)

- Empaquetar la app actual como APK con `cargo-apk` o `xbuild`; base de referencia:
  [heng30/slint-template](https://github.com/heng30/slint-template) (MIT).
- Metadatos en `Cargo.toml`: nombre "Onda", paquete `dev.onda.app`, SDK mínimo 26,
  permiso `READ_MEDIA_AUDIO` (y `READ_EXTERNAL_STORAGE` con `maxSdkVersion` 32).
- Job de CI que compila el APK arm64 de depuración y lo sube como artifact.
- Solo empaquetado: el layout móvil va en la tarea 09.

**Terminado cuando:** el artifact APK aparece en el run de CI.

## Siguientes (se detallan al llegar)

- 09 — Layout móvil según DISENO.md (pestañas Inicio, Buscar, Biblioteca y minirreproductor).
- 10 — Conectar biblioteca, reproductor y letras a la UI (después de 03, 04, 05 y 07).
