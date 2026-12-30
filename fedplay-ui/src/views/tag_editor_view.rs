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

        let escape = gtk4::EventControllerKey::new();
        let close_window = window.clone();
        escape.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                close_window.close();
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
        window.add_controller(escape);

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
        let paste_cover_button = gtk4::Button::with_label(&crate::i18n::tr("Paste cover"));
        paste_cover_button.add_css_class("pill");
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

        let pending = Rc::clone(&pending_cover);
        let preview = cover_image.clone();
        let error = error_label.clone();
        paste_cover_button.connect_clicked(move |_| {
            let Some(display) = gtk4::gdk::Display::default() else {
                error.set_text(&crate::i18n::tr("Clipboard is unavailable."));
                return;
            };
            let pending = Rc::clone(&pending);
            let preview = preview.clone();
            let error = error.clone();
            display.clipboard().read_texture_async(
                None::<&gtk4::gio::Cancellable>,
                move |result| {
                    let texture = match result {
                        Ok(Some(texture)) => texture,
                        Ok(None) => {
                            error.set_text(&crate::i18n::tr("No image found in clipboard."));
                            return;
                        }
                        Err(_) => {
                            error
                                .set_text(&crate::i18n::tr("Could not read image from clipboard."));
                            return;
                        }
                    };
                    let bytes = texture.save_to_png_bytes().to_vec();
                    if bytes.len() > 5 * 1024 * 1024 {
                        error.set_text(&crate::i18n::tr("The image exceeds 5 MB."));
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
                        error.set_text(&crate::i18n::tr("Could not read image from clipboard."));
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
        let cover_actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        cover_actions.append(&change_cover_button);
        cover_actions.append(&paste_cover_button);
        cover_box.append(&cover_actions);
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

        let year_entry = gtk4::Entry::new();
        year_entry.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr("Year"))]);
        year_entry.set_input_purpose(gtk4::InputPurpose::Digits);
        year_entry.set_max_length(4);
        year_entry.set_width_chars(8);
        if let Some(year) = current_meta.year {
            year_entry.set_text(&year.to_string());
        }
        let year_row = adw::ActionRow::new();
        year_row.set_title(&crate::i18n::tr("Year"));
        year_row.add_suffix(&year_entry);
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
            let year_text = year_entry.text().trim().to_string();
            let year = if year_text.is_empty() {
                None
            } else if year_text.len() == 4
                && year_text.bytes().all(|byte| byte.is_ascii_digit())
                && year_text
                    .parse::<u32>()
                    .is_ok_and(|value| (1900..=2999).contains(&value))
            {
                year_text.parse::<u32>().ok()
            } else {
                error_label.set_text(&crate::i18n::tr("Year must be between 1900 and 2999"));
                return;
            };

            let new_metadata = TrackMetadata {
                title: non_empty_text(title_row.text().as_str()),
                artist: non_empty_text(artist_row.text().as_str()),
                album: non_empty_text(album_row.text().as_str()),
                genre: non_empty_text(genre_row.text().as_str()),

                track_number: (track_number > 0).then_some(track_number as u32),

                year,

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

    /// Abre um editor que aplica apenas os campos preenchidos a todas as faixas.
    pub fn new_bulk(tracks: Vec<Track>, on_saved: Rc<dyn Fn(Vec<Track>) + 'static>) -> Self {
        let window = adw::Window::builder()
            .title(crate::i18n::tr("Edit Metadata"))
            .default_width(500)
            .default_height(480)
            .modal(true)
            .build();
        crate::theme::attach(&window);
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(16);
        content.set_margin_bottom(24);
        let header = adw::HeaderBar::new();
        let cancel = gtk4::Button::with_label(&crate::i18n::tr("Cancel"));
        let close = window.clone();
        cancel.connect_clicked(move |_| close.close());
        header.pack_start(&cancel);
        let title = adw::WindowTitle::new(&crate::i18n::tr("Edit Metadata"), "");
        header.set_title_widget(Some(&title));
        let save = gtk4::Button::with_label(&crate::i18n::tr("Save"));
        save.add_css_class("suggested-action");
        header.pack_end(&save);
        let note = gtk4::Label::new(Some(&crate::i18n::tr(
            "Only filled fields will be changed for all selected tracks",
        )));
        note.set_wrap(true);
        note.set_halign(gtk4::Align::Start);
        note.add_css_class("dim-label");
        content.append(&note);
        let group = adw::PreferencesGroup::new();
        let make_row = |label: &str| {
            let row = adw::EntryRow::new();
            row.set_title(&crate::i18n::tr(label));
            group.add(&row);
            row
        };
        let title_row = make_row("Title");
        let artist_row = make_row("Artist");
        let album_row = make_row("Album");
        let genre_row = make_row("Genre");
        let track_number_row = make_row("Track number");
        track_number_row.set_input_purpose(gtk4::InputPurpose::Digits);
        let year_row = make_row("Year");
        year_row.set_input_purpose(gtk4::InputPurpose::Digits);
        content.append(&group);
        let error = gtk4::Label::new(None);
        error.add_css_class("error");
        error.set_halign(gtk4::Align::Start);
        content.append(&error);
        let layout = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        layout.append(&header);
        layout.append(&content);
        window.set_content(Some(&layout));
        let escape = gtk4::EventControllerKey::new();
        let close = window.clone();
        escape.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                close.close();
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
        window.add_controller(escape);
        let close_after_save = window.clone();
        save.connect_clicked(move |button| {
            let year_text = year_row.text().trim().to_string();
            let year = if year_text.is_empty() {
                None
            } else if year_text.len() == 4
                && year_text.bytes().all(|byte| byte.is_ascii_digit())
                && year_text
                    .parse::<u32>()
                    .is_ok_and(|value| (1900..=2999).contains(&value))
            {
                year_text.parse::<u32>().ok()
            } else {
                error.set_text(&crate::i18n::tr("Year must be between 1900 and 2999"));
                return;
            };
            let track_number_text = track_number_row.text().trim().to_string();
            let track_number = if track_number_text.is_empty() {
                None
            } else if track_number_text.bytes().all(|byte| byte.is_ascii_digit())
                && track_number_text
                    .parse::<u32>()
                    .is_ok_and(|value| (1..=999).contains(&value))
            {
                track_number_text.parse::<u32>().ok()
            } else {
                error.set_text(&crate::i18n::tr("Track number must be between 1 and 999"));
                return;
            };
            let changes = fedplay_core::TrackMetadata {
                title: non_empty_text(title_row.text().as_str()),
                artist: non_empty_text(artist_row.text().as_str()),
                album: non_empty_text(album_row.text().as_str()),
                genre: non_empty_text(genre_row.text().as_str()),
                year,
                track_number,
                duration_ms: None,
            };
            if changes.title.is_none()
                && changes.artist.is_none()
                && changes.album.is_none()
                && changes.genre.is_none()
                && changes.track_number.is_none()
                && changes.year.is_none()
            {
                error.set_text(&crate::i18n::tr("Enter at least one metadata field"));
                return;
            }
            let mut updated = tracks.clone();
            for track in &mut updated {
                if let Some(value) = changes.title.as_ref() {
                    track.metadata.title = Some(value.clone());
                }
                if let Some(value) = changes.artist.as_ref() {
                    track.metadata.artist = Some(value.clone());
                }
                if let Some(value) = changes.album.as_ref() {
                    track.metadata.album = Some(value.clone());
                }
                if let Some(value) = changes.genre.as_ref() {
                    track.metadata.genre = Some(value.clone());
                }
                if let Some(value) = changes.track_number {
                    track.metadata.track_number = Some(value);
                }
                if let Some(value) = changes.year {
                    track.metadata.year = Some(value);
                }
            }
            let to_write = updated.clone();
            let saved = Rc::clone(&on_saved);
            let close = close_after_save.clone();
            let error_label = error.clone();
            let save_button = button.clone();
            button.set_sensitive(false);
            crate::background::run(
                move || {
                    for track in &to_write {
                        fedplay_core::write_metadata(&track.path, &track.metadata)
                            .map_err(|error| format!("{}: {error}", track.path.display()))?;
                    }
                    Ok::<_, String>(())
                },
                move |result| match result {
                    Ok(()) => {
                        saved(updated);
                        close.close();
                    }
                    Err(message) => {
                        error_label.set_text(
                            &crate::i18n::tr("Could not save: {message}")
                                .replace("{message}", &message),
                        );
                        save_button.set_sensitive(true);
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
