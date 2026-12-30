//! Fedplay - Reprodutor de áudio para Fedora
//!
//! Aplicação principal com interface GTK4 + Libadwaita

mod app;
mod artwork;
mod background;
mod file_chooser;
mod i18n;
mod notifications;
mod online_search;
mod theme;
mod views;
mod widgets;

use app::FedplayApp;
use gtk4::prelude::*;
use libadwaita as adw;

fn main() {
    i18n::initialize();
    // Criar aplicação Adwaita
    let app = adw::Application::builder()
        .application_id("com.github.fedplay.Fedplay")
        .build();

    let show_player = gtk4::gio::SimpleAction::new("show-player", None);
    let weak_app = app.downgrade();
    show_player.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade() {
            app.activate();
        }
    });
    app.add_action(&show_player);
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        match FedplayApp::new(app) {
            Ok(fedplay_app) => fedplay_app.build_ui(),
            Err(error) => eprintln!("Erro ao iniciar FedPlay: {error}"),
        }
    });

    app.run();
}
