//! Pistas marcadas con "Me gusta" (`me_gusta.json`), en el orden en que se marcaron.
//! Lógica pura; la lectura y escritura del archivo están en [`crate::config`].

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Nombre del archivo de "Me gusta".
pub const ARCHIVO: &str = "me_gusta.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeGusta {
    pistas: Vec<PathBuf>,
}

impl MeGusta {
    pub fn contiene(&self, ruta: &Path) -> bool {
        self.pistas.iter().any(|marcada| marcada == ruta)
    }

    /// Marca la pista si no lo estaba y la desmarca si lo estaba. Devuelve el estado nuevo.
    pub fn alternar(&mut self, ruta: &Path) -> bool {
        if self.contiene(ruta) {
            self.pistas.retain(|marcada| marcada != ruta);
            false
        } else {
            self.pistas.push(ruta.to_path_buf());
            true
        }
    }

    /// Pistas en el orden en que se marcaron.
    pub fn pistas(&self) -> &[PathBuf] {
        &self.pistas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternar_marca_y_desmarca_en_orden() {
        let mut me_gusta = MeGusta::default();
        let (a, b) = (Path::new("/m/a.mp3"), Path::new("/m/b.mp3"));
        assert!(me_gusta.alternar(b));
        assert!(me_gusta.alternar(a));
        assert!(me_gusta.contiene(a));
        assert_eq!(me_gusta.pistas(), [b, a]);
        assert!(!me_gusta.alternar(b));
        assert!(!me_gusta.contiene(b));
        assert_eq!(me_gusta.pistas(), [a]);
    }

    #[test]
    fn json_compatible() {
        let me_gusta: MeGusta = serde_json::from_str(r#"{"pistas": ["/m/a.mp3"]}"#).unwrap();
        assert!(me_gusta.contiene(Path::new("/m/a.mp3")));
        assert_eq!(
            serde_json::from_str::<MeGusta>("{}").unwrap(),
            MeGusta::default()
        );
    }
}
