# Onda

Reproductor de música ligero escrito en Rust con [Slint](https://slint.dev), para escritorio
(Windows y Linux) y Android, con bajo consumo de RAM. Diseño en [docs/DISENO.md](docs/DISENO.md)
y plan de trabajo en [docs/TAREAS.md](docs/TAREAS.md).

## Compilar

Requiere Rust estable (edición 2024).

```sh
cargo run              # depuración
cargo build --release  # binario optimizado en target/release/onda
cargo test             # pruebas del estado de la interfaz
```

En Linux, compilar requiere las cabeceras de fontconfig (`libfontconfig1-dev` en Debian y
Ubuntu); ejecutar en X11 requiere además `libxkbcommon-x11-0`.

### Android

Con el NDK instalado y [cargo-ndk](https://github.com/bbqsrc/cargo-ndk):

```sh
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a check
```

Por ahora solo se comprueba que compila; el empaquetado del APK llega en la tarea 08.
