//! Onda: reproductor de música ligero en Rust y Slint.

mod app;
pub mod biblioteca;
mod config;
mod estado;
mod historial;
pub mod letras;
mod me_gusta;
pub mod reproductor;
mod vistas;

slint::include_modules!();

/// Crea la ventana principal, carga la biblioteca y ejecuta el bucle de eventos hasta que
/// se cierra. Al salir guarda las preferencias.
pub fn run() {
    let ventana = VentanaPrincipal::new().expect("no se pudo crear la ventana principal");
    conectar_ventana(&ventana);
    let cerrar = app::iniciar(&ventana);

    ventana
        .run()
        .expect("falló el bucle de eventos de la ventana principal");
    cerrar();
}

/// Botones de la barra de título propia. El arrastre y el cambio de tamaño los hace Slint
/// (`WindowMoveArea` y `resize-border-width`).
fn conectar_ventana(ventana: &VentanaPrincipal) {
    let v = ventana.as_weak();
    ventana.on_minimizar(move || {
        if let Some(v) = v.upgrade() {
            v.window().set_minimized(true);
        }
    });

    let v = ventana.as_weak();
    ventana.on_alternar_maximizar(move || {
        if let Some(v) = v.upgrade() {
            let ventana = v.window();
            ventana.set_maximized(!ventana.is_maximized());
        }
    });

    let v = ventana.as_weak();
    ventana.on_cerrar(move || {
        if let Some(v) = v.upgrade() {
            // Ocultar la única ventana termina el bucle de eventos.
            let _ = v.hide();
        }
    });
}

/// Entrada de Android: inicializa el backend android-activity de Slint y arranca la app.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("no se pudo iniciar el backend de Android");
    run();
}
