//! Índices de álbumes y artistas construidos a partir de las pistas (lógica pura).

use std::collections::HashMap;

use super::pista::Pista;
use super::portadas;

/// Álbum agrupado por artista del álbum y título (sin distinguir mayúsculas).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Album {
    pub titulo: String,
    /// Artista del álbum (o el de la pista si el archivo no trae artista del álbum).
    pub artista: String,
    /// Año más antiguo entre sus pistas.
    pub anio: Option<u32>,
    /// Identificador de la portada en la caché (ver [`portadas::ruta_portada`]).
    pub portada: Option<String>,
    /// Índices en [`Biblioteca::pistas`](super::Biblioteca::pistas), por disco y número.
    pub pistas: Vec<usize>,
}

/// Artista con sus álbumes y todas las pistas en las que aparece.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Artista {
    pub nombre: String,
    /// Índices en [`Biblioteca::albumes`](super::Biblioteca::albumes) donde es el artista
    /// del álbum, por año.
    pub albumes: Vec<usize>,
    /// Índices en [`Biblioteca::pistas`](super::Biblioteca::pistas) donde es artista de la
    /// pista o del álbum, en el orden de los álbumes.
    pub pistas: Vec<usize>,
}

/// Clave de agrupación sin mayúsculas ni espacios en los extremos.
pub(crate) fn normalizar(texto: &str) -> String {
    texto.trim().to_lowercase()
}

/// Clave de orden: sin mayúsculas ni acentos, para que "Ámbar" vaya antes que "Zafiro".
/// Solo ordena; la agrupación usa [`normalizar`], que conserva los acentos.
pub(crate) fn clave_orden(texto: &str) -> String {
    texto
        .trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(sin_acento)
        .collect()
}

/// Letra base de las vocales y consonantes con diacríticos del latín más comunes.
fn sin_acento(letra: char) -> char {
    match letra {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ő' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ç' | 'ć' | 'č' => 'c',
        'ñ' | 'ń' | 'ň' => 'n',
        'ś' | 'š' | 'ş' => 's',
        'ź' | 'ż' | 'ž' => 'z',
        'ď' => 'd',
        'ğ' => 'g',
        'ł' | 'ľ' => 'l',
        'ř' => 'r',
        'ť' => 't',
        otra => otra,
    }
}

/// Agrupa las pistas en álbumes (ordenados por artista, año y título) y en artistas
/// (ordenados por nombre).
pub(crate) fn agrupar(pistas: &[Pista]) -> (Vec<Album>, Vec<Artista>) {
    let albumes = agrupar_albumes(pistas);
    let artistas = agrupar_artistas(pistas, &albumes);
    (albumes, artistas)
}

fn agrupar_albumes(pistas: &[Pista]) -> Vec<Album> {
    let mut albumes: Vec<Album> = Vec::new();
    let mut por_clave: HashMap<(String, String), usize> = HashMap::new();

    for (indice, pista) in pistas.iter().enumerate() {
        let clave = (
            normalizar(pista.artista_del_album()),
            normalizar(&pista.album),
        );
        let posicion = *por_clave.entry(clave).or_insert_with(|| {
            albumes.push(Album {
                titulo: pista.album.clone(),
                artista: pista.artista_del_album().to_owned(),
                ..Album::default()
            });
            albumes.len() - 1
        });
        let album = &mut albumes[posicion];
        album.pistas.push(indice);
        album.anio = match (album.anio, pista.anio) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if pista.tiene_portada && album.portada.is_none() {
            album.portada = Some(portadas::id_portada(
                pista.artista_del_album(),
                &pista.album,
            ));
        }
    }

    for album in &mut albumes {
        album.pistas.sort_by_cached_key(|&i| {
            let pista = &pistas[i];
            (
                pista.disco.unwrap_or(1),
                pista.numero.unwrap_or(u32::MAX),
                clave_orden(&pista.titulo),
                pista.ruta.clone(),
            )
        });
    }
    // Sin año va después de los que tienen año. Los empates sin acentos se resuelven con ellos.
    albumes.sort_by_cached_key(|album| {
        (
            clave_orden(&album.artista),
            normalizar(&album.artista),
            album.anio.is_none(),
            album.anio,
            clave_orden(&album.titulo),
            normalizar(&album.titulo),
        )
    });
    albumes
}

fn agrupar_artistas(pistas: &[Pista], albumes: &[Album]) -> Vec<Artista> {
    let mut artistas: Vec<Artista> = Vec::new();
    let mut por_clave: HashMap<String, usize> = HashMap::new();
    let mut posicion_de = |nombre: &str, artistas: &mut Vec<Artista>| -> usize {
        *por_clave.entry(normalizar(nombre)).or_insert_with(|| {
            artistas.push(Artista {
                nombre: nombre.to_owned(),
                ..Artista::default()
            });
            artistas.len() - 1
        })
    };

    for (indice_album, album) in albumes.iter().enumerate() {
        let del_album = posicion_de(&album.artista, &mut artistas);
        artistas[del_album].albumes.push(indice_album);
        for &indice_pista in &album.pistas {
            artistas[del_album].pistas.push(indice_pista);
            let de_la_pista = posicion_de(&pistas[indice_pista].artista, &mut artistas);
            if de_la_pista != del_album {
                artistas[de_la_pista].pistas.push(indice_pista);
            }
        }
    }

    // Con la misma clave sin acentos ("Ambar" y "Ámbar"), el orden se desempata con acentos.
    artistas
        .sort_by_cached_key(|artista| (clave_orden(&artista.nombre), normalizar(&artista.nombre)));
    artistas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biblioteca::pista::Etiquetas;
    use std::path::PathBuf;

    fn pista(ruta: &str, artista: &str, album: &str, numero: u32, anio: Option<u32>) -> Pista {
        Pista::desde_etiquetas(
            PathBuf::from(ruta),
            Etiquetas {
                titulo: Some(format!("Tema {numero}")),
                artista: Some(artista.into()),
                album: Some(album.into()),
                numero: Some(numero),
                anio,
                ..Etiquetas::default()
            },
        )
    }

    #[test]
    fn agrupa_por_album_y_ordena_pistas_por_numero() {
        let pistas = vec![
            pista("c.mp3", "Lago Norte", "Mareas", 3, Some(2019)),
            pista("a.mp3", "Lago Norte", "Mareas", 1, Some(2019)),
            pista("b.mp3", "lago norte", "MAREAS ", 2, Some(2019)),
        ];
        let (albumes, artistas) = agrupar(&pistas);
        assert_eq!(albumes.len(), 1);
        assert_eq!(albumes[0].titulo, "Mareas");
        assert_eq!(albumes[0].artista, "Lago Norte");
        assert_eq!(albumes[0].pistas, vec![1, 2, 0]);
        assert_eq!(artistas.len(), 1);
        assert_eq!(artistas[0].albumes, vec![0]);
        assert_eq!(artistas[0].pistas, vec![1, 2, 0]);
    }

    #[test]
    fn mismo_titulo_con_otro_artista_es_otro_album() {
        let pistas = vec![
            pista("a.mp3", "Lago Norte", "Grandes éxitos", 1, None),
            pista("b.mp3", "Cobre", "Grandes éxitos", 1, None),
        ];
        let (albumes, _) = agrupar(&pistas);
        assert_eq!(albumes.len(), 2);
        assert_eq!(albumes[0].artista, "Cobre");
        assert_eq!(albumes[1].artista, "Lago Norte");
    }

    #[test]
    fn ordena_albumes_por_artista_y_anio() {
        let pistas = vec![
            pista("1.mp3", "Zafiro", "Uno", 1, Some(2001)),
            pista("2.mp3", "Arena", "Tarde", 1, Some(2015)),
            pista("3.mp3", "Arena", "Sin fecha", 1, None),
            pista("4.mp3", "Arena", "Temprano", 1, Some(2003)),
        ];
        let (albumes, artistas) = agrupar(&pistas);
        let titulos: Vec<_> = albumes.iter().map(|a| a.titulo.as_str()).collect();
        assert_eq!(titulos, ["Temprano", "Tarde", "Sin fecha", "Uno"]);
        let nombres: Vec<_> = artistas.iter().map(|a| a.nombre.as_str()).collect();
        assert_eq!(nombres, ["Arena", "Zafiro"]);
        assert_eq!(artistas[0].albumes, vec![0, 1, 2]);
    }

    #[test]
    fn ordena_por_disco_y_usa_el_anio_mas_antiguo() {
        let mut segunda = pista("d2.flac", "Cobre", "Doble", 1, Some(2012));
        segunda.disco = Some(2);
        let pistas = vec![
            segunda,
            pista("d1-2.flac", "Cobre", "Doble", 2, Some(2010)),
            pista("d1-1.flac", "Cobre", "Doble", 1, None),
        ];
        let (albumes, _) = agrupar(&pistas);
        assert_eq!(albumes[0].pistas, vec![2, 1, 0]);
        assert_eq!(albumes[0].anio, Some(2010));
    }

    #[test]
    fn artista_del_album_agrupa_recopilatorios() {
        let mut uno = pista("1.mp3", "Cobre", "Verano", 1, Some(2020));
        let mut dos = pista("2.mp3", "Arena", "Verano", 2, Some(2020));
        uno.artista_album = Some("Varios".into());
        dos.artista_album = Some("Varios".into());
        dos.tiene_portada = true;
        let (albumes, artistas) = agrupar(&[uno, dos]);
        assert_eq!(albumes.len(), 1);
        assert_eq!(albumes[0].artista, "Varios");
        assert_eq!(
            albumes[0].portada.as_deref(),
            Some(portadas::id_portada("Varios", "Verano").as_str())
        );
        let nombres: Vec<_> = artistas.iter().map(|a| a.nombre.as_str()).collect();
        assert_eq!(nombres, ["Arena", "Cobre", "Varios"]);
        // Cada artista de pista conserva su pista; "Varios" tiene el álbum y ambas pistas.
        assert_eq!(artistas[0].pistas, vec![1]);
        assert_eq!(artistas[1].pistas, vec![0]);
        assert!(artistas[0].albumes.is_empty());
        assert_eq!(artistas[2].albumes, vec![0]);
        assert_eq!(artistas[2].pistas, vec![0, 1]);
    }

    #[test]
    fn el_orden_ignora_acentos_pero_la_agrupacion_no() {
        let pistas = vec![
            pista("1.mp3", "Zafiro", "Uno", 1, None),
            pista("2.mp3", "Ámbar", "Éter", 1, None),
            pista("3.mp3", "Ámbar", "Duna", 1, None),
            pista("4.mp3", "Ambar", "Mar", 1, None),
        ];
        let (albumes, artistas) = agrupar(&pistas);
        let titulos: Vec<_> = albumes.iter().map(|a| a.titulo.as_str()).collect();
        assert_eq!(titulos, ["Mar", "Duna", "Éter", "Uno"]);
        let nombres: Vec<_> = artistas.iter().map(|a| a.nombre.as_str()).collect();
        assert_eq!(nombres, ["Ambar", "Ámbar", "Zafiro"]);
        assert_eq!(clave_orden(" Ñandú Çé "), "nandu ce");
    }

    #[test]
    fn pistas_sin_etiquetas_van_al_album_desconocido() {
        let pistas = vec![
            Pista::desde_etiquetas(PathBuf::from("x.mp3"), Etiquetas::default()),
            Pista::desde_etiquetas(PathBuf::from("y.mp3"), Etiquetas::default()),
        ];
        let (albumes, artistas) = agrupar(&pistas);
        assert_eq!(albumes.len(), 1);
        assert_eq!(albumes[0].titulo, crate::biblioteca::ALBUM_DESCONOCIDO);
        assert_eq!(albumes[0].portada, None);
        assert_eq!(artistas[0].nombre, crate::biblioteca::ARTISTA_DESCONOCIDO);
    }
}
