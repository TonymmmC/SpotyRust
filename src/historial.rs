//! Historial de álbumes reproducidos (`historial.json`), el más reciente primero.
//! Alimenta los accesos rápidos del inicio. Lógica pura; la lectura y escritura del
//! archivo están en [`crate::config`].

use serde::{Deserialize, Serialize};

/// Nombre del archivo del historial.
pub const ARCHIVO: &str = "historial.json";

/// Álbumes que se recuerdan como máximo.
const MAXIMO: usize = 50;

/// Identificadores de álbum (ver [`crate::vistas::id_album`]), el más reciente primero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Historial {
    albumes: Vec<String>,
}

impl Historial {
    /// Anota que se reprodujo el álbum. Devuelve `false` si ya era el más reciente y no
    /// hay nada que guardar.
    pub fn registrar(&mut self, id: &str) -> bool {
        if self.albumes.first().is_some_and(|primero| primero == id) {
            return false;
        }
        self.albumes.retain(|anotado| anotado != id);
        self.albumes.insert(0, id.to_owned());
        self.albumes.truncate(MAXIMO);
        true
    }

    /// Álbumes del más reciente al más antiguo.
    pub fn albumes(&self) -> &[String] {
        &self.albumes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_ultimo_reproducido_va_primero_sin_repetidos() {
        let mut historial = Historial::default();
        assert!(historial.registrar("a"));
        assert!(historial.registrar("b"));
        assert!(historial.registrar("a"));
        assert!(!historial.registrar("a"));
        assert_eq!(historial.albumes(), ["a", "b"]);
    }

    #[test]
    fn recuerda_como_maximo_cincuenta() {
        let mut historial = Historial::default();
        for i in 0..60 {
            historial.registrar(&i.to_string());
        }
        assert_eq!(historial.albumes().len(), MAXIMO);
        assert_eq!(historial.albumes()[0], "59");
        assert_eq!(historial.albumes()[MAXIMO - 1], "10");
    }
}
