//! Biblioteca local: escaneo de carpetas, etiquetas, portadas y caché incremental.
//!
//! - [`escanear`] recorre una carpeta y devuelve la [`Biblioteca`] completa.
//! - [`escanear_en_hilo`] hace lo mismo en un hilo propio e informa el [`Progreso`] por canal.
//!
//! Las rutas de la música y de la caché llegan como parámetro porque Android usa otras.
//! En la caché quedan `biblioteca.json` y las miniaturas en `portadas/`.

mod cache;
mod escaneo;
mod indice;
mod lector;
mod pista;
pub mod portadas;

use std::path::PathBuf;

pub use escaneo::{EXTENSIONES, Escaneo, Progreso, escanear, escanear_en_hilo};
pub use indice::{Album, Artista};
pub use pista::{ALBUM_DESCONOCIDO, ARTISTA_DESCONOCIDO, Etiquetas, Pista};

/// Resultado de un escaneo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Biblioteca {
    /// Todas las pistas, ordenadas por ruta.
    pub pistas: Vec<Pista>,
    /// Álbumes ordenados por artista y año.
    pub albumes: Vec<Album>,
    /// Artistas ordenados por nombre.
    pub artistas: Vec<Artista>,
    /// Problemas encontrados; el escaneo sigue con el resto de archivos.
    pub errores: Vec<ErrorArchivo>,
}

/// Archivo o carpeta que no se pudo leer, con el motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorArchivo {
    pub ruta: PathBuf,
    pub mensaje: String,
}
