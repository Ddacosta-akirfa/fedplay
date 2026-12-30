//! Player bar persistente do Fedplay

use fedplay_audio::GStreamerPlayer;
use fedplay_core::{PlaybackState, RepeatMode, Track};
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Player bar na parte inferior da janela
pub struct PlayerBar {
    pub widget: gtk4::Box,
    title_label: gtk4::Label,
    artist_label: gtk4::Label,
    artist_button: gtk4::Button,
    album_label: gtk4::Label,
    album_button: gtk4::Button,
    details_label: gtk4::Label,
    cover_image: gtk4::Image,
    cover_button: gtk4::Button,
    play_button: gtk4::Button,
    prev_button: gtk4::Button,
    next_button: gtk4::Button,
    shuffle_button: gtk4::Button,
    repeat_button: gtk4::Button,
    favorite_button: gtk4::Button,
    add_playlist_button: gtk4::Button,
    lyrics_button: gtk4::Button,
    queue_button: gtk4::Button,
    track_changed: Rc<RefCell<Option<Rc<dyn Fn(Track)>>>>,
    progress_changed: Rc<RefCell<Option<Rc<dyn Fn(u64)>>>>,
    current_track: Rc<RefCell<Option<Track>>>,
    shuffle_enabled: Rc<RefCell<bool>>,
    repeat_mode: Rc<RefCell<RepeatMode>>,
    is_favorite: Rc<RefCell<bool>>,
    current_time: gtk4::Label,
    total_time: gtk4::Label,
    progress_scale: gtk4::Scale,
    volume_scale: gtk4::Scale,
    mute_button: gtk4::Button,
    last_volume: Rc<Cell<f64>>,
    updating_progress: Rc<Cell<bool>>,
    favorite_generation: Rc<Cell<u64>>,
    track_revision: Cell<u64>,
}

impl PlayerBar {
    /// Cria uma nova player bar
    pub fn new(player: Rc<RefCell<GStreamerPlayer>>) -> Self {
        let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
        bar.add_css_class("player-bar");

        // Coluna esquerda: capa + info
        let info_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
        info_box.set_size_request(350, -1);
        info_box.set_halign(gtk4::Align::Start);

        // Capa da música (agora guardamos a referência)
        let cover_image = gtk4::Image::from_icon_name("audio-x-generic-symbolic");
        cover_image.set_pixel_size(100);
        cover_image.set_size_request(100, 100);
        cover_image.add_css_class("cover");
        let cover_button = gtk4::Button::new();
        cover_button.set_size_request(100, 100);
        cover_button.add_css_class("flat");
        cover_button.add_css_class("player-link");
        cover_button.set_child(Some(&cover_image));
        crate::i18n::action_label(&cover_button, "Show lyrics");

        let text_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        text_box.set_valign(gtk4::Align::Center);
        text_box.set_hexpand(true);

        let title_label = gtk4::Label::new(Some(&crate::i18n::tr("No track selected")));
        title_label.add_css_class("body-medium");
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title_label.set_halign(gtk4::Align::Start);
        title_label.set_hexpand(true);
        title_label.set_max_width_chars(28);

        let artist_label = gtk4::Label::new(Some("Fedplay"));
        artist_label.add_css_class("dim-label");
        artist_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        artist_label.set_halign(gtk4::Align::Start);
        artist_label.set_hexpand(true);
        artist_label.set_max_width_chars(28);
        let artist_button = gtk4::Button::new();
        artist_button.add_css_class("flat");
        artist_button.add_css_class("player-link");
        artist_button.add_css_class("player-info-link");
        artist_button.set_halign(gtk4::Align::Start);
        artist_button.set_hexpand(true);
        artist_button.set_child(Some(&artist_label));
        crate::i18n::action_label(&artist_button, "Open artist page");

        text_box.append(&title_label);
        text_box.append(&artist_button);
        let album_label = gtk4::Label::new(Some(&crate::i18n::tr("Unknown album")));
        album_label.add_css_class("dim-label");
        album_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        album_label.set_halign(gtk4::Align::Start);
        album_label.set_hexpand(true);
        album_label.set_max_width_chars(36);
        let album_button = gtk4::Button::new();
        album_button.add_css_class("flat");
        album_button.add_css_class("player-link");
        album_button.add_css_class("player-info-link");
        album_button.set_halign(gtk4::Align::Start);
        album_button.set_hexpand(true);
        album_button.set_child(Some(&album_label));
        crate::i18n::action_label(&album_button, "Open album page");
        let details_label = gtk4::Label::new(None);
        details_label.add_css_class("dim-label");
        details_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        details_label.set_halign(gtk4::Align::Start);
        details_label.set_hexpand(true);
        details_label.set_max_width_chars(36);
        details_label.set_visible(false);
        text_box.append(&album_button);
        text_box.append(&details_label);

        info_box.append(&cover_button);
        info_box.append(&text_box);

        // Coluna central: controles
        let controls_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        controls_box.set_halign(gtk4::Align::Center);

        let buttons_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        buttons_box.set_halign(gtk4::Align::Center);

        let shuffle_button = gtk4::Button::from_icon_name("media-playlist-shuffle-symbolic");
        shuffle_button.add_css_class("control-button");
        crate::i18n::action_label(&shuffle_button, "Shuffle playback");
        let lyrics_button = gtk4::Button::from_icon_name("format-text-plaintext-symbolic");
        lyrics_button.add_css_class("control-button");
        crate::i18n::action_label(&lyrics_button, "Show lyrics");
        let queue_button = gtk4::Button::from_icon_name("view-list-symbolic");
        queue_button.add_css_class("control-button");
        crate::i18n::action_label(&queue_button, "Show current playlist");

        let prev_button = gtk4::Button::from_icon_name("media-skip-backward-symbolic");
        prev_button.add_css_class("control-button");
        crate::i18n::action_label(&prev_button, "Previous track");

        let play_button = gtk4::Button::from_icon_name("media-playback-start-symbolic");
        play_button.add_css_class("play-button");
        crate::i18n::action_label(&play_button, "Play/Pause");

        let next_button = gtk4::Button::from_icon_name("media-skip-forward-symbolic");
        next_button.add_css_class("control-button");
        crate::i18n::action_label(&next_button, "Next track");

        let repeat_button = gtk4::Button::from_icon_name("media-playlist-repeat-symbolic");
        repeat_button.add_css_class("control-button");
        crate::i18n::action_label(&repeat_button, "Repeat off");

        let favorite_button = gtk4::Button::from_icon_name("non-starred-symbolic");
        favorite_button.add_css_class("control-button");
        crate::i18n::action_label(&favorite_button, "Favorite this track");
        let add_playlist_button = gtk4::Button::from_icon_name("list-add-symbolic");
        add_playlist_button.add_css_class("control-button");
        crate::i18n::action_label(&add_playlist_button, "Add to playlist");

        // Lógica do Shuffle
        let shuffle_enabled = Rc::new(RefCell::new(false));
        let shuffle_btn_clone = shuffle_button.clone();
        let shuffle_state = shuffle_enabled.clone();
        shuffle_button.connect_clicked(move |_| {
            let mut state = shuffle_state.borrow_mut();
            *state = !*state;
            shuffle_btn_clone.update_state(&[gtk4::accessible::State::Pressed(if *state {
                gtk4::AccessibleTristate::True
            } else {
                gtk4::AccessibleTristate::False
            })]);
            if *state {
                shuffle_btn_clone.add_css_class("active");
                crate::i18n::action_label(&shuffle_btn_clone, "Shuffle enabled");
            } else {
                shuffle_btn_clone.remove_css_class("active");
                crate::i18n::action_label(&shuffle_btn_clone, "Shuffle playback");
            }
        });

        // Lógica do Play/Pause
        let player_play = player.clone();
        // let play_btn_clone = play_button.clone();

        play_button.connect_clicked(move |_| {
            let state = player_play.borrow().get_state();

            let result = if matches!(state.playback, PlaybackState::Playing) {
                player_play.borrow().pause()
            } else {
                player_play.borrow().play()
            };

            if let Err(error) = result {
                eprintln!("[Fedplay UI] Erro no controlo de reprodução: {error}");
            }
        });

        // Lógica do Repeat
        let repeat_mode = Rc::new(RefCell::new(RepeatMode::Off));
        let repeat_btn_clone = repeat_button.clone();
        let repeat_state = Rc::clone(&repeat_mode);

        repeat_button.connect_clicked(move |_| {
            let mut mode = repeat_state.borrow_mut();

            *mode = match *mode {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };

            repeat_btn_clone.set_icon_name(repeat_icon_name(*mode));
            crate::i18n::action_label(&repeat_btn_clone, repeat_tooltip(*mode));
            repeat_btn_clone.update_state(&[gtk4::accessible::State::Pressed(
                if *mode != RepeatMode::Off {
                    gtk4::AccessibleTristate::True
                } else {
                    gtk4::AccessibleTristate::False
                },
            )]);

            if *mode != RepeatMode::Off {
                repeat_btn_clone.add_css_class("active");
            } else {
                repeat_btn_clone.remove_css_class("active");
            }
        });

        let current_track: Rc<RefCell<Option<Track>>> = Rc::new(RefCell::new(None));
        // Lógica do Favorite
        let is_favorite = Rc::new(RefCell::new(false));
        let fav_btn_clone = favorite_button.clone();
        let fav_state = is_favorite.clone();
        let favorite_track = Rc::clone(&current_track);
        let favorite_generation = Rc::new(Cell::new(0u64));
        let click_generation = Rc::clone(&favorite_generation);
        favorite_button.connect_clicked(move |_| {
            let Some(track) = favorite_track.borrow().clone().filter(|t| t.id != 0) else {
                return;
            };
            let previous = *fav_state.borrow();
            let next = !previous;
            let generation = click_generation.get().wrapping_add(1);
            click_generation.set(generation);
            *fav_state.borrow_mut() = next;
            update_favorite_button(&fav_btn_clone, next);
            fav_btn_clone.set_sensitive(false);
            let state = Rc::clone(&fav_state);
            let button = fav_btn_clone.clone();
            let current = Rc::clone(&click_generation);
            crate::background::library(
                move |manager| {
                    manager
                        .set_favorite(track.id, next)
                        .map_err(|e| e.to_string())
                },
                move |result| {
                    if current.get() != generation {
                        return;
                    }
                    if let Err(error) = result {
                        eprintln!("Favoritos: {error}");
                        *state.borrow_mut() = previous;
                        update_favorite_button(&button, previous);
                    }
                    button.set_sensitive(true);
                },
            );
        });

        buttons_box.append(&queue_button);
        buttons_box.append(&lyrics_button);
        buttons_box.append(&shuffle_button);
        buttons_box.append(&prev_button);
        buttons_box.append(&play_button);
        buttons_box.append(&next_button);
        buttons_box.append(&repeat_button);
        buttons_box.append(&favorite_button);
        buttons_box.append(&add_playlist_button);

        // Slider de progresso
        let progress_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        progress_box.set_halign(gtk4::Align::Center);

        let current_time = gtk4::Label::new(Some("0:00"));
        current_time.add_css_class("numeric-mono");

        let scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.0, 100.0, 1.0);
        scale.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr(
            "Playback position",
        ))]);

        scale.set_draw_value(false);
        scale.set_size_request(300, -1);
        scale.set_range(0.0, 1.0);
        scale.set_increments(1.0, 5.0);
        scale.set_sensitive(false);

        let updating_progress = Rc::new(Cell::new(false));

        let player_seek = Rc::clone(&player);
        let updating_seek = Rc::clone(&updating_progress);

        scale.connect_value_changed(move |scale| {
            if updating_seek.get() {
                return;
            }

            let position_ms = scale.value().round() as u64;

            if let Err(error) = player_seek.borrow().seek(position_ms) {
                eprintln!("[Fedplay UI] Erro ao procurar posição: {error}");
            }
        });

        let total_time = gtk4::Label::new(Some("0:00"));
        total_time.add_css_class("numeric-mono");

        progress_box.append(&current_time);
        progress_box.append(&scale);
        progress_box.append(&total_time);

        controls_box.append(&buttons_box);
        controls_box.append(&progress_box);

        // Coluna direita: ações
        let actions_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        actions_box.set_halign(gtk4::Align::End);
        actions_box.set_size_request(190, -1);

        let mute_button = gtk4::Button::from_icon_name("audio-volume-high-symbolic");
        mute_button.add_css_class("flat");
        crate::i18n::action_label(&mute_button, "Mute");
        let volume_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.0, 1.0, 0.05);
        volume_scale.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr(
            "Volume",
        ))]);
        volume_scale.set_size_request(95, -1);
        volume_scale.set_draw_value(false);
        volume_scale.set_value(1.0);
        let last_volume = Rc::new(Cell::new(1.0));
        let volume_player = Rc::clone(&player);
        let mute_for_scale = mute_button.clone();
        let last_for_scale = Rc::clone(&last_volume);
        volume_scale.connect_value_changed(move |scale| {
            if let Err(error) = volume_player.borrow().set_volume(scale.value()) {
                eprintln!("Erro ao alterar volume: {error}");
            }
            if scale.value() > 0.0 {
                last_for_scale.set(scale.value());
                mute_for_scale.set_icon_name("audio-volume-high-symbolic");
                crate::i18n::action_label(&mute_for_scale, "Mute");
            } else {
                mute_for_scale.set_icon_name("audio-volume-muted-symbolic");
                crate::i18n::action_label(&mute_for_scale, "Unmute");
            }
        });
        actions_box.append(&mute_button);
        actions_box.append(&volume_scale);
        let scale_for_mute = volume_scale.clone();
        let last_for_mute = Rc::clone(&last_volume);
        mute_button.connect_clicked(move |button| {
            if scale_for_mute.value() > 0.0 {
                last_for_mute.set(scale_for_mute.value());
                scale_for_mute.set_value(0.0);
                button.set_icon_name("audio-volume-muted-symbolic");
                crate::i18n::action_label(button, "Unmute");
            } else {
                scale_for_mute.set_value(last_for_mute.get().max(0.05));
                button.set_icon_name("audio-volume-high-symbolic");
                crate::i18n::action_label(button, "Mute");
            }
        });
        let edit = gtk4::Button::from_icon_name("document-edit-symbolic");
        edit.add_css_class("flat");
        crate::i18n::action_label(&edit, "Edit Metadata");
        edit.set_action_name(Some("win.edit-current-tags"));
        actions_box.append(&edit);

        let layout = gtk4::CenterBox::new();
        layout.set_hexpand(true);
        layout.set_start_widget(Some(&info_box));
        layout.set_center_widget(Some(&controls_box));
        layout.set_end_widget(Some(&actions_box));
        bar.append(&layout);

        Self {
            widget: bar,
            title_label,
            artist_label,
            artist_button,
            album_label,
            album_button,
            details_label,
            cover_image,
            cover_button,
            play_button,
            prev_button,
            next_button,
            shuffle_button,
            repeat_button,
            favorite_button,
            add_playlist_button,
            lyrics_button,
            queue_button,
            track_changed: Rc::default(),
            progress_changed: Rc::default(),
            current_track,
            shuffle_enabled,
            repeat_mode,
            is_favorite,
            current_time,
            total_time,
            progress_scale: scale,
            volume_scale,
            mute_button,
            last_volume,
            updating_progress,
            favorite_generation,
            track_revision: Cell::new(0),
        }
    }

    pub fn connect_repeat_changed<F>(&self, callback: F)
    where
        F: Fn(RepeatMode) + 'static,
    {
        let repeat_state = Rc::clone(&self.repeat_mode);

        self.repeat_button.connect_clicked(move |_| {
            callback(*repeat_state.borrow());
        });
    }

    pub fn connect_shuffle_changed<F>(&self, callback: F)
    where
        F: Fn(bool) + 'static,
    {
        let shuffle_state = Rc::clone(&self.shuffle_enabled);

        self.shuffle_button.connect_clicked(move |_| {
            callback(*shuffle_state.borrow());
        });
    }

    pub fn connect_add_to_playlist(&self, callback: impl Fn(Track) + 'static) {
        let current = Rc::clone(&self.current_track);
        self.add_playlist_button.connect_clicked(move |_| {
            if let Some(track) = current.borrow().clone().filter(|track| track.id != 0) {
                callback(track);
            }
        });
    }

    pub fn connect_show_lyrics(&self, callback: impl Fn() + 'static) {
        let callback = Rc::new(callback);
        let lyrics_callback = Rc::clone(&callback);
        self.lyrics_button
            .connect_clicked(move |_| lyrics_callback());
        self.cover_button.connect_clicked(move |_| callback());
    }

    pub fn show_lyrics(&self) {
        self.lyrics_button.emit_clicked();
    }

    pub fn connect_show_queue(&self, callback: impl Fn() + 'static) {
        self.queue_button.connect_clicked(move |_| callback());
    }

    pub fn connect_artist_activated(&self, callback: impl Fn(Track) + 'static) {
        let current = Rc::clone(&self.current_track);
        self.artist_button.connect_clicked(move |_| {
            if let Some(track) = current.borrow().clone() {
                callback(track);
            }
        });
    }

    pub fn connect_album_activated(&self, callback: impl Fn(Track) + 'static) {
        let current = Rc::clone(&self.current_track);
        self.album_button.connect_clicked(move |_| {
            if let Some(track) = current.borrow().clone() {
                callback(track);
            }
        });
    }

    pub fn connect_track_changed(&self, callback: impl Fn(Track) + 'static) {
        *self.track_changed.borrow_mut() = Some(Rc::new(callback));
    }

    pub fn connect_progress_changed(&self, callback: impl Fn(u64) + 'static) {
        *self.progress_changed.borrow_mut() = Some(Rc::new(callback));
    }

    /// Atualiza as informações da faixa na interface
    pub fn set_track(&self, track: &Track) {
        self.track_revision
            .set(self.track_revision.get().wrapping_add(1));
        self.title_label.set_text(&track.display_title());
        self.artist_label
            .set_text(&crate::i18n::artist_name(&track.display_artist()));
        self.album_label.set_text(&crate::i18n::album_name(
            track.metadata.album.as_deref().unwrap_or(""),
        ));
        self.album_button.set_visible(track.id != 0);
        let mut details = Vec::new();
        if let Some(number) = track.metadata.track_number {
            details.push(crate::i18n::tr("Track {n}").replace("{n}", &number.to_string()));
        }
        if let Some(year) = track.metadata.year {
            details.push(year.to_string());
        }
        if let Some(genre) = &track.metadata.genre {
            details.push(genre.clone());
        }
        self.details_label.set_text(&details.join(" · "));
        self.details_label.set_visible(!details.is_empty());
        // self.play_button
        // .set_icon_name("media-playback-pause-symbolic");
        let changed = self
            .current_track
            .borrow()
            .as_ref()
            .is_none_or(|old| old.path != track.path);
        *self.current_track.borrow_mut() = Some(track.clone());
        if let Some(callback) = self.track_changed.borrow().as_ref().cloned() {
            callback(track.clone());
        }
        let generation = self.favorite_generation.get().wrapping_add(1);
        self.favorite_generation.set(generation);
        *self.is_favorite.borrow_mut() = false;
        update_favorite_button(&self.favorite_button, false);
        self.favorite_button.set_sensitive(track.id != 0);
        if track.id != 0 {
            let id = track.id;
            let state = Rc::clone(&self.is_favorite);
            let button = self.favorite_button.clone();
            let current = Rc::clone(&self.favorite_generation);
            self.favorite_button.set_sensitive(false);
            crate::background::library(
                move |manager| {
                    if changed {
                        manager.record_play(id).map_err(|e| e.to_string())?;
                    }
                    manager.is_favorite(id).map_err(|e| e.to_string())
                },
                move |result| {
                    if current.get() != generation {
                        return;
                    }
                    match result {
                        Ok(favorite) => {
                            *state.borrow_mut() = favorite;
                            update_favorite_button(&button, favorite);
                        }
                        Err(error) => eprintln!("Histórico/favoritos: {error}"),
                    }
                    button.set_sensitive(true);
                },
            );
        }

        // Carregar a capa do ficheiro
        self.update_cover_art(track);
    }

    /// Extrai e atualiza a capa da música
    fn update_cover_art(&self, track: &Track) {
        self.cover_image
            .set_icon_name(Some("audio-x-generic-symbolic"));
        crate::artwork::request(&self.cover_image, &track.path, 100, true);
    }

    /// Retorna a faixa atualmente carregada
    pub fn get_current_track(&self) -> Option<Track> {
        self.current_track.borrow().clone()
    }

    pub fn track_revision(&self) -> u64 {
        self.track_revision.get()
    }

    /// Atualiza o progresso da reprodução na interface.
    pub fn update_progress(&self, position_ms: u64, duration_ms: u64) {
        let duration = duration_ms.max(1);

        self.updating_progress.set(true);

        self.progress_scale.set_range(0.0, duration as f64);
        self.progress_scale
            .set_value(position_ms.min(duration_ms) as f64);

        self.progress_scale.set_sensitive(duration_ms > 0);

        self.current_time.set_text(&format_time(position_ms));
        self.total_time.set_text(&format_time(duration_ms));
        if let Some(callback) = self.progress_changed.borrow().as_ref().cloned() {
            callback(position_ms);
        }

        self.updating_progress.set(false);
    }

    /// Atualiza o botão de reprodução conforme o estado real do player.
    pub fn set_playback_state(&self, state: PlaybackState) {
        match state {
            PlaybackState::Playing => {
                self.play_button
                    .set_icon_name("media-playback-pause-symbolic");

                crate::i18n::action_label(&self.play_button, "Pause playback");
            }

            PlaybackState::Paused | PlaybackState::Stopped => {
                self.play_button
                    .set_icon_name("media-playback-start-symbolic");

                crate::i18n::action_label(&self.play_button, "Play");
            }
        }
    }

    pub fn cycle_repeat(&self) {
        self.repeat_button.emit_clicked();
    }

    pub fn set_shuffle(&self, enabled: bool) {
        if *self.shuffle_enabled.borrow() != enabled {
            self.shuffle_button.emit_clicked();
        }
    }

    pub fn set_repeat(&self, target: RepeatMode) {
        for _ in 0..3 {
            if *self.repeat_mode.borrow() == target {
                break;
            }
            self.repeat_button.emit_clicked();
        }
    }

    pub fn set_volume(&self, volume: f64) {
        self.volume_scale.set_value(volume.clamp(0.0, 1.0));
        if volume > 0.0 {
            self.last_volume.set(volume.clamp(0.0, 1.0));
        }
    }

    pub fn toggle_mute(&self) {
        self.mute_button.emit_clicked();
    }

    pub fn connect_seeked(&self, callback: impl Fn(u64) + 'static) {
        let updating = Rc::clone(&self.updating_progress);
        self.progress_scale.connect_value_changed(move |scale| {
            if !updating.get() {
                callback(scale.value().round() as u64);
            }
        });
    }

    pub fn toggle_playback(&self) {
        self.play_button.emit_clicked();
    }

    pub fn next(&self) {
        self.next_button.emit_clicked();
    }

    pub fn previous(&self) {
        self.prev_button.emit_clicked();
    }

    /// Regista uma acção para o botão de faixa anterior.
    pub fn connect_previous_clicked<F>(&self, callback: F)
    where
        F: Fn() + 'static,
    {
        self.prev_button.connect_clicked(move |_| {
            callback();
        });
    }

    /// Regista uma acção para o botão de próxima faixa.
    pub fn connect_next_clicked<F>(&self, callback: F)
    where
        F: Fn() + 'static,
    {
        self.next_button.connect_clicked(move |_| {
            callback();
        });
    }
}

fn update_favorite_button(button: &gtk4::Button, favorite: bool) {
    button.update_state(&[gtk4::accessible::State::Pressed(if favorite {
        gtk4::AccessibleTristate::True
    } else {
        gtk4::AccessibleTristate::False
    })]);
    button.set_icon_name(if favorite {
        "starred-symbolic"
    } else {
        "non-starred-symbolic"
    });
    if favorite {
        button.add_css_class("favorite-active");
    } else {
        button.remove_css_class("favorite-active");
    }
    crate::i18n::action_label(
        button,
        if favorite {
            "Remove from favorites"
        } else {
            "Favorite this track"
        },
    );
}

// Funcoes auxiliares

fn repeat_icon_name(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::Off | RepeatMode::All => "media-playlist-repeat-symbolic",
        RepeatMode::One => "media-playlist-repeat-song-symbolic",
    }
}

fn repeat_tooltip(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::Off => "Repeat off",
        RepeatMode::All => "Repeat all tracks",
        RepeatMode::One => "Repeat current track",
    }
}

/// Formata milissegundos no formato mm:ss ou hh:mm:ss.
fn format_time(milliseconds: u64) -> String {
    let total_seconds = milliseconds / 1000;

    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}
