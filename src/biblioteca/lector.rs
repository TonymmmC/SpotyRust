//! Lectura de etiquetas y portada embebida con `lofty`.

use std::path::Path;
use std::time::Duration;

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

    let resultado = etiquetas_de(&etiquetas, duracion);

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

/// Toma cada campo de la primera etiqueta que lo tenga. Un texto vacío o un número 0
/// cuentan como ausentes: se pasa a la siguiente etiqueta (p. ej. un ID3v2 con título vacío
/// y un ID3v1 con título).
fn etiquetas_de(etiquetas: &[&Tag], duracion: Duration) -> Etiquetas {
    let texto = |leer: &dyn Fn(&Tag) -> Option<String>| {
        etiquetas
            .iter()
            .find_map(|t| leer(t).filter(|valor| !valor.trim().is_empty()))
    };
    let numero = |leer: &dyn Fn(&Tag) -> Option<u32>| {
        etiquetas
            .iter()
            .find_map(|t| leer(t).filter(|&valor| valor > 0))
    };
    Etiquetas {
        titulo: texto(&|t| t.title().map(|v| v.into_owned())),
        artista: texto(&|t| t.artist().map(|v| v.into_owned())),
        album: texto(&|t| t.album().map(|v| v.into_owned())),
        artista_album: texto(&|t| t.get_string(ItemKey::AlbumArtist).map(str::to_owned)),
        numero: numero(&|t| t.track()),
        disco: numero(&|t| t.disk()),
        anio: numero(&|t| t.date().map(|fecha| u32::from(fecha.year))),
        genero: texto(&|t| t.genre().map(|v| v.into_owned())),
        duracion,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::tag::TagType;

    #[test]
    fn campo_vacio_pasa_a_la_siguiente_etiqueta() {
        let mut id3v2 = Tag::new(TagType::Id3v2);
        id3v2.insert_text(ItemKey::TrackTitle, "  ".into());
        id3v2.insert_text(ItemKey::TrackArtist, "Lago Norte".into());
        id3v2.insert_text(ItemKey::TrackNumber, "0".into());
        let mut id3v1 = Tag::new(TagType::Id3v1);
        id3v1.insert_text(ItemKey::TrackTitle, "Brisa".into());
        id3v1.insert_text(ItemKey::TrackArtist, "Otro".into());
        id3v1.insert_text(ItemKey::TrackNumber, "7".into());

        let etiquetas = etiquetas_de(&[&id3v2, &id3v1], Duration::from_secs(9));
        assert_eq!(etiquetas.titulo.as_deref(), Some("Brisa"));
        assert_eq!(etiquetas.artista.as_deref(), Some("Lago Norte"));
        assert_eq!(etiquetas.numero, Some(7));
        assert_eq!(etiquetas.album, None);
        assert_eq!(etiquetas.duracion, Duration::from_secs(9));
    }
}
