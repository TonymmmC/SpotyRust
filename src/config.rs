//! Preferencias del usuario en `config.json` y lectura y escritura de los archivos JSON
//! del directorio de configuración (`config.json`, `historial.json`, `me_gusta.json`).

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::reproductor::ModoRepetir;

/// Nombre del archivo de preferencias.
pub const ARCHIVO: &str = "config.json";

/// Volumen al empezar sin `config.json`.
const VOLUMEN_INICIAL: f32 = 0.7;

/// Preferencias que se conservan entre sesiones. Los campos que faltan en el archivo toman
/// su valor por defecto, así que un `config.json` antiguo sigue valiendo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Carpeta de música elegida; `None` usa la carpeta Música del sistema.
    pub carpeta: Option<PathBuf>,
    /// Volumen entre 0 y 1.
    pub volumen: f32,
    pub silenciado: bool,
    pub aleatorio: bool,
    #[serde(with = "repetir_json")]
    pub repetir: ModoRepetir,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            carpeta: None,
            volumen: VOLUMEN_INICIAL,
            silenciado: false,
            aleatorio: false,
            repetir: ModoRepetir::Apagado,
        }
    }
}

impl Config {
    /// Recorta los valores fuera de rango que pudiera traer un archivo editado a mano.
    pub fn saneada(mut self) -> Self {
        self.volumen = if self.volumen.is_finite() {
            self.volumen.clamp(0.0, 1.0)
        } else {
            VOLUMEN_INICIAL
        };
        self
    }
}

/// `ModoRepetir` como texto en el JSON: "apagado", "lista" o "cancion".
mod repetir_json {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::reproductor::ModoRepetir;

    pub fn serialize<S: Serializer>(modo: &ModoRepetir, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match modo {
            ModoRepetir::Apagado => "apagado",
            ModoRepetir::Lista => "lista",
            ModoRepetir::Cancion => "cancion",
        })
    }

    /// Un valor desconocido cuenta como apagado en lugar de invalidar todo el archivo.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<ModoRepetir, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "lista" => ModoRepetir::Lista,
            "cancion" => ModoRepetir::Cancion,
            _ => ModoRepetir::Apagado,
        })
    }
}

/// Carpetas donde la app guarda sus archivos.
#[derive(Debug, Clone)]
pub struct Rutas {
    /// `config.json`, `historial.json` y `me_gusta.json`.
    pub config: PathBuf,
    /// Caché de la biblioteca (`biblioteca.json` y portadas).
    pub cache: PathBuf,
}

impl Rutas {
    /// Directorios de configuración y caché del sistema, en una subcarpeta `onda`.
    /// Si el sistema no los da, se usa la carpeta temporal.
    pub fn del_sistema() -> Self {
        let base = |dir: Option<PathBuf>| dir.unwrap_or_else(std::env::temp_dir).join("onda");
        Self {
            config: base(dirs::config_dir()),
            cache: base(dirs::cache_dir()),
        }
    }
}

/// Lee un JSON. Si no existe devuelve el valor por defecto; si no se puede leer, también,
/// y lo registra en la salida de errores.
pub fn leer_json<T: DeserializeOwned + Default>(ruta: &Path) -> T {
    match fs::read_to_string(ruta) {
        Ok(texto) => serde_json::from_str(&texto).unwrap_or_else(|error| {
            eprintln!("onda: {} ilegible, se ignora: {error}", ruta.display());
            T::default()
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => T::default(),
        Err(error) => {
            eprintln!("onda: no se pudo leer {}: {error}", ruta.display());
            T::default()
        }
    }
}

/// Escribe un JSON en un archivo temporal y lo renombra, para no dejarlo a medias.
pub fn guardar_json<T: Serialize>(ruta: &Path, valor: &T) -> io::Result<()> {
    if let Some(carpeta) = ruta.parent() {
        fs::create_dir_all(carpeta)?;
    }
    let temporal = ruta.with_extension("json.tmp");
    let texto = serde_json::to_string_pretty(valor).map_err(io::Error::other)?;
    let mut archivo = fs::File::create(&temporal)?;
    archivo.write_all(texto.as_bytes())?;
    archivo.sync_all()?;
    drop(archivo);
    fs::rename(&temporal, ruta)
}

/// Igual que [`guardar_json`], pero solo registra el error: perder una preferencia no debe
/// interrumpir la reproducción.
pub fn guardar_o_avisar<T: Serialize>(ruta: &Path, valor: &T) {
    if let Err(error) = guardar_json(ruta, valor) {
        eprintln!("onda: no se pudo guardar {}: {error}", ruta.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archivo_vacio_o_parcial_usa_valores_por_defecto() {
        let vacia: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(vacia, Config::default());

        let parcial: Config = serde_json::from_str(r#"{"aleatorio": true}"#).unwrap();
        assert!(parcial.aleatorio);
        assert_eq!(parcial.volumen, VOLUMEN_INICIAL);
        assert_eq!(parcial.repetir, ModoRepetir::Apagado);
    }

    #[test]
    fn ida_y_vuelta_conserva_todo() {
        let config = Config {
            carpeta: Some(PathBuf::from("/música/discos")),
            volumen: 0.25,
            silenciado: true,
            aleatorio: true,
            repetir: ModoRepetir::Cancion,
        };
        let texto = serde_json::to_string(&config).unwrap();
        assert!(texto.contains(r#""repetir":"cancion""#), "{texto}");
        assert_eq!(serde_json::from_str::<Config>(&texto).unwrap(), config);
    }

    #[test]
    fn valores_fuera_de_rango_se_corrigen() {
        let config: Config =
            serde_json::from_str(r#"{"volumen": 3.5, "repetir": "otro"}"#).unwrap();
        let config = config.saneada();
        assert_eq!(config.volumen, 1.0);
        assert_eq!(config.repetir, ModoRepetir::Apagado);
    }

    #[test]
    fn guardar_y_leer_json() {
        let carpeta = std::env::temp_dir().join(format!("onda-config-test-{}", std::process::id()));
        let ruta = carpeta.join("sub").join(ARCHIVO);
        let _ = fs::remove_dir_all(&carpeta);

        assert_eq!(leer_json::<Config>(&ruta), Config::default());
        let config = Config {
            volumen: 0.4,
            ..Config::default()
        };
        guardar_json(&ruta, &config).unwrap();
        assert_eq!(leer_json::<Config>(&ruta), config);
        assert!(!ruta.with_extension("json.tmp").exists());

        fs::write(&ruta, "{ roto").unwrap();
        assert_eq!(leer_json::<Config>(&ruta), Config::default());
        let _ = fs::remove_dir_all(&carpeta);
    }
}
