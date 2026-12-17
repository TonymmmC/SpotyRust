//! Datos de muestra para la interfaz estática: nombres inventados y portadas generadas
//! como degradados de color, sin imágenes de terceros.

use slint::{Color, ModelRc, SharedString, VecModel};

use crate::estado::{EstadoUi, Pista};
use crate::{AccesoRapido, Album, Lista, ModoRepetir};

/// Par de colores para un degradado, generado a partir de un índice.
///
/// Reparte los tonos con el ángulo áureo para que portadas vecinas no se parezcan.
fn degradado(indice: u32) -> (Color, Color) {
    let tono = (indice as f32 * 137.508 + 12.0) % 360.0;
    let a = hsl(tono, 0.62, 0.48);
    let b = hsl((tono + 40.0) % 360.0, 0.55, 0.22);
    (a, b)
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

fn modelo<T: Clone + 'static>(datos: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(datos))
}

/// 8 accesos rápidos para la grilla del inicio.
pub fn accesos() -> ModelRc<AccesoRapido> {
    let titulos = [
        "Tardes de lluvia",
        "Mezcla diaria 1",
        "Rock en español",
        "Café y teclado",
        "Los Faros: grandes éxitos",
        "Noches de verano",
        "Concentración profunda",
        "Cumbia del altiplano",
    ];
    modelo(
        titulos
            .iter()
            .zip(0u32..)
            .map(|(titulo, i)| {
                let (color_a, color_b) = degradado(i);
                AccesoRapido {
                    titulo: SharedString::from(*titulo),
                    color_a,
                    color_b,
                }
            })
            .collect(),
    )
}

/// 8 álbumes recientes con su artista.
pub fn recientes() -> ModelRc<Album> {
    let albumes = [
        ("Marea alta", "Lucía Ferrán"),
        ("Ciudad de neón", "Los Faros"),
        ("Altiplano", "Kuraka"),
        ("Sal y limón", "Bruno Calvo"),
        ("Horizonte 404", "Señal Débil"),
        ("Primavera tardía", "Inés Molina"),
        ("Ruta 7", "Carretera Sur"),
        ("Madera y fuego", "Trío Ceibo"),
    ];
    modelo(
        albumes
            .iter()
            .zip(20u32..)
            .map(|((titulo, artista), i)| {
                let (color_a, color_b) = degradado(i);
                Album {
                    titulo: SharedString::from(*titulo),
                    subtitulo: SharedString::from(*artista),
                    color_a,
                    color_b,
                }
            })
            .collect(),
    )
}

/// 6 listas de la biblioteca.
pub fn listas() -> ModelRc<Lista> {
    let titulos = [
        "Para correr",
        "Clásicos de los 80",
        "Acústico",
        "Fin de semana",
        "Lo-fi para estudiar",
        "Viaje largo",
    ];
    modelo(
        titulos
            .iter()
            .zip(40u32..)
            .map(|(titulo, i)| {
                let (color_a, color_b) = degradado(i);
                Lista {
                    titulo: SharedString::from(*titulo),
                    color_a,
                    color_b,
                }
            })
            .collect(),
    )
}

/// Estado inicial: una canción en pausa a los 0:45 de 3:03.
pub fn estado() -> EstadoUi {
    let (color_a, color_b) = degradado(0);
    EstadoUi {
        pista: Pista {
            lista: "Tardes de lluvia".into(),
            cancion: "Faro en la niebla".into(),
            artista: "Lucía Ferrán".into(),
            color_a,
            color_b,
            me_gusta: true,
            letra: "La niebla baja despacio\nsobre el puerto dormido,\n\
                    y un faro cuenta los barcos\nque el mar no ha devuelto."
                .into(),
            duracion: 183,
        },
        reproduciendo: false,
        aleatorio: true,
        repetir: ModoRepetir::Apagado,
        posicion: 45,
        volumen: 0.7,
        silenciado: false,
        chip: 0,
    }
}
