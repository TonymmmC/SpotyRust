//! Punto de entrada de escritorio.

// En Windows, sin consola en compilaciones release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    onda::run();
}
