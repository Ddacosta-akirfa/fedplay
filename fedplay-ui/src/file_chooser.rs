//! Diálogos nativos GTK. GTK usa o portal FileChooser quando está disponível.
use gtk4::prelude::*;
use libadwaita::prelude::*;

pub fn dialog(title: &str) -> gtk4::FileDialog {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(&crate::i18n::tr(title));
    dialog.set_modal(true);
    dialog
}

/// Distingue o cancelamento de uma falha do seletor.
pub fn report_error(error: &gtk4::glib::Error) {
    if error.matches(gtk4::DialogError::Dismissed)
        || error.matches(gtk4::gio::IOErrorEnum::Cancelled)
    {
        return;
    }
    let dialog = libadwaita::MessageDialog::new(
        None::<&gtk4::Window>,
        Some(&crate::i18n::tr("File chooser unavailable")),
        Some(&error.to_string()),
    );
    dialog.add_response("close", &crate::i18n::tr("Close"));
    dialog.present();
}
