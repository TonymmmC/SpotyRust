//! Onda: reproductor de música ligero en Rust y Slint.

slint::include_modules!();

/// Crea la ventana principal y ejecuta el bucle de eventos hasta que se cierra.
pub fn run() {
    let ventana = VentanaPrincipal::new().expect("no se pudo crear la ventana principal");
    ventana
        .run()
        .expect("falló el bucle de eventos de la ventana principal");
}

/// Entrada de Android: inicializa el backend android-activity de Slint y arranca la app.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("no se pudo iniciar el backend de Android");
    run();
}
