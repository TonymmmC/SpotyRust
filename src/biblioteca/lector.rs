//! Lectura de etiquetas y portada embebida con `lofty`.

use std::path::Path;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag};

use super::pista::Etiquetas;

/// Etiquetas de un archivo y los bytes de su portada embebida, si tiene.
pub(crate) struct Lectura {
    pub etiquetas: Etiquetas,
    pub portada: Option<Vec<u8>>,
}

/// Lee un archivo de audio. Si trae varias etiquetas (p. ej. ID3v2 e ID3v1), cada campo se
/// toma de la primera que lo tenga, empezando por la principal del formato.
pub(crate) fn leer(ruta: &Path) -> Result<Lectura, String> {
    let mut archivo = Probe::open(ruta)
        .and_then(|sonda| sonda.options(ParseOptions::new()).read())
        .map_err(|error| error.to_string())?;

    let duracion = archivo.properties().duration();
    let principal = archivo.primary_tag_type();
    let mut etiquetas: Vec<&Tag> = archivo.tags().iter().collect();
    etiquetas.sort_by_key(|tag| tag.tag_type() != principal);

    let texto = |leer: &dyn Fn(&Tag) -> Option<String>| etiquetas.iter().find_map(|t| leer(t));
    let numero = |leer: &dyn Fn(&Tag) -> Option<u32>| etiquetas.iter().find_map(|t| leer(t));
    let resultado = Etiquetas {
        titulo: texto(&|t| t.title().map(|v| v.into_owned())),
        artista: texto(&|t| t.artist().map(|v| v.into_owned())),
        album: texto(&|t| t.album().map(|v| v.into_owned())),
        artista_album: texto(&|t| t.get_string(ItemKey::AlbumArtist).map(str::to_owned)),
        numero: numero(&|t| t.track()),
        disco: numero(&|t| t.disk()),
        anio: numero(&|t| t.date().map(|fecha| u32::from(fecha.year))),
        genero: texto(&|t| t.genre().map(|v| v.into_owned())),
        duracion,
    };

    // Portada: la frontal si hay, si no la primera imagen de cualquier etiqueta.
    let ubicacion = etiquetas
        .iter()
        .find_map(|tag| {
            tag.pictures()
                .iter()
                .position(|imagen| imagen.pic_type() == PictureType::CoverFront)
                .map(|posicion| (tag.tag_type(), posicion))
        })
        .or_else(|| {
            etiquetas
                .iter()
                .find(|tag| !tag.pictures().is_empty())
                .map(|tag| (tag.tag_type(), 0))
        });
    let portada = ubicacion.and_then(|(tipo, posicion)| {
        // Se saca la imagen de la etiqueta en vez de copiarla.
        let mut tag = archivo.remove(tipo)?;
        Some(tag.remove_picture(posicion).into_data())
    });

    Ok(Lectura {
        etiquetas: resultado,
        portada,
    })
}
