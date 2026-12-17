//! Motor de reproducción: cola de pistas y reproductor de audio en un hilo propio.
//!
//! La interfaz envía [`Comando`]s al [`Reproductor`] y recibe [`Evento`]s por un canal.
//! La lógica de la cola está en [`cola`] y no depende del audio.

pub mod cola;
mod motor;

use std::fmt;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

pub use cola::{Anterior, Cola, ModoRepetir};

/// Órdenes que acepta el reproductor.
#[derive(Debug, Clone, PartialEq)]
pub enum Comando {
    /// Sustituye la cola por estas pistas y empieza a reproducir la del índice dado.
    /// Se conservan los modos aleatorio y repetir vigentes.
    Cargar(Vec<PathBuf>, usize),
    /// Reanuda la reproducción. Tras el fin de la cola, empieza de nuevo desde el principio.
    Reproducir,
    /// Pausa la reproducción.
    Pausar,
    /// Alterna entre reproducir y pausar.
    Alternar,
    /// Pasa a la pista siguiente.
    Siguiente,
    /// Reinicia la pista si van más de 3 s; si no, pasa a la anterior.
    Anterior,
    /// Salta a esa posición de la pista actual.
    Buscar(Duration),
    /// Volumen entre 0.0 y 1.0 (se recorta a ese rango).
    Volumen(f32),
    /// Activa o desactiva el orden aleatorio.
    Aleatorio(bool),
    /// Cambia el modo de repetición.
    Repetir(ModoRepetir),
}

/// Avisos que emite el reproductor.
#[derive(Debug, Clone, PartialEq)]
pub enum Evento {
    /// Empezó a sonar otra pista (o la misma, al repetir).
    PistaCambiada {
        /// Posición de la pista en la lista recibida en [`Comando::Cargar`].
        indice: usize,
        ruta: PathBuf,
        /// Duración total, si el decodificador la conoce.
        duracion: Option<Duration>,
    },
    /// Posición de la pista actual. Se emite como máximo 4 veces por segundo.
    Posicion(Duration),
    /// Se terminó la cola (sin repetir). La reproducción queda detenida.
    Fin,
    /// No se pudo abrir o decodificar una pista; el reproductor pasa a la siguiente.
    Error { ruta: PathBuf, mensaje: String },
}

/// Error al crear el reproductor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorReproductor {
    /// No hay dispositivo de salida de audio o no se pudo abrir.
    SinDispositivo(String),
    /// No se pudo crear el hilo del reproductor.
    Hilo(String),
}

impl fmt::Display for ErrorReproductor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SinDispositivo(detalle) => {
                write!(f, "no se pudo abrir la salida de audio: {detalle}")
            }
            Self::Hilo(detalle) => write!(f, "no se pudo crear el hilo de audio: {detalle}"),
        }
    }
}

impl std::error::Error for ErrorReproductor {}

/// Mensajes internos del hilo de audio.
enum Mensaje {
    Comando(Comando),
    /// La pista cargada en esa generación terminó de sonar.
    Terminada(u64),
    Salir,
}

/// Reproductor de audio que corre en su propio hilo.
///
/// Al soltarlo, la reproducción se detiene y el hilo termina.
pub struct Reproductor {
    enviar: Sender<Mensaje>,
    hilo: Option<JoinHandle<()>>,
}

impl Reproductor {
    /// Abre el dispositivo de audio por defecto y arranca el hilo del reproductor.
    ///
    /// Devuelve el reproductor y el canal por el que llegan sus eventos. Si no hay
    /// dispositivo de audio, devuelve [`ErrorReproductor::SinDispositivo`] sin entrar en pánico.
    pub fn nuevo() -> Result<(Self, Receiver<Evento>), ErrorReproductor> {
        let (enviar, recibir) = mpsc::channel();
        let (eventos_tx, eventos_rx) = mpsc::channel();
        let (listo_tx, listo_rx) = mpsc::sync_channel(1);
        let enviar_interno = enviar.clone();

        // El flujo de audio no es `Send` en todas las plataformas: se abre dentro del hilo.
        let hilo = std::thread::Builder::new()
            .name("onda-audio".into())
            .spawn(move || motor::ejecutar(recibir, enviar_interno, eventos_tx, listo_tx))
            .map_err(|e| ErrorReproductor::Hilo(e.to_string()))?;

        match listo_rx.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    enviar,
                    hilo: Some(hilo),
                },
                eventos_rx,
            )),
            Ok(Err(detalle)) => {
                let _ = hilo.join();
                Err(ErrorReproductor::SinDispositivo(detalle))
            }
            Err(_) => {
                let _ = hilo.join();
                Err(ErrorReproductor::SinDispositivo(
                    "el hilo de audio terminó al iniciar".into(),
                ))
            }
        }
    }

    /// Envía un comando al reproductor. Si el hilo ya terminó, se descarta.
    pub fn enviar(&self, comando: Comando) {
        let _ = self.enviar.send(Mensaje::Comando(comando));
    }
}

impl Drop for Reproductor {
    fn drop(&mut self) {
        let _ = self.enviar.send(Mensaje::Salir);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}
