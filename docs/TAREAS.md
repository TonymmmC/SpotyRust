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

### [x] 03 — Interacción de la interfaz

- Play/pausa alterna ícono y tooltip. Aleatorio y repetir alternan estado (acento + punto).
  Repetir cicla: apagado → lista → canción.
- Slider de progreso y de volumen arrastrables; tiempos `m:ss` y restante `-m:ss`.
- Chips seleccionables (uno activo). Hover en tarjetas y botones según DISENO.md.
- Barra de título propia: ventana sin marco, arrastre desde la barra superior, doble clic
  maximiza, botones minimizar, maximizar y cerrar funcionales (accessor de winit de Slint).
- Estado de UI en un struct Rust; la UI solo emite callbacks. Sin audio todavía.

**Terminado cuando:** todos los controles responden y la ventana se mueve y redimensiona.

### [x] 04 — Biblioteca local (paralela, sin UI)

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

### [x] 05 — Motor de reproducción (paralela, sin UI)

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

Después de la 10.

- Campo de búsqueda de la barra superior conectado a la biblioteca real.
- Coincidencia sin mayúsculas ni acentos ("cancion" encuentra "Canción"), por título, artista
  y álbum. Lógica pura en `src/busqueda.rs`, con tests.
- Vista de resultados en el centro con secciones Canciones, Álbumes y Artistas; los chips filtran.
  Sin resultados: "Sin resultados para «texto»".
- Espera de 150 ms tras la última tecla; Esc vacía el campo y vuelve a Inicio.
- 10 000 pistas: búsqueda en menos de 20 ms (test de rendimiento con datos generados).

**Terminado cuando:** tests en verde y captura de resultados en el PR.

### [x] 07 — Letras (paralela, sin UI)

- Módulo `src/letras.rs`. Dependencias: crate `lrc`; `lofty` para letra embebida.
- `cargar(ruta_audio) -> Option<Letra>`: primero `.lrc` con el mismo nombre; si no, letra
  embebida (USLT). Letra sin marcas de tiempo = texto plano sin sincronizar.
- `Letra::linea_en(posicion: Duration) -> Option<usize>` con búsqueda binaria.

**Terminado cuando:** tests de `.lrc` sincronizado, texto plano y `linea_en` en verde.

### [x] 08 — APK de Android en CI (paralela, sin UI)

- Empaquetar la app actual como APK con `cargo-apk` o `xbuild`; base de referencia:
  [heng30/slint-template](https://github.com/heng30/slint-template) (MIT).
- Metadatos en `Cargo.toml`: nombre "Onda", paquete `dev.onda.app`, SDK mínimo 26,
  permiso `READ_MEDIA_AUDIO` (y `READ_EXTERNAL_STORAGE` con `maxSdkVersion` 32).
- Job de CI que compila el APK arm64 de depuración y lo sube como artifact.
- Solo empaquetado: el layout móvil va en la tarea 09.

**Terminado cuando:** el artifact APK aparece en el run de CI.

### [ ] 05b — Opus y nombres de archivo (paralela a la 10, sin UI, prioridad alta)

La biblioteca de prueba es 90 % `.opus` y rodio 0.23 no decodifica Opus.

- Decodificador: `opus-pure` (Rust puro, BSD-3-Clause) sobre el demuxer Ogg de symphonia 0.5.5
  (la misma versión que usa rodio). `rodio::Source` propio en `src/reproductor/opus.rs`:
  48 kHz, descartar el pre-skip (`delay` de la pista), muestras entrelazadas f32.
- Búsqueda: `FormatReader::seek` de symphonia, reiniciar el decodificador y descartar ~80 ms de preroll.
- Despacho por extensión (sin distinguir mayúsculas): `.opus` al Source propio; el resto al Decoder de rodio.
- Verificar en docs.rs la firma real de `opus-pure` y del trait `Source` de rodio 0.23.
- Plan B si `opus-pure` falla: `symphonia-adapter-libopus` 0.2.9 con el mismo Source
  (requiere cmake y `ANDROID_NDK_HOME` en CI).
- Biblioteca: si un archivo no tiene etiquetas de artista o título, separar el nombre
  "Artista - Título" (primer " - "); sin separador, todo es título.
- Tests: archivo Opus corto generado o incluido en `tests/datos/` (licencia libre, < 100 KB):
  duración correcta, pre-skip aplicado, búsqueda a la mitad; separación de nombres de archivo.

**Terminado cuando:** tests en verde en los 3 jobs; el PR indica tiempo de decodificación de 1 minuto de Opus.

### [x] 10 — Conectar biblioteca, reproductor y letras a la UI

Primera versión usable en escritorio. Reemplaza `src/muestra.rs` por datos reales.

- Carpeta de música: la guardada en `config.json` (directorio de configuración del sistema)
  o, si no hay, la carpeta Música del usuario. Menú `⋯` de la barra superior: "Elegir carpeta"
  con diálogo nativo (`rfd`, solo escritorio).
- Escaneo en segundo plano al iniciar con `biblioteca::escanear`; se muestra la caché al
  instante y se actualiza al terminar. Progreso: barra fina bajo la barra superior.
- Biblioteca vacía: estado vacío en el centro con título "Biblioteca vacía" y botón "Elegir carpeta".
- Inicio: accesos rápidos = 8 álbumes reproducidos hace poco (historial en `historial.json`;
  si está vacío, los agregados más recientes). Recientes = álbumes agregados más recientes.
- Chips: Todo (Inicio), Canciones (lista virtualizada con `ListView`: #, título, artista,
  álbum, duración), Álbumes (grilla), Artistas (grilla con imagen redonda).
- Botón play verde de la tarjeta (hover): reproduce el álbum. Clic en la tarjeta: abre la vista
  de álbum (tarea 13; hasta entonces, reproduce). Doble clic en una canción: reproduce desde
  ella con la lista visible como cola.
- Barra de reproducción y panel derecho conectados a `reproductor`: los eventos llegan a la
  UI con `slint::invoke_from_event_loop` desde un hilo puente (sin timers en reposo). La UI
  vacía el canal siempre. Posición en milisegundos.
- "Me gusta": el check del panel derecho alterna la pista en `me_gusta.json`; la lista
  "Me gusta" de la biblioteca la reproduce.
- Letra: tarjeta "Letra" con `letras::cargar`; línea actual resaltada y desplazada a la vista.
- Portadas: miniaturas de 64 y 300 px de la caché. Nunca cargar la imagen original.
- Persistir volumen, aleatorio y repetir en `config.json`.
- Atajos: espacio reproduce o pausa (fuera del campo de búsqueda).
- Título de la ventana: "Canción · Artista" mientras suena; "Onda" en reposo.

**Terminado cuando:** con 1 000 pistas reales la app reproduce, cambia de pista y muestra la letra;
el PR indica RAM (working set) tras escanear y tras 5 minutos de reproducción.

### [ ] 13 — Vistas de detalle y navegación

Después de la 10. Portar estructura y medidas de las páginas de álbum, playlist y artista de la
referencia de DISENO.md.

- Vista de álbum y de lista: cabecera con portada 232 px, tipo ("Álbum", "Lista"), título grande,
  artista · año · N canciones, duración total; degradado del color dominante de la portada
  (calculado en la miniatura de 64 px). Barra de acciones: play verde 56 px, aleatorio, "Me gusta",
  `⋯`. Tabla virtualizada: #, título + artista, álbum, duración; fila en reproducción en acento
  con ícono de ecualizador; hover muestra play en la columna #.
- Vista de artista: cabecera con nombre, "Populares" (pistas más reproducidas según historial)
  y grilla de álbumes del artista.
- Navegación: pila de historial; botones Atrás y Adelante de la barra superior; Inicio vacía
  la pila. Clic en artista o álbum dentro de cualquier fila navega a su vista.
- Menú contextual (clic derecho en canción, álbum o lista): Agregar a la cola, Agregar a lista ▸,
  Ir al artista, Ir al álbum, Mostrar en carpeta (solo escritorio). Al final y separado,
  acciones destructivas.
- Panel Cola (botón "Cola" de la barra de reproducción): reemplaza el panel derecho; secciones
  "Sonando" y "A continuación"; quitar y reordenar arrastrando.

**Terminado cuando:** capturas de álbum, artista, menú y cola en el PR; tests de la pila de navegación.

### [ ] 12 — Listas propias

Después de la 13.

- Módulo `src/listas.rs` (lógica pura con tests): crear, renombrar, borrar, agregar, quitar y
  reordenar pistas; guardado atómico en `listas.json` (escribir a temporal y renombrar).
- Pistas referidas por ruta; si un archivo desaparece, la fila se muestra atenuada y no se
  reproduce.
- Botón "Crear lista" de la biblioteca: crea "Mi lista n.º N" y abre su vista con el título
  editable. Portada: mosaico de las 4 primeras portadas.
- Borrar: confirmación "¿Eliminar «Nombre»?" con botón "Eliminar lista".
- Biblioteca lateral: "Me gusta" primero, luego listas por último uso.

**Terminado cuando:** tests del módulo en verde y captura de una lista con canciones.

### [ ] 14 — Configuración

Después de la 12. Vista "Configuración" desde el menú `⋯` de la barra superior.

- Secciones con rótulo corto: Biblioteca (carpetas de música: agregar y quitar varias;
  botón "Reescanear"; total de canciones), Reproducción (reanudar la última cola al iniciar;
  normalizar volumen si hay ReplayGain), Almacenamiento (tamaño de la caché; botón
  "Vaciar caché"), Acerca de (versión, licencias de terceros).
- Todo se guarda en `config.json` al cambiar, sin botón Guardar.
- Textos según DISENO.md y sentence case.

**Terminado cuando:** captura de la vista y cambios persistidos tras reiniciar.

### [ ] 09 — Versión móvil (Android)

Después de la 10.

- Layout de una columna según DISENO.md: pestañas Inicio, Buscar y Biblioteca abajo;
  minirreproductor encima; reproductor a pantalla completa al tocarlo.
- Pedir `READ_MEDIA_AUDIO` (o `READ_EXTERNAL_STORAGE` en Android ≤ 12) al iniciar.
  Carpeta por defecto: almacenamiento compartido, carpetas Music y Download.
- Rutas de caché y configuración: directorios internos de la app.
- La misma lógica que escritorio; solo cambia el layout (`ventana.es-movil`).

**Terminado cuando:** el APK de CI escanea la música del teléfono y reproduce; capturas en el PR.

### [ ] 15 — Pantalla completa, minirreproductor y audio

Después de la 14.

- Pantalla completa (botón "Pantalla completa" de la barra de reproducción; Esc sale): fondo con
  el color dominante de la portada, portada grande, título y artista, letra sincronizada grande
  con la línea actual resaltada, controles y progreso abajo; se ocultan tras 3 s sin mover el ratón.
- Minirreproductor (solo escritorio): ventana compacta siempre encima con portada, título,
  controles y progreso; botón para volver a la ventana principal. Verificar en la doc de Slint
  1.19 cómo fijar "siempre encima".
- Reproducción sin pausas entre pistas del mismo álbum (encolar la siguiente antes de que termine).
- Crossfade de 0 a 12 s (Configuración > Reproducción); desactivado dentro de un mismo álbum.
- Ecualizador de 10 bandas con preajustes (Plano, Graves, Voz, Agudos) en Configuración;
  filtros biquad en el hilo de audio, sin asignaciones por muestra.

**Terminado cuando:** capturas de pantalla completa y minirreproductor; tests de la lógica de
crossfade y de los coeficientes del ecualizador.

### [ ] 16 — Datos de internet

Después de la 15. Opción "Datos de internet" en Configuración, **desactivada por defecto**.

- Cliente HTTP liviano y bloqueante en un hilo propio (`ureq` con rustls), sin runtime async.
- Portadas que falten: MusicBrainz (búsqueda de release) + Cover Art Archive. Máximo
  1 petición por segundo a MusicBrainz y User-Agent `Onda/<versión> (https://github.com/TonymmmC/SpotyRust)`.
- Fotos de artista: imagen de Wikidata enlazada desde MusicBrainz.
- Letras sincronizadas que falten: API pública de LRCLIB.
- Todo se guarda en la caché; nunca modificar los archivos de música del usuario.
- Sin conexión o con error: silencio, reintento en el próximo inicio. Sin diálogos.

**Terminado cuando:** tests con respuestas grabadas (sin red en CI) y captura de un álbum sin portada
local que la obtuvo.

### [ ] 17 — Sincronización entre PC y teléfono (red local)

Después de la 16. Se divide en tres PR en este orden.

- **17a Emparejamiento:** descubrimiento por mDNS en la red local; emparejar con un código de
  6 dígitos que muestra un dispositivo y se escribe en el otro; cifrado (TLS con certificado propio
  fijado al emparejar, o Noise). Lista "Dispositivos" en Configuración con "Olvidar dispositivo".
- **17b Datos:** sincronizar listas, Me gusta e historial. Identidad de pista independiente de la
  ruta: artista + álbum + título + duración normalizados. Fusión por elemento con marca de tiempo
  (gana el último cambio); borrados como lápidas. Pistas que no existen en un dispositivo: atenuadas.
- **17c Control remoto:** botón de dispositivos en la barra de reproducción (como "Conectar a un
  dispositivo"): ver qué suena en el otro y controlarlo (play, pausa, siguiente, volumen,
  buscar). Cada dispositivo reproduce sus propios archivos.
- Lógica de fusión pura con tests; sin servidor en internet.

**Terminado cuando:** dos instancias en la misma red se emparejan, sincronizan y se controlan;
tests de fusión en verde.

## Orden

05b (en paralelo) · 10 → 13 → 12 → 14 → 06 → 09 → 11 → 15 → 16 → 17.

## Siguientes (se detallan al llegar)

- 11 — Controles del sistema: teclas multimedia y panel del sistema en Windows (SMTC) y
  Linux (MPRIS); notificación y reproducción en segundo plano en Android.
