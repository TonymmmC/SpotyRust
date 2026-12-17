//! Caché `biblioteca.json`: la pista ya leída de cada archivo, con su tamaño y fecha de
//! modificación. Un archivo se vuelve a leer solo si alguno de los dos cambió.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::pista::Pista;

/// Nombre del archivo de caché dentro de la carpeta de caché.
pub const ARCHIVO: &str = "biblioteca.json";

/// Versión del formato. Una caché de otra versión se descarta entera.
const VERSION: u32 = 1;

/// Tamaño y fecha de modificación de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Huella {
    pub tamano: u64,
    /// Segundos y nanosegundos desde 1970; `None` si el sistema no da la fecha.
    pub modificado: Option<(u64, u32)>,
}

impl Huella {
    pub fn de(metadatos: &fs::Metadata) -> Self {
        let modificado = metadatos
            .modified()
            .ok()
            .and_then(|fecha| fecha.duration_since(UNIX_EPOCH).ok())
            .map(|desde| (desde.as_secs(), desde.subsec_nanos()));
        Self {
            tamano: metadatos.len(),
            modificado,
        }
    }

    /// La entrada guardada sigue valiendo para el archivo actual. Sin fecha no se puede
    /// saber, así que se vuelve a leer.
    pub fn vigente(&self, actual: &Self) -> bool {
        self.modificado.is_some() && self == actual
    }
}

/// Una pista de la caché con la huella del archivo del que salió.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entrada {
    pub huella: Huella,
    pub pista: Pista,
}

#[derive(Deserialize)]
struct Cabecera {
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct Archivo<E> {
    version: u32,
    entradas: E,
}

/// Lee la caché. Si no existe, o es de otra versión, devuelve una vacía.
pub(crate) fn cargar(ruta: &Path) -> Result<HashMap<PathBuf, Entrada>, String> {
    let texto = match fs::read_to_string(ruta) {
        Ok(texto) => texto,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(format!("no se pudo leer la caché: {error}")),
    };
    let ilegible = |error: serde_json::Error| format!("caché ilegible, se reconstruye: {error}");
    // Primero solo la versión: el resto puede tener otro formato.
    let cabecera: Cabecera = serde_json::from_str(&texto).map_err(ilegible)?;
    if cabecera.version != VERSION {
        return Ok(HashMap::new());
    }
    let leido: Archivo<Vec<Entrada>> = serde_json::from_str(&texto).map_err(ilegible)?;
    Ok(leido
        .entradas
        .into_iter()
        .map(|entrada| (entrada.pista.ruta.clone(), entrada))
        .collect())
}

/// Guarda la caché en un archivo temporal y lo renombra. Las rutas que no son UTF-8 no se
/// pueden escribir en JSON: esas pistas quedan fuera y se leen de nuevo en el próximo escaneo.
pub(crate) fn guardar(ruta: &Path, entradas: &[Entrada]) -> Result<(), String> {
    let validas: Vec<&Entrada> = entradas
        .iter()
        .filter(|entrada| entrada.pista.ruta.to_str().is_some())
        .collect();
    if let Some(carpeta) = ruta.parent() {
        fs::create_dir_all(carpeta)
            .map_err(|error| format!("no se pudo crear la carpeta de caché: {error}"))?;
    }
    let temporal = ruta.with_extension("json.tmp");
    let resultado = (|| -> Result<(), String> {
        let mut escritor =
            BufWriter::new(File::create(&temporal).map_err(|error| error.to_string())?);
        let contenido = Archivo {
            version: VERSION,
            entradas: validas,
        };
        serde_json::to_writer(&mut escritor, &contenido).map_err(|error| error.to_string())?;
        escritor.flush().map_err(|error| error.to_string())?;
        drop(escritor);
        fs::rename(&temporal, ruta).map_err(|error| error.to_string())
    })();
    resultado.map_err(|error| {
        let _ = fs::remove_file(&temporal);
        format!("no se pudo guardar la caché: {error}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biblioteca::pista::Etiquetas;

    fn huella(tamano: u64, modificado: Option<(u64, u32)>) -> Huella {
        Huella { tamano, modificado }
    }

    #[test]
    fn vigente_solo_con_mismo_tamano_y_fecha() {
        let guardada = huella(100, Some((1_700_000_000, 5)));
        assert!(guardada.vigente(&huella(100, Some((1_700_000_000, 5)))));
        assert!(!guardada.vigente(&huella(101, Some((1_700_000_000, 5)))));
        assert!(!guardada.vigente(&huella(100, Some((1_700_000_001, 5)))));
        assert!(!guardada.vigente(&huella(100, Some((1_700_000_000, 6)))));
        assert!(!huella(100, None).vigente(&huella(100, None)));
    }

    #[test]
    fn guarda_y_carga_la_misma_caché() {
        let carpeta = std::env::temp_dir().join(format!("onda-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&carpeta);
        let ruta = carpeta.join(ARCHIVO);
        assert!(cargar(&ruta).unwrap().is_empty());

        let entrada = Entrada {
            huella: huella(42, Some((10, 20))),
            pista: Pista::desde_etiquetas(PathBuf::from("musica/a.mp3"), Etiquetas::default()),
        };
        guardar(&ruta, std::slice::from_ref(&entrada)).unwrap();
        let cargada = cargar(&ruta).unwrap();
        assert_eq!(cargada.len(), 1);
        assert_eq!(cargada[Path::new("musica/a.mp3")], entrada);

        fs::write(&ruta, "{ no es json").unwrap();
        assert!(cargar(&ruta).is_err());
        fs::write(&ruta, r#"{"version":999,"entradas":[{"otro":"formato"}]}"#).unwrap();
        assert!(cargar(&ruta).unwrap().is_empty());
        let _ = fs::remove_dir_all(&carpeta);
    }
}
