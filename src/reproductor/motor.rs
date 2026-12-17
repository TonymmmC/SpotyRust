//! Hilo de audio: atiende los comandos y controla la salida con rodio.
//!
//! Cada pista se reproduce en un `Player` propio. Tras la pista se añade una fuente
//! vacía que avisa al hilo cuando la pista termina; la generación del aviso permite
//! descartar avisos de pistas que ya se reemplazaron.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use rodio::source::EmptyCallback;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};

use super::{Anterior, Cola, Comando, Evento, Mensaje};

/// Intervalo mínimo entre dos eventos `Posicion` (4 por segundo como máximo).
const PERIODO_POSICION: Duration = Duration::from_millis(250);

/// Abre la salida de audio, avisa por `listo` si lo consiguió y atiende mensajes
/// hasta recibir `Salir`.
pub(super) fn ejecutar(
    recibir: Receiver<Mensaje>,
    interno: Sender<Mensaje>,
    eventos: Sender<Evento>,
    listo: SyncSender<Result<(), String>>,
) {
    let mut salida = match DeviceSinkBuilder::open_default_sink() {
        Ok(salida) => salida,
        Err(error) => {
            let _ = listo.send(Err(error.to_string()));
            return;
        }
    };
    salida.log_on_drop(false);
    let _ = listo.send(Ok(()));

    let mut motor = Motor::nuevo(salida, interno, eventos);
    loop {
        let mensaje = if motor.espera_posicion() {
            match recibir.recv_timeout(motor.tiempo_hasta_posicion()) {
                Ok(mensaje) => Some(mensaje),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            // Sin nada sonando no hay posición que emitir: se bloquea hasta el próximo mensaje.
            match recibir.recv() {
                Ok(mensaje) => Some(mensaje),
                Err(_) => break,
            }
        };

        match mensaje {
            Some(Mensaje::Salir) => break,
            Some(Mensaje::Comando(comando)) => motor.atender(comando),
            // Los avisos de pistas ya reemplazadas se descartan.
            Some(Mensaje::Terminada(generacion)) if generacion == motor.generacion => {
                motor.pista_terminada();
            }
            Some(Mensaje::Terminada(_)) | None => {}
        }
        motor.emitir_posicion();
    }
}

struct Motor {
    salida: MixerDeviceSink,
    /// `Player` de la pista actual; `None` si no hay nada cargado.
    player: Option<Player>,
    cola: Cola,
    volumen: f32,
    /// Lo que pidió el usuario: se respeta al cambiar de pista.
    pausado: bool,
    /// Se incrementa con cada pista cargada.
    generacion: u64,
    interno: Sender<Mensaje>,
    eventos: Sender<Evento>,
    /// Última emisión de `Posicion`, conservada entre pistas.
    ultima_posicion: Option<Instant>,
    /// Hay que emitir la posición aunque esté en pausa (tras `Buscar`).
    posicion_pendiente: bool,
}

impl Motor {
    fn nuevo(salida: MixerDeviceSink, interno: Sender<Mensaje>, eventos: Sender<Evento>) -> Self {
        Self {
            salida,
            player: None,
            cola: Cola::nueva(Vec::new(), 0),
            volumen: 1.0,
            pausado: false,
            generacion: 0,
            interno,
            eventos,
            ultima_posicion: None,
            posicion_pendiente: false,
        }
    }

    fn sonando(&self) -> bool {
        self.player.is_some() && !self.pausado
    }

    fn espera_posicion(&self) -> bool {
        self.player.is_some() && (!self.pausado || self.posicion_pendiente)
    }

    fn tiempo_hasta_posicion(&self) -> Duration {
        self.ultima_posicion
            .map(|ultima| PERIODO_POSICION.saturating_sub(ultima.elapsed()))
            .unwrap_or(Duration::ZERO)
    }

    fn emitir(&self, evento: Evento) {
        let _ = self.eventos.send(evento);
    }

    /// Emite `Posicion` si toca y no se superan 4 eventos por segundo.
    fn emitir_posicion(&mut self) {
        if !self.espera_posicion() || !self.tiempo_hasta_posicion().is_zero() {
            return;
        }
        if let Some(player) = &self.player {
            self.emitir(Evento::Posicion(player.get_pos()));
            self.ultima_posicion = Some(Instant::now());
            self.posicion_pendiente = false;
        }
    }

    fn atender(&mut self, comando: Comando) {
        match comando {
            Comando::Cargar(pistas, indice) => {
                let (aleatorio, repetir) = (self.cola.aleatorio(), self.cola.repetir());
                self.cola = Cola::nueva(pistas, indice);
                self.cola.establecer_repetir(repetir);
                self.cola.establecer_aleatorio(aleatorio);
                self.pausado = false;
                self.player = None;
                self.reproducir_actual();
            }
            Comando::Reproducir => self.reanudar(),
            Comando::Pausar => self.pausar(),
            Comando::Alternar => {
                if self.sonando() {
                    self.pausar();
                } else {
                    self.reanudar();
                }
            }
            Comando::Siguiente => {
                if self.cola.siguiente().is_some() {
                    self.reproducir_actual();
                } else if self.player.is_some() {
                    self.terminar_cola();
                }
            }
            Comando::Anterior => {
                let transcurrido = self.player.as_ref().map_or(Duration::ZERO, Player::get_pos);
                match self.cola.anterior(transcurrido) {
                    Anterior::Reiniciar => self.reiniciar_pista(),
                    Anterior::Pista(_) => self.reproducir_actual(),
                }
            }
            Comando::Buscar(posicion) => {
                if let Some(player) = &self.player {
                    // Si la pista no admite saltos se queda donde está; la posición
                    // emitida a continuación lo refleja.
                    let _ = player.try_seek(posicion);
                    self.posicion_pendiente = true;
                }
            }
            Comando::Volumen(volumen) => {
                self.volumen = if volumen.is_finite() {
                    volumen.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if let Some(player) = &self.player {
                    player.set_volume(self.volumen);
                }
            }
            Comando::Aleatorio(activo) => self.cola.establecer_aleatorio(activo),
            Comando::Repetir(modo) => self.cola.establecer_repetir(modo),
        }
    }

    fn reanudar(&mut self) {
        self.pausado = false;
        match &self.player {
            Some(player) => player.play(),
            None => self.reproducir_actual(),
        }
    }

    fn pausar(&mut self) {
        self.pausado = true;
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    fn reiniciar_pista(&mut self) {
        if let Some(player) = &self.player
            && player.try_seek(Duration::ZERO).is_err()
        {
            // Sin salto posible, se vuelve a abrir la pista desde el principio.
            self.reproducir_actual();
        }
        self.posicion_pendiente = self.player.is_some();
    }

    fn pista_terminada(&mut self) {
        if self.cola.al_terminar().is_some() {
            self.reproducir_actual();
        } else {
            self.terminar_cola();
        }
    }

    /// Fin de la cola: detiene la salida y deja la cola al principio para `Reproducir`.
    fn terminar_cola(&mut self) {
        self.player = None;
        self.pausado = false;
        self.cola.rebobinar();
        self.emitir(Evento::Fin);
    }

    /// Reproduce la pista actual de la cola. Si no se puede abrir, emite `Error` y
    /// prueba con la siguiente, como mucho una vez por pista de la cola.
    fn reproducir_actual(&mut self) {
        let mut intentos = 0;
        while let Some(indice) = self.cola.indice_actual() {
            let ruta = self.cola.pistas()[indice].clone();
            match abrir(&ruta) {
                Ok(decodificador) => {
                    self.poner(decodificador, indice, ruta);
                    return;
                }
                Err(mensaje) => {
                    self.emitir(Evento::Error { ruta, mensaje });
                    intentos += 1;
                    if intentos >= self.cola.len() || self.cola.siguiente().is_none() {
                        break;
                    }
                }
            }
        }
        if self.cola.is_empty() {
            self.player = None;
        } else {
            self.terminar_cola();
        }
    }

    /// Crea un `Player` nuevo para la pista; el anterior se detiene al soltarlo.
    fn poner(&mut self, decodificador: Decoder<BufReader<File>>, indice: usize, ruta: PathBuf) {
        self.generacion += 1;
        let generacion = self.generacion;
        let duracion = decodificador.total_duration();

        let player = Player::connect_new(self.salida.mixer());
        player.set_volume(self.volumen);
        if self.pausado {
            player.pause();
        }
        player.append(decodificador);
        let aviso = self.interno.clone();
        player.append(EmptyCallback::new(Box::new(move || {
            let _ = aviso.send(Mensaje::Terminada(generacion));
        })));

        // `ultima_posicion` no se reinicia: el límite de 4 por segundo vale también
        // al cambiar de pista seguido.
        self.player = Some(player);
        self.emitir(Evento::PistaCambiada {
            indice,
            ruta,
            duracion,
        });
    }
}

/// Abre el archivo y prepara su decodificador.
fn abrir(ruta: &Path) -> Result<Decoder<BufReader<File>>, String> {
    let archivo = File::open(ruta).map_err(|e| format!("no se pudo abrir el archivo: {e}"))?;
    let tamano = archivo.metadata().map(|m| m.len()).ok();

    let mut constructor = Decoder::builder()
        .with_data(BufReader::new(archivo))
        .with_seekable(true);
    if let Some(tamano) = tamano {
        constructor = constructor.with_byte_len(tamano);
    }
    // La extensión orienta al decodificador cuando la cabecera es ambigua.
    if let Some(extension) = ruta.extension().and_then(|e| e.to_str()) {
        constructor = constructor.with_hint(&extension.to_ascii_lowercase());
    }
    constructor
        .build()
        .map_err(|e| format!("no se pudo decodificar: {e}"))
}
