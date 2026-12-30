//! Vista de letras sincronizadas com ficheiros LRC locais.

use fedplay_core::Track;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone)]
struct LyricLine {
    at_ms: Option<u64>,
    text: String,
}

#[derive(Clone)]
pub struct LyricsView {
    pub widget: gtk4::Box,
    background: gtk4::Picture,
    back_button: gtk4::Button,
    search_button: gtk4::Button,
    title: gtk4::Label,
    artist: gtk4::Label,
    album: gtk4::Label,
    cover: gtk4::Image,
    list: gtk4::ListBox,
    scroll: gtk4::ScrolledWindow,
    empty: gtk4::Label,
    auto_scroll: gtk4::Switch,
    open_button: gtk4::Button,
    paste_button: gtk4::Button,
    current_track: Rc<RefCell<Option<Track>>>,
    rows: Rc<RefCell<Vec<(gtk4::ListBoxRow, Option<u64>)>>>,
    current_line: Rc<Cell<Option<usize>>>,
    generation: Rc<Cell<u64>>,
}

impl LyricsView {
    pub fn new() -> Self {
        let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        widget.add_css_class("lyrics-view");

        let header = gtk4::CenterBox::new();
        header.add_css_class("lyrics-header");
        header.set_margin_start(14);
        header.set_margin_end(14);
        let back = gtk4::Button::from_icon_name("go-previous-symbolic");
        back.add_css_class("flat");
        crate::i18n::action_label(&back, "Back to All Music");
        let title = gtk4::Label::new(Some(&crate::i18n::tr("Synchronized Lyrics")));
        title.add_css_class("track-title");
        header.set_start_widget(Some(&back));
        header.set_center_widget(Some(&title));
        widget.append(&header);

        let body = gtk4::Box::new(gtk4::Orientation::Horizontal, 24);
        body.set_margin_start(20);
        body.set_margin_end(20);
        body.set_margin_top(20);
        body.set_margin_bottom(20);
        body.set_vexpand(true);

        let background = gtk4::Picture::new();
        background.set_content_fit(gtk4::ContentFit::Cover);
        background.set_can_shrink(true);
        background.set_hexpand(true);
        background.set_vexpand(true);
        background.add_css_class("lyrics-background");
        let scrim = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        scrim.set_can_target(false);
        scrim.add_css_class("lyrics-scrim");
        let panel = gtk4::Overlay::new();
        panel.set_child(Some(&background));
        panel.add_overlay(&scrim);
        panel.add_overlay(&body);

        let details = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        details.set_size_request(290, -1);
        details.set_hexpand(false);
        details.set_valign(gtk4::Align::Center);
        let cover = gtk4::Image::from_icon_name("audio-x-generic-symbolic");
        cover.set_pixel_size(230);
        cover.set_size_request(230, 230);
        cover.add_css_class("lyrics-cover");
        let title = gtk4::Label::new(Some(&crate::i18n::tr("No track selected")));
        title.add_css_class("hero-title");
        title.set_halign(gtk4::Align::Start);
        title.set_wrap(true);
        title.set_width_chars(24);
        title.set_max_width_chars(24);
        let artist = gtk4::Label::new(None);
        artist.add_css_class("track-artist");
        artist.set_halign(gtk4::Align::Start);
        let album = gtk4::Label::new(None);
        album.add_css_class("dim-label");
        album.set_halign(gtk4::Align::Start);
        let open = gtk4::Button::with_label(&crate::i18n::tr("Add or open LRC file"));
        open.add_css_class("pill");
        open.set_halign(gtk4::Align::Start);
        let paste = gtk4::Button::with_label(&crate::i18n::tr("Paste lyrics"));
        paste.add_css_class("pill");
        paste.set_halign(gtk4::Align::Start);
        let search = gtk4::Button::with_label(&crate::i18n::tr("Search lyrics online"));
        search.add_css_class("pill");
        search.set_halign(gtk4::Align::Start);
        let lyric_actions = gtk4::Grid::new();
        lyric_actions.set_column_spacing(8);
        lyric_actions.set_row_spacing(8);
        lyric_actions.set_halign(gtk4::Align::Start);
        paste.set_hexpand(false);
        lyric_actions.attach(&open, 0, 0, 1, 1);
        lyric_actions.attach(&search, 1, 0, 1, 1);
        lyric_actions.attach(&paste, 0, 1, 1, 1);
        details.append(&cover);
        details.append(&title);
        details.append(&artist);
        details.append(&album);
        details.append(&lyric_actions);

        let right = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        right.set_hexpand(true);
        right.set_vexpand(true);
        right.add_css_class("lyrics-panel");
        let auto_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        auto_row.add_css_class("lyrics-auto-scroll");
        auto_row.set_margin_start(14);
        auto_row.set_margin_end(14);
        auto_row.set_margin_top(10);
        auto_row.set_margin_bottom(10);
        let auto_label = gtk4::Label::new(Some(&crate::i18n::tr("Auto-scroll")));
        auto_label.set_hexpand(true);
        auto_label.set_halign(gtk4::Align::Start);
        let auto_scroll = gtk4::Switch::new();
        auto_scroll.set_active(true);
        auto_row.append(&auto_label);
        auto_row.append(&auto_scroll);
        right.append(&auto_row);

        let scroll = gtk4::ScrolledWindow::new();
        scroll.set_vexpand(true);
        scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        let list = gtk4::ListBox::new();
        list.add_css_class("lyrics-lines");
        list.set_selection_mode(gtk4::SelectionMode::None);
        let empty = gtk4::Label::new(Some(&crate::i18n::tr(
            "No LRC file found next to this track",
        )));
        empty.add_css_class("dim-label");
        empty.set_halign(gtk4::Align::Start);
        empty.set_margin_start(18);
        empty.set_margin_top(24);
        list.append(&empty);
        scroll.set_child(Some(&list));
        right.append(&scroll);

        body.append(&details);
        body.append(&right);
        widget.append(&panel);

        let view = Self {
            widget,
            background,
            back_button: back,
            search_button: search,
            title,
            artist,
            album,
            cover,
            list,
            scroll,
            empty,
            auto_scroll,
            open_button: open,
            paste_button: paste,
            current_track: Rc::new(RefCell::new(None)),
            rows: Rc::new(RefCell::new(Vec::new())),
            current_line: Rc::new(Cell::new(None)),
            generation: Rc::new(Cell::new(0)),
        };
        view
    }

    pub fn connect_back(&self, callback: impl Fn() + 'static) {
        self.back_button.connect_clicked(move |_| callback());
    }

    pub fn connect_search(&self, callback: impl Fn(Track) + 'static) {
        let current_track = Rc::clone(&self.current_track);
        self.search_button.connect_clicked(move |_| {
            if let Some(track) = current_track.borrow().clone() {
                callback(track);
            }
        });
    }

    pub fn connect_open(&self, callback: impl Fn(Track) + 'static) {
        let current_track = Rc::clone(&self.current_track);
        self.open_button.connect_clicked(move |_| {
            if let Some(track) = current_track.borrow().clone() {
                callback(track);
            }
        });
    }

    pub fn connect_paste(&self, callback: impl Fn(Track) + 'static) {
        let current_track = Rc::clone(&self.current_track);
        self.paste_button.connect_clicked(move |_| {
            if let Some(track) = current_track.borrow().clone() {
                callback(track);
            }
        });
    }

    pub fn set_track(&self, track: &Track) {
        *self.current_track.borrow_mut() = Some(track.clone());
        self.title.set_text(&track.display_title());
        self.artist
            .set_text(&crate::i18n::artist_name(&track.display_artist()));
        let mut details = track
            .metadata
            .album
            .as_deref()
            .map(crate::i18n::album_name)
            .unwrap_or_default();
        if let Some(year) = track.metadata.year {
            if !details.is_empty() {
                details.push_str(" · ");
            }
            details.push_str(&year.to_string());
        }
        self.album.set_text(&details);
        self.cover.set_icon_name(Some("audio-x-generic-symbolic"));
        crate::artwork::request(&self.cover, &track.path, 230, true);
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        let generation_cell = Rc::clone(&self.generation);
        let background = self.background.clone();
        let path = track.path.clone();
        crate::background::run(
            move || blurred_cover_bytes(&path),
            move |bytes| {
                if generation_cell.get() != generation {
                    return;
                }
                if let Some(bytes) = bytes {
                    if let Ok(texture) =
                        gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from_owned(bytes))
                    {
                        background.set_paintable(Some(&texture));
                    }
                } else {
                    background.set_paintable(None::<&gtk4::gdk::Paintable>);
                }
            },
        );
        self.render_lyrics(None);

        let path = lyrics_path(track);
        let view = self.clone();
        crate::background::run(
            move || path.and_then(|path| std::fs::read_to_string(path).ok()),
            move |content| {
                if view.generation.get() == generation {
                    view.render_lyrics(content.as_deref());
                }
            },
        );
    }

    pub fn update_progress(&self, position_ms: u64) {
        let active = self
            .rows
            .borrow()
            .iter()
            .enumerate()
            .filter_map(|(index, (_, time))| {
                time.filter(|time| *time <= position_ms).map(|_| index)
            })
            .last();
        if active == self.current_line.get() {
            return;
        }
        for (row, _) in self.rows.borrow().iter() {
            row.remove_css_class("near-lyric-line");
            row.remove_css_class("current-lyric-line");
        }
        self.current_line.set(active);
        if let Some(index) = active {
            if index > 0 {
                if let Some((row, _)) = self.rows.borrow().get(index - 1) {
                    row.add_css_class("near-lyric-line");
                }
            }
            if let Some((row, _)) = self.rows.borrow().get(index + 1) {
                row.add_css_class("near-lyric-line");
            }
            if let Some((row, _)) = self.rows.borrow().get(index) {
                row.add_css_class("current-lyric-line");
                if self.auto_scroll.is_active() {
                    let adjustment = self.scroll.vadjustment();
                    let target = (index as f64 * 48.0 - adjustment.page_size() * 0.35)
                        .clamp(0.0, (adjustment.upper() - adjustment.page_size()).max(0.0));
                    adjustment.set_value(target);
                }
            }
        }
    }

    fn render_lyrics(&self, content: Option<&str>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        self.rows.borrow_mut().clear();
        self.current_line.set(None);
        let lines = content.map(parse_lrc).unwrap_or_default();
        if lines.is_empty() {
            self.empty
                .set_text(&crate::i18n::tr("No LRC file found next to this track"));
            self.empty.set_visible(true);
            self.list.append(&self.empty);
            return;
        }
        self.empty.set_visible(false);
        for lyric in lines {
            let row = gtk4::ListBoxRow::new();
            row.add_css_class("lyric-line");
            let label = gtk4::Label::new(Some(&lyric.text));
            label.set_halign(gtk4::Align::Start);
            label.set_wrap(true);
            label.set_margin_start(14);
            label.set_margin_end(14);
            label.set_margin_top(10);
            label.set_margin_bottom(10);
            row.set_child(Some(&label));
            self.list.append(&row);
            self.rows.borrow_mut().push((row, lyric.at_ms));
        }
    }
}

fn blurred_cover_bytes(path: &std::path::Path) -> Option<Vec<u8>> {
    let bytes = fedplay_core::cached_cover(path).ok().flatten()?;
    let loader = gtk4::gdk_pixbuf::PixbufLoader::new();
    loader.write(&bytes).ok()?;
    loader.close().ok()?;
    let pixbuf = loader.pixbuf()?;
    let low_res = pixbuf.scale_simple(64, 40, gtk4::gdk_pixbuf::InterpType::Bilinear)?;
    let blurred = low_res.scale_simple(1280, 800, gtk4::gdk_pixbuf::InterpType::Bilinear)?;
    blurred.save_to_bufferv("png", &[]).ok()
}

pub fn store_lyrics(track: &Track, content: &str) -> Result<(), String> {
    let path = lyrics_path_for_save(track);
    std::fs::write(path, content).map_err(|error| error.to_string())
}

fn lyrics_path(track: &Track) -> Option<PathBuf> {
    let lower = lyrics_path_for_save(track);
    if lower.is_file() {
        return Some(lower);
    }
    let upper = track.path.with_extension("LRC");
    upper.is_file().then_some(upper)
}

fn lyrics_path_for_save(track: &Track) -> PathBuf {
    let lower = track.path.with_extension("lrc");
    if lower.is_file() {
        lower
    } else {
        let upper = track.path.with_extension("LRC");
        if upper.is_file() { upper } else { lower }
    }
}

fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut result = Vec::new();
    for raw in content.trim_start_matches('\u{feff}').lines() {
        let mut remaining = raw.trim();
        let mut timestamps = Vec::new();
        while let Some(rest) = remaining.strip_prefix('[') {
            let Some((stamp, tail)) = rest.split_once(']') else {
                break;
            };
            if let Some(at_ms) = parse_timestamp(stamp) {
                timestamps.push(at_ms);
                remaining = tail;
            } else {
                break;
            }
        }
        let text = strip_inline_timestamps(remaining).trim().to_string();
        if timestamps.is_empty() {
            if !text.is_empty() && !raw.trim_start().starts_with('[') {
                result.push(LyricLine { at_ms: None, text });
            }
        } else {
            for at_ms in timestamps {
                result.push(LyricLine {
                    at_ms: Some(at_ms),
                    text: text.clone(),
                });
            }
        }
    }
    result
}

fn strip_inline_timestamps(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut remaining = input;
    while let Some(start) = remaining.find('<') {
        output.push_str(&remaining[..start]);
        let after_open = &remaining[start + 1..];
        let Some(end) = after_open.find('>') else {
            output.push_str(&remaining[start..]);
            return output;
        };
        let marker = &after_open[..end];
        if parse_timestamp(marker).is_some() {
            remaining = &after_open[end + 1..];
        } else {
            output.push('<');
            output.push_str(marker);
            output.push('>');
            remaining = &after_open[end + 1..];
        }
    }
    output.push_str(remaining);
    output
}

fn parse_timestamp(value: &str) -> Option<u64> {
    let (minutes, rest) = value.split_once(':')?;
    let (seconds, fraction) = rest.split_once('.').unwrap_or((rest, ""));
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<u64>().ok()?;
    if seconds >= 60 {
        return None;
    }
    let fraction_ms = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        _ => fraction.get(..3)?.parse::<u64>().ok()?,
    };
    Some((minutes * 60 + seconds) * 1000 + fraction_ms)
}
