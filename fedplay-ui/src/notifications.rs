//! Notificações do ambiente de trabalho via GNotification.
use gtk4::{gio, prelude::*};

pub fn enabled() -> bool {
    crate::app::preferences_path()
        .map(|path| path.with_file_name("notifications"))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_none_or(|value| value.trim() != "off")
}

pub fn save_enabled(enabled: bool) {
    if let Some(path) = crate::app::preferences_path().map(|p| p.with_file_name("notifications")) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, if enabled { "on" } else { "off" });
    }
}

pub fn now_playing(app: &impl IsA<gio::Application>, track: &fedplay_core::Track) {
    let notification = gio::Notification::new(&track.display_title());
    notification.set_body(Some(&crate::i18n::artist_name(&track.display_artist())));
    notification.set_icon(&gio::ThemedIcon::new("com.github.fedplay.Fedplay"));
    notification.set_default_action("app.show-player");
    app.send_notification(Some("now-playing"), &notification);
}

pub fn playback_error(app: &impl IsA<gio::Application>, message: &str) {
    let notification = gio::Notification::new(&crate::i18n::tr("Playback failed"));
    notification.set_body(Some(message));
    notification.set_default_action("app.show-player");
    app.send_notification(Some("playback-error"), &notification);
}
