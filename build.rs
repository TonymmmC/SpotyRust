//! Compila la interfaz Slint a código Rust en tiempo de compilación.

fn main() {
    slint_build::compile("ui/app.slint").expect("no se pudo compilar ui/app.slint");
}
