//! Traduções gettext para a interface.
use gtk4::glib;
use gtk4::prelude::*;
use std::ffi::{CString, c_char, c_int};

unsafe extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *const c_char;
    fn bindtextdomain(domain: *const c_char, directory: *const c_char) -> *const c_char;
    fn textdomain(domain: *const c_char) -> *const c_char;
    fn setenv(name: *const c_char, value: *const c_char, overwrite: c_int) -> c_int;
}

pub fn initialize() {
    let preference = language_preference();
    match preference.as_str() {
        "en" => set_language_environment(c"en"),
        "pt_BR" => set_language_environment(c"pt_BR"),
        _ => {}
    }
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
        if preference != "system" {
            // LANGUAGE is ignored by gettext when LC_MESSAGES remains in the C locale.
            setlocale(5, c"en_US.UTF-8".as_ptr());
        }
        bindtextdomain(c"fedplay".as_ptr(), directory.as_ptr());
        textdomain(c"fedplay".as_ptr());
    }
}

fn set_language_environment(language: &std::ffi::CStr) {
    unsafe {
        setenv(c"LANGUAGE".as_ptr(), language.as_ptr(), 1);
    }
}

fn config_directory() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })
        .map(|path| path.join("fedplay"))
}

pub fn language_preference() -> String {
    config_directory()
        .and_then(|path| std::fs::read_to_string(path.join("language")).ok())
        .map(|value| value.trim().to_string())
        .filter(|value| matches!(value.as_str(), "system" | "en" | "pt_BR"))
        .unwrap_or_else(|| "system".into())
}

pub fn save_language_preference(language: &str) -> Result<(), String> {
    if !matches!(language, "system" | "en" | "pt_BR") {
        return Err("Unsupported language".into());
    }
    let path = config_directory()
        .ok_or_else(|| "Could not locate the configuration directory".to_string())?;
    std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    std::fs::write(path.join("language"), language).map_err(|error| error.to_string())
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
