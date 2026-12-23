//! View da biblioteca de músicas

use fedplay_core::Track;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// View da biblioteca de músicas
pub struct LibraryView {
    pub widget: gtk4::Box,
    list_box: gtk4::ListBox,
    tracks: Rc<RefCell<Vec<Track>>>,
    all_tracks: Rc<RefCell<Vec<Track>>>,
    search: gtk4::SearchEntry,
    import_button: gtk4::Button,
    count_label: gtk4::Label,
    render_generation: Rc<Cell<u64>>,
}

impl LibraryView {
    /// Cria uma nova view de biblioteca
    pub fn new() -> Self {
        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);
        scrolled.add_css_class("view-surface");

        let list_box = gtk4::ListBox::new();
        list_box.add_css_class("sound-list");
        list_box.set_margin_start(16);
        list_box.set_margin_end(16);
        list_box.set_margin_top(16);
        list_box.set_margin_bottom(16);
        list_box.set_selection_mode(gtk4::SelectionMode::Single);

        let tracks = Rc::new(RefCell::new(Vec::new()));

        let search = gtk4::SearchEntry::new();
        search.set_placeholder_text(Some(&crate::i18n::tr(
            "Search title, artist, album or genre",
        )));
        search.set_visible(false);
        search.set_margin_start(16);
        search.set_margin_end(16);
        search.set_margin_top(8);

        let all_tracks = Rc::new(RefCell::new(Vec::<Track>::new()));
        let visible_tracks = Rc::clone(&tracks);
        let all_for_search = Rc::clone(&all_tracks);
        let list_for_search = list_box.clone();
        let render_generation = Rc::new(Cell::new(0));
        let generation_for_search = Rc::clone(&render_generation);
        search.connect_search_changed(move |entry| {
            let query = entry.text().trim().to_lowercase();
            let filtered: Vec<Track> = all_for_search
                .borrow()
                .iter()
                .filter(|track| matches_search(track, &query))
                .cloned()
                .collect();
            render_tracks(
                &list_for_search,
                &visible_tracks,
                &generation_for_search,
                filtered,
            );
        });

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        body.set_margin_start(4);
        body.set_margin_end(4);
        let status = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        status.set_margin_start(16);
        status.set_margin_top(8);
        status.append(&gtk4::Image::from_icon_name("audio-volume-high-symbolic"));
        let status_label = gtk4::Label::new(Some(&crate::i18n::tr("Local library")));
        status_label.add_css_class("section-caption");
        status.append(&status_label);
        body.append(&status);
        body.append(&list_box);
        let panel = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        panel.add_css_class("sound-panel");
        panel.set_margin_start(16);
        panel.set_margin_end(16);
        panel.set_margin_bottom(16);
        panel.append(&gtk4::Image::from_icon_name("drive-harddisk-symbolic"));
        let storage = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        storage.set_hexpand(true);
        let label = gtk4::Label::new(Some(&crate::i18n::tr("Local storage")));
        label.set_halign(gtk4::Align::Start);
        label.add_css_class("track-title");
        let count_label = gtk4::Label::new(None);
        count_label.set_halign(gtk4::Align::Start);
        count_label.add_css_class("dim-label");
        count_label.add_css_class("caption");
        storage.append(&label);
        storage.append(&count_label);
        panel.append(&storage);
        let import_button = gtk4::Button::with_label(&crate::i18n::tr("Import folder"));
        import_button.add_css_class("pill");
        panel.append(&import_button);
        body.append(&panel);
        scrolled.set_child(Some(&body));
        let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        widget.append(&search);
        widget.append(&scrolled);

        Self {
            widget,
            all_tracks,
            search,
            import_button,
            count_label,
            render_generation,
            list_box,
            tracks,
        }
    }

    fn build_track_row(track: &Track) -> gtk4::ListBoxRow {
        let row = gtk4::ListBoxRow::new();
        row.add_css_class("track-row");

        let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        row_box.set_margin_start(12);
        row_box.set_margin_end(12);
        row_box.set_margin_top(8);
        row_box.set_margin_bottom(8);

        let cover = super::collection_view::cover_for(Some(track), 40, false);

        let text_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        text_box.set_vexpand(true);
        text_box.set_valign(gtk4::Align::Center);

        let title = track
            .metadata
            .title
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| track.display_title());

        let artist = crate::i18n::artist_name(track.metadata.artist.as_deref().unwrap_or(""));

        let album = crate::i18n::album_name(track.metadata.album.as_deref().unwrap_or(""));

        let title_label = gtk4::Label::new(Some(&title));
        title_label.add_css_class("track-title");
        title_label.set_halign(gtk4::Align::Start);
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let artist_label = gtk4::Label::new(Some(&format!("{artist} • {album}")));
        artist_label.add_css_class("track-artist");
        artist_label.set_halign(gtk4::Align::Start);
        artist_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        text_box.append(&title_label);
        text_box.append(&artist_label);

        let right_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        right_box.set_valign(gtk4::Align::Center);

        let duration = track
            .metadata
            .duration_ms
            .map(|milliseconds| {
                let total_seconds = milliseconds / 1000;
                format!("{}:{:02}", total_seconds / 60, total_seconds % 60)
            })
            .unwrap_or_else(|| "--:--".to_string());

        let duration_label = gtk4::Label::new(Some(&duration));
        duration_label.add_css_class("numeric-mono");
        let format = track
            .path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_uppercase();
        if !format.is_empty() {
            let badge = gtk4::Label::new(Some(&format));
            badge.add_css_class("format-badge");
            right_box.append(&badge);
        }
        right_box.append(&duration_label);

        let menu_button = gtk4::MenuButton::new();
        menu_button.set_icon_name("view-more-symbolic");
        crate::i18n::action_label(&menu_button, "Track options");
        menu_button.add_css_class("flat");
        let popover = gtk4::Popover::new();
        let edit = gtk4::Button::with_label(&crate::i18n::tr("Edit Metadata"));
        edit.add_css_class("flat");
        let selected_row = row.clone();
        let close = popover.clone();
        edit.connect_clicked(move |_| {
            if let Some(list) = selected_row
                .parent()
                .and_then(|p| p.downcast::<gtk4::ListBox>().ok())
            {
                list.select_row(Some(&selected_row));
                let _ = selected_row.activate_action("win.edit-tags", None);
            }
            close.popdown();
        });
        popover.set_child(Some(&edit));
        menu_button.set_popover(Some(&popover));
        right_box.append(&menu_button);

        row_box.append(&cover);
        row_box.append(&text_box);
        row_box.append(&right_box);

        row.set_child(Some(&row_box));

        row
    }

    /// Conecta um callback para quando uma faixa for ativada (duplo-clique ou Enter)
    pub fn connect_track_activated<F: Fn(&Track) + 'static>(&self, callback: F) {
        let tracks = self.tracks.clone();
        let callback = Rc::new(callback);

        self.list_box.connect_row_activated(move |_, row| {
            let index = row.index();
            let tracks = tracks.borrow();
            if (index as usize) < tracks.len() {
                callback(&tracks[index as usize]);
            }
        });
    }

    pub fn get_selected_track(&self) -> Option<Track> {
        if let Some(row) = self.list_box.selected_row() {
            let index = row.index();
            let tracks = self.tracks.borrow();
            if (index as usize) < tracks.len() {
                return Some(tracks[index as usize].clone());
            }
        }
        None
    }

    pub fn sort_by(&self, field: u8) {
        let mut tracks = self.all_tracks.borrow().clone();
        tracks.sort_by_key(|track| match field {
            1 => (
                track.display_artist().to_lowercase(),
                track.display_title().to_lowercase(),
            ),
            2 => (
                track
                    .metadata
                    .album
                    .clone()
                    .unwrap_or_default()
                    .to_lowercase(),
                track.display_title().to_lowercase(),
            ),
            _ => (track.display_title().to_lowercase(), String::new()),
        });
        self.set_tracks(tracks);
    }

    pub fn connect_import(&self, callback: impl Fn() + 'static) {
        self.import_button.connect_clicked(move |_| callback());
    }

    pub fn set_query(&self, query: &str) {
        self.search.set_visible(true);
        self.search.set_text(query);
    }

    pub fn show_search(&self, visible: bool) {
        self.search.set_visible(visible);
        if visible {
            self.search.grab_focus();
        } else {
            self.search.set_text("");
        }
    }

    pub fn tracks_snapshot(&self) -> Vec<Track> {
        self.all_tracks.borrow().clone()
    }

    pub fn set_tracks(&self, new_tracks: Vec<Track>) {
        if *self.all_tracks.borrow() == new_tracks {
            return;
        }
        self.count_label
            .set_text(&crate::i18n::tracks(new_tracks.len()));
        *self.all_tracks.borrow_mut() = new_tracks;
        let query = self.search.text().trim().to_lowercase();
        let filtered = self
            .all_tracks
            .borrow()
            .iter()
            .filter(|track| matches_search(track, &query))
            .cloned()
            .collect();
        render_tracks(
            &self.list_box,
            &self.tracks,
            &self.render_generation,
            filtered,
        );
    }
}

fn matches_search(track: &Track, query: &str) -> bool {
    query.is_empty()
        || [
            track.metadata.title.as_deref(),
            track.metadata.artist.as_deref(),
            track.metadata.album.as_deref(),
            track.metadata.genre.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|value| value.to_lowercase().contains(query))
}

fn render_tracks(
    list: &gtk4::ListBox,
    tracks: &Rc<RefCell<Vec<Track>>>,
    generation: &Rc<Cell<u64>>,
    new_tracks: Vec<Track>,
) {
    let current = generation.get().wrapping_add(1);
    generation.set(current);
    *tracks.borrow_mut() = new_tracks;
    let list = list.clone();
    let tracks = Rc::clone(tracks);
    let generation = Rc::clone(generation);
    list.set_sensitive(false);
    let mut clearing = true;
    let mut next = 0;
    gtk4::glib::idle_add_local(move || {
        if generation.get() != current {
            return gtk4::glib::ControlFlow::Break;
        }
        // Remove e adiciona um número limitado de linhas por ciclo GTK.
        if clearing {
            for _ in 0..64 {
                if let Some(row) = list.row_at_index(0) {
                    list.remove(&row);
                } else {
                    clearing = false;
                    break;
                }
            }
            if clearing {
                return gtk4::glib::ControlFlow::Continue;
            }
        }
        let tracks = tracks.borrow();
        let end = (next + 32).min(tracks.len());
        for track in &tracks[next..end] {
            list.append(&LibraryView::build_track_row(track));
        }
        next = end;
        if next == tracks.len() {
            list.set_sensitive(true);
            gtk4::glib::ControlFlow::Break
        } else {
            gtk4::glib::ControlFlow::Continue
        }
    });
}
