//! Letras de canciones: archivo `.lrc` junto al audio o letra embebida en las etiquetas.
//!
//! La interpretación del texto ([`Letra::desde_texto`]) es lógica pura; [`cargar`] solo
//! lee del disco y le pasa el texto.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use lrc::Lyrics;

/// Tamaño máximo de un `.lrc` que se lee. Un archivo de letra real pesa unos pocos KB;
/// el límite evita cargar en memoria un archivo grande renombrado por error.
const TAMANO_MAXIMO_LRC: u64 = 1024 * 1024;

/// Una línea de una letra sincronizada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linea {
    /// Momento de la canción en que empieza la línea.
    pub inicio: Duration,
    /// Texto de la línea. Puede estar vacío (pausa instrumental).
    pub texto: String,
}

/// Letra de una canción.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Letra {
    /// Líneas con marca de tiempo, ordenadas por `inicio`.
    Sincronizada(Vec<Linea>),
    /// Texto sin marcas de tiempo, una entrada por línea (las vacías separan estrofas).
    Plana(Vec<String>),
}

impl Letra {
    /// Interpreta el texto de una letra. Si alguna línea tiene marca de tiempo (formato LRC)
    /// la letra es sincronizada; si no, es texto plano. Devuelve `None` si no hay texto.
    ///
    /// En una letra sincronizada se descartan las líneas que el formato LRC no admite. Una
    /// letra plana se arma con las líneas originales, así que se conservan encabezados como
    /// `[Verso 1: X]` aunque parezcan etiquetas LRC.
    pub fn desde_texto(texto: &str) -> Option<Letra> {
        let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);

        let mut marcadas: Vec<(i64, String)> = Vec::new();
        let mut desfase_ms: i64 = 0;

        for linea in texto.lines() {
            let linea = normalizar_marcas(linea.trim());

            // Se interpreta línea por línea: una línea mal formada no invalida el resto.
            let Ok(lrc) = Lyrics::from_str(&linea) else {
                continue;
            };
            if let Some(desfase) = lrc.metadata.get_text("offset")
                && let Ok(ms) = desfase.trim().parse::<i64>()
            {
                desfase_ms = ms;
            }
            for (marca, texto) in lrc.get_timed_lines() {
                marcadas.push((marca.get_timestamp(), texto.trim().to_string()));
            }
        }

        if !marcadas.is_empty() {
            // `[offset:+N]` adelanta la letra N milisegundos.
            let mut lineas: Vec<Linea> = marcadas
                .into_iter()
                .map(|(ms, texto)| Linea {
                    inicio: Duration::from_millis(ms.saturating_sub(desfase_ms).max(0) as u64),
                    texto,
                })
                .collect();
            // Orden estable: con la misma marca se respeta el orden del archivo.
            lineas.sort_by_key(|l| l.inicio);
            return Some(Letra::Sincronizada(lineas));
        }

        let mut planas: Vec<String> = texto.lines().map(|l| l.trim().to_string()).collect();
        let inicio = planas.iter().position(|l| !l.is_empty())?;
        let fin = planas.iter().rposition(|l| !l.is_empty())? + 1;
        planas.truncate(fin);
        planas.drain(..inicio);
        Some(Letra::Plana(planas))
    }

    /// Indica si la letra tiene marcas de tiempo.
    pub fn es_sincronizada(&self) -> bool {
        matches!(self, Letra::Sincronizada(_))
    }

    /// Índice de la línea que se está cantando en `posicion`: la última cuyo inicio no es
    /// posterior a `posicion`. `None` antes de la primera línea o si la letra es plana.
    pub fn linea_en(&self, posicion: Duration) -> Option<usize> {
        match self {
            Letra::Sincronizada(lineas) => lineas
                .partition_point(|l| l.inicio <= posicion)
                .checked_sub(1),
            Letra::Plana(_) => None,
        }
    }
}

/// Lleva la fracción de segundo de las marcas de tiempo iniciales a dos dígitos
/// (centésimas), que es lo único que acepta el crate `lrc`. Muchos `.lrc` usan
/// milésimas (`[00:12.345]`) o décimas (`[00:12.5]`).
fn normalizar_marcas(linea: &str) -> String {
    let mut salida = String::with_capacity(linea.len());
    let mut resto = linea;

    while let Some(tras_corchete) = resto.strip_prefix('[') {
        let Some(cierre) = tras_corchete.find(']') else {
            break;
        };
        let marca = &tras_corchete[..cierre];
        let Some(normalizada) = normalizar_marca(marca) else {
            break;
        };
        salida.push('[');
        salida.push_str(&normalizada);
        salida.push(']');
        resto = &tras_corchete[cierre + 1..];
    }

    salida.push_str(resto);
    salida
}

/// `mm:ss.f…` con la fracción llevada a dos dígitos, o `None` si `marca` no es una marca
/// de tiempo con fracción.
fn normalizar_marca(marca: &str) -> Option<String> {
    let (minutos_segundos, fraccion) = marca.split_once('.')?;
    let (minutos, segundos) = minutos_segundos.split_once(':')?;
    let digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digitos(minutos) || !digitos(segundos) || !digitos(fraccion) {
        return None;
    }
    let centesimas = format!("{:0<2}", &fraccion[..fraccion.len().min(2)]);
    Some(format!("{minutos}:{segundos}.{centesimas}"))
}

/// Carga la letra de un archivo de audio. Primero busca un `.lrc` con el mismo nombre, sin
/// distinguir mayúsculas (`Cancion.mp3` → `cancion.LRC`); si no hay, usa la letra embebida
/// en las etiquetas (USLT en ID3v2, `LYRICS` en Vorbis, `©lyr` en MP4).
///
/// No falla: si no hay letra o no se puede leer, devuelve `None`.
pub fn cargar(ruta_audio: &Path) -> Option<Letra> {
    leer_lrc(ruta_audio)
        .as_deref()
        .and_then(Letra::desde_texto)
        .or_else(|| {
            leer_embebida(ruta_audio)
                .as_deref()
                .and_then(Letra::desde_texto)
        })
}

/// Texto del `.lrc` hermano del audio, si existe.
fn leer_lrc(ruta_audio: &Path) -> Option<String> {
    let ruta = buscar_lrc(ruta_audio)?;
    if fs::metadata(&ruta).ok()?.len() > TAMANO_MAXIMO_LRC {
        return None;
    }
    fs::read(&ruta).ok().map(|bytes| decodificar(&bytes))
}

/// Ruta del `.lrc` con el mismo nombre que el audio, sin distinguir mayúsculas
/// (`Tema.mp3` encuentra `tema.LRC`). Los sistemas de archivos de Android y Linux sí las
/// distinguen, así que se recorre la carpeta si el nombre exacto no existe.
fn buscar_lrc(ruta_audio: &Path) -> Option<PathBuf> {
    let exacta = ruta_audio.with_extension("lrc");
    if exacta.is_file() {
        return Some(exacta);
    }
    let buscado = exacta.file_name()?;
    let carpeta = match ruta_audio.parent() {
        Some(carpeta) if !carpeta.as_os_str().is_empty() => carpeta,
        _ => Path::new("."),
    };
    fs::read_dir(carpeta)
        .ok()?
        .flatten()
        .find(|entrada| {
            entrada.file_name().eq_ignore_ascii_case(buscado)
                && entrada.file_type().is_ok_and(|tipo| tipo.is_file())
        })
        .map(|entrada| entrada.path())
}

/// Decodifica un `.lrc`: UTF-8 (con o sin BOM), UTF-16 con BOM o, si nada de eso es
/// válido, Latin-1, habitual en archivos viejos con tildes y eñes.
fn decodificar(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], desde: fn([u8; 2]) -> u16| {
        let unidades = bytes.as_chunks::<2>().0.iter().map(|&par| desde(par));
        char::decode_utf16(unidades)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
    };

    if let Some(resto) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(resto).into_owned();
    }
    if let Some(resto) = bytes.strip_prefix(b"\xFF\xFE") {
        return utf16(resto, u16::from_le_bytes);
    }
    if let Some(resto) = bytes.strip_prefix(b"\xFE\xFF") {
        return utf16(resto, u16::from_be_bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(texto) => texto.to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// Letra embebida en las etiquetas del audio, sin leer portadas ni propiedades de audio.
fn leer_embebida(ruta_audio: &Path) -> Option<String> {
    let opciones = ParseOptions::new()
        .read_properties(false)
        .read_cover_art(false);
    let archivo = Probe::open(ruta_audio)
        .ok()?
        .options(opciones)
        .read()
        .ok()?;

    archivo.tags().iter().find_map(|etiqueta| {
        [ItemKey::Lyrics, ItemKey::UnsyncLyrics]
            .into_iter()
            .filter_map(|clave| etiqueta.get_string(clave))
            .find(|texto| !texto.trim().is_empty())
            .map(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn textos(letra: &Letra) -> Vec<&str> {
        match letra {
            Letra::Sincronizada(lineas) => lineas.iter().map(|l| l.texto.as_str()).collect(),
            Letra::Plana(lineas) => lineas.iter().map(String::as_str).collect(),
        }
    }

    /// Carpeta temporal propia de cada test, borrada al terminar.
    struct Carpeta(std::path::PathBuf);

    impl Carpeta {
        fn nueva(nombre: &str) -> Carpeta {
            let ruta =
                std::env::temp_dir().join(format!("onda-letras-{}-{nombre}", std::process::id()));
            let _ = fs::remove_dir_all(&ruta);
            fs::create_dir_all(&ruta).unwrap();
            Carpeta(ruta)
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lrc_sincronizado() {
        let texto = "\u{feff}[ti:Canción de prueba]\r\n\
                     [ar:Nadie]\r\n\
                     \r\n\
                     [00:12.00]Primera línea\r\n\
                     [00:15.30][01:02.00]Estribillo\r\n\
                     [00:20.00]\r\n\
                     [00:18.50]Fuera de orden\r\n";
        let letra = Letra::desde_texto(texto).unwrap();

        assert_eq!(
            letra,
            Letra::Sincronizada(vec![
                Linea {
                    inicio: ms(12_000),
                    texto: "Primera línea".into()
                },
                Linea {
                    inicio: ms(15_300),
                    texto: "Estribillo".into()
                },
                Linea {
                    inicio: ms(18_500),
                    texto: "Fuera de orden".into()
                },
                Linea {
                    inicio: ms(20_000),
                    texto: String::new()
                },
                Linea {
                    inicio: ms(62_000),
                    texto: "Estribillo".into()
                },
            ])
        );
        assert!(letra.es_sincronizada());
    }

    #[test]
    fn lrc_con_milesimas_y_decimas() {
        let letra = Letra::desde_texto("[00:01.5]Uno\n[00:02.345]Dos\n[00:03]Tres").unwrap();
        let inicios: Vec<Duration> = match &letra {
            Letra::Sincronizada(lineas) => lineas.iter().map(|l| l.inicio).collect(),
            Letra::Plana(_) => panic!("debería ser sincronizada"),
        };
        assert_eq!(inicios, [ms(1_500), ms(2_340), ms(3_000)]);
    }

    #[test]
    fn lrc_con_desfase() {
        let letra = Letra::desde_texto("[offset:+500]\n[00:00.20]A\n[00:10.00]B").unwrap();
        let inicios: Vec<Duration> = match &letra {
            Letra::Sincronizada(lineas) => lineas.iter().map(|l| l.inicio).collect(),
            Letra::Plana(_) => panic!("debería ser sincronizada"),
        };
        assert_eq!(inicios, [ms(0), ms(9_500)]);
    }

    #[test]
    fn linea_mal_formada_no_invalida_el_resto() {
        let letra =
            Letra::desde_texto("[00:01.00]Bien\n[00:02.00]Mal [x:y]\n[00:03.00]Bien").unwrap();
        assert_eq!(textos(&letra), ["Bien", "Bien"]);
    }

    #[test]
    fn texto_plano() {
        let texto = "\n\nPrimera estrofa\nsegunda línea\n\nOtra estrofa: [coro]\n\n";
        let letra = Letra::desde_texto(texto).unwrap();

        assert_eq!(
            letra,
            Letra::Plana(vec![
                "Primera estrofa".into(),
                "segunda línea".into(),
                String::new(),
                "Otra estrofa: [coro]".into(),
            ])
        );
        assert!(!letra.es_sincronizada());
        assert_eq!(letra.linea_en(ms(60_000)), None);
    }

    #[test]
    fn texto_plano_conserva_encabezados_con_corchetes() {
        let texto = "[Verso 1: Ana]\nPrimera línea\n\n[Coro: Ana y Luis]\nEstribillo";
        let letra = Letra::desde_texto(texto).unwrap();

        assert_eq!(
            textos(&letra),
            [
                "[Verso 1: Ana]",
                "Primera línea",
                "",
                "[Coro: Ana y Luis]",
                "Estribillo"
            ]
        );
    }

    #[test]
    fn texto_vacio_no_es_letra() {
        assert_eq!(Letra::desde_texto(""), None);
        assert_eq!(Letra::desde_texto("  \n\n "), None);
    }

    #[test]
    fn linea_en_busca_la_linea_activa() {
        let letra =
            Letra::desde_texto("[00:05.00]A\n[00:10.00]B\n[00:10.00]C\n[00:20.00]D").unwrap();

        assert_eq!(letra.linea_en(ms(0)), None);
        assert_eq!(letra.linea_en(ms(4_999)), None);
        assert_eq!(letra.linea_en(ms(5_000)), Some(0));
        assert_eq!(letra.linea_en(ms(9_999)), Some(0));
        // Con la misma marca gana la última línea.
        assert_eq!(letra.linea_en(ms(10_000)), Some(2));
        assert_eq!(letra.linea_en(ms(19_999)), Some(2));
        assert_eq!(letra.linea_en(ms(20_000)), Some(3));
        assert_eq!(letra.linea_en(Duration::from_secs(3_600)), Some(3));
    }

    #[test]
    fn decodifica_utf16_y_latin1() {
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("Canción".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(decodificar(&utf16), "Canción");
        assert_eq!(decodificar(b"Canci\xF3n con e\xF1e"), "Canción con eñe");
        assert_eq!(decodificar("Canción".as_bytes()), "Canción");
    }

    #[test]
    fn cargar_prefiere_el_lrc() {
        let carpeta = Carpeta::nueva("lrc");
        let audio = carpeta.0.join("tema.mp3");
        fs::write(&audio, b"no es audio").unwrap();
        fs::write(carpeta.0.join("tema.lrc"), "[00:01.00]Desde el lrc").unwrap();

        let letra = cargar(&audio).unwrap();
        assert_eq!(textos(&letra), ["Desde el lrc"]);
    }

    #[test]
    fn cargar_encuentra_el_lrc_sin_distinguir_mayusculas() {
        let carpeta = Carpeta::nueva("mayusculas");
        let audio = carpeta.0.join("Tema.mp3");
        fs::write(&audio, b"no es audio").unwrap();
        fs::write(carpeta.0.join("tema.LRC"), "[00:01.00]Con otras mayúsculas").unwrap();
        fs::write(carpeta.0.join("otro.lrc"), "[00:01.00]De otra canción").unwrap();

        let letra = cargar(&audio).unwrap();
        assert_eq!(textos(&letra), ["Con otras mayúsculas"]);
    }

    #[test]
    fn cargar_sin_letra_devuelve_none() {
        let carpeta = Carpeta::nueva("sin-letra");
        let audio = carpeta.0.join("tema.mp3");
        fs::write(&audio, b"no es audio").unwrap();

        assert_eq!(cargar(&audio), None);
        assert_eq!(cargar(&carpeta.0.join("no-existe.mp3")), None);
    }

    #[test]
    fn cargar_letra_embebida_uslt() {
        use lofty::config::WriteOptions;
        use lofty::tag::{Tag, TagExt, TagType};

        let carpeta = Carpeta::nueva("uslt");
        let audio = carpeta.0.join("tema.mp3");

        // Tres cuadros MPEG-1 capa III en silencio (128 kbps, 44,1 kHz, 417 bytes cada uno).
        let mut cuadro = vec![0u8; 417];
        cuadro[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x64]);
        fs::write(&audio, cuadro.repeat(3)).unwrap();

        let mut etiqueta = Tag::new(TagType::Id3v2);
        etiqueta.insert_text(
            ItemKey::UnsyncLyrics,
            "Letra embebida\nsegunda línea".into(),
        );
        etiqueta
            .save_to_path(&audio, WriteOptions::default())
            .unwrap();

        let letra = cargar(&audio).unwrap();
        assert_eq!(
            letra,
            Letra::Plana(vec!["Letra embebida".into(), "segunda línea".into()])
        );
    }
}
