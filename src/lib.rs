//! Onda: reproductor de música ligero en Rust y Slint.

pub mod biblioteca;
mod estado;
pub mod letras;
mod muestra;
pub mod reproductor;

use std::cell::RefCell;
use std::rc::Rc;

use estado::EstadoUi;

slint::include_modules!();

/// Crea la ventana principal con los datos de muestra y ejecuta el bucle de eventos
/// hasta que se cierra.
pub fn run() {
    let ventana = VentanaPrincipal::new().expect("no se pudo crear la ventana principal");
    ventana.set_accesos(muestra::accesos());
    ventana.set_recientes(muestra::recientes());
    ventana.set_listas(muestra::listas());

    let estado = Rc::new(RefCell::new(muestra::estado()));
    mostrar(&ventana, &estado.borrow());
    conectar_controles(&ventana, &estado);
    conectar_ventana(&ventana);

    ventana
        .run()
        .expect("falló el bucle de eventos de la ventana principal");
}

/// Copia el estado a las propiedades de la ventana.
fn mostrar(ventana: &VentanaPrincipal, estado: &EstadoUi) {
    ventana.set_actual(estado.reproduciendo_ui());
    ventana.set_chip_activo(estado.chip);
}

/// Aplica un cambio al estado y lo vuelve a mostrar.
fn actualizar(
    ventana: &slint::Weak<VentanaPrincipal>,
    estado: &Rc<RefCell<EstadoUi>>,
    cambio: impl FnOnce(&mut EstadoUi),
) {
    let mut estado = estado.borrow_mut();
    cambio(&mut estado);
    if let Some(ventana) = ventana.upgrade() {
        mostrar(&ventana, &estado);
    }
}

/// Cada callback de la interfaz cambia el estado en Rust; la UI no guarda estado propio.
fn conectar_controles(ventana: &VentanaPrincipal, estado: &Rc<RefCell<EstadoUi>>) {
    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_alternar_reproduccion(move || actualizar(&v, &e, EstadoUi::alternar_reproduccion));

    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_alternar_aleatorio(move || actualizar(&v, &e, EstadoUi::alternar_aleatorio));

    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_ciclar_repetir(move || actualizar(&v, &e, EstadoUi::ciclar_repetir));

    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_buscar(move |fraccion| actualizar(&v, &e, |e| e.buscar(fraccion)));

    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_cambiar_volumen(move |volumen| actualizar(&v, &e, |e| e.cambiar_volumen(volumen)));

    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_alternar_silencio(move || actualizar(&v, &e, EstadoUi::alternar_silencio));

    let (v, e) = (ventana.as_weak(), estado.clone());
    ventana.on_chip_elegido(move |indice| actualizar(&v, &e, |e| e.elegir_chip(indice)));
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
