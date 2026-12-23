//! Traduções gettext para a interface.
use gtk4::glib;
use gtk4::prelude::*;
use std::ffi::{CString, c_char, c_int};

unsafe extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *const c_char;
    fn bindtextdomain(domain: *const c_char, directory: *const c_char) -> *const c_char;
    fn textdomain(domain: *const c_char) -> *const c_char;
}

pub fn initialize() {
    let directory = std::env::var("FEDPLAY_LOCALEDIR").unwrap_or_else(|_| {
        if std::env::current_exe()
            .is_ok_and(|p| p.parent() == Some(std::path::Path::new(env!("FEDPLAY_BUILD_PROFILE"))))
        {
            env!("FEDPLAY_BUILD_LOCALE").into()
        } else if std::env::current_exe().is_ok_and(|p| p.starts_with("/app")) {
            "/app/share/locale".into()
        } else {
            "/usr/share/locale".into()
        }
    });
    let Ok(directory) = CString::new(directory) else {
        return;
    };
    // LC_ALL é 6 em Linux.
    unsafe {
        setlocale(6, c"".as_ptr());
        bindtextdomain(c"fedplay".as_ptr(), directory.as_ptr());
        textdomain(c"fedplay".as_ptr());
    }
}

pub fn tr(message: &str) -> glib::GString {
    glib::dgettext(Some("fedplay"), message)
}

pub fn count(n: usize, singular: &str, plural: &str) -> String {
    glib::dngettext(Some("fedplay"), singular, plural, n as _).replace("{n}", &n.to_string())
}

pub fn tracks(n: usize) -> String {
    count(n, "{n} track", "{n} tracks")
}

pub fn artist_name(name: &str) -> String {
    if name.is_empty() || name.eq_ignore_ascii_case("Artista Desconhecido") {
        tr("Unknown artist").to_string()
    } else {
        name.to_string()
    }
}

pub fn album_name(name: &str) -> String {
    if name.is_empty() || name.eq_ignore_ascii_case("Álbum Desconhecido") {
        tr("Unknown album").to_string()
    } else {
        name.to_string()
    }
}

/// Dá nome aos controlos representados apenas por um ícone.
pub fn action_label(widget: &impl IsA<gtk4::Widget>, message: &str) {
    let text = tr(message);
    widget.as_ref().set_tooltip_text(Some(&text));
    widget
        .as_ref()
        .update_property(&[gtk4::accessible::Property::Label(&text)]);
}
