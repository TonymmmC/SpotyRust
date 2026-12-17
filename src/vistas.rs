//! Qué muestra cada vista a partir de la biblioteca: accesos rápidos, recientes, orden de
//! la lista de canciones y textos. Lógica pura, sin I/O ni Slint (salvo el tipo `Color`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use slint::Color;

use crate::biblioteca::{Album, Biblioteca, portadas};

/// Accesos rápidos del inicio.
pub const ACCESOS: usize = 8;

/// Tarjetas de "Recientes" en el inicio.
pub const RECIENTES: usize = 12;

/// Identificador estable de un álbum: el mismo que usa su portada en la caché.
pub fn id_album(album: &Album) -> String {
    portadas::id_portada(&album.artista, &album.titulo)
}

/// Índices derivados de la biblioteca que la interfaz consulta a menudo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Indices {
    /// Álbum de cada pista (índice en `Biblioteca::albumes`).
    pub album_de_pista: Vec<usize>,
    /// Pistas en el orden de la vista Canciones: por álbum (artista, año, título) y, dentro
    /// de cada álbum, por disco y número.
    pub canciones: Vec<usize>,
    /// Pista de cada ruta.
    pub por_ruta: HashMap<PathBuf, usize>,
}

impl Indices {
    pub fn de(biblioteca: &Biblioteca) -> Self {
        let mut album_de_pista = vec![0; biblioteca.pistas.len()];
        let mut canciones = Vec::with_capacity(biblioteca.pistas.len());
        for (indice_album, album) in biblioteca.albumes.iter().enumerate() {
            for &pista in &album.pistas {
                album_de_pista[pista] = indice_album;
                canciones.push(pista);
            }
        }
        let por_ruta = biblioteca
            .pistas
            .iter()
            .enumerate()
            .map(|(indice, pista)| (pista.ruta.clone(), indice))
            .collect();
        Self {
            album_de_pista,
            canciones,
            por_ruta,
        }
    }
}

/// Álbumes agregados más recientemente. `agregado` da, por álbum, la fecha (en segundos)
/// de su archivo más nuevo; a igual fecha se respeta el orden de la biblioteca.
pub fn recientes(agregado: &[u64], cantidad: usize) -> Vec<usize> {
    let mut orden: Vec<usize> = (0..agregado.len()).collect();
    orden.sort_by(|&a, &b| agregado[b].cmp(&agregado[a]));
    orden.truncate(cantidad);
    orden
}

/// Accesos rápidos: los álbumes del historial que siguen en la biblioteca, del más reciente
/// al más antiguo, completados con los agregados más recientes hasta llegar a [`ACCESOS`].
pub fn accesos(biblioteca: &Biblioteca, historial: &[String], agregado: &[u64]) -> Vec<usize> {
    let por_id: HashMap<String, usize> = biblioteca
        .albumes
        .iter()
        .enumerate()
        .map(|(indice, album)| (id_album(album), indice))
        .collect();
    let mut elegidos: Vec<usize> = Vec::with_capacity(ACCESOS);
    let candidatos = historial
        .iter()
        .filter_map(|id| por_id.get(id).copied())
        .chain(recientes(agregado, agregado.len()));
    for album in candidatos {
        if elegidos.len() == ACCESOS {
            break;
        }
        if !elegidos.contains(&album) {
            elegidos.push(album);
        }
    }
    elegidos
}

/// Duración como `m:ss`.
pub fn tiempo(duracion: Duration) -> String {
    let segundos = duracion.as_secs();
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

/// Par de colores para la portada generada de un álbum sin imagen, estable para la misma
/// semilla. Reparte los tonos con el ángulo áureo para que portadas vecinas no se parezcan.
pub fn degradado(semilla: u64) -> (Color, Color) {
    let tono = ((semilla % 1000) as f32 * 137.508 + 12.0) % 360.0;
    (
        hsl(tono, 0.62, 0.48),
        hsl((tono + 40.0) % 360.0, 0.55, 0.22),
    )
}

/// Semilla de color a partir de un identificador de álbum (hexadecimal).
pub fn semilla(id: &str) -> u64 {
    u64::from_str_radix(id, 16).unwrap_or_else(|_| id.bytes().map(u64::from).sum())
}

/// Convierte HSL (tono en grados, saturación y luminosidad entre 0 y 1) a color RGB.
fn hsl(tono: f32, saturacion: f32, luminosidad: f32) -> Color {
    let c = (1.0 - (2.0 * luminosidad - 1.0).abs()) * saturacion;
    let h = tono / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = luminosidad - c / 2.0;
    let canal = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::from_rgb_u8(canal(r), canal(g), canal(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biblioteca::{Etiquetas, Pista};

    fn pista(ruta: &str, artista: &str, album: &str, numero: u32) -> Pista {
        Pista::desde_etiquetas(
            PathBuf::from(ruta),
            Etiquetas {
                titulo: Some(ruta.into()),
                artista: Some(artista.into()),
                album: Some(album.into()),
                numero: Some(numero),
                ..Etiquetas::default()
            },
        )
    }

    /// Dos álbumes: "Mareas" de Bruma (pistas 0 y 2) y "Altiplano" de Ande (pista 1).
    fn biblioteca() -> Biblioteca {
        let pistas = vec![
            pista("/m/a.mp3", "Bruma", "Mareas", 2),
            pista("/m/b.mp3", "Ande", "Altiplano", 1),
            pista("/m/c.mp3", "Bruma", "Mareas", 1),
        ];
        let (albumes, artistas) = crate::biblioteca::agrupar_para_tests(&pistas);
        Biblioteca {
            pistas,
            albumes,
            artistas,
            errores: Vec::new(),
        }
    }

    #[test]
    fn canciones_en_orden_de_album_y_numero() {
        let b = biblioteca();
        let indices = Indices::de(&b);
        // Álbumes por artista: Ande antes que Bruma.
        assert_eq!(b.albumes[0].titulo, "Altiplano");
        assert_eq!(indices.canciones, [1, 2, 0]);
        assert_eq!(indices.album_de_pista, [1, 0, 1]);
        assert_eq!(indices.por_ruta[&PathBuf::from("/m/c.mp3")], 2);
    }

    #[test]
    fn recientes_por_fecha_y_estables() {
        assert_eq!(recientes(&[5, 9, 5, 1], 3), [1, 0, 2]);
        assert_eq!(recientes(&[], 3), Vec::<usize>::new());
    }

    #[test]
    fn accesos_primero_historial_y_luego_agregados() {
        let b = biblioteca();
        let mareas = id_album(&b.albumes[1]);
        // Sin historial: agregados más recientes.
        assert_eq!(accesos(&b, &[], &[10, 20]), [1, 0]);
        // Con historial: primero lo reproducido; los ids que ya no existen se saltan.
        let historial = vec!["inexistente".to_owned(), mareas];
        assert_eq!(accesos(&b, &historial, &[30, 20]), [1, 0]);
    }

    #[test]
    fn accesos_como_maximo_ocho() {
        let agregado: Vec<u64> = (0..20).collect();
        let b = Biblioteca {
            albumes: vec![Album::default(); 20],
            ..Biblioteca::default()
        };
        let elegidos = accesos(&b, &[], &agregado);
        assert_eq!(elegidos.len(), ACCESOS);
        assert_eq!(elegidos[0], 19);
    }

    #[test]
    fn formato_de_tiempo() {
        assert_eq!(tiempo(Duration::ZERO), "0:00");
        assert_eq!(tiempo(Duration::from_millis(45_900)), "0:45");
        assert_eq!(tiempo(Duration::from_secs(138)), "2:18");
        assert_eq!(tiempo(Duration::from_secs(3600)), "60:00");
    }

    #[test]
    fn degradado_estable_por_album() {
        let id = portadas::id_portada("Bruma", "Mareas");
        assert_eq!(degradado(semilla(&id)), degradado(semilla(&id)));
        assert_ne!(degradado(1), degradado(2));
    }
}
