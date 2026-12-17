//! Estado de la interfaz. La UI solo emite callbacks; este módulo decide qué cambia y
//! produce el `Reproduciendo` que se muestra. Lógica pura: el audio lo hace `reproductor`.

use std::path::PathBuf;
use std::time::Duration;

use slint::Image;

use crate::reproductor::ModoRepetir;
use crate::vistas::{degradado, tiempo};
use crate::{ModoRepetir as ModoRepetirUi, Reproduciendo};

/// Pista que suena (o está en pausa), con lo que muestran la barra y el panel derecho.
#[derive(Clone, Debug, PartialEq)]
pub struct PistaActual {
    pub ruta: PathBuf,
    pub cancion: String,
    pub artista: String,
    /// Semilla del degradado que sustituye a la portada si no hay imagen.
    pub semilla: u64,
    pub me_gusta: bool,
    pub duracion: Duration,
}

/// Estado completo de los controles de la interfaz.
#[derive(Clone, Debug)]
pub struct EstadoUi {
    /// Nombre de lo que se está reproduciendo: álbum, artista, "Canciones" o "Me gusta".
    pub lista: String,
    pub pista: Option<PistaActual>,
    pub reproduciendo: bool,
    pub aleatorio: bool,
    pub repetir: ModoRepetir,
    /// Posición en la pista actual, siempre entre 0 y su duración.
    pub posicion: Duration,
    /// Volumen elegido entre 0 y 1; se conserva al silenciar.
    pub volumen: f32,
    pub silenciado: bool,
    /// Índice del chip activo del centro: Todo, Canciones, Álbumes, Artistas.
    pub chip: i32,
}

/// Volumen al quitar el silencio si el elegido era 0.
const VOLUMEN_AL_REACTIVAR: f32 = 0.5;

impl Default for EstadoUi {
    fn default() -> Self {
        Self {
            lista: String::new(),
            pista: None,
            reproduciendo: false,
            aleatorio: false,
            repetir: ModoRepetir::Apagado,
            posicion: Duration::ZERO,
            volumen: 0.7,
            silenciado: false,
            chip: 0,
        }
    }
}

impl EstadoUi {
    /// Alterna reproducir y pausar. Sin pista cargada no hace nada y devuelve `false`.
    pub fn alternar_reproduccion(&mut self) -> bool {
        if self.pista.is_none() {
            return false;
        }
        self.reproduciendo = !self.reproduciendo;
        true
    }

    /// Se cargó una cola nueva: el reproductor empieza a sonar.
    pub fn cola_cargada(&mut self, lista: String) {
        self.lista = lista;
        self.reproduciendo = true;
    }

    /// Empezó otra pista; se mantiene si estaba en pausa o sonando.
    pub fn pista_cambiada(&mut self, pista: PistaActual) {
        self.pista = Some(pista);
        self.posicion = Duration::ZERO;
    }

    /// Se terminó la cola: queda la última pista en reposo, al principio.
    pub fn fin(&mut self) {
        self.reproduciendo = false;
        self.posicion = Duration::ZERO;
    }

    /// Posición informada por el reproductor.
    pub fn actualizar_posicion(&mut self, posicion: Duration) {
        self.posicion = match &self.pista {
            Some(pista) if !pista.duracion.is_zero() => posicion.min(pista.duracion),
            _ => posicion,
        };
    }

    pub fn alternar_aleatorio(&mut self) -> bool {
        self.aleatorio = !self.aleatorio;
        self.aleatorio
    }

    /// Apagado → lista → canción → apagado.
    pub fn ciclar_repetir(&mut self) -> ModoRepetir {
        self.repetir = match self.repetir {
            ModoRepetir::Apagado => ModoRepetir::Lista,
            ModoRepetir::Lista => ModoRepetir::Cancion,
            ModoRepetir::Cancion => ModoRepetir::Apagado,
        };
        self.repetir
    }

    /// Mueve la posición a una fracción (0 a 1) de la duración y devuelve dónde buscar.
    /// Sin pista o sin duración conocida no hay nada que buscar.
    pub fn buscar(&mut self, fraccion: f32) -> Option<Duration> {
        let duracion = self.pista.as_ref()?.duracion;
        if duracion.is_zero() {
            return None;
        }
        self.posicion = duracion.mul_f32(fraccion.clamp(0.0, 1.0));
        Some(self.posicion)
    }

    /// Fija el volumen (0 a 1). Moverlo quita el silencio.
    pub fn cambiar_volumen(&mut self, volumen: f32) {
        self.volumen = volumen.clamp(0.0, 1.0);
        self.silenciado = false;
    }

    /// Silencia, o recupera el volumen anterior.
    pub fn alternar_silencio(&mut self) {
        if self.volumen_efectivo() > 0.0 {
            self.silenciado = true;
        } else {
            self.silenciado = false;
            if self.volumen == 0.0 {
                self.volumen = VOLUMEN_AL_REACTIVAR;
            }
        }
    }

    pub fn elegir_chip(&mut self, indice: i32) {
        self.chip = indice;
    }

    /// Cambia "Me gusta" de la pista actual si es la de `ruta`.
    pub fn marcar_me_gusta(&mut self, ruta: &std::path::Path, me_gusta: bool) {
        if let Some(pista) = self.pista.as_mut().filter(|pista| pista.ruta == ruta) {
            pista.me_gusta = me_gusta;
        }
    }

    /// Volumen que se oye: 0 si está silenciado.
    pub fn volumen_efectivo(&self) -> f32 {
        if self.silenciado { 0.0 } else { self.volumen }
    }

    /// Título de la ventana: "Canción · Artista" mientras suena; "Onda" en reposo.
    pub fn titulo_ventana(&self) -> String {
        match &self.pista {
            Some(pista) if self.reproduciendo => format!("{} · {}", pista.cancion, pista.artista),
            _ => "Onda".to_owned(),
        }
    }

    /// Lo que muestra la interfaz. `portada` es la miniatura de la pista actual, si hay.
    pub fn reproduciendo_ui(&self, portada: Option<Image>) -> Reproduciendo {
        let (cancion, artista, semilla, me_gusta, duracion) = match &self.pista {
            Some(p) => (
                p.cancion.as_str(),
                p.artista.as_str(),
                p.semilla,
                p.me_gusta,
                p.duracion,
            ),
            None => ("", "", 0, false, Duration::ZERO),
        };
        let progreso = if duracion.is_zero() {
            0.0
        } else {
            (self.posicion.as_secs_f64() / duracion.as_secs_f64()) as f32
        };
        let (color_a, color_b) = degradado(semilla);
        let restante = duracion.saturating_sub(self.posicion);
        Reproduciendo {
            hay_pista: self.pista.is_some(),
            lista: self.lista.as_str().into(),
            cancion: cancion.into(),
            artista: artista.into(),
            color_a,
            color_b,
            tiene_portada: portada.is_some(),
            portada: portada.unwrap_or_default(),
            me_gusta,
            posicion: tiempo(self.posicion).into(),
            // Con la duración redondeada hacia arriba, posición + restante suman la duración.
            restante: format!("-{}", tiempo(restante + Duration::from_millis(999))).into(),
            progreso,
            volumen: self.volumen_efectivo(),
            silenciado: self.volumen_efectivo() == 0.0,
            reproduciendo: self.reproduciendo,
            aleatorio: self.aleatorio,
            repetir: match self.repetir {
                ModoRepetir::Apagado => ModoRepetirUi::Apagado,
                ModoRepetir::Lista => ModoRepetirUi::Lista,
                ModoRepetir::Cancion => ModoRepetirUi::Cancion,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pista() -> PistaActual {
        PistaActual {
            ruta: PathBuf::from("/m/faro.flac"),
            cancion: "Faro".into(),
            artista: "Bruma".into(),
            semilla: 7,
            me_gusta: false,
            duracion: Duration::from_secs(183),
        }
    }

    fn estado() -> EstadoUi {
        let mut e = EstadoUi {
            volumen: 0.7,
            ..EstadoUi::default()
        };
        e.cola_cargada("Mareas".into());
        e.pista_cambiada(pista());
        e.actualizar_posicion(Duration::from_millis(45_200));
        e
    }

    #[test]
    fn tiempos_en_la_interfaz() {
        let ui = estado().reproduciendo_ui(None);
        assert_eq!(ui.posicion, "0:45");
        assert_eq!(ui.restante, "-2:18");
        assert!(ui.hay_pista && !ui.tiene_portada);
    }

    #[test]
    fn sin_pista_no_reproduce_ni_busca() {
        let mut e = EstadoUi::default();
        assert!(!e.alternar_reproduccion());
        assert!(!e.reproduciendo);
        assert_eq!(e.buscar(0.5), None);
        assert_eq!(e.titulo_ventana(), "Onda");
        let ui = e.reproduciendo_ui(None);
        assert!(!ui.hay_pista);
        assert_eq!(ui.posicion, "0:00");
    }

    #[test]
    fn titulo_de_la_ventana_solo_mientras_suena() {
        let mut e = estado();
        assert_eq!(e.titulo_ventana(), "Faro · Bruma");
        assert!(e.alternar_reproduccion());
        assert_eq!(e.titulo_ventana(), "Onda");
        e.alternar_reproduccion();
        e.fin();
        assert_eq!(e.titulo_ventana(), "Onda");
        assert_eq!(e.posicion, Duration::ZERO);
    }

    #[test]
    fn cambiar_de_pista_conserva_la_pausa() {
        let mut e = estado();
        e.alternar_reproduccion();
        e.pista_cambiada(pista());
        assert!(!e.reproduciendo);
        assert_eq!(e.posicion, Duration::ZERO);
        e.cola_cargada("Canciones".into());
        assert!(e.reproduciendo);
    }

    #[test]
    fn repetir_cicla_en_orden() {
        let mut e = estado();
        assert_eq!(e.ciclar_repetir(), ModoRepetir::Lista);
        assert_eq!(e.ciclar_repetir(), ModoRepetir::Cancion);
        assert_eq!(e.ciclar_repetir(), ModoRepetir::Apagado);
    }

    #[test]
    fn buscar_se_limita_a_la_duracion() {
        let mut e = estado();
        assert_eq!(e.buscar(0.5), Some(Duration::from_millis(91_500)));
        assert_eq!(e.buscar(2.0), Some(Duration::from_secs(183)));
        assert_eq!(e.reproduciendo_ui(None).restante, "-0:00");
        assert_eq!(e.buscar(-1.0), Some(Duration::ZERO));
        e.actualizar_posicion(Duration::from_secs(500));
        assert_eq!(e.posicion, Duration::from_secs(183));
    }

    #[test]
    fn me_gusta_solo_de_la_pista_actual() {
        let mut e = estado();
        e.marcar_me_gusta(std::path::Path::new("/otra.mp3"), true);
        assert!(!e.reproduciendo_ui(None).me_gusta);
        e.marcar_me_gusta(std::path::Path::new("/m/faro.flac"), true);
        assert!(e.reproduciendo_ui(None).me_gusta);
    }

    #[test]
    fn silencio_conserva_el_volumen() {
        let mut e = estado();
        e.alternar_silencio();
        assert_eq!(e.volumen_efectivo(), 0.0);
        assert!(e.reproduciendo_ui(None).silenciado);
        e.alternar_silencio();
        assert_eq!(e.volumen_efectivo(), 0.7);
    }

    #[test]
    fn mover_el_volumen_quita_el_silencio() {
        let mut e = estado();
        e.alternar_silencio();
        e.cambiar_volumen(0.3);
        assert!(!e.silenciado);
        assert_eq!(e.volumen_efectivo(), 0.3);
    }

    #[test]
    fn quitar_silencio_con_volumen_cero_lo_recupera() {
        let mut e = estado();
        e.cambiar_volumen(0.0);
        assert!(e.reproduciendo_ui(None).silenciado);
        e.alternar_silencio();
        assert_eq!(e.volumen_efectivo(), VOLUMEN_AL_REACTIVAR);
    }
}
