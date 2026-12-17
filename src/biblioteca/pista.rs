//! Pista de la biblioteca y valores por defecto cuando faltan etiquetas (lógica pura).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Artista que se muestra cuando el archivo no tiene etiqueta de artista.
pub const ARTISTA_DESCONOCIDO: &str = "Artista desconocido";

/// Álbum que se muestra cuando el archivo no tiene etiqueta de álbum.
pub const ALBUM_DESCONOCIDO: &str = "Álbum desconocido";

/// Una canción de la biblioteca, con los valores por defecto ya aplicados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pista {
    pub ruta: PathBuf,
    pub titulo: String,
    pub artista: String,
    pub album: String,
    /// Artista del álbum según la etiqueta; `None` si el archivo no lo trae.
    pub artista_album: Option<String>,
    pub numero: Option<u32>,
    pub disco: Option<u32>,
    pub anio: Option<u32>,
    pub genero: Option<String>,
    pub duracion: Duration,
    /// Hay portada de su álbum guardada en la caché.
    pub tiene_portada: bool,
}

/// Etiquetas tal como vienen del archivo, sin valores por defecto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Etiquetas {
    pub titulo: Option<String>,
    pub artista: Option<String>,
    pub album: Option<String>,
    pub artista_album: Option<String>,
    pub numero: Option<u32>,
    pub disco: Option<u32>,
    pub anio: Option<u32>,
    pub genero: Option<String>,
    pub duracion: Duration,
}

impl Pista {
    /// Construye la pista aplicando los valores por defecto: sin título, el nombre del
    /// archivo (sin extensión); sin artista ni álbum, los textos "desconocido".
    /// Los textos vacíos o con solo espacios cuentan como ausentes, igual que los números 0.
    pub fn desde_etiquetas(ruta: PathBuf, etiquetas: Etiquetas) -> Self {
        let titulo = limpiar(etiquetas.titulo).unwrap_or_else(|| nombre_de_archivo(&ruta));
        Self {
            titulo,
            artista: limpiar(etiquetas.artista).unwrap_or_else(|| ARTISTA_DESCONOCIDO.to_owned()),
            album: limpiar(etiquetas.album).unwrap_or_else(|| ALBUM_DESCONOCIDO.to_owned()),
            artista_album: limpiar(etiquetas.artista_album),
            numero: etiquetas.numero.filter(|&n| n > 0),
            disco: etiquetas.disco.filter(|&n| n > 0),
            anio: etiquetas.anio.filter(|&n| n > 0),
            genero: limpiar(etiquetas.genero),
            duracion: etiquetas.duracion,
            tiene_portada: false,
            ruta,
        }
    }

    /// Artista con el que se agrupa el álbum: el artista del álbum si existe, si no el de la pista.
    pub fn artista_del_album(&self) -> &str {
        self.artista_album.as_deref().unwrap_or(&self.artista)
    }
}

fn limpiar(texto: Option<String>) -> Option<String> {
    let texto = texto?;
    let recortado = texto.trim();
    if recortado.is_empty() {
        None
    } else if recortado.len() == texto.len() {
        Some(texto)
    } else {
        Some(recortado.to_owned())
    }
}

fn nombre_de_archivo(ruta: &Path) -> String {
    ruta.file_stem()
        .or_else(|| ruta.file_name())
        .map(|nombre| nombre.to_string_lossy().into_owned())
        .unwrap_or_else(|| ruta.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_etiquetas_usa_valores_por_defecto() {
        let pista = Pista::desde_etiquetas(
            PathBuf::from("musica/01 Mi canción.flac"),
            Etiquetas::default(),
        );
        assert_eq!(pista.titulo, "01 Mi canción");
        assert_eq!(pista.artista, ARTISTA_DESCONOCIDO);
        assert_eq!(pista.album, ALBUM_DESCONOCIDO);
        assert_eq!(pista.artista_album, None);
        assert_eq!(pista.numero, None);
        assert_eq!(pista.disco, None);
        assert_eq!(pista.anio, None);
        assert_eq!(pista.genero, None);
        assert!(!pista.tiene_portada);
        assert_eq!(pista.artista_del_album(), ARTISTA_DESCONOCIDO);
    }

    #[test]
    fn textos_vacios_y_ceros_cuentan_como_ausentes() {
        let etiquetas = Etiquetas {
            titulo: Some("   ".into()),
            artista: Some(String::new()),
            album: Some(" \t".into()),
            artista_album: Some(" ".into()),
            numero: Some(0),
            disco: Some(0),
            anio: Some(0),
            genero: Some(String::new()),
            duracion: Duration::from_secs(3),
        };
        let pista = Pista::desde_etiquetas(PathBuf::from("a/b/tema.mp3"), etiquetas);
        assert_eq!(pista.titulo, "tema");
        assert_eq!(pista.artista, ARTISTA_DESCONOCIDO);
        assert_eq!(pista.album, ALBUM_DESCONOCIDO);
        assert_eq!(pista.artista_album, None);
        assert_eq!((pista.numero, pista.disco, pista.anio), (None, None, None));
        assert_eq!(pista.genero, None);
        assert_eq!(pista.duracion, Duration::from_secs(3));
    }

    #[test]
    fn conserva_etiquetas_y_recorta_espacios() {
        let etiquetas = Etiquetas {
            titulo: Some(" Brisa ".into()),
            artista: Some("Lago Norte".into()),
            album: Some("Mareas".into()),
            artista_album: Some("Varios".into()),
            numero: Some(4),
            disco: Some(2),
            anio: Some(2019),
            genero: Some("Indie".into()),
            duracion: Duration::from_secs(201),
        };
        let pista = Pista::desde_etiquetas(PathBuf::from("x.ogg"), etiquetas);
        assert_eq!(pista.titulo, "Brisa");
        assert_eq!(pista.artista, "Lago Norte");
        assert_eq!(pista.album, "Mareas");
        assert_eq!(pista.artista_del_album(), "Varios");
        assert_eq!(
            (pista.numero, pista.disco, pista.anio),
            (Some(4), Some(2), Some(2019))
        );
        assert_eq!(pista.genero.as_deref(), Some("Indie"));
    }
}
