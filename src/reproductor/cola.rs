//! Cola de reproducción: orden de las pistas, aleatorio y repetir.
//!
//! Lógica pura, sin audio ni hilos, para poder probarla con tests unitarios.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// Tiempo transcurrido a partir del cual "anterior" reinicia la pista en vez de retroceder.
pub const UMBRAL_REINICIO: Duration = Duration::from_secs(3);

/// Modo de repetición de la cola.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModoRepetir {
    /// Al terminar la última pista, la reproducción se detiene.
    #[default]
    Apagado,
    /// Al terminar la última pista, vuelve a la primera.
    Lista,
    /// Al terminar una pista, se repite la misma.
    Cancion,
}

/// Resultado de pedir la pista anterior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anterior {
    /// Volver al inicio de la pista actual.
    Reiniciar,
    /// Pasar a la pista con este índice (posición en la lista original).
    Pista(usize),
}

/// Cola de pistas con su orden de reproducción.
///
/// Los índices que devuelve son siempre posiciones en la lista original de pistas,
/// tanto con aleatorio activado como desactivado.
#[derive(Debug, Clone)]
pub struct Cola {
    /// Pistas en el orden original en que se cargaron.
    pistas: Vec<PathBuf>,
    /// Orden de reproducción: índices sobre `pistas`.
    orden: Vec<usize>,
    /// Posición actual dentro de `orden`.
    posicion: usize,
    aleatorio: bool,
    repetir: ModoRepetir,
    /// Estado del generador pseudoaleatorio usado para mezclar.
    semilla: u64,
}

impl Cola {
    /// Crea una cola con las pistas dadas, empezando en `indice` (se ajusta al rango válido).
    pub fn nueva(pistas: Vec<PathBuf>, indice: usize) -> Self {
        Self::con_semilla(pistas, indice, semilla_del_reloj())
    }

    /// Igual que [`Cola::nueva`], pero con una semilla fija para el modo aleatorio.
    /// Útil en tests para obtener mezclas reproducibles.
    pub fn con_semilla(pistas: Vec<PathBuf>, indice: usize, semilla: u64) -> Self {
        let orden: Vec<usize> = (0..pistas.len()).collect();
        let posicion = indice.min(pistas.len().saturating_sub(1));
        Self {
            pistas,
            orden,
            posicion,
            aleatorio: false,
            repetir: ModoRepetir::Apagado,
            semilla,
        }
    }

    /// Número de pistas en la cola.
    pub fn len(&self) -> usize {
        self.pistas.len()
    }

    /// `true` si la cola no tiene pistas.
    pub fn is_empty(&self) -> bool {
        self.pistas.is_empty()
    }

    /// Pistas en el orden original.
    pub fn pistas(&self) -> &[PathBuf] {
        &self.pistas
    }

    /// Índice (en la lista original) de la pista actual, o `None` si la cola está vacía.
    pub fn indice_actual(&self) -> Option<usize> {
        self.orden.get(self.posicion).copied()
    }

    /// Ruta de la pista actual, o `None` si la cola está vacía.
    pub fn actual(&self) -> Option<&Path> {
        self.indice_actual().map(|i| self.pistas[i].as_path())
    }

    /// Orden de reproducción actual, como índices sobre la lista original.
    pub fn orden(&self) -> &[usize] {
        &self.orden
    }

    /// `true` si el modo aleatorio está activado.
    pub fn aleatorio(&self) -> bool {
        self.aleatorio
    }

    /// Modo de repetición actual.
    pub fn repetir(&self) -> ModoRepetir {
        self.repetir
    }

    /// Cambia el modo de repetición.
    pub fn establecer_repetir(&mut self, modo: ModoRepetir) {
        self.repetir = modo;
    }

    /// Activa o desactiva el modo aleatorio.
    ///
    /// Al activarlo, la pista actual queda primera y el resto se mezcla. Al desactivarlo,
    /// se vuelve al orden original y la pista actual se conserva.
    pub fn establecer_aleatorio(&mut self, activo: bool) {
        if activo == self.aleatorio {
            return;
        }
        self.aleatorio = activo;
        let actual = self.indice_actual();
        if activo {
            let mut resto: Vec<usize> = (0..self.pistas.len())
                .filter(|&i| Some(i) != actual)
                .collect();
            self.mezclar(&mut resto);
            self.orden = actual.into_iter().chain(resto).collect();
            self.posicion = 0;
        } else {
            self.orden = (0..self.pistas.len()).collect();
            self.posicion = actual.unwrap_or(0);
        }
    }

    /// Avance pedido por el usuario. Con repetir `Cancion` también avanza, como `Lista`.
    ///
    /// Devuelve el índice de la nueva pista, o `None` si se llegó al final de la cola
    /// con repetir `Apagado` (la pista actual no cambia).
    pub fn siguiente(&mut self) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        if self.posicion + 1 < self.orden.len() {
            self.posicion += 1;
        } else if self.repetir == ModoRepetir::Apagado {
            return None;
        } else {
            self.posicion = 0;
        }
        self.indice_actual()
    }

    /// Avance automático al terminar la pista actual.
    ///
    /// Con repetir `Cancion` devuelve la misma pista; si no, se comporta como
    /// [`Cola::siguiente`].
    pub fn al_terminar(&mut self) -> Option<usize> {
        if self.repetir == ModoRepetir::Cancion {
            return self.indice_actual();
        }
        self.siguiente()
    }

    /// Retroceso pedido por el usuario, sabiendo cuánto lleva sonando la pista actual.
    ///
    /// Si van más de 3 s, o si es la primera pista con repetir `Apagado`, se reinicia la
    /// pista actual. Si no, se pasa a la anterior (con repetir activado, desde la primera
    /// se salta a la última).
    pub fn anterior(&mut self, transcurrido: Duration) -> Anterior {
        if self.is_empty() || transcurrido > UMBRAL_REINICIO {
            return Anterior::Reiniciar;
        }
        if self.posicion > 0 {
            self.posicion -= 1;
        } else if self.repetir == ModoRepetir::Apagado {
            return Anterior::Reiniciar;
        } else {
            self.posicion = self.orden.len() - 1;
        }
        match self.indice_actual() {
            Some(indice) => Anterior::Pista(indice),
            None => Anterior::Reiniciar,
        }
    }

    /// Vuelve al principio del orden de reproducción (tras terminar la cola).
    pub fn rebobinar(&mut self) {
        self.posicion = 0;
    }

    /// Mezcla Fisher-Yates con un generador SplitMix64: suficiente para barajar una cola
    /// y evita depender de un crate de números aleatorios.
    fn mezclar(&mut self, valores: &mut [usize]) {
        for i in (1..valores.len()).rev() {
            let j = (self.siguiente_aleatorio() % (i as u64 + 1)) as usize;
            valores.swap(i, j);
        }
    }

    fn siguiente_aleatorio(&mut self) -> u64 {
        self.semilla = self.semilla.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.semilla;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Semilla a partir del reloj del sistema; no hace falta calidad criptográfica.
fn semilla_del_reloj() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rutas(n: usize) -> Vec<PathBuf> {
        (0..n)
            .map(|i| PathBuf::from(format!("pista{i}.mp3")))
            .collect()
    }

    fn cola(n: usize, indice: usize) -> Cola {
        Cola::con_semilla(rutas(n), indice, 42)
    }

    #[test]
    fn cola_vacia_no_tiene_actual_ni_siguiente() {
        let mut c = cola(0, 0);
        assert!(c.is_empty());
        assert_eq!(c.indice_actual(), None);
        assert_eq!(c.actual(), None);
        assert_eq!(c.siguiente(), None);
        assert_eq!(c.al_terminar(), None);
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Reiniciar);
        c.establecer_aleatorio(true);
        assert_eq!(c.indice_actual(), None);
    }

    #[test]
    fn indice_inicial_se_ajusta_al_rango() {
        let c = cola(3, 10);
        assert_eq!(c.indice_actual(), Some(2));
        assert_eq!(c.actual(), Some(Path::new("pista2.mp3")));
    }

    #[test]
    fn siguiente_en_orden_y_se_detiene_al_final_sin_repetir() {
        let mut c = cola(3, 0);
        assert_eq!(c.siguiente(), Some(1));
        assert_eq!(c.siguiente(), Some(2));
        assert_eq!(c.siguiente(), None);
        // Al final, la pista actual no cambia.
        assert_eq!(c.indice_actual(), Some(2));
        assert_eq!(c.al_terminar(), None);
    }

    #[test]
    fn repetir_lista_vuelve_al_principio() {
        let mut c = cola(3, 2);
        c.establecer_repetir(ModoRepetir::Lista);
        assert_eq!(c.al_terminar(), Some(0));
        assert_eq!(c.siguiente(), Some(1));
    }

    #[test]
    fn repetir_cancion_repite_al_terminar_pero_siguiente_avanza() {
        let mut c = cola(3, 2);
        c.establecer_repetir(ModoRepetir::Cancion);
        assert_eq!(c.al_terminar(), Some(2));
        assert_eq!(c.al_terminar(), Some(2));
        // El usuario pide siguiente: avanza y da la vuelta como con Lista.
        assert_eq!(c.siguiente(), Some(0));
    }

    #[test]
    fn anterior_reinicia_si_van_mas_de_tres_segundos() {
        let mut c = cola(3, 1);
        assert_eq!(c.anterior(Duration::from_millis(3001)), Anterior::Reiniciar);
        assert_eq!(c.indice_actual(), Some(1));
    }

    #[test]
    fn anterior_retrocede_con_tres_segundos_o_menos() {
        let mut c = cola(3, 2);
        assert_eq!(c.anterior(Duration::from_secs(3)), Anterior::Pista(1));
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Pista(0));
    }

    #[test]
    fn anterior_en_la_primera_pista() {
        let mut c = cola(3, 0);
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Reiniciar);
        assert_eq!(c.indice_actual(), Some(0));

        c.establecer_repetir(ModoRepetir::Lista);
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Pista(2));
    }

    #[test]
    fn aleatorio_mantiene_la_actual_y_mezcla_el_resto() {
        let mut c = cola(20, 7);
        c.establecer_aleatorio(true);
        assert!(c.aleatorio());
        assert_eq!(c.indice_actual(), Some(7));
        assert_eq!(c.orden()[0], 7);

        // Es una permutación de todas las pistas.
        let mut ordenado = c.orden().to_vec();
        ordenado.sort_unstable();
        assert_eq!(ordenado, (0..20).collect::<Vec<_>>());

        // Con 20 pistas y semilla fija, el resto no queda en el orden original.
        let resto_original: Vec<usize> = (0..20).filter(|&i| i != 7).collect();
        assert_ne!(&c.orden()[1..], resto_original.as_slice());
    }

    #[test]
    fn aleatorio_recorre_todas_las_pistas_una_vez() {
        let mut c = cola(10, 4);
        c.establecer_aleatorio(true);
        let mut vistas = vec![c.indice_actual().unwrap()];
        while let Some(i) = c.siguiente() {
            vistas.push(i);
        }
        vistas.sort_unstable();
        assert_eq!(vistas, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn misma_semilla_misma_mezcla() {
        let mut a = cola(15, 0);
        let mut b = cola(15, 0);
        a.establecer_aleatorio(true);
        b.establecer_aleatorio(true);
        assert_eq!(a.orden(), b.orden());
    }

    #[test]
    fn activar_aleatorio_dos_veces_no_vuelve_a_mezclar() {
        let mut c = cola(10, 0);
        c.establecer_aleatorio(true);
        c.siguiente();
        let orden = c.orden().to_vec();
        let actual = c.indice_actual();
        c.establecer_aleatorio(true);
        assert_eq!(c.orden(), orden.as_slice());
        assert_eq!(c.indice_actual(), actual);
    }

    #[test]
    fn desactivar_aleatorio_vuelve_al_orden_original() {
        let mut c = cola(10, 0);
        c.establecer_aleatorio(true);
        c.siguiente();
        c.siguiente();
        let actual = c.indice_actual().unwrap();

        c.establecer_aleatorio(false);
        assert!(!c.aleatorio());
        assert_eq!(c.orden(), (0..10).collect::<Vec<_>>().as_slice());
        // Conserva la pista actual y sigue desde ella en orden original (con Lista,
        // para que la comprobación valga aunque la actual sea la última).
        assert_eq!(c.indice_actual(), Some(actual));
        c.establecer_repetir(ModoRepetir::Lista);
        assert_eq!(c.siguiente(), Some((actual + 1) % 10));
    }

    #[test]
    fn ciclos_de_aleatorio_restauran_el_orden_original() {
        let original: Vec<usize> = (0..12).collect();
        let mut c = cola(12, 5);
        for vuelta in 0..5 {
            c.establecer_aleatorio(true);
            let actual = c.indice_actual().unwrap();
            assert_eq!(c.orden()[0], actual, "vuelta {vuelta}");
            let mut ordenado = c.orden().to_vec();
            ordenado.sort_unstable();
            assert_eq!(ordenado, original, "vuelta {vuelta}");

            // Avanza algo dentro del orden mezclado antes de desactivar.
            for _ in 0..vuelta {
                c.siguiente();
            }
            let actual = c.indice_actual().unwrap();
            c.establecer_aleatorio(false);
            assert_eq!(c.orden(), original.as_slice(), "vuelta {vuelta}");
            assert_eq!(c.indice_actual(), Some(actual), "vuelta {vuelta}");
        }
    }

    #[test]
    fn una_pista_sin_repetir() {
        let mut c = cola(1, 0);
        assert_eq!(c.siguiente(), None);
        assert_eq!(c.al_terminar(), None);
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Reiniciar);
        assert_eq!(c.anterior(Duration::from_secs(10)), Anterior::Reiniciar);
        assert_eq!(c.indice_actual(), Some(0));
    }

    #[test]
    fn una_pista_con_repetir_lista() {
        let mut c = cola(1, 0);
        c.establecer_repetir(ModoRepetir::Lista);
        assert_eq!(c.siguiente(), Some(0));
        assert_eq!(c.al_terminar(), Some(0));
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Pista(0));
        assert_eq!(c.anterior(Duration::from_secs(10)), Anterior::Reiniciar);
    }

    #[test]
    fn una_pista_con_repetir_cancion() {
        let mut c = cola(1, 0);
        c.establecer_repetir(ModoRepetir::Cancion);
        assert_eq!(c.al_terminar(), Some(0));
        assert_eq!(c.siguiente(), Some(0));
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Pista(0));
        assert_eq!(c.anterior(Duration::from_secs(10)), Anterior::Reiniciar);
    }

    #[test]
    fn una_pista_con_aleatorio() {
        let mut c = cola(1, 0);
        c.establecer_aleatorio(true);
        assert_eq!(c.orden(), &[0]);
        assert_eq!(c.siguiente(), None);
        c.establecer_aleatorio(false);
        assert_eq!(c.orden(), &[0]);
        assert_eq!(c.indice_actual(), Some(0));
    }

    #[test]
    fn aleatorio_con_repetir_lista_da_la_vuelta_al_orden_mezclado() {
        let mut c = cola(5, 2);
        c.establecer_aleatorio(true);
        c.establecer_repetir(ModoRepetir::Lista);
        for _ in 0..4 {
            c.siguiente();
        }
        // Tras la última del orden mezclado vuelve a la primera, que es la pista inicial.
        assert_eq!(c.siguiente(), Some(2));
    }

    #[test]
    fn anterior_en_aleatorio_sigue_el_orden_mezclado() {
        let mut c = cola(8, 3);
        c.establecer_aleatorio(true);
        let segunda = c.siguiente().unwrap();
        c.siguiente();
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Pista(segunda));
        assert_eq!(c.anterior(Duration::ZERO), Anterior::Pista(3));
    }

    #[test]
    fn rebobinar_vuelve_al_principio_del_orden() {
        let mut c = cola(4, 3);
        c.rebobinar();
        assert_eq!(c.indice_actual(), Some(0));
    }
}
