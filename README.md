# Onda

Reproductor de música ligero escrito en Rust con [Slint](https://slint.dev), para escritorio
(Windows y Linux) y Android, con bajo consumo de RAM. Diseño en [docs/DISENO.md](docs/DISENO.md)
y plan de trabajo en [docs/TAREAS.md](docs/TAREAS.md).

## Uso

Al iniciar, Onda muestra la biblioteca guardada y vuelve a escanear la carpeta de música en
segundo plano. La carpeta es la del sistema (Música) hasta que se elige otra en el menú `⋯`
de la barra superior ("Elegir carpeta"). Espacio reproduce o pausa.

Preferencias (`config.json`), historial y "Me gusta" se guardan en la carpeta de configuración
del sistema, en `onda/` (`~/.config/onda` en Linux, `%APPDATA%\onda` en Windows); la caché de
la biblioteca y las miniaturas de portada, en la carpeta de caché (`~/.cache/onda`,
`%LOCALAPPDATA%\onda`). Los archivos de música nunca se modifican.

## Compilar

Requiere Rust estable (edición 2024).

```sh
cargo run              # depuración
cargo build --release  # binario optimizado en target/release/onda
cargo test             # pruebas
```

En Linux, compilar requiere las cabeceras de fontconfig y ALSA (`libfontconfig1-dev` y
`libasound2-dev` en Debian y Ubuntu); ejecutar en X11 requiere además `libxkbcommon-x11-0`.

### Android

Con el SDK (plataforma android-35 y build-tools), el NDK y
[cargo-apk](https://github.com/rust-mobile/cargo-apk):

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --lib  # APK de depuración en target/debug/apk/onda.apk
```

CI compila el APK arm64 de depuración y lo sube como artifact (`onda-debug-arm64-apk`).
