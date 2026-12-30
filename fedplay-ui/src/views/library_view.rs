//! Vista tabular da biblioteca de músicas.

use fedplay_core::Track;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

type TrackHandler = Rc<RefCell<Option<Rc<dyn Fn(Track)>>>>;

#[derive(Default)]
struct TrackActions {
    add_to_playlist: TrackHandler,
    add_lyrics: TrackHandler,
    paste_lyrics: TrackHandler,
    search_lyrics: TrackHandler,
    search_cover: TrackHandler,
    open_artist: TrackHandler,
}

/// Vista da biblioteca de músicas.
pub struct LibraryView {
    pub widget: gtk4::Box,
    column_view: gtk4::ColumnView,
    model: gtk4::StringList,
    selection: gtk4::MultiSelection,
    selected_track_ids: Rc<RefCell<std::collections::HashSet<u64>>>,
    query: RefCell<String>,
    scrolled: gtk4::ScrolledWindow,
    tracks: Rc<RefCell<Vec<Track>>>,
    all_tracks: Rc<RefCell<Vec<Track>>>,
    import_button: gtk4::Button,
    count_label: gtk4::Label,
    actions: Rc<TrackActions>,
    manual_sort: Cell<Option<u8>>,
}

impl LibraryView {
    /// Cria uma nova vista tabular da biblioteca.
    pub fn new() -> Self {
        let model = gtk4::StringList::new(&[]);
        let sorted_model = gtk4::SortListModel::new(Some(model.clone()), None::<gtk4::Sorter>);
        let selection = gtk4::MultiSelection::new(Some(sorted_model.clone()));
        let selected_track_ids = Rc::new(RefCell::new(std::collections::HashSet::new()));

        let column_view = gtk4::ColumnView::new(Some(selection.clone()));
        column_view.add_css_class("library-table");
        column_view.set_show_row_separators(true);
        column_view.set_show_column_separators(false);

        let tracks = Rc::new(RefCell::new(Vec::<Track>::new()));
        let all_tracks = Rc::new(RefCell::new(Vec::<Track>::new()));
        let actions = Rc::new(TrackActions::default());
        column_view.append_column(&selection_column(
            selection.clone(),
            Rc::clone(&selected_track_ids),
        ));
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
                (heading == "Artist").then(|| Rc::clone(&actions.open_artist)),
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
        widget.append(&status);
        widget.append(&scrolled);
        widget.append(&panel);

        Self {
            widget,
            column_view,
            model,
            selection,
            selected_track_ids,
            query: RefCell::new(String::new()),
            scrolled,
            tracks,
            all_tracks,
            import_button,
            count_label,
            actions,
            manual_sort: Cell::new(None),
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

    pub fn get_selected_tracks(&self) -> Vec<Track> {
        let selected = self.selected_track_ids.borrow();
        self.tracks
            .borrow()
            .iter()
            .filter(|track| selected.contains(&track.id))
            .cloned()
            .collect()
    }

    pub fn sort_by(&self, field: u8) {
        self.manual_sort.set(Some(field));
        self.column_view
            .sort_by_column(None, gtk4::SortType::Ascending);
        let mut tracks = self.all_tracks.borrow().clone();
        sort_tracks(&mut tracks, field);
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

    pub fn connect_artist_activated(&self, callback: impl Fn(Track) + 'static) {
        *self.actions.open_artist.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn set_query(&self, query: &str) {
        let query = query.trim().to_lowercase();
        if *self.query.borrow() == query {
            return;
        }
        *self.query.borrow_mut() = query.clone();
        let filtered = self
            .all_tracks
            .borrow()
            .iter()
            .filter(|track| matches_search(track, &query))
            .cloned()
            .collect();
        render_tracks(&self.model, &self.tracks, filtered);
    }

    pub fn tracks_snapshot(&self) -> Vec<Track> {
        self.all_tracks.borrow().clone()
    }

    pub fn set_tracks(&self, mut new_tracks: Vec<Track>) {
        if let Some(field) = self.manual_sort.get() {
            sort_tracks(&mut new_tracks, field);
        }
        if *self.all_tracks.borrow() == new_tracks {
            return;
        }
        let selected_ids = self.selected_track_ids.borrow().clone();
        let scroll_position = self.scrolled.vadjustment().value();
        self.count_label
            .set_text(&crate::i18n::tracks(new_tracks.len()));
        *self.all_tracks.borrow_mut() = new_tracks;
        let query = self.query.borrow().clone();
        let filtered = self
            .all_tracks
            .borrow()
            .iter()
            .filter(|track| matches_search(track, &query))
            .cloned()
            .collect();
        render_tracks(&self.model, &self.tracks, filtered);
        self.selection.unselect_all();
        for position in 0..self.selection.n_items() {
            if track_for_item(self.selection.item(position), &self.tracks)
                .is_some_and(|track| selected_ids.contains(&track.id))
            {
                self.selection.select_item(position, false);
            }
        }
        let adjustment = self.scrolled.vadjustment();
        gtk4::glib::timeout_add_local_once(Duration::from_millis(60), move || {
            adjustment.set_value(scroll_position);
        });
    }
}

fn sort_tracks(tracks: &mut [Track], field: u8) {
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
    activate: Option<TrackHandler>,
) -> gtk4::ColumnViewColumn {
    let factory = gtk4::SignalListItemFactory::new();
    let setup_tracks = Rc::clone(&tracks);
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
        if let Some(activate) = activate.clone() {
            let button = gtk4::Button::new();
            button.add_css_class("flat");
            button.set_halign(gtk4::Align::Start);
            button.set_child(Some(&label));
            let list_item = item.clone();
            let tracks = Rc::clone(&setup_tracks);
            button.connect_clicked(move |_| {
                let Some(track) = track_for_item(list_item.item(), &tracks) else {
                    return;
                };
                if let Some(callback) = activate.borrow().as_ref().cloned() {
                    callback(track);
                }
            });
            item.set_child(Some(&button));
        } else {
            item.set_child(Some(&label));
        }
    });
    let bind_tracks = Rc::clone(&tracks);
    factory.connect_bind(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(track) = track_for_item(item.item(), &bind_tracks) else {
            return;
        };
        let label = item.child().and_then(|child| {
            child.clone().downcast::<gtk4::Label>().ok().or_else(|| {
                child
                    .downcast::<gtk4::Button>()
                    .ok()?
                    .child()?
                    .downcast::<gtk4::Label>()
                    .ok()
            })
        });
        if let Some(label) = label {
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

fn selection_column(
    selection: gtk4::MultiSelection,
    selected_track_ids: Rc<RefCell<std::collections::HashSet<u64>>>,
) -> gtk4::ColumnViewColumn {
    let factory = gtk4::SignalListItemFactory::new();
    let setup_selection = selection.clone();
    factory.connect_setup(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let check = gtk4::CheckButton::new();
        check.set_halign(gtk4::Align::Center);
        check.set_valign(gtk4::Align::Center);
        crate::i18n::action_label(&check, "Select track");
        let row = item.clone();
        let selection = setup_selection.clone();
        let selected_ids = Rc::clone(&selected_track_ids);
        let syncing = Rc::new(Cell::new(false));
        let syncing_for_toggle = Rc::clone(&syncing);
        let selected_ids_for_toggle = Rc::clone(&selected_ids);
        check.connect_toggled(move |check| {
            if syncing_for_toggle.get() {
                return;
            }
            let position = row.position();
            let Some(id) = row
                .item()
                .and_downcast::<gtk4::StringObject>()
                .and_then(|item| item.string().parse::<u64>().ok())
            else {
                return;
            };
            if check.is_active() {
                selected_ids_for_toggle.borrow_mut().insert(id);
                if position == u32::MAX {
                    return;
                }
                selection.select_item(position, false);
            } else {
                selected_ids_for_toggle.borrow_mut().remove(&id);
                if position != u32::MAX {
                    selection.unselect_item(position);
                }
            }
        });
        let click_check = check.clone();
        let click = gtk4::GestureClick::new();
        click.set_button(1);
        click.set_propagation_phase(gtk4::PropagationPhase::Capture);
        click.connect_pressed(move |gesture, _, _, _| {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            click_check.set_active(!click_check.is_active());
        });
        check.add_controller(click);
        let check_for_item = check.clone();
        let syncing_for_item = Rc::clone(&syncing);
        item.connect_item_notify(move |item| {
            let selected = item
                .item()
                .and_downcast::<gtk4::StringObject>()
                .and_then(|item| item.string().parse::<u64>().ok())
                .is_some_and(|id| selected_ids.borrow().contains(&id));
            syncing_for_item.set(true);
            check_for_item.set_active(selected);
            syncing_for_item.set(false);
        });
        item.set_child(Some(&check));
    });
    let column = gtk4::ColumnViewColumn::new(None, Some(factory));
    column.set_fixed_width(42);
    column.set_resizable(false);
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
    selection: gtk4::MultiSelection,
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
        edit.connect_clicked(move |_| {
            selection.select_item(selected_item.position(), true);
        });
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
