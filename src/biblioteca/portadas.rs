//! Portadas de álbum en la caché: miniaturas JPEG de 64 px y 300 px, una por álbum.
//!
//! La imagen embebida se decodifica, se reduce y se descarta enseguida: solo quedan
//! las miniaturas en disco.

use std::fs::{self, File};
use std::io::{BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, Limits};

use super::indice::normalizar;

/// Carpeta de portadas dentro de la caché.
pub const CARPETA: &str = "portadas";

/// Calidad JPEG de las miniaturas.
const CALIDAD_JPEG: u8 = 85;

/// Memoria máxima para decodificar una portada embebida.
const MEMORIA_MAXIMA: u64 = 64 * 1024 * 1024;

/// Tamaños de portada guardados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tamano {
    /// 64 × 64 px (listas y barra de reproducción).
    Pequena,
    /// 300 × 300 px (tarjetas y panel derecho).
    Grande,
}

impl Tamano {
    /// Lado en píxeles.
    pub const fn lado(self) -> u32 {
        match self {
            Self::Pequena => 64,
            Self::Grande => 300,
        }
    }
}

/// Identificador estable de la portada de un álbum: hash FNV-1a de 64 bits del artista del
/// álbum y el título normalizados, en hexadecimal. Estable entre versiones de Rust, a
/// diferencia de `DefaultHasher`, porque se guarda en disco.
pub fn id_portada(artista_album: &str, album: &str) -> String {
    const BASE: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIMO: u64 = 0x0000_0100_0000_01b3;
    let clave = format!("{}\u{1f}{}", normalizar(artista_album), normalizar(album));
    let hash = clave.bytes().fold(BASE, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIMO)
    });
    format!("{hash:016x}")
}

/// Ruta de la miniatura de un álbum dentro de la caché.
pub fn ruta_portada(cache: &Path, id: &str, tamano: Tamano) -> PathBuf {
    cache
        .join(CARPETA)
        .join(format!("{id}-{}.jpg", tamano.lado()))
}

/// Las dos miniaturas del álbum ya están en la caché.
pub(crate) fn existe(cache: &Path, id: &str) -> bool {
    [Tamano::Pequena, Tamano::Grande]
        .iter()
        .all(|&tamano| ruta_portada(cache, id, tamano).is_file())
}

/// Decodifica la imagen embebida (JPEG o PNG) y guarda sus miniaturas cuadradas,
/// recortadas al centro.
pub(crate) fn guardar(cache: &Path, id: &str, datos: &[u8]) -> Result<(), String> {
    let mut lector = ImageReader::new(Cursor::new(datos))
        .with_guessed_format()
        .map_err(|error| format!("portada ilegible: {error}"))?;
    let mut limites = Limits::default();
    limites.max_alloc = Some(MEMORIA_MAXIMA);
    lector.limits(limites);
    let original = lector
        .decode()
        .map_err(|error| format!("portada ilegible: {error}"))?;

    let lado = Tamano::Grande.lado();
    let grande = original.resize_to_fill(lado, lado, FilterType::Lanczos3);
    drop(original);
    let lado = Tamano::Pequena.lado();
    let pequena = grande.resize_to_fill(lado, lado, FilterType::Triangle);

    fs::create_dir_all(cache.join(CARPETA))
        .map_err(|error| format!("no se pudo crear la carpeta de portadas: {error}"))?;
    escribir_jpeg(&grande, &ruta_portada(cache, id, Tamano::Grande))?;
    escribir_jpeg(&pequena, &ruta_portada(cache, id, Tamano::Pequena))
}

/// Escribe en un archivo temporal y lo renombra, para no dejar miniaturas a medias.
fn escribir_jpeg(imagen: &DynamicImage, destino: &Path) -> Result<(), String> {
    let temporal = destino.with_extension("jpg.tmp");
    let resultado = (|| {
        let mut archivo = BufWriter::new(File::create(&temporal).map_err(|e| e.to_string())?);
        imagen
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut archivo, CALIDAD_JPEG))
            .map_err(|e| e.to_string())?;
        archivo.flush().map_err(|e| e.to_string())?;
        drop(archivo);
        fs::rename(&temporal, destino).map_err(|e| e.to_string())
    })();
    if let Err(error) = resultado {
        let _ = fs::remove_file(&temporal);
        return Err(format!("no se pudo guardar {}: {error}", destino.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_estable_y_sin_mayusculas() {
        let id = id_portada("Lago Norte", "Mareas");
        assert_eq!(id.len(), 16);
        assert_eq!(id, id_portada(" lago norte", "MAREAS "));
        assert_ne!(id, id_portada("Lago Norte", "Mareas 2"));
        // Separador entre campos: mover texto de un campo a otro cambia el id.
        assert_ne!(id_portada("ab", "c"), id_portada("a", "bc"));
        // Valor fijo: si cambia, se invalidan las portadas guardadas.
        assert_eq!(id_portada("", ""), "af63d24c8601db8e");
    }

    #[test]
    fn ruta_por_tamano() {
        let ruta = ruta_portada(Path::new("cache"), "abc", Tamano::Pequena);
        assert_eq!(ruta, Path::new("cache").join("portadas").join("abc-64.jpg"));
        let ruta = ruta_portada(Path::new("cache"), "abc", Tamano::Grande);
        assert_eq!(
            ruta,
            Path::new("cache").join("portadas").join("abc-300.jpg")
        );
    }
}
