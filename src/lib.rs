//! Onda: reproductor de música ligero en Rust y Slint.

pub mod biblioteca;
pub mod letras;
mod muestra;
pub mod reproductor;

slint::include_modules!();

/// Crea la ventana principal con los datos de muestra y ejecuta el bucle de eventos
/// hasta que se cierra.
pub fn run() {
    let ventana = VentanaPrincipal::new().expect("no se pudo crear la ventana principal");
    ventana.set_accesos(muestra::accesos());
    ventana.set_recientes(muestra::recientes());
    ventana.set_listas(muestra::listas());
    ventana.set_actual(muestra::actual());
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
