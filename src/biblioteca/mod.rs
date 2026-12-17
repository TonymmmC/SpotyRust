//! Biblioteca local: escaneo de carpetas, etiquetas, portadas y caché incremental.
//!
//! - [`escanear`] recorre una carpeta y devuelve la [`Biblioteca`] completa.
//! - [`escanear_en_hilo`] hace lo mismo en un hilo propio e informa el [`Progreso`] por canal.
//! - [`cargar_cache`] devuelve lo guardado en la caché, sin leer la música.
//!
//! Las rutas de la música y de la caché llegan como parámetro porque Android usa otras.
//! En la caché quedan `biblioteca.json` y las miniaturas en `portadas/`.
//!
//! Límites conocidos:
//! - No se siguen los enlaces simbólicos a carpetas (evita ciclos); los enlaces a archivos sí.
//! - Las miniaturas ya guardadas no se actualizan: si cambia la portada embebida de un álbum,
//!   se sigue usando la anterior hasta borrar su archivo en `portadas/`.
//! - Si la raíz no se puede leer, `biblioteca.json` no se modifica; si falla una subcarpeta,
//!   se conservan en la caché sus entradas previas.

mod cache;
mod escaneo;
mod indice;
mod lector;
mod pista;
pub mod portadas;

use std::path::PathBuf;

pub use escaneo::{EXTENSIONES, Escaneo, Progreso, cargar_cache, escanear, escanear_en_hilo};
/// Agrupación de pistas en álbumes y artistas, para los tests de otros módulos.
#[cfg(test)]
pub(crate) use indice::agrupar as agrupar_para_tests;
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
