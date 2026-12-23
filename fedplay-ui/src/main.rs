//! Fedplay - Reprodutor de áudio para Fedora
//!
//! Aplicação principal com interface GTK4 + Libadwaita

mod app;
mod artwork;
mod background;
mod i18n;
mod theme;
mod views;
mod widgets;

use app::FedplayApp;
use gtk4::gio::prelude::*;
use libadwaita as adw;

fn main() {
    i18n::initialize();
    // Criar aplicação Adwaita
    let app = adw::Application::builder()
        .application_id("com.github.fedplay.Fedplay")
        .build();

    app.connect_activate(|app| match FedplayApp::new(app) {
        Ok(fedplay_app) => fedplay_app.build_ui(),
        Err(error) => {
            eprintln!("Erro ao iniciar FedPlay: {error}");
        }
    });

    app.run();
}
