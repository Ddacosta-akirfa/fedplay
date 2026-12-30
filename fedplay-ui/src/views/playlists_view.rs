//! Playlists locais e listas automáticas.
use fedplay_core::{Playlist, Track};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Activation = Rc<RefCell<Option<Rc<dyn Fn(Track, Vec<Track>)>>>>;
type Exported = Rc<RefCell<Option<Rc<dyn Fn(usize)>>>>;

#[derive(Clone)]
pub struct PlaylistsView {
    pub widget: gtk4::Box,
    selected: Rc<Cell<Option<i64>>>,
    detail_generation: Rc<Cell<u64>>,
    refresh_pending: Rc<Cell<bool>>,
    overview: gtk4::ListBox,
    detail: gtk4::Box,
    activation: Activation,
    exported: Exported,
}

impl PlaylistsView {
    pub fn new() -> Self {
        let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        widget.set_margin_start(16);
        widget.set_margin_end(16);
        widget.set_margin_top(12);
        let toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        toolbar.set_halign(gtk4::Align::End);
        let create = gtk4::Button::with_label(&crate::i18n::tr("New playlist"));
        create.add_css_class("suggested-action");
        let import = gtk4::Button::with_label(&crate::i18n::tr("Import M3U8"));
        toolbar.append(&import);
        toolbar.append(&create);
        widget.append(&toolbar);
        let panes = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
        panes.set_vexpand(true);
        let overview_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        overview_box.set_size_request(250, -1);
        let overview = gtk4::ListBox::new();
        overview.add_css_class("sound-list");
        overview.set_selection_mode(gtk4::SelectionMode::Single);
        overview_box.append(&overview);
        let scroll = gtk4::ScrolledWindow::new();
        scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scroll.set_child(Some(&overview_box));
        panes.append(&scroll);
        let detail = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        detail.set_margin_bottom(16);
        let detail_scroll = gtk4::ScrolledWindow::new();
        detail_scroll.set_hexpand(true);
        detail_scroll.set_child(Some(&detail));
        panes.append(&detail_scroll);
        widget.append(&panes);
        let view = Self {
            widget,
            selected: Rc::default(),
            detail_generation: Rc::default(),
            refresh_pending: Rc::default(),
            overview,
            detail,
            activation: Rc::default(),
            exported: Rc::default(),
        };
        let create_view = view.clone();
        create.connect_clicked(move |_| {
            let view = create_view.clone();
            name_dialog(&crate::i18n::tr("New playlist"), "", move |name| {
                let name = name.to_owned();
                let view = view.clone();
                crate::background::library(
                    move |manager| manager.create_playlist(&name).map_err(|e| e.to_string()),
                    move |result| {
                        if let Err(error) = result {
                            eprintln!("Playlist: {error}");
                        }
                        view.refresh();
                    },
                );
            });
        });
        let import_view = view.clone();
        import.connect_clicked(move |_| {
            let dialog = crate::file_chooser::dialog("Import M3U8 playlist");
            let view = import_view.clone();
            dialog.open(
                None::<&gtk4::Window>,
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
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Playlist")
                        .to_string();
                    crate::background::library(
                        move |manager| manager.import_m3u8(&path, &name),
                        move |result| {
                            if let Err(error) = result {
                                eprintln!("Importação: {error}");
                            }
                            view.refresh();
                        },
                    );
                },
            );
        });
        view.refresh();
        view
    }

    pub fn connect_track_activated(&self, callback: impl Fn(Track, Vec<Track>) + 'static) {
        *self.activation.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn connect_exported(&self, callback: impl Fn(usize) + 'static) {
        *self.exported.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn refresh(&self) {
        if self.refresh_pending.replace(true) {
            return;
        }
        let view = self.clone();
        crate::background::library(
            |manager| manager.playlists().map_err(|e| e.to_string()),
            move |result| {
                view.refresh_pending.set(false);
                match result {
                    Ok(playlists) => view.render_overview(playlists),
                    Err(error) => eprintln!("Playlists: {error}"),
                }
            },
        );
    }

    fn render_overview(&self, playlists: Vec<Playlist>) {
        while let Some(row) = self.overview.row_at_index(0) {
            self.overview.remove(&row);
        }
        let selected = self
            .selected
            .get()
            .and_then(|id| playlists.iter().find(|p| p.id == id))
            .or_else(|| playlists.first())
            .cloned();
        let mut previous_smart = None;
        for playlist in playlists {
            let smart = playlist.system_key.is_some();
            let row = adw::ActionRow::new();
            row.set_title(&glib_escape(&playlist_title(&playlist)));
            row.set_activatable(true);
            let icon = match playlist.system_key.as_deref() {
                Some("favorites") => "starred-symbolic",
                Some("recent") => "document-open-recent-symbolic",
                Some("most_played") => "media-playback-start-symbolic",
                _ => "view-list-symbolic",
            };
            row.add_prefix(&gtk4::Image::from_icon_name(icon));
            if previous_smart != Some(smart) {
                let label = gtk4::Label::new(Some(&crate::i18n::tr(if smart {
                    "SMART PLAYLISTS"
                } else {
                    "MY PLAYLISTS"
                })));
                label.add_css_class("section-caption");
                label.set_halign(gtk4::Align::Start);
                label.set_margin_top(12);
                label.set_margin_bottom(4);
                row.set_header(Some(&label));
                previous_smart = Some(smart);
            }
            let is_selected = selected.as_ref().is_some_and(|p| p.id == playlist.id);
            let view = self.clone();
            row.connect_activated(move |_| view.show_detail(playlist.clone()));
            self.overview.append(&row);
            if is_selected {
                self.overview.select_row(Some(&row));
            }
        }
        if let Some(playlist) = selected {
            self.show_detail(playlist);
        }
    }

    fn show_detail(&self, playlist: Playlist) {
        self.selected.set(Some(playlist.id));
        let generation = self.detail_generation.get().wrapping_add(1);
        self.detail_generation.set(generation);
        let view = self.clone();
        let query = playlist.clone();
        crate::background::library(
            move |manager| manager.playlist_tracks(&query),
            move |result| {
                if view.detail_generation.get() != generation {
                    return;
                }
                match result {
                    Ok(tracks) => view.render_detail(playlist, tracks),
                    Err(error) => eprintln!("Playlist: {error}"),
                }
            },
        );
    }

    fn render_detail(&self, playlist: Playlist, tracks: Vec<Track>) {
        while let Some(child) = self.detail.first_child() {
            self.detail.remove(&child);
        }
        self.selected.set(Some(playlist.id));
        let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        header.add_css_class("artist-hero");
        header.append(&super::collection_view::cover_for(
            tracks.first(),
            88,
            false,
        ));
        let title = gtk4::Label::new(Some(&playlist_title(&playlist)));
        title.add_css_class("hero-title");
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title.set_hexpand(true);
        title.set_halign(gtk4::Align::Start);
        header.append(&title);
        if playlist.system_key.is_none() {
            let rename = gtk4::Button::from_icon_name("document-edit-symbolic");
            crate::i18n::action_label(&rename, "Rename");
            let view = self.clone();
            let item = playlist.clone();
            rename.connect_clicked(move |_| {
                let view = view.clone();
                let item = item.clone();
                let name = item.name.clone();
                name_dialog(&crate::i18n::tr("Rename playlist"), &name, move |name| {
                    let name = name.to_owned();
                    let id = item.id;
                    let view = view.clone();
                    crate::background::library(
                        move |manager| {
                            manager
                                .rename_playlist(id, &name)
                                .map_err(|e| e.to_string())
                        },
                        move |result| {
                            if let Err(error) = result {
                                eprintln!("Playlist: {error}");
                            }
                            view.refresh();
                        },
                    );
                });
            });
            header.append(&rename);
            let delete = gtk4::Button::from_icon_name("user-trash-symbolic");
            crate::i18n::action_label(&delete, "Delete playlist");
            let view = self.clone();
            let id = playlist.id;
            delete.connect_clicked(move |_| {
                let dialog = adw::MessageDialog::new(
                    None::<&gtk4::Window>,
                    Some(&crate::i18n::tr("Delete playlist?")),
                    None,
                );
                dialog.add_response("cancel", &crate::i18n::tr("Cancel"));
                dialog.add_response("delete", &crate::i18n::tr("Delete"));
                dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
                let view = view.clone();
                dialog.connect_response(None, move |_, response| {
                    if response == "delete" {
                        let view = view.clone();
                        crate::background::library(
                            move |manager| manager.delete_playlist(id).map_err(|e| e.to_string()),
                            move |result| {
                                if let Err(error) = result {
                                    eprintln!("Playlist: {error}");
                                }
                                view.refresh();
                            },
                        );
                    }
                });
                dialog.present();
            });
            header.append(&delete);
            let add = gtk4::Button::from_icon_name("list-add-symbolic");
            crate::i18n::action_label(&add, "Add track");
            let view = self.clone();
            let item = playlist.clone();
            add.connect_clicked(move |_| view.choose_track(item.clone()));
            header.append(&add);
        }
        let export = gtk4::Button::from_icon_name("document-save-symbolic");
        crate::i18n::action_label(&export, "Export M3U8");
        let item = playlist.clone();
        let exported = Rc::clone(&self.exported);
        export.connect_clicked(move |_| {
            let exported = Rc::clone(&exported);
            let dialog = crate::file_chooser::dialog("Export M3U8 playlist");
            dialog.set_initial_name(Some(&format!("{}.m3u8", item.name)));
            let item = item.clone();
            dialog.save(
                None::<&gtk4::Window>,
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
                    let exported = Rc::clone(&exported);
                    crate::background::library(
                        move |manager| manager.export_m3u8(&item, &path),
                        move |result| match result {
                            Ok(count) => {
                                if let Some(callback) = exported.borrow().as_ref() {
                                    callback(count);
                                }
                            }
                            Err(error) => eprintln!("Exportação: {error}"),
                        },
                    );
                },
            );
        });
        header.append(&export);
        let play = gtk4::Button::from_icon_name("media-playback-start-symbolic");
        play.add_css_class("suggested-action");
        crate::i18n::action_label(&play, "Play");
        let play_fn = Rc::clone(&self.activation);
        let play_tracks = tracks.clone();
        play.connect_clicked(move |_| {
            if let (Some(track), Some(callback)) = (play_tracks.first(), play_fn.borrow().as_ref())
            {
                callback(track.clone(), play_tracks.clone());
            }
        });
        header.append(&play);
        self.detail.append(&header);
        let count = gtk4::Label::new(Some(&crate::i18n::tracks(tracks.len())));
        count.add_css_class("dim-label");
        count.set_halign(gtk4::Align::Start);
        self.detail.append(&count);
        let columns = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        columns.set_margin_start(10);
        columns.set_margin_end(10);
        columns.add_css_class("section-caption");
        let number = gtk4::Label::new(Some("#"));
        number.set_width_chars(3);
        columns.append(&number);
        let title = column(&crate::i18n::tr("TITLE"), 16, true);
        title.set_hexpand(true);
        columns.append(&title);
        columns.append(&column(&crate::i18n::tr("ARTIST"), 12, false));
        columns.append(&column(&crate::i18n::tr("ALBUM"), 13, false));
        let time_heading = gtk4::Label::new(Some(&crate::i18n::tr("TIME")));
        time_heading.set_halign(gtk4::Align::Start);
        columns.append(&time_heading);
        let format_heading = gtk4::Label::new(Some(&crate::i18n::tr("FORMAT")));
        format_heading.set_halign(gtk4::Align::Start);
        columns.append(&format_heading);
        self.detail.append(&columns);
        let list = gtk4::ListBox::new();
        list.add_css_class("sound-list");
        list.set_selection_mode(gtk4::SelectionMode::None);
        let ids: Rc<Vec<u64>> = Rc::new(tracks.iter().map(|t| t.id).collect());
        let playlist_tracks = Rc::new(tracks);
        let rows = Rc::clone(&playlist_tracks);
        let list_rows = list.clone();
        let view = self.clone();
        let playlist_rows = playlist.clone();
        let generation = self.detail_generation.get();
        let mut next = 0usize;
        gtk4::glib::idle_add_local(move || {
            if view.detail_generation.get() != generation {
                return gtk4::glib::ControlFlow::Break;
            }
            let end = (next + 32).min(rows.len());
            for index in next..end {
                let track = rows[index].clone();
                let playlist = &playlist_rows;
                let row = gtk4::ListBoxRow::new();
                let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
                line.set_margin_start(10);
                line.set_margin_end(10);
                line.set_margin_top(6);
                line.set_margin_bottom(6);
                let number = gtk4::Label::new(Some(&(index + 1).to_string()));
                number.add_css_class("numeric-mono");
                number.set_width_chars(3);
                number.set_halign(gtk4::Align::Start);
                line.append(&number);
                let title = column(&track.display_title(), 16, true);
                title.set_hexpand(true);
                line.append(&title);
                line.append(&column(&track.display_artist(), 12, false));
                line.append(&column(
                    track.metadata.album.as_deref().unwrap_or("—"),
                    13,
                    false,
                ));
                let duration = track
                    .metadata
                    .duration_ms
                    .map(|ms| format!("{}:{:02}", ms / 60000, (ms / 1000) % 60))
                    .unwrap_or_else(|| "—".into());
                let time = gtk4::Label::new(Some(&duration));
                time.add_css_class("numeric-mono");
                time.set_halign(gtk4::Align::Start);
                line.append(&time);
                let format = track
                    .path
                    .extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .to_uppercase();
                let badge = gtk4::Label::new(Some(&format));
                badge.add_css_class("format-badge");
                badge.set_halign(gtk4::Align::Start);
                line.append(&badge);
                let tools = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
                tools.add_css_class("playlist-tools");
                if playlist.system_key.is_none() {
                    for (icon, offset) in [("go-up-symbolic", -1isize), ("go-down-symbolic", 1)] {
                        let button = gtk4::Button::from_icon_name(icon);
                        crate::i18n::action_label(
                            &button,
                            if offset < 0 {
                                "Move track up"
                            } else {
                                "Move track down"
                            },
                        );
                        button.set_valign(gtk4::Align::Center);
                        button.set_sensitive(
                            index
                                .checked_add_signed(offset)
                                .is_some_and(|i| i < ids.len()),
                        );
                        let view = view.clone();
                        let item = playlist.clone();
                        let ids = ids.clone();
                        button.connect_clicked(move |_| {
                            let mut order = ids.as_ref().clone();
                            if let Some(to) = index
                                .checked_add_signed(offset)
                                .filter(|i| *i < order.len())
                            {
                                order.swap(index, to);
                                let id = item.id;
                                let item = item.clone();
                                let view = view.clone();
                                crate::background::library(
                                    move |manager| {
                                        manager
                                            .reorder_playlist(id, &order)
                                            .map_err(|e| e.to_string())
                                    },
                                    move |result| {
                                        if let Err(error) = result {
                                            eprintln!("Playlist: {error}");
                                        }
                                        view.show_detail(item);
                                    },
                                );
                            }
                        });
                        tools.append(&button);
                    }
                    let remove = gtk4::Button::from_icon_name("list-remove-symbolic");
                    crate::i18n::action_label(&remove, "Remove track from playlist");
                    remove.set_valign(gtk4::Align::Center);
                    let view = view.clone();
                    let item = playlist.clone();
                    remove.connect_clicked(move |_| {
                        let id = item.id;
                        let track_id = track.id;
                        let item = item.clone();
                        let view = view.clone();
                        crate::background::library(
                            move |manager| {
                                manager
                                    .remove_playlist_track(id, track_id)
                                    .map_err(|e| e.to_string())
                            },
                            move |result| {
                                if let Err(error) = result {
                                    eprintln!("Playlist: {error}");
                                }
                                view.show_detail(item);
                            },
                        );
                    });
                    tools.append(&remove);
                }
                line.append(&tools);
                row.set_child(Some(&line));
                list_rows.append(&row);
            }
            next = end;
            if next == rows.len() {
                gtk4::glib::ControlFlow::Break
            } else {
                gtk4::glib::ControlFlow::Continue
            }
        });
        let activation = Rc::clone(&self.activation);
        list.connect_row_activated(move |_, row| {
            if let (Some(track), Some(callback)) = (
                playlist_tracks.get(row.index() as usize),
                activation.borrow().as_ref(),
            ) {
                callback(track.clone(), playlist_tracks.as_ref().clone());
            }
        });
        self.detail.append(&list);
    }

    fn choose_track(&self, playlist: Playlist) {
        let view = self.clone();
        crate::background::library(
            |manager| manager.get_tracks().map_err(|e| e.to_string()),
            move |result| match result {
                Ok(tracks) => view.choose_track_from(playlist, tracks),
                Err(error) => eprintln!("Biblioteca: {error}"),
            },
        );
    }

    fn choose_track_from(&self, playlist: Playlist, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let labels: Vec<String> = tracks
            .iter()
            .map(|t| format!("{} — {}", t.display_title(), t.display_artist()))
            .collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let dropdown = gtk4::DropDown::from_strings(&refs);
        let dialog = adw::MessageDialog::new(
            None::<&gtk4::Window>,
            Some(&crate::i18n::tr("Add track")),
            None,
        );
        dialog.add_response("cancel", &crate::i18n::tr("Cancel"));
        dialog.add_response("add", &crate::i18n::tr("Add"));
        dialog.set_extra_child(Some(&dropdown));
        let view = self.clone();
        dialog.connect_response(None, move |_, response| {
            if response == "add" {
                if let Some(track) = tracks.get(dropdown.selected() as usize) {
                    let id = playlist.id;
                    let track_id = track.id;
                    let playlist = playlist.clone();
                    let view = view.clone();
                    crate::background::library(
                        move |manager| {
                            manager
                                .add_playlist_track(id, track_id)
                                .map_err(|e| e.to_string())
                        },
                        move |result| {
                            if let Err(error) = result {
                                eprintln!("Playlist: {error}");
                            }
                            view.show_detail(playlist);
                        },
                    );
                }
            }
        });
        dialog.present();
    }
}

fn column(text: &str, width: i32, title: bool) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_halign(gtk4::Align::Start);
    label.set_width_chars(width);
    label.set_max_width_chars(width);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.add_css_class(if title { "track-title" } else { "track-artist" });
    label
}

fn playlist_title(playlist: &Playlist) -> String {
    match playlist.system_key.as_deref() {
        Some("favorites") => crate::i18n::tr("Favorites").to_string(),
        Some("recent") => crate::i18n::tr("Recently played").to_string(),
        Some("most_played") => crate::i18n::tr("Most played").to_string(),
        _ => playlist.name.clone(),
    }
}

fn glib_escape(value: &str) -> String {
    gtk4::glib::markup_escape_text(value).to_string()
}

fn name_dialog(title: &str, initial: &str, callback: impl Fn(&str) + 'static) {
    let dialog = adw::MessageDialog::new(None::<&gtk4::Window>, Some(title), None);
    dialog.add_response("cancel", &crate::i18n::tr("Cancel"));
    dialog.add_response("save", &crate::i18n::tr("Save"));
    let entry = gtk4::Entry::new();
    entry.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr(
        "Playlist name",
    ))]);
    entry.set_text(initial);
    dialog.set_extra_child(Some(&entry));
    dialog.connect_response(None, move |_, response| {
        if response == "save" && !entry.text().trim().is_empty() {
            callback(entry.text().trim());
        }
    });
    dialog.present();
}
