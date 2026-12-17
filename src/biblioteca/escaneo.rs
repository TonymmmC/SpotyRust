//! Recorrido de carpetas y escaneo completo (I/O), en el hilo actual o en uno propio.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

use super::cache::{self, Entrada, Huella};
use super::pista::Pista;
use super::{Biblioteca, ErrorArchivo, indice, lector, portadas};

/// Extensiones de audio que se escanean (sin distinguir mayúsculas).
pub const EXTENSIONES: [&str; 6] = ["mp3", "flac", "ogg", "opus", "m4a", "wav"];

/// Avance del escaneo: archivos de audio procesados del total encontrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progreso {
    pub procesados: usize,
    pub total: usize,
}

/// Escaneo en curso en su propio hilo.
pub struct Escaneo {
    /// Recibe el progreso; se cierra cuando el escaneo termina.
    pub progreso: Receiver<Progreso>,
    hilo: JoinHandle<Biblioteca>,
}

impl Escaneo {
    /// Espera a que termine y devuelve la biblioteca. `Err` solo si el hilo entró en pánico.
    pub fn esperar(self) -> thread::Result<Biblioteca> {
        self.hilo.join()
    }

    /// El escaneo ya terminó y [`Escaneo::esperar`] no bloquea.
    pub fn terminado(&self) -> bool {
        self.hilo.is_finished()
    }
}

/// Escanea `raiz` recursivamente usando la caché de `cache` en el hilo actual.
pub fn escanear(raiz: &Path, cache: &Path) -> Biblioteca {
    escanear_con_progreso(raiz, cache, |_| {})
}

/// Escanea en un hilo propio. El progreso llega por [`Escaneo::progreso`]; el resultado,
/// con [`Escaneo::esperar`]. Falla solo si el sistema no puede crear el hilo.
pub fn escanear_en_hilo(raiz: PathBuf, cache: PathBuf) -> io::Result<Escaneo> {
    let (emisor, progreso) = mpsc::channel();
    let hilo = thread::Builder::new()
        .name("escaneo-biblioteca".into())
        .spawn(move || {
            escanear_con_progreso(&raiz, &cache, |avance| {
                // Si nadie escucha el progreso, el escaneo sigue igual.
                let _ = emisor.send(avance);
            })
        })?;
    Ok(Escaneo { progreso, hilo })
}

/// Biblioteca guardada en la caché para las pistas bajo `raiz`, sin leer la música ni
/// comprobar los archivos: sirve para mostrarla al instante mientras corre el escaneo.
/// Sin caché, o si no se puede leer, devuelve una biblioteca vacía.
pub fn cargar_cache(raiz: &Path, cache: &Path) -> Biblioteca {
    let ruta_cache = cache.join(cache::ARCHIVO);
    let (entradas, errores) = match cache::cargar(&ruta_cache) {
        Ok(entradas) => (entradas, Vec::new()),
        Err(mensaje) => (
            HashMap::new(),
            vec![ErrorArchivo {
                ruta: ruta_cache,
                mensaje,
            }],
        ),
    };
    let mut pistas: Vec<Pista> = entradas
        .into_values()
        .map(|entrada| entrada.pista)
        .filter(|pista| pista.ruta.starts_with(raiz))
        .collect();
    pistas.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    let (albumes, artistas) = indice::agrupar(&pistas);
    Biblioteca {
        pistas,
        albumes,
        artistas,
        errores,
    }
}

fn escanear_con_progreso(
    raiz: &Path,
    cache: &Path,
    mut avisar: impl FnMut(Progreso),
) -> Biblioteca {
    let mut errores = Vec::new();
    let Listado { archivos, fallidas } = listar(raiz, &mut errores);
    let total = archivos.len();
    avisar(Progreso {
        procesados: 0,
        total,
    });

    let ruta_cache = cache.join(cache::ARCHIVO);
    let mut previas = cache::cargar(&ruta_cache).unwrap_or_else(|mensaje| {
        errores.push(ErrorArchivo {
            ruta: ruta_cache.clone(),
            mensaje,
        });
        HashMap::new()
    });

    let mut portadas_listas = HashSet::new();
    let mut entradas = Vec::with_capacity(total);
    for (posicion, ruta) in archivos.into_iter().enumerate() {
        let previa = previas.remove(&ruta);
        match procesar(ruta, previa, cache, &mut portadas_listas, &mut errores) {
            Ok(entrada) => entradas.push(entrada),
            Err(error) => errores.push(error),
        }
        avisar(Progreso {
            procesados: posicion + 1,
            total,
        });
    }

    // Si la raíz no se pudo leer (tarjeta SD o USB sin montar), la caché queda como estaba.
    // Si falló una subcarpeta, se conservan sus entradas previas para no releerla entera
    // cuando vuelva; no entran en la biblioteca porque ahora no se pueden abrir.
    let raiz_fallida = fallidas.iter().any(|carpeta| carpeta == raiz);
    if !raiz_fallida {
        let conservadas = conservar_bajo(previas, &fallidas);
        let pistas_nuevas = entradas.len();
        entradas.extend(conservadas);
        if let Err(mensaje) = cache::guardar(&ruta_cache, &entradas) {
            errores.push(ErrorArchivo {
                ruta: ruta_cache,
                mensaje,
            });
        }
        entradas.truncate(pistas_nuevas);
    }

    let pistas: Vec<Pista> = entradas.into_iter().map(|entrada| entrada.pista).collect();
    let (albumes, artistas) = indice::agrupar(&pistas);
    Biblioteca {
        pistas,
        albumes,
        artistas,
        errores,
    }
}

/// Devuelve la entrada de un archivo: la de la caché si sigue vigente, si no la lee.
fn procesar(
    ruta: PathBuf,
    previa: Option<Entrada>,
    cache: &Path,
    portadas_listas: &mut HashSet<String>,
    errores: &mut Vec<ErrorArchivo>,
) -> Result<Entrada, ErrorArchivo> {
    let error = |ruta: &Path, mensaje: String| ErrorArchivo {
        ruta: ruta.to_path_buf(),
        mensaje,
    };
    let metadatos = fs::metadata(&ruta).map_err(|e| error(&ruta, e.to_string()))?;
    let huella = Huella::de(&metadatos);

    if let Some(previa) = previa
        && previa.huella.vigente(&huella)
        && (!previa.pista.tiene_portada || portada_lista(&previa.pista, cache, portadas_listas))
    {
        return Ok(previa);
    }

    let lectura = lector::leer(&ruta).map_err(|mensaje| error(&ruta, mensaje))?;
    let mut pista = Pista::desde_etiquetas(ruta, lectura.etiquetas);
    if let Some(datos) = lectura.portada {
        let id = portadas::id_portada(pista.artista_del_album(), &pista.album);
        pista.tiene_portada = portada_lista(&pista, cache, portadas_listas)
            || match portadas::guardar(cache, &id, &datos) {
                Ok(()) => {
                    portadas_listas.insert(id);
                    true
                }
                Err(mensaje) => {
                    errores.push(error(&pista.ruta, mensaje));
                    false
                }
            };
        // `datos` se libera aquí: la imagen original no se conserva.
    }
    Ok(Entrada { huella, pista })
}

/// Entradas previas de la caché que están dentro de alguna carpeta que no se pudo leer.
fn conservar_bajo(previas: HashMap<PathBuf, Entrada>, fallidas: &[PathBuf]) -> Vec<Entrada> {
    let mut conservadas: Vec<Entrada> = previas
        .into_values()
        .filter(|entrada| {
            fallidas
                .iter()
                .any(|carpeta| entrada.pista.ruta.starts_with(carpeta))
        })
        .collect();
    conservadas.sort_by(|a, b| a.pista.ruta.cmp(&b.pista.ruta));
    conservadas
}

/// La portada del álbum de la pista ya está guardada (se comprueba en disco una vez por álbum).
fn portada_lista(pista: &Pista, cache: &Path, portadas_listas: &mut HashSet<String>) -> bool {
    let id = portadas::id_portada(pista.artista_del_album(), &pista.album);
    if portadas_listas.contains(&id) {
        return true;
    }
    let existe = portadas::existe(cache, &id);
    if existe {
        portadas_listas.insert(id);
    }
    existe
}

/// Resultado de recorrer la raíz.
struct Listado {
    /// Archivos de audio, ordenados por ruta.
    archivos: Vec<PathBuf>,
    /// Carpetas que no se pudieron leer, o leer completas.
    fallidas: Vec<PathBuf>,
}

/// Archivos de audio bajo `raiz`. Ignora archivos y carpetas ocultos y no sigue enlaces a
/// carpetas (evita ciclos).
fn listar(raiz: &Path, errores: &mut Vec<ErrorArchivo>) -> Listado {
    let mut archivos = Vec::new();
    let mut fallidas = Vec::new();
    let mut pendientes = vec![raiz.to_path_buf()];
    while let Some(carpeta) = pendientes.pop() {
        let lectura = match fs::read_dir(&carpeta) {
            Ok(lectura) => lectura,
            Err(error) => {
                errores.push(ErrorArchivo {
                    ruta: carpeta.clone(),
                    mensaje: error.to_string(),
                });
                fallidas.push(carpeta);
                continue;
            }
        };
        for entrada in lectura {
            let entrada = match entrada {
                Ok(entrada) => entrada,
                Err(error) => {
                    // El listado de esta carpeta quedó incompleto.
                    errores.push(ErrorArchivo {
                        ruta: carpeta.clone(),
                        mensaje: error.to_string(),
                    });
                    if fallidas.last() != Some(&carpeta) {
                        fallidas.push(carpeta.clone());
                    }
                    continue;
                }
            };
            let ruta = entrada.path();
            if es_oculto(&entrada) {
                continue;
            }
            let tipo = match entrada.file_type() {
                Ok(tipo) => tipo,
                Err(error) => {
                    // Puede ser una carpeta: se trata como no leída.
                    errores.push(ErrorArchivo {
                        ruta: ruta.clone(),
                        mensaje: error.to_string(),
                    });
                    fallidas.push(ruta);
                    continue;
                }
            };
            if tipo.is_dir() {
                pendientes.push(ruta);
            } else if es_audio(&ruta) && (tipo.is_file() || ruta.is_file()) {
                archivos.push(ruta);
            }
        }
    }
    archivos.sort();
    Listado { archivos, fallidas }
}

/// La ruta tiene una de las [`EXTENSIONES`] de audio.
fn es_audio(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONES
                .iter()
                .any(|valida| extension.eq_ignore_ascii_case(valida))
        })
}

/// Nombre que empieza con punto o, en Windows, con el atributo de oculto.
fn es_oculto(entrada: &fs::DirEntry) -> bool {
    nombre_oculto(&entrada.file_name().to_string_lossy()) || atributo_oculto(entrada)
}

#[cfg(windows)]
fn atributo_oculto(entrada: &fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    entrada
        .metadata()
        .is_ok_and(|metadatos| metadatos.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

#[cfg(not(windows))]
fn atributo_oculto(_entrada: &fs::DirEntry) -> bool {
    false
}

fn nombre_oculto(nombre: &str) -> bool {
    nombre.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biblioteca::portadas::{Tamano, ruta_portada};
    use crate::biblioteca::{ALBUM_DESCONOCIDO, ARTISTA_DESCONOCIDO};
    use lofty::config::WriteOptions;
    use lofty::picture::{MimeType, Picture, PictureType};
    use lofty::tag::{Accessor, ItemKey, Tag, TagExt, TagType};
    use std::time::Duration;

    /// Carpeta temporal que se borra al salir del test.
    struct Temporal(PathBuf);

    impl Temporal {
        fn nueva(nombre: &str) -> Self {
            let ruta = std::env::temp_dir().join(format!("onda-{nombre}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&ruta);
            fs::create_dir_all(&ruta).unwrap();
            Self(ruta)
        }
    }

    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// WAV PCM de 16 bits, mono, 8000 Hz, con `muestras` muestras en silencio.
    fn escribir_wav(ruta: &Path, muestras: u32) {
        let datos = muestras * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + datos).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // canales
        bytes.extend_from_slice(&8000u32.to_le_bytes()); // frecuencia
        bytes.extend_from_slice(&16000u32.to_le_bytes()); // bytes por segundo
        bytes.extend_from_slice(&2u16.to_le_bytes()); // alineación
        bytes.extend_from_slice(&16u16.to_le_bytes()); // bits por muestra
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&datos.to_le_bytes());
        bytes.resize(bytes.len() + datos as usize, 0);
        if let Some(carpeta) = ruta.parent() {
            fs::create_dir_all(carpeta).unwrap();
        }
        fs::write(ruta, bytes).unwrap();
    }

    /// PNG de 400 × 200 de un solo color.
    fn png_rectangular() -> Vec<u8> {
        let imagen = image::RgbImage::from_pixel(400, 200, image::Rgb([200, 40, 40]));
        let mut bytes = Vec::new();
        imagen
            .write_to(&mut io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    fn etiquetar(ruta: &Path, titulo: &str, numero: u32, con_portada: bool) {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.set_title(titulo.into());
        tag.set_artist("Lago Norte".into());
        tag.set_album("Mareas".into());
        tag.insert_text(ItemKey::AlbumArtist, "Lago Norte".into());
        tag.set_track(numero);
        tag.insert_text(ItemKey::RecordingDate, "2019".into());
        tag.set_genre("Indie".into());
        if con_portada {
            tag.push_picture(
                Picture::unchecked(png_rectangular())
                    .pic_type(PictureType::CoverFront)
                    .mime_type(MimeType::Png)
                    .build(),
            );
        }
        tag.save_to_path(ruta, WriteOptions::default()).unwrap();
    }

    #[test]
    fn reconoce_extensiones_y_ocultos() {
        assert!(es_audio(Path::new("a/b.MP3")));
        assert!(es_audio(Path::new("b.flac")));
        assert!(es_audio(Path::new("c.Opus")));
        assert!(!es_audio(Path::new("portada.jpg")));
        assert!(!es_audio(Path::new("sin_extension")));
        assert!(!es_audio(Path::new("mp3")));
        assert!(nombre_oculto(".oculto.mp3"));
        assert!(!nombre_oculto("visible.mp3"));
    }

    #[test]
    fn escanea_valores_por_defecto_y_omite_ocultos_y_errores() {
        let musica = Temporal::nueva("defecto-musica");
        let cache = Temporal::nueva("defecto-cache");
        escribir_wav(&musica.0.join("Sin etiquetas.wav"), 8000);
        escribir_wav(&musica.0.join("sub/Otra.WAV"), 4000);
        escribir_wav(&musica.0.join(".oculta.wav"), 100);
        escribir_wav(&musica.0.join(".carpeta/dentro.wav"), 100);
        fs::write(musica.0.join("notas.txt"), "no es audio").unwrap();
        fs::write(musica.0.join("roto.mp3"), "no es un mp3").unwrap();

        let biblioteca = escanear(&musica.0, &cache.0);

        let titulos: Vec<_> = biblioteca
            .pistas
            .iter()
            .map(|p| p.titulo.as_str())
            .collect();
        assert_eq!(titulos, ["Sin etiquetas", "Otra"]);
        let pista = &biblioteca.pistas[0];
        assert_eq!(pista.artista, ARTISTA_DESCONOCIDO);
        assert_eq!(pista.album, ALBUM_DESCONOCIDO);
        assert_eq!(pista.duracion, Duration::from_secs(1));
        assert!(!pista.tiene_portada);
        assert_eq!(biblioteca.albumes.len(), 1);
        assert_eq!(biblioteca.albumes[0].pistas.len(), 2);
        assert_eq!(biblioteca.errores.len(), 1, "{:?}", biblioteca.errores);
        assert!(biblioteca.errores[0].ruta.ends_with("roto.mp3"));
        assert!(cache.0.join(cache::ARCHIVO).is_file());
    }

    #[test]
    fn lee_etiquetas_y_guarda_portadas_en_dos_tamanos() {
        let musica = Temporal::nueva("portadas-musica");
        let cache = Temporal::nueva("portadas-cache");
        for (numero, nombre) in [(2, "b.wav"), (1, "a.wav")] {
            let ruta = musica.0.join(nombre);
            escribir_wav(&ruta, 800);
            etiquetar(&ruta, &format!("Tema {numero}"), numero, true);
        }

        let biblioteca = escanear(&musica.0, &cache.0);
        assert!(biblioteca.errores.is_empty(), "{:?}", biblioteca.errores);
        let pista = &biblioteca.pistas[0];
        assert_eq!(pista.titulo, "Tema 1");
        assert_eq!(pista.artista, "Lago Norte");
        assert_eq!(pista.album, "Mareas");
        assert_eq!(pista.artista_album.as_deref(), Some("Lago Norte"));
        assert_eq!((pista.numero, pista.anio), (Some(1), Some(2019)));
        assert_eq!(pista.genero.as_deref(), Some("Indie"));
        assert!(pista.tiene_portada);

        let album = &biblioteca.albumes[0];
        assert_eq!(album.pistas, vec![0, 1]);
        let id = album.portada.as_deref().expect("el álbum tiene portada");
        for tamano in [Tamano::Pequena, Tamano::Grande] {
            let miniatura = image::open(ruta_portada(&cache.0, id, tamano)).unwrap();
            assert_eq!(
                (miniatura.width(), miniatura.height()),
                (tamano.lado(), tamano.lado())
            );
        }
        // Una portada por álbum, sin temporales.
        assert_eq!(fs::read_dir(cache.0.join("portadas")).unwrap().count(), 2);
    }

    #[test]
    fn la_cache_solo_relee_archivos_cambiados() {
        let musica = Temporal::nueva("incremental-musica");
        let cache = Temporal::nueva("incremental-cache");
        let igual = musica.0.join("igual.wav");
        let cambia = musica.0.join("cambia.wav");
        let borrada = musica.0.join("borrada.wav");
        escribir_wav(&igual, 800);
        escribir_wav(&cambia, 800);
        escribir_wav(&borrada, 800);
        assert_eq!(escanear(&musica.0, &cache.0).pistas.len(), 3);

        // Se marca la caché: si un archivo no se relee, conserva el título marcado.
        let ruta_cache = cache.0.join(cache::ARCHIVO);
        let mut entradas: Vec<Entrada> =
            cache::cargar(&ruta_cache).unwrap().into_values().collect();
        for entrada in &mut entradas {
            entrada.pista.titulo = "desde la caché".into();
        }
        cache::guardar(&ruta_cache, &entradas).unwrap();

        // Otro tamaño: se relee.
        escribir_wav(&cambia, 1600);
        fs::remove_file(&borrada).unwrap();
        escribir_wav(&musica.0.join("nueva.wav"), 800);

        let biblioteca = escanear(&musica.0, &cache.0);
        assert!(biblioteca.errores.is_empty(), "{:?}", biblioteca.errores);
        let titulo_de = |ruta: &Path| {
            biblioteca
                .pistas
                .iter()
                .find(|pista| pista.ruta == ruta)
                .map(|pista| pista.titulo.clone())
        };
        assert_eq!(titulo_de(&igual).as_deref(), Some("desde la caché"));
        assert_eq!(titulo_de(&cambia).as_deref(), Some("cambia"));
        assert_eq!(
            titulo_de(&musica.0.join("nueva.wav")).as_deref(),
            Some("nueva")
        );
        assert_eq!(titulo_de(&borrada), None);
        assert_eq!(biblioteca.pistas.len(), 3);

        // La caché nueva ya no tiene el archivo borrado.
        let guardada = cache::cargar(&ruta_cache).unwrap();
        assert_eq!(guardada.len(), 3);
        assert!(!guardada.contains_key(&borrada));
    }

    #[test]
    fn cargar_cache_devuelve_lo_escaneado_bajo_la_raiz() {
        let musica = Temporal::nueva("cargar-cache-musica");
        let cache = Temporal::nueva("cargar-cache-cache");
        assert!(cargar_cache(&musica.0, &cache.0).pistas.is_empty());

        escribir_wav(&musica.0.join("b.wav"), 800);
        escribir_wav(&musica.0.join("sub/a.wav"), 800);
        let escaneada = escanear(&musica.0, &cache.0);
        assert_eq!(escaneada.pistas.len(), 2);

        let guardada = cargar_cache(&musica.0, &cache.0);
        assert_eq!(guardada.pistas, escaneada.pistas);
        assert_eq!(guardada.albumes, escaneada.albumes);
        assert_eq!(guardada.artistas, escaneada.artistas);

        // Otra carpeta de música no ve las pistas de esta.
        let otra = musica.0.join("sub");
        assert_eq!(cargar_cache(&otra, &cache.0).pistas.len(), 1);
        assert!(cargar_cache(&cache.0, &cache.0).pistas.is_empty());
    }

    #[test]
    fn la_cache_relee_si_faltan_las_portadas() {
        let musica = Temporal::nueva("sin-portadas-musica");
        let cache = Temporal::nueva("sin-portadas-cache");
        let ruta = musica.0.join("a.wav");
        escribir_wav(&ruta, 800);
        etiquetar(&ruta, "Tema 1", 1, true);
        let id = escanear(&musica.0, &cache.0).albumes[0]
            .portada
            .clone()
            .unwrap();

        fs::remove_dir_all(cache.0.join("portadas")).unwrap();
        let biblioteca = escanear(&musica.0, &cache.0);
        assert_eq!(biblioteca.albumes[0].portada.as_deref(), Some(id.as_str()));
        assert!(portadas::existe(&cache.0, &id));
    }

    #[test]
    fn escanea_en_hilo_e_informa_progreso() {
        let musica = Temporal::nueva("hilo-musica");
        let cache = Temporal::nueva("hilo-cache");
        for nombre in ["1.wav", "2.wav", "3.wav"] {
            escribir_wav(&musica.0.join(nombre), 80);
        }
        let escaneo = escanear_en_hilo(musica.0.clone(), cache.0.clone()).unwrap();
        let avances: Vec<Progreso> = escaneo.progreso.iter().collect();
        let biblioteca = escaneo.esperar().unwrap();
        assert_eq!(biblioteca.pistas.len(), 3);
        let procesados: Vec<usize> = avances.iter().map(|a| a.procesados).collect();
        assert_eq!(procesados, [0, 1, 2, 3]);
        assert!(avances.iter().all(|a| a.total == 3));
    }

    #[test]
    fn raiz_sin_montar_no_pisa_la_cache() {
        let base = Temporal::nueva("sin-montar");
        let musica = base.0.join("musica");
        let cache = base.0.join("cache");
        escribir_wav(&musica.join("a.wav"), 80);
        escribir_wav(&musica.join("sub/b.wav"), 80);
        assert_eq!(escanear(&musica, &cache).pistas.len(), 2);
        let ruta_cache = cache.join(cache::ARCHIVO);
        let antes = fs::read(&ruta_cache).unwrap();

        // La raíz desaparece (tarjeta SD retirada): biblioteca vacía, caché intacta.
        fs::rename(&musica, base.0.join("retirada")).unwrap();
        let biblioteca = escanear(&musica, &cache);
        assert!(biblioteca.pistas.is_empty());
        assert_eq!(biblioteca.errores.len(), 1);
        assert_eq!(fs::read(&ruta_cache).unwrap(), antes);

        // Vuelve: se reutiliza la caché.
        fs::rename(base.0.join("retirada"), &musica).unwrap();
        assert_eq!(escanear(&musica, &cache).pistas.len(), 2);
    }

    #[test]
    fn conserva_entradas_bajo_carpetas_fallidas() {
        let entrada = |ruta: &str| Entrada {
            huella: Huella {
                tamano: 1,
                modificado: Some((1, 0)),
            },
            pista: Pista::desde_etiquetas(PathBuf::from(ruta), Default::default()),
        };
        let previas: HashMap<PathBuf, Entrada> = [
            "m/usb/b.mp3",
            "m/usb/a.mp3",
            "m/borrada.mp3",
            "m/usb2/c.mp3",
        ]
        .into_iter()
        .map(|ruta| (PathBuf::from(ruta), entrada(ruta)))
        .collect();
        let conservadas = conservar_bajo(previas, &[PathBuf::from("m/usb")]);
        let rutas: Vec<_> = conservadas.iter().map(|e| e.pista.ruta.clone()).collect();
        assert_eq!(
            rutas,
            [PathBuf::from("m/usb/a.mp3"), PathBuf::from("m/usb/b.mp3")]
        );
    }

    #[test]
    fn raiz_inexistente_se_registra_sin_panico() {
        let cache = Temporal::nueva("inexistente-cache");
        let raiz = cache.0.join("no-existe");
        let biblioteca = escanear(&raiz, &cache.0);
        assert!(biblioteca.pistas.is_empty());
        assert_eq!(biblioteca.errores.len(), 1);
        assert_eq!(biblioteca.errores[0].ruta, raiz);
    }
}
