//! Diálogo de edição de metadados de uma faixa.

use fedplay_core::{Track, TrackMetadata, write_metadata};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Diálogo para visualizar e editar os metadados de uma faixa.
pub struct TagEditorDialog {
    /// Janela do editor de metadados.
    pub widget: adw::Window,
}

impl TagEditorDialog {
    /// Cria um diálogo preenchido com os metadados da faixa.
    ///
    /// `on_saved` é executado quando os metadados são guardados
    /// com sucesso.
    pub fn new(track: &Track, on_saved: Rc<dyn Fn(Track) + 'static>) -> Self {
        // Janela principal do diálogo.
        let window = adw::Window::builder()
            .title(crate::i18n::tr("Edit Metadata"))
            .default_width(500)
            .default_height(600)
            .modal(true)
            .build();

        crate::theme::attach(&window);

        // Carregar os metadados existentes.
        let current_meta = track.metadata.clone();

        // Conteúdo principal.
        let main_box = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
        main_box.add_css_class("tag-editor-surface");
        main_box.set_margin_top(8);
        main_box.set_margin_bottom(24);
        main_box.set_margin_start(24);
        main_box.set_margin_end(24);

        // --------------------------------------------------
        // Cabeçalho
        // --------------------------------------------------

        let header = adw::HeaderBar::new();

        let cancel_button = gtk4::Button::with_label(&crate::i18n::tr("Cancel"));
        cancel_button.set_tooltip_text(Some(&crate::i18n::tr("Cancel editing")));

        let window_for_cancel = window.clone();

        cancel_button.connect_clicked(move |_| {
            window_for_cancel.close();
        });

        header.pack_start(&cancel_button);

        let window_title = adw::WindowTitle::new(&crate::i18n::tr("Edit Metadata"), "");
        header.set_title_widget(Some(&window_title));

        let save_button = gtk4::Button::with_label(&crate::i18n::tr("Save"));
        save_button.add_css_class("suggested-action");
        save_button.set_tooltip_text(Some(&crate::i18n::tr("Save metadata")));

        header.pack_end(&save_button);

        header.add_css_class("tag-editor-header");

        // --------------------------------------------------
        // Capa do álbum
        // --------------------------------------------------

        let cover_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        cover_box.set_halign(gtk4::Align::Center);
        cover_box.set_margin_bottom(8);

        let cover_image = gtk4::Image::from_icon_name("audio-x-generic-symbolic");
        cover_image.set_pixel_size(150);
        cover_image.add_css_class("card");
        cover_image.set_accessible_role(gtk4::AccessibleRole::Img);
        cover_image.set_tooltip_text(Some(&crate::i18n::tr("Album cover")));

        let change_cover_button = gtk4::Button::with_label(&crate::i18n::tr("Change cover"));
        change_cover_button.add_css_class("pill");
        change_cover_button
            .set_tooltip_text(Some(&crate::i18n::tr("Select a WebP, JPEG or PNG image")));
        let pending_cover: Rc<RefCell<Option<Vec<u8>>>> = Rc::default();
        crate::artwork::request(&cover_image, &track.path, 150, true);
        let error_label = gtk4::Label::new(None);
        error_label.add_css_class("error");
        error_label.set_wrap(true);
        let cover_pending = Rc::clone(&pending_cover);
        let cover_preview = cover_image.clone();
        let cover_error = error_label.clone();
        let cover_window = window.clone();
        change_cover_button.connect_clicked(move |_| {
            let dialog = crate::file_chooser::dialog("Select cover");
            let filter = gtk4::FileFilter::new();
            filter.set_name(Some(&crate::i18n::tr("WebP, JPEG and PNG")));
            filter.add_mime_type("image/jpeg");
            filter.add_mime_type("image/png");
            filter.add_mime_type("image/webp");
            dialog.set_default_filter(Some(&filter));
            let pending = Rc::clone(&cover_pending);
            let preview = cover_preview.clone();
            let error = cover_error.clone();
            dialog.open(
                Some(&cover_window),
                None::<&gtk4::gio::Cancellable>,
                move |result| {
                    let file = match result {
                        Ok(file) => file,
                        Err(error) => {
                            crate::file_chooser::report_error(&error);
                            return;
                        }
                    };
                    let Some(path) = file.path() else { return };
                    let Ok(info) = std::fs::metadata(&path) else {
                        return;
                    };
                    if info.len() > 5 * 1024 * 1024 {
                        error.set_text(&crate::i18n::tr("The image exceeds 5 MB."));
                        return;
                    }
                    let Ok(bytes) = std::fs::read(path) else {
                        error.set_text(&crate::i18n::tr("Could not read the image."));
                        return;
                    };
                    let is_jpeg = bytes.starts_with(&[0xff, 0xd8, 0xff]);
                    let is_png = bytes.starts_with(b"\x89PNG\r\n\x1a\n");
                    let is_webp = bytes.starts_with(b"RIFF")
                        && bytes.get(8..12).is_some_and(|kind| kind == b"WEBP");
                    if !(is_jpeg || is_png || is_webp) {
                        error.set_text(&crate::i18n::tr("Select a WebP, JPEG or PNG image."));
                        return;
                    }
                    let Some(pixbuf) = decode_image(&bytes) else {
                        error.set_text(&crate::i18n::tr("Invalid image."));
                        return;
                    };
                    let Some(scaled) =
                        pixbuf.scale_simple(500, 500, gtk4::gdk_pixbuf::InterpType::Bilinear)
                    else {
                        return;
                    };
                    let Ok(output) = scaled.save_to_bufferv("png", &[]) else {
                        return;
                    };
                    if output.len() > 5 * 1024 * 1024 {
                        error.set_text(&crate::i18n::tr("The resized cover exceeds 5 MB."));
                        return;
                    }
                    preview.set_from_pixbuf(Some(&scaled));
                    *pending.borrow_mut() = Some(output);
                    error.set_text("");
                },
            );
        });

        cover_box.append(&cover_image);
        cover_box.append(&change_cover_button);
        cover_box.append(&error_label);

        main_box.append(&cover_box);

        // --------------------------------------------------
        // Informações da faixa
        // --------------------------------------------------

        let preferences_group = adw::PreferencesGroup::new();
        preferences_group.set_title(&crate::i18n::tr("Track information"));

        // Título.
        let title_row = adw::EntryRow::new();
        title_row.set_title(&crate::i18n::tr("Title"));

        if let Some(title) = current_meta.title.as_deref() {
            title_row.set_text(title);
        }

        preferences_group.add(&title_row);

        // Artista.
        let artist_row = adw::EntryRow::new();
        artist_row.set_title(&crate::i18n::tr("Artist"));

        if let Some(artist) = current_meta.artist.as_deref() {
            artist_row.set_text(artist);
        }

        preferences_group.add(&artist_row);

        // Álbum.
        let album_row = adw::EntryRow::new();
        album_row.set_title(&crate::i18n::tr("Album"));

        if let Some(album) = current_meta.album.as_deref() {
            album_row.set_text(album);
        }

        preferences_group.add(&album_row);

        // Género.
        let genre_row = adw::EntryRow::new();
        genre_row.set_title(&crate::i18n::tr("Genre"));

        if let Some(genre) = current_meta.genre.as_deref() {
            genre_row.set_text(genre);
        }

        // --------------------------------------------------
        // Número da faixa e ano
        // --------------------------------------------------

        let track_number_adjustment = gtk4::Adjustment::new(0.0, 0.0, 999.0, 1.0, 10.0, 0.0);
        let track_number_spin = gtk4::SpinButton::new(Some(&track_number_adjustment), 1.0, 0);
        track_number_spin.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr(
            "Track number",
        ))]);
        track_number_spin.set_numeric(true);
        track_number_spin.set_value(current_meta.track_number.unwrap_or(0) as f64);
        let number_row = adw::ActionRow::new();
        number_row.set_title(&crate::i18n::tr("Track number"));
        number_row.add_suffix(&track_number_spin);
        preferences_group.add(&number_row);

        let year_adjustment = gtk4::Adjustment::new(0.0, 0.0, 9999.0, 1.0, 10.0, 0.0);
        let year_spin = gtk4::SpinButton::new(Some(&year_adjustment), 1.0, 0);
        year_spin.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr("Year"))]);
        year_spin.set_numeric(true);
        year_spin.set_value(current_meta.year.unwrap_or(0) as f64);
        let year_row = adw::ActionRow::new();
        year_row.set_title(&crate::i18n::tr("Year"));
        year_row.add_suffix(&year_spin);
        preferences_group.add(&year_row);
        preferences_group.add(&genre_row);
        main_box.append(&preferences_group);

        // --------------------------------------------------
        // Informações do ficheiro
        // --------------------------------------------------

        let file_name = track
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Unknown file");

        let file_size = std::fs::metadata(&track.path)
            .ok()
            .map(|metadata| format_file_size(metadata.len()))
            .unwrap_or_else(|| crate::i18n::tr("Unknown size").to_string());

        let file_info = gtk4::Label::new(Some(&format!(
            "{file_name} · {file_size}\n{}",
            track.path.display()
        )));

        file_info.set_halign(gtk4::Align::Start);
        file_info.set_wrap(true);
        file_info.add_css_class("dim-label");
        file_info.add_css_class("sound-panel");

        main_box.append(&file_info);

        // --------------------------------------------------
        // Área com scroll
        // --------------------------------------------------

        let scroll = gtk4::ScrolledWindow::new();
        scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scroll.set_vexpand(true);
        scroll.set_child(Some(&main_box));

        let layout = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        layout.append(&header);
        layout.append(&scroll);
        window.set_content(Some(&layout));

        // --------------------------------------------------
        // Guardar metadados
        // --------------------------------------------------

        let track_to_update = track.clone();
        let window_for_save = window.clone();

        save_button.connect_clicked(move |save_button| {
            let track_number = track_number_spin.value_as_int();
            let year = year_spin.value_as_int();

            let new_metadata = TrackMetadata {
                title: non_empty_text(title_row.text().as_str()),
                artist: non_empty_text(artist_row.text().as_str()),
                album: non_empty_text(album_row.text().as_str()),
                genre: non_empty_text(genre_row.text().as_str()),

                track_number: (track_number > 0).then_some(track_number as u32),

                year: (year > 0).then_some(year as u32),

                duration_ms: current_meta.duration_ms,
            };

            let path = track_to_update.path.clone();
            let metadata = new_metadata.clone();
            let cover = pending_cover.borrow().clone();
            let mut updated_track = track_to_update.clone();
            let window = window_for_save.clone();
            let error = error_label.clone();
            let saved = Rc::clone(&on_saved);
            save_button.set_sensitive(false);
            let button = save_button.clone();
            crate::background::run(
                move || {
                    write_metadata(&path, &metadata).map_err(|e| e.to_string())?;
                    if let Some(bytes) = cover {
                        fedplay_core::write_cover(&path, &bytes).map_err(|e| e.to_string())?;
                    }
                    Ok::<_, String>(())
                },
                move |result| match result {
                    Ok(()) => {
                        updated_track.metadata = new_metadata;
                        saved(updated_track);
                        window.close();
                    }
                    Err(message) => {
                        error.set_text(
                            &crate::i18n::tr("Could not save: {message}")
                                .replace("{message}", &message),
                        );
                        button.set_sensitive(true);
                    }
                },
            );
        });

        Self { widget: window }
    }
}

fn decode_image(bytes: &[u8]) -> Option<gtk4::gdk_pixbuf::Pixbuf> {
    use gtk4::prelude::*;
    let loader = gtk4::gdk_pixbuf::PixbufLoader::new();
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

/// Converte texto vazio em `None` e remove espaços exteriores.
fn non_empty_text(value: &str) -> Option<String> {
    let value = value.trim();

    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Formata o tamanho de um ficheiro para apresentação.
fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let size = bytes as f64;

    if size >= GB {
        format!("{:.2} GB", size / GB)
    } else if size >= MB {
        format!("{:.2} MB", size / MB)
    } else if size >= KB {
        format!("{:.2} KB", size / KB)
    } else {
        format!("{bytes} bytes")
    }
}
