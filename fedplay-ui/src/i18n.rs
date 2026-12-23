//! Traduções gettext para a interface.
use gtk4::glib;
use std::ffi::{CString, c_char, c_int};

unsafe extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *const c_char;
    fn bindtextdomain(domain: *const c_char, directory: *const c_char) -> *const c_char;
}

pub fn initialize() {
    let directory = std::env::var("FEDPLAY_LOCALEDIR").unwrap_or_else(|_| {
        if std::env::current_exe().is_ok_and(|p| p.starts_with("/app")) {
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
    }
}

pub fn tr(message: &str) -> glib::GString {
    glib::dgettext(Some("fedplay"), message)
}
