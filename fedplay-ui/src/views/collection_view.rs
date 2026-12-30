//! Vistas de artistas e álbuns da biblioteca local.
use fedplay_core::Track;
use gtk4::prelude::*;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

type Play = Rc<dyn Fn(Track, Vec<Track>)>;

#[derive(Clone)]
pub struct CollectionView {
    pub widget: gtk4::ScrolledWindow,
    content: gtk4::Box,
    tracks: Rc<RefCell<Vec<Track>>>,
    selected_artist: Rc<RefCell<Option<String>>>,
    mode: Mode,
    play: Rc<RefCell<Option<Play>>>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Artists,
    Albums,
}

impl CollectionView {
    pub fn new(mode: Mode) -> Self {
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 20);
        content.add_css_class("collection-content");
        content.set_margin_start(20);
        content.set_margin_end(20);
        content.set_margin_top(16);
        content.set_margin_bottom(24);
        let widget = gtk4::ScrolledWindow::new();
        widget.set_vexpand(true);
        widget.set_child(Some(&content));
        Self {
            widget,
            content,
            tracks: Rc::default(),
            selected_artist: Rc::default(),
            mode,
            play: Rc::default(),
        }
    }

    pub fn connect_play(&self, play: impl Fn(Track, Vec<Track>) + 'static) {
        *self.play.borrow_mut() = Some(Rc::new(play));
    }

    pub fn set_tracks(&self, tracks: Vec<Track>) {
        if *self.tracks.borrow() == tracks {
            return;
        }
        *self.tracks.borrow_mut() = tracks;
        self.render();
    }

    pub fn show_artist(&self, name: &str) {
        if self.mode == Mode::Artists {
            *self.selected_artist.borrow_mut() = Some(name.to_string());
            self.render();
        }
    }

    pub fn show_album_for_track(&self, selected: &Track) {
        if self.mode != Mode::Albums {
            return;
        }
        let album_tag = selected.metadata.album.as_deref().unwrap_or("").trim();
        let missing_album = album_tag.is_empty()
            || album_tag.eq_ignore_ascii_case("Unknown album")
            || album_tag.eq_ignore_ascii_case("Álbum Desconhecido");
        let selected_artist = crate::i18n::artist_name(&selected.display_artist());
        let matches = self
            .tracks
            .borrow()
            .iter()
            .filter(|track| {
                let album = track.metadata.album.as_deref().unwrap_or("").trim();
                let track_missing = album.is_empty()
                    || album.eq_ignore_ascii_case("Unknown album")
                    || album.eq_ignore_ascii_case("Álbum Desconhecido");
                if missing_album {
                    track_missing
                } else {
                    !track_missing
                        && album.eq_ignore_ascii_case(album_tag)
                        && crate::i18n::artist_name(&track.display_artist()) == selected_artist
                }
            })
            .cloned()
            .collect::<Vec<_>>();
        if !matches.is_empty() {
            let name = crate::i18n::album_name(album_tag);
            self.show_album(&name, &matches);
        }
    }

    fn render(&self) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let tracks = self.tracks.borrow().clone();
        let mut albums: BTreeMap<(String, String), Vec<Track>> = BTreeMap::new();
        let mut artists: BTreeMap<String, Vec<Track>> = BTreeMap::new();
        for track in tracks {
            let artist = crate::i18n::artist_name(&track.display_artist());
            let album_tag = track.metadata.album.as_deref().unwrap_or("").trim();
            let missing_album = album_tag.is_empty()
                || album_tag.eq_ignore_ascii_case("Unknown album")
                || album_tag.eq_ignore_ascii_case("Álbum Desconhecido");
            let (album_artist, album) = if missing_album {
                (String::new(), crate::i18n::tr("Unknown album").to_string())
            } else {
                (artist.clone(), crate::i18n::album_name(album_tag))
            };
            albums
                .entry((album_artist, album))
                .or_default()
                .push(track.clone());
            artists.entry(artist).or_default().push(track);
        }
        if self.mode == Mode::Albums {
            self.content
                .append(&section_label(&crate::i18n::tr("Albums in the collection")));
            let grid = gtk4::FlowBox::new();
            grid.set_selection_mode(gtk4::SelectionMode::None);
            grid.set_homogeneous(true);
            grid.set_min_children_per_line(2);
            grid.set_max_children_per_line(4);
            grid.set_row_spacing(16);
            grid.set_column_spacing(16);
            for ((artist, album), tracks) in albums {
                let display_artist = if artist.is_empty() {
                    crate::i18n::tr("Various artists").to_string()
                } else {
                    artist
                };
                let card = album_card(&album, &display_artist, &tracks);
                let view = self.clone();
                card.connect_clicked(move |_| view.show_album(&album, &tracks));
                grid.insert(&card, -1);
            }
            self.content.append(&grid);
        } else {
            let selected = self
                .selected_artist
                .borrow()
                .clone()
                .filter(|name| artists.contains_key(name))
                .or_else(|| artists.keys().next().cloned());
            let split = gtk4::Box::new(gtk4::Orientation::Horizontal, 20);
            let detail = gtk4::Box::new(gtk4::Orientation::Vertical, 20);
            detail.set_hexpand(true);
            if let Some(name) = selected {
                *self.selected_artist.borrow_mut() = Some(name.clone());
                let artist_tracks = artists.get(&name).cloned().unwrap_or_default();
                let hero = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
                hero.add_css_class("artist-hero");
                hero.set_margin_bottom(4);
                hero.append(&cover_for(artist_tracks.first(), 96, true));
                let info = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
                info.set_hexpand(true);
                info.set_valign(gtk4::Align::Center);
                info.append(&section_label(&crate::i18n::tr("LOCAL ARTIST")));
                let heading = gtk4::Label::new(Some(&name));
                heading.add_css_class("hero-title");
                heading.set_halign(gtk4::Align::Start);
                info.append(&heading);
                let genre = artist_tracks
                    .iter()
                    .find_map(|t| t.metadata.genre.as_deref())
                    .unwrap_or("");
                let count = crate::i18n::tracks(artist_tracks.len());
                info.append(&muted_label(&if genre.is_empty() {
                    count
                } else {
                    format!("{count} · {genre}")
                }));
                hero.append(&info);
                let play = gtk4::Button::with_label(&crate::i18n::tr("Play all"));
                play.add_css_class("suggested-action");
                let play_fn = Rc::clone(&self.play);
                play.connect_clicked(move |_| {
                    if let (Some(first), Some(callback)) =
                        (artist_tracks.first(), play_fn.borrow().as_ref())
                    {
                        callback(first.clone(), artist_tracks.clone());
                    }
                });
                hero.append(&play);
                detail.append(&hero);
                detail.append(&section_label(&crate::i18n::tr("Popular albums")));
                let grid = gtk4::FlowBox::new();
                grid.set_selection_mode(gtk4::SelectionMode::None);
                grid.set_homogeneous(true);
                grid.set_max_children_per_line(3);
                grid.set_min_children_per_line(2);
                grid.set_row_spacing(12);
                grid.set_column_spacing(12);
                for ((artist, album), tracks) in
                    albums.into_iter().filter(|((artist, album), tracks)| {
                        artist == &name
                            || (artist.is_empty()
                                && album == &crate::i18n::tr("Unknown album")
                                && tracks.iter().any(|track| {
                                    crate::i18n::artist_name(&track.display_artist()) == name
                                }))
                    })
                {
                    let display_artist = if artist.is_empty() {
                        name.clone()
                    } else {
                        artist
                    };
                    let card = album_card(&album, &display_artist, &tracks);
                    let view = self.clone();
                    card.connect_clicked(move |_| view.show_album(&album, &tracks));
                    grid.insert(&card, -1);
                }
                detail.append(&grid);
            }
            split.append(&detail);
            let names = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
            names.set_size_request(205, -1);
            names.append(&section_label(&crate::i18n::tr("Artists in the library")));
            let grid = gtk4::FlowBox::new();
            grid.set_selection_mode(gtk4::SelectionMode::None);
            grid.set_homogeneous(true);
            grid.set_min_children_per_line(2);
            grid.set_max_children_per_line(2);
            grid.set_row_spacing(8);
            grid.set_column_spacing(8);
            let mut artists = artists.into_iter().collect::<Vec<_>>();
            artists.sort_by(|left, right| {
                left.0
                    .to_lowercase()
                    .cmp(&right.0.to_lowercase())
                    .then_with(|| left.0.cmp(&right.0))
            });
            for (name, tracks) in artists {
                let card = gtk4::Button::new();
                card.add_css_class("artist-card");
                card.update_property(&[gtk4::accessible::Property::Label(&name)]);
                let box_ = gtk4::Box::new(gtk4::Orientation::Vertical, 5);
                box_.set_halign(gtk4::Align::Center);
                box_.append(&cover_for(tracks.first(), 48, true));
                let label = gtk4::Label::new(Some(&name));
                label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                label.set_max_width_chars(12);
                box_.append(&label);
                card.set_child(Some(&box_));
                if self.selected_artist.borrow().as_ref() == Some(&name) {
                    card.add_css_class("selected-card");
                    card.update_state(&[gtk4::accessible::State::Pressed(
                        gtk4::AccessibleTristate::True,
                    )]);
                } else {
                    card.update_state(&[gtk4::accessible::State::Pressed(
                        gtk4::AccessibleTristate::False,
                    )]);
                }
                let view = self.clone();
                card.connect_clicked(move |_| {
                    *view.selected_artist.borrow_mut() = Some(name.clone());
                    view.render();
                });
                grid.insert(&card, -1);
            }
            let artist_scroll = gtk4::ScrolledWindow::new();
            artist_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
            artist_scroll.set_vexpand(true);
            artist_scroll.set_child(Some(&grid));
            names.append(&artist_scroll);
            split.append(&names);
            self.content.append(&split);
        }
    }

    fn show_album(&self, album: &str, tracks: &[Track]) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let back = gtk4::Button::with_label(&crate::i18n::tr("Back"));
        back.set_halign(gtk4::Align::Start);
        let view = self.clone();
        back.connect_clicked(move |_| view.render());
        self.content.append(&back);
        let hero = gtk4::Box::new(gtk4::Orientation::Horizontal, 18);
        hero.add_css_class("artist-hero");
        hero.append(&cover_for(tracks.first(), 176, false));
        let info = gtk4::Box::new(gtk4::Orientation::Vertical, 7);
        info.set_valign(gtk4::Align::Center);
        let title = gtk4::Label::new(Some(album));
        title.add_css_class("hero-title");
        title.set_halign(gtk4::Align::Start);
        title.set_wrap(true);
        info.append(&title);
        if let Some(track) = tracks.first() {
            info.append(&muted_label(&crate::i18n::artist_name(
                &track.display_artist(),
            )));
        }
        info.append(&muted_label(&crate::i18n::tracks(tracks.len())));
        hero.append(&info);
        self.content.append(&hero);
        let list = gtk4::ListBox::new();
        list.add_css_class("sound-list");
        list.set_selection_mode(gtk4::SelectionMode::Single);
        let tracks = tracks.to_vec();
        for (index, track) in tracks.iter().enumerate() {
            let row = gtk4::ListBoxRow::new();
            row.add_css_class("album-track-row");
            let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
            line.set_margin_start(14);
            line.set_margin_end(14);
            line.set_margin_top(10);
            line.set_margin_bottom(10);
            let number = gtk4::Label::new(Some(&(index + 1).to_string()));
            number.add_css_class("numeric-mono");
            number.set_width_chars(3);
            line.append(&number);
            let label = gtk4::Label::new(Some(&track.display_title()));
            label.set_halign(gtk4::Align::Start);
            label.set_hexpand(true);
            label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            line.append(&label);
            if let Some(duration) = track.metadata.duration_ms {
                let duration = duration / 1000;
                let duration =
                    gtk4::Label::new(Some(&format!("{}:{:02}", duration / 60, duration % 60)));
                duration.add_css_class("numeric-mono");
                duration.add_css_class("dim-label");
                line.append(&duration);
            }
            row.set_child(Some(&line));
            list.append(&row);
        }
        let play = Rc::clone(&self.play);
        list.connect_row_activated(move |_, row| {
            if let (Some(track), Some(callback)) =
                (tracks.get(row.index() as usize), play.borrow().as_ref())
            {
                callback(track.clone(), tracks.clone());
            }
        });
        self.content.append(&list);
    }
}

pub fn cover_for(track: Option<&Track>, size: i32, round: bool) -> gtk4::Image {
    let image = gtk4::Image::from_icon_name("audio-x-generic-symbolic");
    image.set_pixel_size(size);
    image.set_size_request(size, size);
    image.add_css_class(if round { "round-cover" } else { "cover" });
    if let Some(track) = track {
        crate::artwork::request(&image, &track.path, size, false);
    }
    image
}

fn album_card(album: &str, artist: &str, tracks: &[Track]) -> gtk4::Button {
    let button = gtk4::Button::new();
    button.update_property(&[gtk4::accessible::Property::Label(&format!(
        "{album} · {artist}"
    ))]);
    button.add_css_class("album-card");
    let box_ = gtk4::Box::new(gtk4::Orientation::Vertical, 5);
    box_.append(&cover_for(tracks.first(), 260, false));
    for (text, class) in [
        (album.to_string(), "track-title"),
        (artist.to_string(), "track-artist"),
        (crate::i18n::tracks(tracks.len()), "caption"),
    ] {
        let label = gtk4::Label::new(Some(&text));
        label.add_css_class(class);
        label.set_halign(gtk4::Align::Start);
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        label.set_max_width_chars(23);
        box_.append(&label);
    }
    button.set_child(Some(&box_));
    button
}

fn section_label(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("section-title");
    label.set_halign(gtk4::Align::Start);
    label
}

fn muted_label(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("dim-label");
    label.set_halign(gtk4::Align::Start);
    label
}
