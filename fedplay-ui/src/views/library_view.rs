//! Vista tabular da biblioteca de músicas.

use fedplay_core::Track;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

type TrackHandler = Rc<RefCell<Option<Rc<dyn Fn(Track)>>>>;

#[derive(Default)]
struct TrackActions {
    add_to_playlist: TrackHandler,
    add_lyrics: TrackHandler,
    paste_lyrics: TrackHandler,
    search_lyrics: TrackHandler,
    search_cover: TrackHandler,
}

/// Vista da biblioteca de músicas.
pub struct LibraryView {
    pub widget: gtk4::Box,
    column_view: gtk4::ColumnView,
    model: gtk4::StringList,
    selection: gtk4::SingleSelection,
    tracks: Rc<RefCell<Vec<Track>>>,
    all_tracks: Rc<RefCell<Vec<Track>>>,
    search: gtk4::SearchEntry,
    import_button: gtk4::Button,
    count_label: gtk4::Label,
    actions: Rc<TrackActions>,
}

impl LibraryView {
    /// Cria uma nova vista tabular da biblioteca.
    pub fn new() -> Self {
        let model = gtk4::StringList::new(&[]);
        let sorted_model = gtk4::SortListModel::new(Some(model.clone()), None::<gtk4::Sorter>);
        let selection = gtk4::SingleSelection::new(Some(sorted_model.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);

        let column_view = gtk4::ColumnView::new(Some(selection.clone()));
        column_view.add_css_class("library-table");
        column_view.set_show_row_separators(true);
        column_view.set_show_column_separators(false);

        let tracks = Rc::new(RefCell::new(Vec::<Track>::new()));
        let all_tracks = Rc::new(RefCell::new(Vec::<Track>::new()));
        let actions = Rc::new(TrackActions::default());
        for (heading, width, expand, field, cell) in [
            (
                "Title",
                280,
                true,
                SortField::Title,
                Box::new(|track: &Track| track.display_title()) as Box<dyn Fn(&Track) -> String>,
            ),
            (
                "Artist",
                190,
                false,
                SortField::Artist,
                Box::new(|track: &Track| crate::i18n::artist_name(&track.display_artist())),
            ),
            (
                "Album",
                250,
                false,
                SortField::Album,
                Box::new(|track: &Track| {
                    crate::i18n::album_name(track.metadata.album.as_deref().unwrap_or(""))
                }),
            ),
            (
                "Duration",
                105,
                false,
                SortField::Duration,
                Box::new(|track: &Track| format_duration(track.metadata.duration_ms)),
            ),
            (
                "Format",
                90,
                false,
                SortField::Format,
                Box::new(|track: &Track| track_format(track)),
            ),
        ] {
            let column = text_column(
                &crate::i18n::tr(heading).to_uppercase(),
                width,
                expand,
                Rc::clone(&tracks),
                field,
                cell,
                heading == "Format",
                heading == "Duration",
            );
            column_view.append_column(&column);
        }
        let actions_column =
            action_column(selection.clone(), Rc::clone(&tracks), Rc::clone(&actions));
        column_view.append_column(&actions_column);
        if let Some(sorter) = column_view.sorter() {
            sorted_model.set_sorter(Some(&sorter));
        }
        column_view.set_single_click_activate(true);

        let search = gtk4::SearchEntry::new();
        search.set_placeholder_text(Some(&crate::i18n::tr(
            "Search title, artist, album or genre",
        )));
        search.set_visible(false);
        search.set_margin_start(16);
        search.set_margin_end(16);
        search.set_margin_top(8);

        let visible_tracks = Rc::clone(&tracks);
        let all_for_search = Rc::clone(&all_tracks);
        let model_for_search = model.clone();
        search.connect_search_changed(move |entry| {
            let query = entry.text().trim().to_lowercase();
            let filtered = all_for_search
                .borrow()
                .iter()
                .filter(|track| matches_search(track, &query))
                .cloned()
                .collect();
            render_tracks(&model_for_search, &visible_tracks, filtered);
        });

        let status = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        status.set_margin_start(16);
        status.set_margin_top(10);
        status.set_margin_bottom(6);
        status.append(&gtk4::Image::from_icon_name("audio-volume-high-symbolic"));
        let status_label = gtk4::Label::new(Some(&crate::i18n::tr("Local library")));
        status_label.add_css_class("section-caption");
        status_label.set_halign(gtk4::Align::Start);
        status.append(&status_label);

        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);
        scrolled.add_css_class("view-surface");
        column_view.set_margin_start(16);
        column_view.set_margin_end(16);
        scrolled.set_child(Some(&column_view));

        let panel = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        panel.add_css_class("sound-panel");
        panel.set_margin_start(16);
        panel.set_margin_end(16);
        panel.set_margin_top(10);
        panel.set_margin_bottom(16);
        panel.append(&gtk4::Image::from_icon_name("drive-harddisk-symbolic"));
        let storage = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        storage.set_hexpand(true);
        let label = gtk4::Label::new(Some(&crate::i18n::tr("Local storage")));
        label.set_halign(gtk4::Align::Start);
        label.add_css_class("track-title");
        let count_label = gtk4::Label::new(Some(&crate::i18n::tracks(0)));
        count_label.set_halign(gtk4::Align::Start);
        count_label.add_css_class("dim-label");
        count_label.add_css_class("caption");
        storage.append(&label);
        storage.append(&count_label);
        panel.append(&storage);
        let import_button = gtk4::Button::with_label(&crate::i18n::tr("Import folder"));
        import_button.add_css_class("pill");
        panel.append(&import_button);

        let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        widget.append(&search);
        widget.append(&status);
        widget.append(&scrolled);
        widget.append(&panel);

        Self {
            widget,
            column_view,
            model,
            selection,
            tracks,
            all_tracks,
            search,
            import_button,
            count_label,
            actions,
        }
    }

    /// Conecta um callback para quando uma faixa for ativada.
    pub fn connect_track_activated<F: Fn(&Track) + 'static>(&self, callback: F) {
        let tracks = Rc::clone(&self.tracks);
        let selection = self.selection.clone();
        self.column_view.connect_activate(move |_, position| {
            if let Some(track) = track_for_item(selection.item(position), &tracks) {
                callback(&track);
            }
        });
    }

    pub fn get_selected_track(&self) -> Option<Track> {
        track_for_item(self.selection.selected_item(), &self.tracks)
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

    pub fn connect_add_to_playlist(&self, callback: impl Fn(Track) + 'static) {
        *self.actions.add_to_playlist.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn connect_add_lyrics(&self, callback: impl Fn(Track) + 'static) {
        *self.actions.add_lyrics.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn connect_paste_lyrics(&self, callback: impl Fn(Track) + 'static) {
        *self.actions.paste_lyrics.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn connect_search_lyrics(&self, callback: impl Fn(Track) + 'static) {
        *self.actions.search_lyrics.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn connect_search_cover(&self, callback: impl Fn(Track) + 'static) {
        *self.actions.search_cover.borrow_mut() = Some(Rc::new(callback));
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
        render_tracks(&self.model, &self.tracks, filtered);
    }
}

fn text_column(
    title: &str,
    width: i32,
    expand: bool,
    tracks: Rc<RefCell<Vec<Track>>>,
    field: SortField,
    value: Box<dyn Fn(&Track) -> String>,
    badge: bool,
    right_align: bool,
) -> gtk4::ColumnViewColumn {
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let label = gtk4::Label::new(None);
        label.set_halign(if right_align {
            gtk4::Align::End
        } else if badge {
            gtk4::Align::Center
        } else {
            gtk4::Align::Start
        });
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        label.set_margin_start(12);
        label.set_margin_end(12);
        label.set_margin_top(9);
        label.set_margin_bottom(9);
        if badge {
            label.add_css_class("format-badge");
        }
        if right_align {
            label.add_css_class("numeric-mono");
        }
        item.set_child(Some(&label));
    });
    let bind_tracks = Rc::clone(&tracks);
    factory.connect_bind(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(track) = track_for_item(item.item(), &bind_tracks) else {
            return;
        };
        if let Some(label) = item
            .child()
            .and_then(|child| child.downcast::<gtk4::Label>().ok())
        {
            label.set_text(&value(&track));
        }
    });
    let sorter = sorter_for(Rc::clone(&tracks), field);
    let column = gtk4::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_sorter(Some(&sorter));
    column.set_fixed_width(width);
    column.set_resizable(true);
    column.set_expand(expand);
    column
}

#[derive(Clone, Copy)]
enum SortField {
    Title,
    Artist,
    Album,
    Duration,
    Format,
}

fn sorter_for(tracks: Rc<RefCell<Vec<Track>>>, field: SortField) -> gtk4::CustomSorter {
    gtk4::CustomSorter::new(move |left, right| {
        let Some(left) = track_for_item(Some(left.clone()), &tracks) else {
            return gtk4::Ordering::Equal;
        };
        let Some(right) = track_for_item(Some(right.clone()), &tracks) else {
            return gtk4::Ordering::Equal;
        };
        let ordering = match field {
            SortField::Title => left
                .display_title()
                .to_lowercase()
                .cmp(&right.display_title().to_lowercase()),
            SortField::Artist => left
                .display_artist()
                .to_lowercase()
                .cmp(&right.display_artist().to_lowercase()),
            SortField::Album => left
                .metadata
                .album
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .cmp(&right.metadata.album.as_deref().unwrap_or("").to_lowercase()),
            SortField::Duration => left.metadata.duration_ms.cmp(&right.metadata.duration_ms),
            SortField::Format => track_format(&left).cmp(&track_format(&right)),
        };
        match ordering {
            std::cmp::Ordering::Less => gtk4::Ordering::Smaller,
            std::cmp::Ordering::Equal => gtk4::Ordering::Equal,
            std::cmp::Ordering::Greater => gtk4::Ordering::Larger,
        }
    })
}

fn track_for_item(
    item: Option<gtk4::glib::Object>,
    tracks: &Rc<RefCell<Vec<Track>>>,
) -> Option<Track> {
    let item = item?.downcast::<gtk4::StringObject>().ok()?;
    let id = item.string().parse::<u64>().ok()?;
    tracks.borrow().iter().find(|track| track.id == id).cloned()
}

fn action_column(
    selection: gtk4::SingleSelection,
    tracks: Rc<RefCell<Vec<Track>>>,
    actions: Rc<TrackActions>,
) -> gtk4::ColumnViewColumn {
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let menu = gtk4::MenuButton::new();
        menu.set_icon_name("view-more-symbolic");
        menu.add_css_class("flat");
        crate::i18n::action_label(&menu, "Track options");
        let popover = gtk4::Popover::new();
        let menu_content = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let edit = gtk4::Button::with_label(&crate::i18n::tr("Edit Metadata"));
        edit.add_css_class("flat");
        let selected_item = item.clone();
        let selection = selection.clone();
        edit.connect_clicked(move |_| selection.set_selected(selected_item.position()));
        edit.set_action_name(Some("win.edit-tags"));
        menu_content.append(&edit);
        for (label, handler) in [
            ("Add to playlist", Rc::clone(&actions.add_to_playlist)),
            ("Add lyrics", Rc::clone(&actions.add_lyrics)),
            ("Paste lyrics", Rc::clone(&actions.paste_lyrics)),
            ("Search lyrics online", Rc::clone(&actions.search_lyrics)),
            ("Search cover online", Rc::clone(&actions.search_cover)),
        ] {
            let button = gtk4::Button::with_label(&crate::i18n::tr(label));
            button.add_css_class("flat");
            let item = item.clone();
            let tracks = Rc::clone(&tracks);
            let handler = Rc::clone(&handler);
            button.connect_clicked(move |_| {
                let Some(track) = track_for_item(item.item(), &tracks) else {
                    return;
                };
                if let Some(callback) = handler.borrow().as_ref().cloned() {
                    callback(track);
                }
            });
            menu_content.append(&button);
        }
        popover.set_child(Some(&menu_content));
        menu.set_popover(Some(&popover));
        item.set_child(Some(&menu));
    });
    let column = gtk4::ColumnViewColumn::new(None, Some(factory));
    column.set_fixed_width(48);
    column.set_resizable(false);
    column
}

fn format_duration(duration_ms: Option<u64>) -> String {
    duration_ms.map_or_else(
        || "--:--".into(),
        |milliseconds| {
            let seconds = milliseconds / 1000;
            format!("{}:{:02}", seconds / 60, seconds % 60)
        },
    )
}

fn track_format(track: &Track) -> String {
    track
        .path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_uppercase()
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
    model: &gtk4::StringList,
    tracks: &Rc<RefCell<Vec<Track>>>,
    new_tracks: Vec<Track>,
) {
    *tracks.borrow_mut() = new_tracks;
    let positions = (0..tracks.borrow().len())
        .map(|position| tracks.borrow()[position].id.to_string())
        .collect::<Vec<_>>();
    let additions = positions.iter().map(String::as_str).collect::<Vec<_>>();
    model.splice(0, model.n_items(), &additions);
}
