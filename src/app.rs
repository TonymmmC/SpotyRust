//! Conexión de la interfaz con la biblioteca, el reproductor y las letras.
//!
//! Todo el estado vive en [`App`], en el hilo de la interfaz. Los demás hilos (escaneo,
//! puente de eventos del reproductor, carga de letras y diálogo de carpeta) no tocan la
//! ventana: le envían el resultado con `slint::invoke_from_event_loop`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use slint::{ComponentHandle, Image, Model, ModelNotify, ModelRc, ModelTracker, SharedString};

use crate::biblioteca::portadas::{self, Tamano};
use crate::biblioteca::{self, Biblioteca};
use crate::config::{self, Config, Rutas, guardar_o_avisar, leer_json};
use crate::estado::{EstadoUi, PistaActual};
use crate::historial::{self, Historial};
use crate::letras::{self, Letra};
use crate::me_gusta::{self, MeGusta};
use crate::reproductor::{Comando, Evento, Reproductor};
use crate::vistas::{self, Indices, degradado, id_album, semilla, tiempo};
use crate::{AccesoRapido, Album, Cancion, VentanaPrincipal};

/// Intervalo mínimo entre dos avisos de progreso del escaneo a la interfaz.
const PERIODO_PROGRESO: Duration = Duration::from_millis(100);

/// Biblioteca cargada con los índices que usa la interfaz. Se construye fuera del hilo de
/// la interfaz porque consulta las fechas de los archivos.
pub struct Datos {
    biblioteca: Biblioteca,
    indices: Indices,
    /// Por álbum, fecha (segundos desde 1970) de su archivo más nuevo.
    agregado: Vec<u64>,
    cache: PathBuf,
}

impl Datos {
    fn vacios(cache: PathBuf) -> Self {
        Self {
            biblioteca: Biblioteca::default(),
            indices: Indices::default(),
            agregado: Vec::new(),
            cache,
        }
    }

    fn nuevos(biblioteca: Biblioteca, cache: PathBuf) -> Self {
        let agregado = biblioteca
            .albumes
            .iter()
            .map(|album| {
                album
                    .pistas
                    .iter()
                    .filter_map(|&pista| fecha(&biblioteca.pistas[pista].ruta))
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        Self {
            indices: Indices::de(&biblioteca),
            biblioteca,
            agregado,
            cache,
        }
    }

    /// Misma biblioteca: no hace falta reconstruir los modelos.
    fn igual_que(&self, otra: &Biblioteca) -> bool {
        self.biblioteca.pistas == otra.pistas
            && self.biblioteca.albumes == otra.albumes
            && self.biblioteca.artistas == otra.artistas
    }

    fn portada(&self, album: usize, tamano: Tamano) -> Option<Image> {
        let id = self.biblioteca.albumes.get(album)?.portada.as_deref()?;
        Image::load_from_path(&portadas::ruta_portada(&self.cache, id, tamano)).ok()
    }

    fn tarjeta_album(&self, indice: usize) -> Album {
        let album = &self.biblioteca.albumes[indice];
        let (color_a, color_b) = degradado(semilla(&id_album(album)));
        let portada = self.portada(indice, Tamano::Grande);
        let subtitulo = match album.anio {
            Some(anio) => format!("{anio} · {}", album.artista),
            None => album.artista.clone(),
        };
        Album {
            titulo: album.titulo.as_str().into(),
            subtitulo: subtitulo.into(),
            color_a,
            color_b,
            tiene_portada: portada.is_some(),
            portada: portada.unwrap_or_default(),
            indice: indice as i32,
        }
    }

    /// Tarjeta redonda de artista: la portada de su primer álbum que tenga una.
    fn tarjeta_artista(&self, indice: usize) -> Album {
        let artista = &self.biblioteca.artistas[indice];
        let (color_a, color_b) = degradado(semilla(&portadas::id_portada(&artista.nombre, "")));
        let portada = artista
            .albumes
            .iter()
            .find_map(|&album| self.portada(album, Tamano::Grande));
        Album {
            titulo: artista.nombre.as_str().into(),
            subtitulo: "Artista".into(),
            color_a,
            color_b,
            tiene_portada: portada.is_some(),
            portada: portada.unwrap_or_default(),
            indice: indice as i32,
        }
    }

    fn acceso(&self, indice: usize) -> AccesoRapido {
        let album = &self.biblioteca.albumes[indice];
        let (color_a, color_b) = degradado(semilla(&id_album(album)));
        let portada = self.portada(indice, Tamano::Pequena);
        AccesoRapido {
            titulo: album.titulo.as_str().into(),
            color_a,
            color_b,
            tiene_portada: portada.is_some(),
            portada: portada.unwrap_or_default(),
            album: indice as i32,
        }
    }

    fn cancion(&self, fila: usize) -> Cancion {
        let pista = &self.biblioteca.pistas[self.indices.canciones[fila]];
        Cancion {
            numero: (fila + 1).to_string().into(),
            titulo: pista.titulo.as_str().into(),
            artista: pista.artista.as_str().into(),
            album: pista.album.as_str().into(),
            duracion: tiempo(pista.duracion).into(),
        }
    }
}

/// Fecha de modificación de un archivo en segundos desde 1970.
fn fecha(ruta: &Path) -> Option<u64> {
    let modificado = std::fs::metadata(ruta).ok()?.modified().ok()?;
    Some(modificado.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

/// Modelo que crea cada fila solo cuando la interfaz la pide. Con `ListView` solo se piden
/// las filas visibles, así que solo se cargan esas portadas (y Slint guarda las imágenes
/// en una caché acotada).
struct ModeloPerezoso<T> {
    filas: usize,
    crear: Box<dyn Fn(usize) -> T>,
    notificar: ModelNotify,
}

impl<T: Clone + 'static> Model for ModeloPerezoso<T> {
    type Data = T;

    fn row_count(&self) -> usize {
        self.filas
    }

    fn row_data(&self, fila: usize) -> Option<T> {
        (fila < self.filas).then(|| (self.crear)(fila))
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notificar
    }
}

fn perezoso<T: Clone + 'static>(filas: usize, crear: impl Fn(usize) -> T + 'static) -> ModelRc<T> {
    ModelRc::new(ModeloPerezoso {
        filas,
        crear: Box::new(crear),
        notificar: ModelNotify::default(),
    })
}

fn modelo<T: Clone + 'static>(filas: Vec<T>) -> ModelRc<T> {
    ModelRc::new(slint::VecModel::from(filas))
}

/// Estado de la aplicación en el hilo de la interfaz.
struct App {
    ventana: slint::Weak<VentanaPrincipal>,
    rutas: Rutas,
    config: Config,
    historial: Historial,
    me_gusta: MeGusta,
    datos: Rc<Datos>,
    estado: EstadoUi,
    /// `None` si no hay salida de audio: la biblioteca se ve igual, pero no suena.
    reproductor: Option<Reproductor>,
    /// Miniatura de 300 px del álbum de la pista actual.
    portada_actual: Option<Image>,
    letra: Option<Letra>,
    linea_actual: Option<usize>,
    /// Cambia con cada letra mostrada, para que el panel vuelva al principio.
    letra_id: i32,
    /// Generación del escaneo en curso: los resultados de escaneos anteriores se descartan.
    escaneo: u64,
    escaneando: bool,
    dialogo_abierto: bool,
}

thread_local! {
    static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
}

/// Ejecuta `f` con la aplicación. Solo en el hilo de la interfaz; si ya se cerró, no hace nada.
fn con_app(f: impl FnOnce(&mut App)) {
    let app = APP.with(|app| app.borrow().clone());
    if let Some(app) = app {
        f(&mut app.borrow_mut());
    }
}

/// Pide al hilo de la interfaz que ejecute `f` con la aplicación (desde cualquier hilo).
/// Devuelve `false` si el bucle de eventos ya terminó.
fn en_la_interfaz(f: impl FnOnce(&mut App) + Send + 'static) -> bool {
    slint::invoke_from_event_loop(move || con_app(f)).is_ok()
}

/// Prepara la aplicación sobre la ventana y conecta sus callbacks. Devuelve una función
/// que guarda las preferencias y suelta el reproductor; hay que llamarla al cerrar.
pub fn iniciar(ventana: &VentanaPrincipal) -> impl FnOnce() {
    let rutas = Rutas::del_sistema();
    let config: Config = leer_json::<Config>(&rutas.config.join(config::ARCHIVO)).saneada();
    let historial: Historial = leer_json(&rutas.config.join(historial::ARCHIVO));
    let me_gusta: MeGusta = leer_json(&rutas.config.join(me_gusta::ARCHIVO));

    let estado = EstadoUi {
        volumen: config.volumen,
        silenciado: config.silenciado,
        aleatorio: config.aleatorio,
        repetir: config.repetir,
        ..EstadoUi::default()
    };

    let reproductor = match Reproductor::nuevo() {
        Ok((reproductor, eventos)) => {
            reproductor.enviar(Comando::Volumen(estado.volumen_efectivo()));
            reproductor.enviar(Comando::Aleatorio(estado.aleatorio));
            reproductor.enviar(Comando::Repetir(estado.repetir));
            puente_de_eventos(eventos);
            Some(reproductor)
        }
        Err(error) => {
            eprintln!("onda: {error}");
            None
        }
    };

    let app = App {
        ventana: ventana.as_weak(),
        datos: Rc::new(Datos::vacios(rutas.cache.clone())),
        rutas,
        config,
        historial,
        me_gusta,
        estado,
        reproductor,
        portada_actual: None,
        letra: None,
        linea_actual: None,
        letra_id: 0,
        escaneo: 0,
        escaneando: false,
        dialogo_abierto: false,
    };
    APP.with(|celda| *celda.borrow_mut() = Some(Rc::new(RefCell::new(app))));

    conectar(ventana);
    con_app(|app| {
        app.mostrar_biblioteca();
        app.mostrar_reproduccion();
        app.iniciar_escaneo();
    });

    || {
        con_app(App::guardar_config);
        // Al soltar la aplicación se suelta el reproductor, que detiene el audio.
        let app = APP.with(|celda| celda.borrow_mut().take());
        drop(app);
    }
}

/// Hilo puente: espera eventos del reproductor y los pasa a la interfaz en lotes. No hay
/// temporizadores: en reposo el hilo queda bloqueado en `recv`. La interfaz vacía el canal
/// en cada lote, así que nunca se acumulan eventos.
fn puente_de_eventos(eventos: Receiver<Evento>) {
    let resultado = thread::Builder::new()
        .name("onda-eventos".into())
        .spawn(move || {
            while let Ok(primero) = eventos.recv() {
                let mut lote = vec![primero];
                lote.extend(eventos.try_iter());
                let entregado = en_la_interfaz(move |app| {
                    for evento in lote {
                        app.evento(evento);
                    }
                });
                if !entregado {
                    break;
                }
            }
        });
    if let Err(error) = resultado {
        eprintln!("onda: no se pudo crear el hilo de eventos: {error}");
    }
}

/// Cada callback de la interfaz cambia el estado en Rust; la UI no guarda estado propio.
fn conectar(ventana: &VentanaPrincipal) {
    ventana.on_alternar_reproduccion(|| con_app(App::alternar_reproduccion));
    ventana.on_anterior(|| con_app(|app| app.enviar(Comando::Anterior)));
    ventana.on_siguiente(|| con_app(|app| app.enviar(Comando::Siguiente)));
    ventana.on_alternar_aleatorio(|| con_app(App::alternar_aleatorio));
    ventana.on_ciclar_repetir(|| con_app(App::ciclar_repetir));
    ventana.on_buscar(|fraccion| con_app(|app| app.buscar(fraccion)));
    ventana.on_cambiar_volumen(|volumen| {
        con_app(|app| {
            app.estado.cambiar_volumen(volumen);
            app.aplicar_volumen();
        })
    });
    ventana.on_alternar_silencio(|| {
        con_app(|app| {
            app.estado.alternar_silencio();
            app.aplicar_volumen();
        })
    });
    ventana.on_chip_elegido(|indice| con_app(|app| app.elegir_chip(indice)));
    ventana.on_elegir_carpeta(|| con_app(App::elegir_carpeta));
    ventana.on_album_elegido(|indice| con_app(|app| app.reproducir_album(indice as usize)));
    ventana.on_artista_elegido(|indice| con_app(|app| app.reproducir_artista(indice as usize)));
    ventana.on_cancion_elegida(|fila| con_app(|app| app.reproducir_canciones(fila as usize)));
    ventana.on_me_gusta_elegido(|| con_app(App::reproducir_me_gusta));
    ventana.on_alternar_me_gusta(|| con_app(App::alternar_me_gusta));
}

impl App {
    fn ventana(&self) -> Option<VentanaPrincipal> {
        self.ventana.upgrade()
    }

    fn enviar(&self, comando: Comando) {
        if let Some(reproductor) = &self.reproductor {
            reproductor.enviar(comando);
        }
    }

    fn carpeta_musica(&self) -> PathBuf {
        self.config
            .carpeta
            .clone()
            .or_else(dirs::audio_dir)
            .or_else(|| dirs::home_dir().map(|casa| casa.join("Música")))
            .unwrap_or_default()
    }

    fn guardar_config(&mut self) {
        self.config.volumen = self.estado.volumen;
        self.config.silenciado = self.estado.silenciado;
        self.config.aleatorio = self.estado.aleatorio;
        self.config.repetir = self.estado.repetir;
        guardar_o_avisar(&self.rutas.config.join(config::ARCHIVO), &self.config);
    }

    // --- Escaneo -------------------------------------------------------------------------

    /// Muestra la caché de la carpeta de música al instante y la escanea en segundo plano.
    fn iniciar_escaneo(&mut self) {
        self.escaneo += 1;
        self.escaneando = true;
        let generacion = self.escaneo;
        let raiz = self.carpeta_musica();
        let cache = self.rutas.cache.clone();
        let resultado = thread::Builder::new()
            .name("onda-biblioteca".into())
            .spawn(move || cargar_biblioteca(generacion, raiz, cache));
        if let Err(error) = resultado {
            eprintln!("onda: no se pudo crear el hilo de la biblioteca: {error}");
            self.escaneando = false;
        }
        self.mostrar_progreso(0.0);
    }

    fn progreso_escaneo(&mut self, generacion: u64, fraccion: f32) {
        if generacion == self.escaneo {
            self.mostrar_progreso(fraccion);
        }
    }

    fn biblioteca_cargada(&mut self, generacion: u64, datos: Datos, terminado: bool) {
        if generacion != self.escaneo {
            return;
        }
        if terminado {
            self.escaneando = false;
        }
        if !self.datos.igual_que(&datos.biblioteca) || self.datos.cache != datos.cache {
            self.datos = Rc::new(datos);
            self.mostrar_biblioteca();
            self.mostrar_reproduccion();
        }
        self.mostrar_progreso(1.0);
    }

    fn escaneo_fallido(&mut self, generacion: u64) {
        if generacion == self.escaneo {
            self.escaneando = false;
            self.mostrar_progreso(1.0);
        }
    }

    #[cfg(not(target_os = "android"))]
    fn elegir_carpeta(&mut self) {
        if self.dialogo_abierto {
            return;
        }
        self.dialogo_abierto = true;
        let inicial = self.carpeta_musica();
        // El diálogo nativo bloquea su hilo; la ventana sigue dibujándose mientras tanto.
        let resultado = thread::Builder::new()
            .name("onda-dialogo".into())
            .spawn(move || {
                let elegida = rfd::FileDialog::new()
                    .set_title("Elegir carpeta")
                    .set_directory(&inicial)
                    .pick_folder();
                en_la_interfaz(move |app| {
                    app.dialogo_abierto = false;
                    if let Some(carpeta) = elegida {
                        app.carpeta_elegida(carpeta);
                    }
                });
            });
        if let Err(error) = resultado {
            eprintln!("onda: no se pudo abrir el diálogo de carpeta: {error}");
            self.dialogo_abierto = false;
        }
    }

    /// En Android la carpeta la decide la tarea 09 (almacenamiento compartido).
    #[cfg(target_os = "android")]
    fn elegir_carpeta(&mut self) {}

    fn carpeta_elegida(&mut self, carpeta: PathBuf) {
        if self.config.carpeta.as_ref() == Some(&carpeta) && !self.escaneando {
            return;
        }
        self.config.carpeta = Some(carpeta);
        self.guardar_config();
        self.datos = Rc::new(Datos::vacios(self.rutas.cache.clone()));
        self.estado.chip = 0;
        self.iniciar_escaneo();
        self.mostrar_biblioteca();
    }

    // --- Reproducción --------------------------------------------------------------------

    /// Carga una cola nueva con esas pistas (índices de la biblioteca) desde `inicio`.
    fn reproducir(&mut self, lista: String, pistas: &[usize], inicio: usize) {
        if pistas.is_empty() || self.reproductor.is_none() {
            return;
        }
        let rutas = pistas
            .iter()
            .map(|&pista| self.datos.biblioteca.pistas[pista].ruta.clone())
            .collect();
        self.enviar(Comando::Cargar(rutas, inicio.min(pistas.len() - 1)));
        self.estado.cola_cargada(lista);
        self.mostrar_reproduccion();
    }

    fn reproducir_album(&mut self, indice: usize) {
        let datos = self.datos.clone();
        if let Some(album) = datos.biblioteca.albumes.get(indice) {
            self.reproducir(album.titulo.clone(), &album.pistas, 0);
        }
    }

    fn reproducir_artista(&mut self, indice: usize) {
        let datos = self.datos.clone();
        if let Some(artista) = datos.biblioteca.artistas.get(indice) {
            self.reproducir(artista.nombre.clone(), &artista.pistas, 0);
        }
    }

    /// Doble clic en la vista Canciones: la lista visible entera es la cola.
    fn reproducir_canciones(&mut self, fila: usize) {
        let datos = self.datos.clone();
        if fila < datos.indices.canciones.len() {
            self.reproducir("Canciones".into(), &datos.indices.canciones, fila);
        }
    }

    fn reproducir_me_gusta(&mut self) {
        let pistas: Vec<usize> = self
            .me_gusta
            .pistas()
            .iter()
            .filter_map(|ruta| self.datos.indices.por_ruta.get(ruta).copied())
            .collect();
        self.reproducir("Me gusta".into(), &pistas, 0);
    }

    fn alternar_reproduccion(&mut self) {
        if self.reproductor.is_some() && self.estado.alternar_reproduccion() {
            self.enviar(Comando::Alternar);
            self.mostrar_reproduccion();
        }
    }

    fn alternar_aleatorio(&mut self) {
        let activo = self.estado.alternar_aleatorio();
        self.enviar(Comando::Aleatorio(activo));
        self.guardar_config();
        self.mostrar_reproduccion();
    }

    fn ciclar_repetir(&mut self) {
        let modo = self.estado.ciclar_repetir();
        self.enviar(Comando::Repetir(modo));
        self.guardar_config();
        self.mostrar_reproduccion();
    }

    fn buscar(&mut self, fraccion: f32) {
        if let Some(posicion) = self.estado.buscar(fraccion) {
            self.enviar(Comando::Buscar(posicion));
            self.actualizar_linea();
            self.mostrar_reproduccion();
        }
    }

    fn aplicar_volumen(&mut self) {
        self.enviar(Comando::Volumen(self.estado.volumen_efectivo()));
        self.mostrar_reproduccion();
    }

    fn alternar_me_gusta(&mut self) {
        let Some(ruta) = self.estado.pista.as_ref().map(|pista| pista.ruta.clone()) else {
            return;
        };
        let marcada = self.me_gusta.alternar(&ruta);
        self.estado.marcar_me_gusta(&ruta, marcada);
        guardar_o_avisar(&self.rutas.config.join(me_gusta::ARCHIVO), &self.me_gusta);
        self.mostrar_reproduccion();
    }

    fn evento(&mut self, evento: Evento) {
        match evento {
            Evento::PistaCambiada { ruta, duracion, .. } => self.pista_cambiada(ruta, duracion),
            Evento::Posicion(posicion) => {
                self.estado.actualizar_posicion(posicion);
                self.actualizar_linea();
                self.mostrar_reproduccion();
            }
            Evento::Fin => {
                self.estado.fin();
                self.actualizar_linea();
                self.mostrar_reproduccion();
            }
            Evento::Error { ruta, mensaje } => {
                eprintln!("onda: {}: {mensaje}", ruta.display());
            }
        }
    }

    fn pista_cambiada(&mut self, ruta: PathBuf, duracion: Option<Duration>) {
        let datos = self.datos.clone();
        let indice = datos.indices.por_ruta.get(&ruta).copied();
        let pista = indice.map(|indice| &datos.biblioteca.pistas[indice]);
        let album = indice.map(|indice| datos.indices.album_de_pista[indice]);

        let (cancion, artista) = match pista {
            Some(pista) => (pista.titulo.clone(), pista.artista.clone()),
            None => (
                ruta.file_stem()
                    .map(|nombre| nombre.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                biblioteca::ARTISTA_DESCONOCIDO.to_owned(),
            ),
        };
        let id = album.map(|album| id_album(&datos.biblioteca.albumes[album]));
        if let Some(id) = &id
            && self.historial.registrar(id)
        {
            guardar_o_avisar(&self.rutas.config.join(historial::ARCHIVO), &self.historial);
        }

        self.portada_actual = album.and_then(|album| datos.portada(album, Tamano::Grande));
        self.estado.pista_cambiada(PistaActual {
            me_gusta: self.me_gusta.contiene(&ruta),
            duracion: duracion
                .or(pista.map(|pista| pista.duracion))
                .unwrap_or_default(),
            semilla: id.as_deref().map(semilla).unwrap_or_default(),
            ruta: ruta.clone(),
            cancion,
            artista,
        });
        self.cargar_letra(ruta);
        self.mostrar_cancion_actual();
        self.mostrar_reproduccion();
    }

    // --- Letra ---------------------------------------------------------------------------

    /// Lee la letra en otro hilo (abre archivos) y la muestra al llegar, si la pista sigue
    /// siendo la misma.
    fn cargar_letra(&mut self, ruta: PathBuf) {
        self.letra = None;
        self.linea_actual = None;
        self.mostrar_letra();
        let resultado = thread::Builder::new()
            .name("onda-letra".into())
            .spawn(move || {
                let letra = letras::cargar(&ruta);
                en_la_interfaz(move |app| app.letra_cargada(&ruta, letra));
            });
        if let Err(error) = resultado {
            eprintln!("onda: no se pudo crear el hilo de la letra: {error}");
        }
    }

    fn letra_cargada(&mut self, ruta: &Path, letra: Option<Letra>) {
        let actual = self.estado.pista.as_ref().map(|pista| pista.ruta.as_path());
        if actual != Some(ruta) {
            return;
        }
        self.letra = letra;
        self.linea_actual = None;
        self.actualizar_linea();
        self.mostrar_letra();
    }

    /// Recalcula la línea que suena; solo toca la ventana si cambió.
    fn actualizar_linea(&mut self) {
        let linea = self
            .letra
            .as_ref()
            .and_then(|letra| letra.linea_en(self.estado.posicion));
        if linea != self.linea_actual {
            self.linea_actual = linea;
            if let Some(ventana) = self.ventana() {
                ventana.set_letra_actual(linea.map_or(-1, |linea| linea as i32));
            }
        }
    }

    // --- Ventana -------------------------------------------------------------------------

    fn elegir_chip(&mut self, indice: i32) {
        self.estado.elegir_chip(indice);
        if indice == 0 {
            // Los accesos rápidos se ordenan por historial al volver al inicio, no mientras
            // se usa, para que las tarjetas no cambien de sitio bajo el puntero.
            self.mostrar_accesos();
        }
        self.mostrar_reproduccion();
    }

    fn mostrar_progreso(&self, fraccion: f32) {
        if let Some(ventana) = self.ventana() {
            ventana.set_escaneando(self.escaneando);
            ventana.set_progreso_escaneo(fraccion);
            ventana
                .set_biblioteca_vacia(!self.escaneando && self.datos.biblioteca.pistas.is_empty());
        }
    }

    fn mostrar_accesos(&self) {
        let Some(ventana) = self.ventana() else {
            return;
        };
        let datos = &self.datos;
        let accesos = vistas::accesos(&datos.biblioteca, self.historial.albumes(), &datos.agregado);
        ventana.set_accesos(modelo(
            accesos.into_iter().map(|a| datos.acceso(a)).collect(),
        ));
    }

    /// Reconstruye los modelos de todas las vistas a partir de `self.datos`.
    fn mostrar_biblioteca(&self) {
        let Some(ventana) = self.ventana() else {
            return;
        };
        let datos = self.datos.clone();
        self.mostrar_accesos();
        let recientes = vistas::recientes(&datos.agregado, vistas::RECIENTES);
        ventana.set_recientes(modelo(
            recientes
                .into_iter()
                .map(|a| datos.tarjeta_album(a))
                .collect(),
        ));

        let d = datos.clone();
        ventana.set_albumes(perezoso(datos.biblioteca.albumes.len(), move |i| {
            d.tarjeta_album(i)
        }));
        let d = datos.clone();
        ventana.set_artistas(perezoso(datos.biblioteca.artistas.len(), move |i| {
            d.tarjeta_artista(i)
        }));
        let d = datos.clone();
        ventana.set_canciones(perezoso(datos.indices.canciones.len(), move |i| {
            d.cancion(i)
        }));
        self.mostrar_cancion_actual();
        self.mostrar_progreso(if self.escaneando { 0.0 } else { 1.0 });
    }

    fn mostrar_cancion_actual(&self) {
        let Some(ventana) = self.ventana() else {
            return;
        };
        let fila = self
            .estado
            .pista
            .as_ref()
            .and_then(|pista| self.datos.indices.por_ruta.get(&pista.ruta))
            .and_then(|indice| {
                self.datos
                    .indices
                    .canciones
                    .iter()
                    .position(|pista| pista == indice)
            });
        ventana.set_cancion_actual(fila.map_or(-1, |fila| fila as i32));
    }

    fn mostrar_letra(&mut self) {
        let Some(ventana) = self.ventana() else {
            return;
        };
        let lineas: Vec<SharedString> = match &self.letra {
            Some(Letra::Sincronizada(lineas)) => lineas
                .iter()
                .map(|linea| linea.texto.as_str().into())
                .collect(),
            Some(Letra::Plana(lineas)) => {
                lineas.iter().map(|linea| linea.as_str().into()).collect()
            }
            None => Vec::new(),
        };
        self.letra_id = self.letra_id.wrapping_add(1);
        ventana.set_letra(modelo(lineas));
        ventana.set_letra_id(self.letra_id);
        ventana.set_letra_actual(self.linea_actual.map_or(-1, |linea| linea as i32));
    }

    fn mostrar_reproduccion(&self) {
        if let Some(ventana) = self.ventana() {
            ventana.set_actual(self.estado.reproduciendo_ui(self.portada_actual.clone()));
            ventana.set_chip_activo(self.estado.chip);
            ventana.set_titulo(self.estado.titulo_ventana().into());
        }
    }
}

/// Hilo de la biblioteca: muestra la caché, escanea y envía el resultado.
fn cargar_biblioteca(generacion: u64, raiz: PathBuf, cache: PathBuf) {
    let previa = biblioteca::cargar_cache(&raiz, &cache);
    if !previa.pistas.is_empty() {
        let datos = Datos::nuevos(previa, cache.clone());
        if !en_la_interfaz(move |app| app.biblioteca_cargada(generacion, datos, false)) {
            return;
        }
    }

    let escaneo = match biblioteca::escanear_en_hilo(raiz, cache.clone()) {
        Ok(escaneo) => escaneo,
        Err(error) => {
            eprintln!("onda: no se pudo crear el hilo de escaneo: {error}");
            en_la_interfaz(move |app| app.escaneo_fallido(generacion));
            return;
        }
    };

    // El canal se cierra cuando el escaneo termina.
    let mut ultimo: Option<Instant> = None;
    for avance in escaneo.progreso.iter() {
        let completo = avance.procesados == avance.total;
        if completo || ultimo.is_none_or(|ultimo| ultimo.elapsed() >= PERIODO_PROGRESO) {
            ultimo = Some(Instant::now());
            let fraccion = if avance.total == 0 {
                1.0
            } else {
                avance.procesados as f32 / avance.total as f32
            };
            if !en_la_interfaz(move |app| app.progreso_escaneo(generacion, fraccion)) {
                return;
            }
        }
    }

    match escaneo.esperar() {
        Ok(biblioteca) => {
            for error in &biblioteca.errores {
                eprintln!("onda: {}: {}", error.ruta.display(), error.mensaje);
            }
            let datos = Datos::nuevos(biblioteca, cache);
            en_la_interfaz(move |app| app.biblioteca_cargada(generacion, datos, true));
        }
        Err(_) => {
            eprintln!("onda: el escaneo de la biblioteca falló");
            en_la_interfaz(move |app| app.escaneo_fallido(generacion));
        }
    }
}
