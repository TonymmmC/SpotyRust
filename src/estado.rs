//! Estado de la interfaz. La UI solo emite callbacks; este módulo decide qué cambia
//! y produce el `Reproduciendo` que se muestra. Todavía no hay audio.

use slint::Color;

use crate::{ModoRepetir, Reproduciendo};

/// Datos de la canción que se muestra en la barra y el panel derecho.
#[derive(Clone, Debug)]
pub struct Pista {
    pub lista: String,
    pub cancion: String,
    pub artista: String,
    pub color_a: Color,
    pub color_b: Color,
    pub me_gusta: bool,
    pub letra: String,
    /// Duración en segundos.
    pub duracion: u32,
}

/// Estado completo de los controles de la interfaz.
#[derive(Clone, Debug)]
pub struct EstadoUi {
    pub pista: Pista,
    pub reproduciendo: bool,
    pub aleatorio: bool,
    pub repetir: ModoRepetir,
    /// Posición en segundos, siempre entre 0 y la duración.
    pub posicion: u32,
    /// Volumen elegido entre 0 y 1; se conserva al silenciar.
    pub volumen: f32,
    pub silenciado: bool,
    /// Índice del chip activo del inicio.
    pub chip: i32,
}

/// Volumen al quitar el silencio si el elegido era 0.
const VOLUMEN_AL_REACTIVAR: f32 = 0.5;

impl EstadoUi {
    pub fn alternar_reproduccion(&mut self) {
        self.reproduciendo = !self.reproduciendo;
    }

    pub fn alternar_aleatorio(&mut self) {
        self.aleatorio = !self.aleatorio;
    }

    /// Apagado → lista → canción → apagado.
    pub fn ciclar_repetir(&mut self) {
        self.repetir = match self.repetir {
            ModoRepetir::Apagado => ModoRepetir::Lista,
            ModoRepetir::Lista => ModoRepetir::Cancion,
            ModoRepetir::Cancion => ModoRepetir::Apagado,
        };
    }

    /// Mueve la posición a una fracción (0 a 1) de la duración.
    pub fn buscar(&mut self, fraccion: f32) {
        let fraccion = fraccion.clamp(0.0, 1.0);
        self.posicion = (fraccion * self.pista.duracion as f32).round() as u32;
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

    /// Volumen que se oye: 0 si está silenciado.
    pub fn volumen_efectivo(&self) -> f32 {
        if self.silenciado { 0.0 } else { self.volumen }
    }

    /// Lo que muestra la interfaz.
    pub fn reproduciendo_ui(&self) -> Reproduciendo {
        let p = &self.pista;
        let progreso = if p.duracion == 0 {
            0.0
        } else {
            self.posicion as f32 / p.duracion as f32
        };
        Reproduciendo {
            lista: p.lista.as_str().into(),
            cancion: p.cancion.as_str().into(),
            artista: p.artista.as_str().into(),
            color_a: p.color_a,
            color_b: p.color_b,
            me_gusta: p.me_gusta,
            letra: p.letra.as_str().into(),
            posicion: tiempo(self.posicion).into(),
            restante: format!("-{}", tiempo(p.duracion.saturating_sub(self.posicion))).into(),
            progreso,
            volumen: self.volumen_efectivo(),
            silenciado: self.volumen_efectivo() == 0.0,
            reproduciendo: self.reproduciendo,
            aleatorio: self.aleatorio,
            repetir: self.repetir,
        }
    }
}

/// Segundos como `m:ss`.
pub fn tiempo(segundos: u32) -> String {
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estado() -> EstadoUi {
        EstadoUi {
            pista: Pista {
                lista: String::new(),
                cancion: String::new(),
                artista: String::new(),
                color_a: Color::default(),
                color_b: Color::default(),
                me_gusta: false,
                letra: String::new(),
                duracion: 183,
            },
            reproduciendo: false,
            aleatorio: false,
            repetir: ModoRepetir::Apagado,
            posicion: 45,
            volumen: 0.7,
            silenciado: false,
            chip: 0,
        }
    }

    #[test]
    fn formato_de_tiempo() {
        assert_eq!(tiempo(0), "0:00");
        assert_eq!(tiempo(45), "0:45");
        assert_eq!(tiempo(138), "2:18");
        assert_eq!(tiempo(3600), "60:00");
    }

    #[test]
    fn tiempos_en_la_interfaz() {
        let ui = estado().reproduciendo_ui();
        assert_eq!(ui.posicion, "0:45");
        assert_eq!(ui.restante, "-2:18");
    }

    #[test]
    fn repetir_cicla_en_orden() {
        let mut e = estado();
        e.ciclar_repetir();
        assert_eq!(e.repetir, ModoRepetir::Lista);
        e.ciclar_repetir();
        assert_eq!(e.repetir, ModoRepetir::Cancion);
        e.ciclar_repetir();
        assert_eq!(e.repetir, ModoRepetir::Apagado);
    }

    #[test]
    fn buscar_se_limita_a_la_duracion() {
        let mut e = estado();
        e.buscar(0.5);
        assert_eq!(e.posicion, 92);
        e.buscar(2.0);
        assert_eq!(e.posicion, 183);
        assert_eq!(e.reproduciendo_ui().restante, "-0:00");
        e.buscar(-1.0);
        assert_eq!(e.posicion, 0);
    }

    #[test]
    fn silencio_conserva_el_volumen() {
        let mut e = estado();
        e.alternar_silencio();
        assert_eq!(e.volumen_efectivo(), 0.0);
        assert!(e.reproduciendo_ui().silenciado);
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
        assert!(e.reproduciendo_ui().silenciado);
        e.alternar_silencio();
        assert_eq!(e.volumen_efectivo(), VOLUMEN_AL_REACTIVAR);
    }
}
