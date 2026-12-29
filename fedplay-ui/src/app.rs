use crate::views::{EmptyView, LibraryView, PlaylistsView, TagEditorDialog};
use crate::widgets::{PlayerBar, Sidebar};

use fedplay_audio::{GStreamerPlayer, PlayerEvent};
use fedplay_core::{
    Database, LibraryManager, PlaybackQueue, PlaybackState, QueueAction, Track, read_metadata,
};

use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// Aplicação principal do FedPlay.
pub struct FedplayApp {
    app: adw::Application,
    player: Rc<RefCell<GStreamerPlayer>>,
    library: Arc<Mutex<LibraryManager>>,
    playback_queue: Rc<RefCell<PlaybackQueue>>,
    notifications_enabled: Rc<Cell<bool>>,
}

impl FedplayApp {
    pub fn new(app: &adw::Application) -> Result<Self, String> {
        let player = GStreamerPlayer::new()
            .map_err(|error| format!("Não foi possível inicializar o leitor: {error}"))?;

        let path = database_path()?;

        let database = Database::new(&path)
            .map_err(|error| format!("Não foi possível inicializar a base de dados: {error}"))?;

        let library = LibraryManager::new(database);

        Ok(Self {
            app: app.clone(),
            player: Rc::new(RefCell::new(player)),
            library: Arc::new(Mutex::new(library)),
            playback_queue: Rc::new(RefCell::new(PlaybackQueue::new())),
            notifications_enabled: Rc::new(Cell::new(crate::notifications::enabled())),
        })
    }

    pub fn build_ui(&self) {
        self.load_css();

        // Ativar a monitorização dos eventos do GStreamer.
        if let Err(error) = self.player.borrow_mut().attach_bus_watch() {
            eprintln!("Não foi possível iniciar a monitorização do áudio: {error}");
        }

        let window = self.build_main_window();

        let toast_overlay = adw::ToastOverlay::new();

        let player_bar = Rc::new(PlayerBar::new(Rc::clone(&self.player)));
        let add_parent = window.clone();
        let add_toast = toast_overlay.clone();
        player_bar.connect_add_to_playlist(move |track| {
            show_add_to_playlist_dialog(&add_parent, &add_toast, track);
        });

        self.setup_shortcuts(&window, &player_bar);

        // Obter o receptor dos eventos do player.
        let event_rx = self.player.borrow_mut().take_events();

        if let Some(event_rx) = event_rx {
            let player_bar_events = Rc::clone(&player_bar);

            let queue_events = Rc::clone(&self.playback_queue);
            let player_events = Rc::clone(&self.player);
            let notifications = Rc::clone(&self.notifications_enabled);
            let notification_app = self.app.clone();

            glib::timeout_add_local(Duration::from_millis(100), move || {
                loop {
                    match event_rx.try_recv() {
                        Ok(event) => match event {
                            PlayerEvent::EndOfStream => {
                                println!("[Fedplay UI] A faixa terminou.");

                                let (action, next_track) = {
                                    let mut queue = queue_events.borrow_mut();

                                    let action = queue.on_track_finished();
                                    let track = queue.current().cloned();

                                    (action, track)
                                };

                                match action {
                                    QueueAction::PlayNext => {
                                        if let Some(track) = next_track {
                                            let mut player = player_events.borrow_mut();

                                            match player.load(&track) {
                                                Ok(()) => match player.play() {
                                                    Ok(()) => {
                                                        println!(
                                                            "[Fedplay UI] A reproduzir: {}",
                                                            track.display_title()
                                                        );

                                                        player_bar_events.set_track(&track);
                                                        player_bar_events.set_playback_state(
                                                            PlaybackState::Playing,
                                                        );
                                                    }
                                                    Err(error) => {
                                                        eprintln!(
                                                            "[Fedplay UI] Não foi possível reproduzir a próxima faixa: {error}"
                                                        );

                                                        player_bar_events.set_playback_state(
                                                            PlaybackState::Stopped,
                                                        );
                                                        player_bar_events.update_progress(0, 0);
                                                    }
                                                },
                                                Err(error) => {
                                                    eprintln!(
                                                        "[Fedplay UI] Não foi possível carregar a próxima faixa: {error}"
                                                    );

                                                    player_bar_events
                                                        .set_playback_state(PlaybackState::Stopped);
                                                    player_bar_events.update_progress(0, 0);
                                                }
                                            }
                                        }
                                    }

                                    QueueAction::ReplayCurrent => {
                                        let player = player_events.borrow_mut();
                                        //  let mut player = player_events.borrow_mut();

                                        if player.seek(0).is_ok() && player.play().is_ok() {
                                            println!("[Fedplay UI] A repetir a faixa actual.");

                                            player_bar_events
                                                .set_playback_state(PlaybackState::Playing);
                                        } else {
                                            eprintln!(
                                                "[Fedplay UI] Não foi possível repetir a faixa."
                                            );

                                            player_bar_events
                                                .set_playback_state(PlaybackState::Stopped);
                                            player_bar_events.update_progress(0, 0);
                                        }
                                    }

                                    QueueAction::Finished => {
                                        println!("[Fedplay UI] Fim da fila de reprodução.");

                                        let _ = player_events.borrow_mut().stop();

                                        player_bar_events
                                            .set_playback_state(PlaybackState::Stopped);
                                        player_bar_events.update_progress(0, 0);
                                    }
                                }
                            }

                            PlayerEvent::Error { message, debug } => {
                                if notifications.get() {
                                    crate::notifications::playback_error(
                                        &notification_app,
                                        &message,
                                    );
                                }
                                eprintln!("[Fedplay UI] Erro: {message}");

                                if let Some(details) = debug {
                                    eprintln!("[Fedplay UI] Detalhes: {details}");
                                }

                                player_bar_events.set_playback_state(PlaybackState::Stopped);
                                player_bar_events.update_progress(0, 0);
                            }

                            PlayerEvent::StateChanged(state) => {
                                println!("[Fedplay UI] Estado de reprodução: {:?}", state);

                                player_bar_events.set_playback_state(state);
                            }
                        },

                        Err(mpsc::TryRecvError::Empty) => break,

                        Err(mpsc::TryRecvError::Disconnected) => {
                            return ControlFlow::Break;
                        }
                    }
                }

                ControlFlow::Continue
            });
        }

        let mpris = Rc::new(fedplay_dbus::Service::start());
        let seek_service = Rc::clone(&mpris);
        player_bar.connect_seeked(move |position| seek_service.seeked(position));
        let mpris_player = Rc::clone(&self.player);
        let mpris_bar = Rc::clone(&player_bar);
        let mpris_queue = Rc::clone(&self.playback_queue);
        let mpris_window = window.clone();
        let notification_app = self.app.clone();
        let notifications = Rc::clone(&self.notifications_enabled);
        let mut notified_track = None;
        let art_revision = Rc::new(Cell::new(0u64));
        let art_url: Rc<RefCell<Option<String>>> = Rc::default();
        let mut last_progress = (u64::MAX, u64::MAX);
        glib::timeout_add_local(Duration::from_millis(250), move || {
            use fedplay_dbus::Command;
            while let Ok(command) = mpris.commands.try_recv() {
                match command {
                    Command::Raise => mpris_window.present(),
                    Command::Next => mpris_bar.next(),
                    Command::Previous => mpris_bar.previous(),
                    Command::Play => {
                        if mpris_player.borrow().get_state().playback != PlaybackState::Playing {
                            mpris_bar.toggle_playback();
                        }
                    }
                    Command::Pause => {
                        if mpris_player.borrow().get_state().playback == PlaybackState::Playing {
                            mpris_bar.toggle_playback();
                        }
                    }
                    Command::PlayPause => mpris_bar.toggle_playback(),
                    Command::Stop => {
                        let _ = mpris_player.borrow().stop();
                    }
                    Command::SetVolume(volume) => mpris_bar.set_volume(volume),
                    Command::SetShuffle(enabled) => mpris_bar.set_shuffle(enabled),
                    Command::SetLoopStatus(status) => {
                        let mode = match status.as_str() {
                            "Track" => fedplay_core::RepeatMode::One,
                            "Playlist" => fedplay_core::RepeatMode::All,
                            _ => fedplay_core::RepeatMode::Off,
                        };
                        mpris_bar.set_repeat(mode);
                    }
                    Command::Seek(offset) => {
                        let player = mpris_player.borrow();
                        let position = player.get_position().unwrap_or(0) as i64;
                        let target = position.saturating_add(offset / 1000).max(0) as u64;
                        if player.seek(target).is_ok() {
                            mpris.seeked(target);
                        }
                    }
                    Command::OpenUri(uri) => {
                        let file = gtk4::gio::File::for_uri(&uri);
                        if let Some(path) = file.path() {
                            let player = Rc::clone(&mpris_player);
                            let bar = Rc::clone(&mpris_bar);
                            crate::background::run(
                                move || {
                                    if !path.is_file() {
                                        return Err(
                                            "O caminho selecionado não corresponde a um ficheiro."
                                                .to_string(),
                                        );
                                    }
                                    let mut metadata = read_metadata(&path).unwrap_or_default();
                                    if metadata.title.is_none() {
                                        metadata.title = path
                                            .file_stem()
                                            .and_then(|name| name.to_str())
                                            .map(str::to_string);
                                    }
                                    Ok(Track::new(0, path, metadata))
                                },
                                move |result| {
                                    let result =
                                        result.and_then(|track| load_track(&player, &bar, track));
                                    if let Err(error) = result {
                                        eprintln!("Erro ao abrir faixa: {error}");
                                    }
                                },
                            );
                        }
                    }
                    Command::SetPosition(position) => {
                        if position >= 0 {
                            let target = position as u64 / 1000;
                            if mpris_player.borrow().seek(target).is_ok() {
                                mpris.seeked(target);
                            }
                        }
                    }
                }
            }
            let player = mpris_player.borrow();
            let state = player.get_state();
            let (position, duration) = if state.playback == PlaybackState::Stopped {
                (0, 0)
            } else {
                (
                    player.get_position().unwrap_or(state.position_ms),
                    player.get_duration().unwrap_or(state.duration_ms),
                )
            };
            if last_progress != (position, duration) {
                mpris_bar.update_progress(position, duration);
                last_progress = (position, duration);
            }
            let track = mpris_bar.get_current_track();
            let revision = mpris_bar.track_revision();
            if art_revision.get() != revision {
                art_revision.set(revision);
                *art_url.borrow_mut() = None;
                if let Some(track) = track.as_ref() {
                    let path = track.path.clone();
                    let guard = Rc::clone(&art_revision);
                    let result_url = Rc::clone(&art_url);
                    crate::background::run(
                        move || fedplay_core::cached_cover_file(&path),
                        move |result| {
                            if guard.get() != revision {
                                return;
                            }
                            if let Ok(Some(path)) = result {
                                *result_url.borrow_mut() =
                                    Some(gtk4::gio::File::for_path(path).uri().to_string());
                            }
                        },
                    );
                }
            }
            let mut snapshot =
                fedplay_dbus::Snapshot::new(state.playback, track.as_ref(), position, duration);
            snapshot.volume = state.volume;
            snapshot.art_url = art_url.borrow().clone();
            let queue = mpris_queue.borrow();
            snapshot.shuffle = queue.is_shuffle_enabled();
            snapshot.loop_status = match queue.repeat_mode() {
                fedplay_core::RepeatMode::Off => "None",
                fedplay_core::RepeatMode::One => "Track",
                fedplay_core::RepeatMode::All => "Playlist",
            }
            .into();
            drop(queue);
            if state.playback == PlaybackState::Playing {
                if let Some(track) = track.as_ref() {
                    if notified_track.as_ref() != Some(&track.path) {
                        if notifications.get() {
                            crate::notifications::now_playing(&notification_app, track);
                        }
                        notified_track = Some(track.path.clone());
                    }
                }
            } else if state.playback == PlaybackState::Stopped {
                if notified_track.take().is_some() {
                    notification_app.withdraw_notification("now-playing");
                }
            }
            mpris.update(snapshot);
            ControlFlow::Continue
        });

        let sidebar = Sidebar::new();

        let title = adw::WindowTitle::new(&crate::i18n::tr("All Music"), &crate::i18n::tracks(0));

        // Cabeçalho com título dinâmico.
        let header = adw::HeaderBar::new();
        header.set_show_title(false);

        let content_stack = self.build_content_stack(
            &player_bar,
            &window,
            &toast_overlay,
            &title,
            &header,
            &sidebar,
        );

        // Configurar os botões do cabeçalho.
        self.setup_header_actions(&header);

        // Área de conteúdo.
        let content_toolbar = adw::ToolbarView::new();
        content_toolbar.add_top_bar(&header);
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let heading = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        heading.add_css_class("content-heading");
        title.set_halign(gtk4::Align::Start);
        heading.append(&title);
        content.append(&heading);
        content.append(&content_stack);
        content_toolbar.set_content(Some(&content));

        // Navegação principal.
        let split_view = self.build_split_view(&sidebar, &content_toolbar);
        split_view.set_vexpand(true);

        // O conteúdo ocupa o espaço disponível e o leitor permanece no rodapé.
        let main_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        main_box.set_vexpand(true);
        player_bar.widget.set_vexpand(false);
        player_bar.widget.set_valign(gtk4::Align::Fill);
        main_box.append(&split_view);
        main_box.append(&player_bar.widget);

        toast_overlay.set_child(Some(&main_box));
        window.set_content(Some(&toast_overlay));

        window.present();
    }

    // --------------------------------------------------
    // Janela principal
    // --------------------------------------------------

    fn build_main_window(&self) -> adw::ApplicationWindow {
        let window = adw::ApplicationWindow::builder()
            .application(&self.app)
            .title("FedPlay")
            .default_width(1440)
            .default_height(900)
            .build();

        window.add_css_class("fedplay-window");
        crate::theme::attach(&window);

        window
    }

    // --------------------------------------------------
    // Cabeçalho
    // --------------------------------------------------

    fn setup_shortcuts(&self, window: &adw::ApplicationWindow, bar: &Rc<PlayerBar>) {
        for (name, accelerator) in [
            ("next-track", "<Control>Right"),
            ("previous-track", "<Control>Left"),
        ] {
            let action = gtk4::gio::SimpleAction::new(name, None);
            let bar = Rc::clone(bar);
            action.connect_activate(move |_, _| match name {
                "toggle-play" => bar.toggle_playback(),
                "next-track" => bar.next(),
                "previous-track" => bar.previous(),
                _ => bar.cycle_repeat(),
            });
            window.add_action(&action);
            self.app
                .set_accels_for_action(&format!("win.{name}"), &[accelerator]);
        }
        // As teclas simples só são tratadas fora de campos de texto.
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let parent = window.downgrade();
        let bar = Rc::clone(bar);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if modifiers.intersects(
                gtk4::gdk::ModifierType::CONTROL_MASK
                    | gtk4::gdk::ModifierType::ALT_MASK
                    | gtk4::gdk::ModifierType::SUPER_MASK
                    | gtk4::gdk::ModifierType::SHIFT_MASK,
            ) {
                return glib::Propagation::Proceed;
            }
            let mut focus = parent
                .upgrade()
                .and_then(|w| gtk4::prelude::GtkWindowExt::focus(&w));
            while let Some(widget) = focus {
                if widget.is::<gtk4::Editable>()
                    || widget.is::<gtk4::TextView>()
                    || (key == gtk4::gdk::Key::space && widget.is::<gtk4::Button>())
                {
                    return glib::Propagation::Proceed;
                }
                focus = widget.parent();
            }
            match key {
                gtk4::gdk::Key::space => bar.toggle_playback(),
                gtk4::gdk::Key::r => bar.cycle_repeat(),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        window.add_controller(keys);
        let preferences = gtk4::gio::SimpleAction::new("preferences", None);
        let parent = window.clone();
        let notifications = Rc::clone(&self.notifications_enabled);
        preferences
            .connect_activate(move |_, _| show_preferences(&parent, Rc::clone(&notifications)));
        window.add_action(&preferences);
        self.app
            .set_accels_for_action("win.preferences", &["<Control>comma"]);
    }

    fn setup_header_actions(&self, header: &adw::HeaderBar) {
        // Menu principal.
        let menu_button = gtk4::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        crate::i18n::action_label(&menu_button, "Main menu");
        menu_button.add_css_class("flat");

        let menu = gtk4::gio::Menu::new();
        menu.append(
            Some(&crate::i18n::tr("Preferences")),
            Some("win.preferences"),
        );
        menu_button.set_menu_model(Some(&menu));

        header.pack_end(&menu_button);
    }

    // --------------------------------------------------
    // Navegação e conteúdo
    // --------------------------------------------------

    fn build_content_stack(
        &self,
        player_bar: &Rc<PlayerBar>,
        window: &adw::ApplicationWindow,
        toast_overlay: &adw::ToastOverlay,
        title: &adw::WindowTitle,
        header: &adw::HeaderBar,
        sidebar: &Sidebar,
    ) -> gtk4::Stack {
        let stack = gtk4::Stack::new();

        // Views
        let library_view = Rc::new(LibraryView::new());
        let empty_view = EmptyView::new();

        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);

        stack.set_vexpand(true);
        stack.set_hexpand(true);

        self.setup_add_button(
            header,
            window,
            Rc::clone(&library_view),
            &stack,
            toast_overlay,
            title,
        );
        self.setup_edit_button(
            header,
            window,
            player_bar,
            toast_overlay,
            Rc::clone(&library_view),
        );
        let lyrics_view = crate::views::LyricsView::new();
        let add_parent = window.clone();
        let add_toast = toast_overlay.clone();
        let add_lyrics_view = lyrics_view.clone();
        library_view.connect_add_to_playlist({
            let parent = window.clone();
            let toast = toast_overlay.clone();
            move |track| show_add_to_playlist_dialog(&parent, &toast, track)
        });
        library_view.connect_add_lyrics(move |track| {
            open_lyrics_file_dialog(&add_parent, &add_toast, &add_lyrics_view, track);
        });
        let paste_parent = window.clone();
        let paste_toast = toast_overlay.clone();
        let paste_view = lyrics_view.clone();
        library_view.connect_paste_lyrics(move |track| {
            paste_lyrics_dialog(&paste_parent, &paste_toast, &paste_view, track);
        });
        let search_parent = window.clone();
        let search_toast = toast_overlay.clone();
        library_view.connect_search_lyrics(move |track| {
            open_track_web_search(&search_parent, &search_toast, &track, false);
        });
        let cover_parent = window.clone();
        let cover_toast = toast_overlay.clone();
        library_view.connect_search_cover(move |track| {
            open_track_web_search(&cover_parent, &cover_toast, &track, true);
        });
        let lyrics_back_stack = stack.clone();
        lyrics_view.connect_back(move || lyrics_back_stack.set_visible_child_name("library"));
        let lyrics_open_parent = window.clone();
        let lyrics_open_toast = toast_overlay.clone();
        let lyrics_open_view = lyrics_view.clone();
        lyrics_view.connect_open(move |track| {
            open_lyrics_file_dialog(
                &lyrics_open_parent,
                &lyrics_open_toast,
                &lyrics_open_view,
                track,
            );
        });
        let paste_lyrics_parent = window.clone();
        let paste_lyrics_toast = toast_overlay.clone();
        let paste_lyrics_view = lyrics_view.clone();
        lyrics_view.connect_paste(move |track| {
            paste_lyrics_dialog(
                &paste_lyrics_parent,
                &paste_lyrics_toast,
                &paste_lyrics_view,
                track,
            );
        });
        let lyrics_search_parent = window.clone();
        let lyrics_search_toast = toast_overlay.clone();
        lyrics_view.connect_search(move |track| {
            open_track_web_search(&lyrics_search_parent, &lyrics_search_toast, &track, false);
        });
        let lyrics_for_track = lyrics_view.clone();
        player_bar.connect_track_changed(move |track| lyrics_for_track.set_track(&track));
        let lyrics_for_progress = lyrics_view.clone();
        player_bar.connect_progress_changed(move |position| {
            lyrics_for_progress.update_progress(position);
        });
        let lyrics_for_button = lyrics_view.clone();
        let lyrics_stack = stack.clone();
        let lyrics_player = Rc::clone(player_bar);
        player_bar.connect_show_lyrics(move || {
            if let Some(track) = lyrics_player.get_current_track() {
                lyrics_for_button.set_track(&track);
            }
            lyrics_stack.set_visible_child_name("lyrics");
        });
        let artists_view = crate::views::collection_view::CollectionView::new(
            crate::views::collection_view::Mode::Artists,
        );
        let albums_view = crate::views::collection_view::CollectionView::new(
            crate::views::collection_view::Mode::Albums,
        );
        let playlists_view = PlaylistsView::new();
        let export_toast = toast_overlay.clone();
        playlists_view.connect_exported(move |count| {
            show_toast(
                &export_toast,
                &crate::i18n::count(count, "{n} track exported", "{n} tracks exported"),
            );
        });

        let playlist_player = Rc::clone(&self.player);
        let playlist_bar = Rc::clone(player_bar);
        let playlist_queue = Rc::clone(&self.playback_queue);
        let play_collection = Rc::new(move |track: Track, tracks: Vec<Track>| {
            {
                let mut queue = playlist_queue.borrow_mut();
                queue.replace_tracks(tracks);
                if let Some(index) = queue.tracks().iter().position(|t| t.id == track.id) {
                    queue.set_current(index);
                }
            }
            let mut player = playlist_player.borrow_mut();
            if player.load(&track).is_ok() && player.play().is_ok() {
                playlist_bar.set_track(&track);
            }
        });
        let play = Rc::clone(&play_collection);
        playlists_view.connect_track_activated(move |track, tracks| play(track, tracks));
        let play = Rc::clone(&play_collection);
        artists_view.connect_play(move |track, tracks| play(track, tracks));
        let play = Rc::clone(&play_collection);
        albums_view.connect_play(move |track, tracks| play(track, tracks));
        let refresh_playlists = playlists_view.clone();
        stack.connect_visible_child_name_notify(move |stack| {
            if stack.visible_child_name().as_deref() == Some("playlists") {
                refresh_playlists.refresh();
            }
        });
        let search_button = gtk4::ToggleButton::new();
        search_button.set_icon_name("system-search-symbolic");
        crate::i18n::action_label(&search_button, "Search music");
        search_button.add_css_class("flat");
        let search_view = Rc::clone(&library_view);
        let search_stack = stack.clone();
        search_button.connect_toggled(move |button| {
            if button.is_active() {
                search_stack.set_visible_child_name("library");
            }
            search_view.show_search(button.is_active());
        });
        header.pack_end(&search_button);
        let search_action = gtk4::gio::SimpleAction::new("search", None);
        let search_button_action = search_button.clone();
        let search_focus = Rc::clone(&library_view);
        let search_stack = stack.clone();
        search_action.connect_activate(move |_, _| {
            search_stack.set_visible_child_name("library");
            search_button_action.set_active(true);
            search_focus.show_search(true);
        });
        window.add_action(&search_action);
        self.app
            .set_accels_for_action("win.search", &["<Control>f"]);

        // Seleção de uma pasta de música.
        let parent_window = window.clone();

        let library = Arc::clone(&self.library);
        let library_view_for_empty = Rc::clone(&library_view);
        let stack_for_empty = stack.clone();
        let title_for_empty = title.clone();
        let toast_for_empty = toast_overlay.clone();

        let playback_queue_empty = Rc::clone(&self.playback_queue);
        let playback_queue_button = Rc::clone(&self.playback_queue);

        empty_view.connect_add_folder(move || {
            open_folder_import_dialog(
                parent_window.clone(),
                Arc::clone(&library),
                Rc::clone(&playback_queue_empty),
                toast_for_empty.clone(),
                Rc::clone(&library_view_for_empty),
                stack_for_empty.clone(),
                title_for_empty.clone(),
            );
        });

        let navigation = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
        navigation.add_css_class("linked");
        for (icon, offset) in [("go-previous-symbolic", -1), ("go-next-symbolic", 1)] {
            let button = gtk4::Button::from_icon_name(icon);
            crate::i18n::action_label(
                &button,
                if offset < 0 {
                    "Previous section"
                } else {
                    "Next section"
                },
            );
            let list = sidebar.list_box.clone();
            button.connect_clicked(move |_| {
                let index = list.selected_row().map_or(0, |row| row.index());
                if let Some(row) = list.row_at_index(index + offset) {
                    list.select_row(Some(&row));
                }
            });
            navigation.append(&button);
        }
        header.pack_start(&navigation);

        let parent = window.clone();
        let library = Arc::clone(&self.library);
        let queue = Rc::clone(&self.playback_queue);
        let toast = toast_overlay.clone();
        let view = Rc::clone(&library_view);
        let target = stack.clone();
        let heading = title.clone();
        library_view.connect_import(move || {
            open_folder_import_dialog(
                parent.clone(),
                Arc::clone(&library),
                Rc::clone(&queue),
                toast.clone(),
                Rc::clone(&view),
                target.clone(),
                heading.clone(),
            );
        });

        let sort_button = gtk4::MenuButton::new();
        sort_button.set_icon_name("view-sort-ascending-symbolic");
        crate::i18n::action_label(&sort_button, "Sort music");
        let sort_menu = gtk4::gio::Menu::new();
        for (name, label, field) in [
            ("sort-title", "Title", 0u8),
            ("sort-artist", "Artist", 1),
            ("sort-album", "Album", 2),
        ] {
            let action = gtk4::gio::SimpleAction::new(name, None);
            let view = Rc::clone(&library_view);
            let target = stack.clone();
            action.connect_activate(move |_, _| {
                view.sort_by(field);
                target.set_visible_child_name("library");
            });
            window.add_action(&action);
            sort_menu.append(Some(&crate::i18n::tr(label)), Some(&format!("win.{name}")));
        }
        sort_button.set_menu_model(Some(&sort_menu));
        header.pack_end(&sort_button);

        let drop_target = gtk4::DropTarget::new(
            gtk4::gdk::FileList::static_type(),
            gtk4::gdk::DragAction::COPY,
        );
        let drop_library = Arc::clone(&self.library);
        let drop_queue = Rc::clone(&self.playback_queue);
        let drop_toast = toast_overlay.clone();
        let drop_view = Rc::clone(&library_view);
        let drop_stack = stack.clone();
        let drop_title = title.clone();
        drop_target.connect_drop(move |_, value, _, _| {
            let Ok(files) = value.get::<gtk4::gdk::FileList>() else {
                return false;
            };
            let paths: Vec<PathBuf> = files.files().into_iter().filter_map(|f| f.path()).collect();
            if paths.is_empty() {
                return false;
            }
            start_directory_import(
                Arc::clone(&drop_library),
                Rc::clone(&drop_queue),
                paths,
                drop_toast.clone(),
                Rc::clone(&drop_view),
                drop_stack.clone(),
                drop_title.clone(),
            );
            true
        });
        stack.add_controller(drop_target);

        stack.add_named(&artists_view.widget, Some("artists"));
        stack.add_named(&albums_view.widget, Some("albums"));
        stack.add_named(&library_view.widget, Some("library"));
        stack.add_named(&empty_view.widget, Some("empty"));
        stack.add_named(&playlists_view.widget, Some("playlists"));
        stack.add_named(&lyrics_view.widget, Some("lyrics"));

        let import_folder_button = gtk4::Button::from_icon_name("folder-open-symbolic");

        import_folder_button.add_css_class("flat");
        crate::i18n::action_label(&import_folder_button, "Import music folder");

        header.pack_end(&import_folder_button);

        let parent_window = window.clone();
        let library = Arc::clone(&self.library);
        let library_view_for_button = Rc::clone(&library_view);
        let stack_for_button = stack.clone();
        let title_for_button = title.clone();
        let toast_for_button = toast_overlay.clone();

        import_folder_button.connect_clicked(move |_| {
            open_folder_import_dialog(
                parent_window.clone(),
                Arc::clone(&library),
                Rc::clone(&playback_queue_button),
                toast_for_button.clone(),
                Rc::clone(&library_view_for_button),
                stack_for_button.clone(),
                title_for_button.clone(),
            );
        });

        let navigation_stack = stack.clone();
        let navigation_title = title.clone();
        let navigation_view = Rc::clone(&library_view);
        sidebar.list_box.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let index = row.index();
            let tracks = navigation_view.tracks_snapshot();
            match index {
                0 => {
                    let empty = tracks.is_empty();
                    navigation_view.set_tracks(tracks.clone());
                    navigation_stack.set_visible_child_name(if empty {
                        "empty"
                    } else {
                        "library"
                    });
                    navigation_title.set_title(&crate::i18n::tr("All Music"));
                    navigation_title.set_subtitle(&crate::i18n::tracks(tracks.len()));
                }
                1 => {
                    let count = tracks
                        .iter()
                        .map(Track::display_artist)
                        .collect::<std::collections::HashSet<_>>()
                        .len();
                    artists_view.set_tracks(tracks);
                    navigation_stack.set_visible_child_name("artists");
                    navigation_title.set_title(&crate::i18n::tr("Artists"));
                    navigation_title.set_subtitle(&crate::i18n::count(
                        count,
                        "{n} artist",
                        "{n} artists",
                    ));
                }
                2 => {
                    let count = tracks
                        .iter()
                        .map(|t| (t.display_artist(), t.metadata.album.clone()))
                        .collect::<std::collections::HashSet<_>>()
                        .len();
                    albums_view.set_tracks(tracks);
                    navigation_stack.set_visible_child_name("albums");
                    navigation_title.set_title(&crate::i18n::tr("Albums"));
                    navigation_title.set_subtitle(&crate::i18n::count(
                        count,
                        "{n} album",
                        "{n} albums",
                    ));
                }
                3 => {
                    navigation_stack.set_visible_child_name("playlists");
                    navigation_title.set_title(&crate::i18n::tr("Playlists"));
                    navigation_title.set_subtitle("");
                }
                _ => {}
            }
        });

        let search_view = Rc::clone(&library_view);
        let search_stack = stack.clone();
        let search_title = title.clone();
        let navigation = sidebar.list_box.clone();
        sidebar.search.connect_search_changed(move |entry| {
            if let Some(row) = navigation.row_at_index(0) {
                navigation.select_row(Some(&row));
            }
            search_stack.set_visible_child_name("library");
            search_title.set_title(&crate::i18n::tr("All Music"));
            search_view.set_query(entry.text().as_str());
        });

        stack.set_visible_child_name("empty");
        title.set_subtitle("");
        let initial_view = Rc::clone(&library_view);
        let initial_queue = Rc::clone(&self.playback_queue);
        let initial_stack = stack.clone();
        let initial_title = title.clone();
        crate::background::library(
            |manager| {
                manager
                    .refresh_watched_directories()
                    .map_err(|error| error.to_string())?;
                manager.get_tracks().map_err(|error| error.to_string())
            },
            move |result| match result {
                Ok(tracks) => {
                    let count = tracks.len();
                    initial_queue.borrow_mut().replace_tracks(tracks.clone());
                    initial_view.set_tracks(tracks);
                    let repair_view = Rc::clone(&initial_view);
                    let repair_queue = Rc::clone(&initial_queue);
                    crate::background::run(
                        || {
                            let database =
                                Database::new(database_path()?).map_err(|e| e.to_string())?;
                            let manager = LibraryManager::new(database);
                            let changed =
                                manager.repair_legacy_library().map_err(|e| e.to_string())?;
                            if changed == 0 {
                                return Ok(None);
                            }
                            manager.get_tracks().map(Some).map_err(|e| e.to_string())
                        },
                        move |result| match result {
                            Ok(Some(tracks)) => {
                                repair_queue.borrow_mut().replace_tracks(tracks.clone());
                                repair_view.set_tracks(tracks);
                            }
                            Ok(None) => {}
                            Err(error) => eprintln!("Erro ao recuperar biblioteca: {error}"),
                        },
                    );
                    if matches!(
                        initial_stack.visible_child_name().as_deref(),
                        Some("empty" | "library")
                    ) {
                        initial_title.set_subtitle(&crate::i18n::tracks(count));
                        initial_stack.set_visible_child_name(if count == 0 {
                            "empty"
                        } else {
                            "library"
                        });
                    }
                }
                Err(error) => eprintln!("Erro ao carregar biblioteca: {error}"),
            },
        );

        // Conectar o duplo-clique nas faixas da biblioteca
        let player_clone_library = self.player.clone();
        let player_bar_clone_library = Rc::clone(player_bar);
        let queue_clone_library = Rc::clone(&self.playback_queue);

        let queue_next = Rc::clone(&self.playback_queue);
        let player_next = Rc::clone(&self.player);
        let player_bar_next = Rc::clone(player_bar);

        player_bar.connect_next_clicked(move || {
            // Obter uma cópia da próxima faixa e libertar o borrow da fila.
            let next_track = { queue_next.borrow_mut().next_track().cloned() };

            let Some(track) = next_track else {
                println!("[Fedplay UI] Não existe próxima faixa.");
                return;
            };

            let mut player = player_next.borrow_mut();

            match player.load(&track) {
                Ok(()) => match player.play() {
                    Ok(()) => {
                        player_bar_next.set_track(&track);
                        player_bar_next.set_playback_state(PlaybackState::Playing);

                        println!("[Fedplay UI] Próxima faixa: {}", track.display_title());
                    }
                    Err(error) => {
                        eprintln!("[Fedplay UI] Erro ao reproduzir próxima faixa: {error}");
                    }
                },
                Err(error) => {
                    eprintln!("[Fedplay UI] Erro ao carregar próxima faixa: {error}");
                }
            }
        });

        let queue_previous = Rc::clone(&self.playback_queue);
        let player_previous = Rc::clone(&self.player);
        let player_bar_previous = Rc::clone(player_bar);

        let queue_repeat = Rc::clone(&self.playback_queue);

        player_bar.connect_repeat_changed(move |mode| {
            queue_repeat.borrow_mut().set_repeat_mode(mode);

            println!("[Fedplay UI] Modo de repetição: {:?}", mode);
        });

        let queue_shuffle = Rc::clone(&self.playback_queue);

        player_bar.connect_shuffle_changed(move |enabled| {
            queue_shuffle.borrow_mut().set_shuffle(enabled);

            println!(
                "[Fedplay UI] Shuffle: {}",
                if enabled { "Activado" } else { "Desactivado" }
            );
        });

        player_bar.connect_previous_clicked(move || {
            let previous_track = { queue_previous.borrow_mut().previous_track().cloned() };

            let Some(track) = previous_track else {
                println!("[Fedplay UI] Não existe faixa anterior.");
                return;
            };

            let mut player = player_previous.borrow_mut();

            match player.load(&track) {
                Ok(()) => match player.play() {
                    Ok(()) => {
                        player_bar_previous.set_track(&track);
                        player_bar_previous.set_playback_state(PlaybackState::Playing);

                        println!("[Fedplay UI] Faixa anterior: {}", track.display_title());
                    }
                    Err(error) => {
                        eprintln!("[Fedplay UI] Erro ao reproduzir faixa anterior: {error}");
                    }
                },
                Err(error) => {
                    eprintln!("[Fedplay UI] Erro ao carregar faixa anterior: {error}");
                }
            }
        });

        let library_for_activation = Rc::clone(&library_view);
        library_view.connect_track_activated(move |track| {
            // Atualizar a faixa atual na fila.
            {
                let mut queue = queue_clone_library.borrow_mut();

                queue.replace_tracks(library_for_activation.tracks_snapshot());
                let index = queue
                    .tracks()
                    .iter()
                    .position(|queued_track| queued_track.id == track.id);

                match index {
                    Some(index) => {
                        queue.set_current(index);
                    }

                    None => {
                        // Caso a faixa ainda não esteja na fila.
                        queue.add(track.clone());

                        let last_index = queue.len() - 1;
                        queue.set_current(last_index);
                    }
                }
            }

            // Carregar e reproduzir a faixa.
            let mut player = player_clone_library.borrow_mut();

            if player.load(track).is_ok() && player.play().is_ok() {
                player_bar_clone_library.set_track(track);
            }
        });

        stack
    }

    fn build_split_view(
        &self,
        sidebar: &Sidebar,
        content: &adw::ToolbarView,
    ) -> adw::NavigationSplitView {
        let split_view = adw::NavigationSplitView::new();

        split_view.set_max_sidebar_width(300.0);
        split_view.set_min_sidebar_width(240.0);

        let sidebar_page = adw::NavigationPage::builder()
            .title("FedPlay")
            .child(&sidebar.widget)
            .build();

        split_view.set_sidebar(Some(&sidebar_page));

        let content_page = adw::NavigationPage::builder()
            .title(crate::i18n::tr("Library"))
            .child(content)
            .build();

        split_view.set_content(Some(&content_page));

        split_view
    }

    // --------------------------------------------------
    // Adicionar música
    // --------------------------------------------------

    fn setup_add_button(
        &self,
        header: &adw::HeaderBar,
        window: &adw::ApplicationWindow,
        view: Rc<LibraryView>,
        stack: &gtk4::Stack,
        toast: &adw::ToastOverlay,
        title: &adw::WindowTitle,
    ) {
        let button = gtk4::Button::from_icon_name("list-add-symbolic");
        button.add_css_class("flat");
        crate::i18n::action_label(&button, "Add audio file");
        let window = window.clone();
        let library = Arc::clone(&self.library);
        let queue = Rc::clone(&self.playback_queue);
        let stack = stack.clone();
        let toast = toast.clone();
        let title = title.clone();
        button.connect_clicked(move |_| {
            let dialog = crate::file_chooser::dialog("Select audio file");
            let filter = gtk4::FileFilter::new();
            filter.set_name(Some("MP3 / M4A"));
            for mime in ["audio/mpeg", "audio/mp4", "audio/x-m4a"] {
                filter.add_mime_type(mime);
            }
            dialog.set_default_filter(Some(&filter));
            let library = Arc::clone(&library);
            let queue = Rc::clone(&queue);
            let view = Rc::clone(&view);
            let stack = stack.clone();
            let toast = toast.clone();
            let title = title.clone();
            dialog.open_multiple(
                Some(&window),
                None::<&gtk4::gio::Cancellable>,
                move |result| {
                    let files = match result {
                        Ok(files) => files,
                        Err(error) => {
                            crate::file_chooser::report_error(&error);
                            return;
                        }
                    };
                    let paths: Vec<PathBuf> = (0..files.n_items())
                        .filter_map(|i| files.item(i)?.downcast::<gtk4::gio::File>().ok()?.path())
                        .collect();
                    if !paths.is_empty() {
                        start_directory_import(library, queue, paths, toast, view, stack, title);
                    }
                },
            );
        });
        header.pack_end(&button);
    }

    // --------------------------------------------------
    // Editar metadados
    // --------------------------------------------------

    fn setup_edit_button(
        &self,
        header: &adw::HeaderBar,
        window: &adw::ApplicationWindow,
        player_bar: &Rc<PlayerBar>,
        toast_overlay: &adw::ToastOverlay,
        library_view: Rc<LibraryView>,
    ) {
        let edit_button = gtk4::Button::from_icon_name("document-edit-symbolic");
        edit_button.add_css_class("flat");
        crate::i18n::action_label(&edit_button, "Edit selected track metadata");
        let undo_button = gtk4::Button::from_icon_name("edit-undo-symbolic");
        let redo_button = gtk4::Button::from_icon_name("edit-redo-symbolic");
        crate::i18n::action_label(&undo_button, "Undo metadata edit");
        crate::i18n::action_label(&redo_button, "Redo metadata edit");
        undo_button.set_sensitive(false);
        redo_button.set_sensitive(false);
        header.pack_end(&edit_button);
        header.pack_end(&undo_button);
        header.pack_end(&redo_button);

        let history = Rc::new(RefCell::new(EditHistory::default()));
        let player = Rc::clone(player_bar);
        let toast = toast_overlay.clone();
        let parent = window.clone();
        let library = Arc::clone(&self.library);
        let queue = Rc::clone(&self.playback_queue);
        let view = Rc::clone(&library_view);
        let history_edit = Rc::clone(&history);
        let undo = undo_button.clone();
        let redo = redo_button.clone();
        edit_button.connect_clicked(move |_| {
            let Some(mut track) = view
                .get_selected_track()
                .or_else(|| player.get_current_track())
            else {
                show_toast(&toast, &crate::i18n::tr("No track selected for editing"));
                return;
            };
            let path = track.path.clone();
            let player = Rc::clone(&player);
            let toast = toast.clone();
            let library = Arc::clone(&library);
            let queue = Rc::clone(&queue);
            let view = Rc::clone(&view);
            let history = Rc::clone(&history_edit);
            let undo = undo.clone();
            let redo = redo.clone();
            let parent = parent.clone();
            crate::background::run(
                move || read_metadata(&path),
                move |result| {
                    if let Ok(metadata) = result {
                        track.metadata = metadata;
                    }
                    let before = track.clone();
                    let on_saved = Rc::new(move |updated: Track| {
                        history
                            .borrow_mut()
                            .undo
                            .push((before.clone(), updated.clone()));
                        history.borrow_mut().redo.clear();
                        undo.set_sensitive(true);
                        redo.set_sensitive(false);
                        refresh_edited_track(&updated, &library, &queue, &view, &player, &toast);
                        show_toast(&toast, &crate::i18n::tr("Metadata saved successfully"));
                    });
                    let dialog = TagEditorDialog::new(&track, on_saved);
                    dialog.widget.set_transient_for(Some(&parent));
                    dialog.widget.present();
                },
            );
        });

        for (button, is_undo) in [(undo_button.clone(), true), (redo_button.clone(), false)] {
            let history = Rc::clone(&history);
            let undo_button = undo_button.clone();
            let redo_button = redo_button.clone();
            let library = Arc::clone(&self.library);
            let queue = Rc::clone(&self.playback_queue);
            let view = Rc::clone(&library_view);
            let player = Rc::clone(player_bar);
            let toast = toast_overlay.clone();
            button.connect_clicked(move |_| {
                let entry = {
                    let mut history = history.borrow_mut();
                    if is_undo {
                        history.undo.pop()
                    } else {
                        history.redo.pop()
                    }
                };
                let Some((before, after)) = entry else { return };
                let target = if is_undo {
                    before.clone()
                } else {
                    after.clone()
                };
                let path = target.path.clone();
                let metadata = target.metadata.clone();
                undo_button.set_sensitive(false);
                redo_button.set_sensitive(false);
                let history = Rc::clone(&history);
                let undo_button = undo_button.clone();
                let redo_button = redo_button.clone();
                let library = Arc::clone(&library);
                let queue = Rc::clone(&queue);
                let view = Rc::clone(&view);
                let player = Rc::clone(&player);
                let toast = toast.clone();
                crate::background::run(
                    move || {
                        fedplay_core::write_metadata(&path, &metadata).map_err(|e| e.to_string())
                    },
                    move |result| {
                        let mut history = history.borrow_mut();
                        match result {
                            Ok(()) => {
                                refresh_edited_track(
                                    &target, &library, &queue, &view, &player, &toast,
                                );
                                if is_undo {
                                    history.redo.push((before, after));
                                } else {
                                    history.undo.push((before, after));
                                }
                            }
                            Err(error) => {
                                show_toast(
                                    &toast,
                                    &crate::i18n::tr("Could not change metadata: {error}")
                                        .replace("{error}", &error.to_string()),
                                );
                                if is_undo {
                                    history.undo.push((before, after));
                                } else {
                                    history.redo.push((before, after));
                                }
                            }
                        }
                        undo_button.set_sensitive(!history.undo.is_empty());
                        redo_button.set_sensitive(!history.redo.is_empty());
                    },
                );
            });
        }
        let action = gtk4::gio::SimpleAction::new("edit-tags", None);
        action.connect_activate(move |_, _| edit_button.emit_clicked());
        window.add_action(&action);
        self.app
            .set_accels_for_action("win.edit-tags", &["<Control>e"]);
    }

    // --------------------------------------------------
    // CSS
    // --------------------------------------------------

    fn load_css(&self) {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(include_str!("../data/style.css"));
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        apply_color_scheme(&read_color_scheme());
    }
}

// ------------------------------------------------------
// Funções auxiliares
// ------------------------------------------------------

pub(crate) fn preferences_path() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|path| path.join("fedplay/appearance"))
}

fn read_color_scheme() -> String {
    preferences_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_else(|| "system".into())
}

fn apply_color_scheme(scheme: &str) {
    let scheme = match scheme {
        "light" => adw::ColorScheme::ForceLight,
        "dark" => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::PreferDark,
    };
    adw::StyleManager::default().set_color_scheme(scheme);
}

fn show_preferences(parent: &adw::ApplicationWindow, notifications: Rc<Cell<bool>>) {
    let window = adw::PreferencesWindow::builder()
        .title(crate::i18n::tr("Preferences"))
        .transient_for(parent)
        .modal(true)
        .build();
    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::new();
    group.set_title(&crate::i18n::tr("Appearance"));
    let row = adw::ComboRow::new();
    row.set_title(&crate::i18n::tr("Theme"));
    let choices = gtk4::StringList::new(&[
        &crate::i18n::tr("System"),
        &crate::i18n::tr("Light"),
        &crate::i18n::tr("Dark"),
    ]);
    row.set_model(Some(&choices));
    row.set_selected(match read_color_scheme().as_str() {
        "light" => 1,
        "dark" => 2,
        _ => 0,
    });
    row.connect_selected_notify(|row| {
        let scheme = match row.selected() {
            1 => "light",
            2 => "dark",
            _ => "system",
        };
        apply_color_scheme(scheme);
        if let Some(path) = preferences_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, scheme);
        }
    });
    group.add(&row);
    page.add(&group);
    let language_group = adw::PreferencesGroup::new();
    language_group.set_title(&crate::i18n::tr("Language"));
    let language_row = adw::ComboRow::new();
    language_row.set_title(&crate::i18n::tr("Application language"));
    language_row.set_subtitle(&crate::i18n::tr("Restart Fedplay to apply the language"));
    let language_choices = gtk4::StringList::new(&[
        &crate::i18n::tr("System language"),
        &crate::i18n::tr("English"),
        &crate::i18n::tr("Português (Brasil)"),
    ]);
    language_row.set_model(Some(&language_choices));
    language_row.set_selected(match crate::i18n::language_preference().as_str() {
        "en" => 1,
        "pt_BR" => 2,
        _ => 0,
    });
    language_row.connect_selected_notify(|row| {
        let language = match row.selected() {
            1 => "en",
            2 => "pt_BR",
            _ => "system",
        };
        if let Err(error) = crate::i18n::save_language_preference(language) {
            eprintln!("Could not save language preference: {error}");
        }
    });
    language_group.add(&language_row);
    page.add(&language_group);
    let notification_group = adw::PreferencesGroup::new();
    notification_group.set_title(&crate::i18n::tr("Notifications"));
    let notification_row = adw::SwitchRow::new();
    notification_row.set_title(&crate::i18n::tr("Playback notifications"));
    notification_row.set_subtitle(&crate::i18n::tr("Show track changes and playback errors"));
    notification_row.set_active(notifications.get());
    notification_row.connect_active_notify(move |row| {
        notifications.set(row.is_active());
        crate::notifications::save_enabled(row.is_active());
    });
    notification_group.add(&notification_row);
    page.add(&notification_group);
    window.add(&page);
    window.present();
}

#[derive(Default)]
struct EditHistory {
    undo: Vec<(Track, Track)>,
    redo: Vec<(Track, Track)>,
}

fn refresh_edited_track(
    track: &Track,
    _library: &Arc<Mutex<LibraryManager>>,
    queue: &Rc<RefCell<PlaybackQueue>>,
    view: &Rc<LibraryView>,
    player: &Rc<PlayerBar>,
    toast: &adw::ToastOverlay,
) {
    crate::artwork::invalidate(&track.path);
    if player
        .get_current_track()
        .is_some_and(|current| current.path == track.path)
    {
        player.set_track(track);
    }
    if track.id == 0 {
        return;
    }
    let updated = track.clone();
    let queue = Rc::clone(queue);
    let view = Rc::clone(view);
    let toast = toast.clone();
    crate::background::library(
        move |manager| {
            manager
                .update_track_metadata(&updated)
                .map_err(|e| e.to_string())?;
            manager.get_tracks().map_err(|e| e.to_string())
        },
        move |result| match result {
            Ok(tracks) => {
                queue.borrow_mut().replace_tracks(tracks.clone());
                view.set_tracks(tracks);
            }
            Err(error) => show_toast(
                &toast,
                &crate::i18n::tr("Could not update the library: {error}")
                    .replace("{error}", &error),
            ),
        },
    );
}

fn start_directory_import(
    _library: Arc<Mutex<LibraryManager>>,
    playback_queue: Rc<RefCell<PlaybackQueue>>,
    paths: Vec<PathBuf>,
    toast_overlay: adw::ToastOverlay,
    library_view: Rc<LibraryView>,
    stack: gtk4::Stack,
    title: adw::WindowTitle,
) {
    show_toast(&toast_overlay, &crate::i18n::tr("Importing music…"));

    let (sender, receiver) = mpsc::channel();

    std::thread::spawn(move || {
        // A importação usa uma ligação própria e não retém o mutex da interface.
        let result = (|| {
            let path = database_path()?;
            let database = Database::new(path).map_err(|e| e.to_string())?;
            let manager = LibraryManager::new(database);
            let summary = manager
                .import_paths(&paths.iter().map(PathBuf::as_path).collect::<Vec<_>>())
                .map_err(|e| e.to_string())?;
            let tracks = manager.get_tracks().map_err(|e| e.to_string())?;
            Ok::<_, String>((summary, tracks))
        })();
        let _ = sender.send(result);
    });

    glib::timeout_add_local(Duration::from_millis(100), move || {
        match receiver.try_recv() {
            Ok(Ok((summary, tracks))) => {
                let count = tracks.len();

                // Actualizar a fila preservando o estado de reprodução.
                {
                    let mut queue = playback_queue.borrow_mut();

                    queue.replace_tracks(tracks.clone());
                }

                // Actualizar os dados e as linhas da biblioteca.
                library_view.set_tracks(tracks);

                // Actualizar a contagem do cabeçalho.
                title.set_subtitle(&crate::i18n::tracks(count));

                // Mostrar a view adequada.
                stack.set_visible_child_name(if count == 0 { "empty" } else { "library" });

                show_toast(
                    &toast_overlay,
                    &crate::i18n::tr(
                        "Import complete: {found} found, {added} added, {updated} updated.",
                    )
                    .replace("{found}", &summary.tracks_found.to_string())
                    .replace("{added}", &summary.tracks_added.to_string())
                    .replace("{updated}", &summary.tracks_updated.to_string()),
                );

                ControlFlow::Break
            }

            Ok(Err(error)) => {
                eprintln!("Erro durante a importação: {error}");

                show_toast(
                    &toast_overlay,
                    &crate::i18n::tr("Could not import music: {error}").replace("{error}", &error),
                );

                ControlFlow::Break
            }

            Err(mpsc::TryRecvError::Empty) => ControlFlow::Continue,

            Err(mpsc::TryRecvError::Disconnected) => {
                show_toast(
                    &toast_overlay,
                    &crate::i18n::tr("Import was interrupted unexpectedly."),
                );

                ControlFlow::Break
            }
        }
    });
}

/// Carrega uma faixa no leitor e inicia a reprodução.
fn load_track(
    player: &Rc<RefCell<GStreamerPlayer>>,
    player_bar: &Rc<PlayerBar>,
    track: Track,
) -> Result<(), String> {
    {
        let mut audio_player = player
            .try_borrow_mut()
            .map_err(|error| format!("Não foi possível aceder ao leitor: {error}"))?;

        audio_player
            .load(&track)
            .map_err(|error| format!("Erro ao carregar a faixa: {error}"))?;

        audio_player
            .play()
            .map_err(|error| format!("Erro ao iniciar a reprodução: {error}"))?;
    }

    // A atualização da interface ocorre depois de libertar
    // o empréstimo mutável do leitor.
    player_bar.set_track(&track);

    Ok(())
}

fn open_folder_import_dialog(
    parent_window: adw::ApplicationWindow,
    library: Arc<Mutex<LibraryManager>>,
    playback_queue: Rc<RefCell<PlaybackQueue>>,
    toast_overlay: adw::ToastOverlay,
    library_view: Rc<LibraryView>,
    stack: gtk4::Stack,
    title: adw::WindowTitle,
) {
    let dialog = crate::file_chooser::dialog("Select music folder");

    dialog.select_folder(
        Some(&parent_window),
        None::<&gtk4::gio::Cancellable>,
        move |result| {
            let folder = match result {
                Ok(folder) => folder,
                Err(error) => {
                    crate::file_chooser::report_error(&error);
                    return;
                }
            };

            let Some(path) = folder.path() else {
                show_toast(
                    &toast_overlay,
                    &crate::i18n::tr("Could not get the folder path."),
                );
                return;
            };

            start_directory_import(
                library,
                playback_queue,
                vec![path],
                toast_overlay,
                library_view,
                stack,
                title,
            );
        },
    );
}

/// Apresenta uma notificação temporária.
fn show_add_to_playlist_dialog(
    parent: &adw::ApplicationWindow,
    toast: &adw::ToastOverlay,
    track: Track,
) {
    crate::background::library(
        |manager| manager.playlists().map_err(|error| error.to_string()),
        {
            let parent = parent.clone();
            let toast = toast.clone();
            move |result: Result<Vec<fedplay_core::Playlist>, String>| {
                let playlists = match result {
                    Ok(playlists) => playlists,
                    Err(error) => {
                        show_toast(
                            &toast,
                            &crate::i18n::tr("Could not load playlists: {error}")
                                .replace("{error}", &error),
                        );
                        return;
                    }
                };
                let dialog = adw::MessageDialog::new(
                    Some(&parent),
                    Some(&crate::i18n::tr("Add to playlist")),
                    Some(&track.display_title()),
                );
                dialog.add_response("cancel", &crate::i18n::tr("Cancel"));
                dialog.add_response("add", &crate::i18n::tr("Add"));
                dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
                let content = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
                let playlist_list = gtk4::ListBox::new();
                playlist_list.add_css_class("boxed-list");
                playlist_list.set_selection_mode(gtk4::SelectionMode::Single);
                let mut first_available = None;
                for playlist in &playlists {
                    let row = gtk4::ListBoxRow::new();
                    let available =
                        matches!(playlist.system_key.as_deref(), None | Some("favorites"));
                    row.set_sensitive(available);
                    let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
                    line.set_margin_start(12);
                    line.set_margin_end(12);
                    line.set_margin_top(8);
                    line.set_margin_bottom(8);
                    let icon = match playlist.system_key.as_deref() {
                        Some("favorites") => "starred-symbolic",
                        Some("recent") => "document-open-recent-symbolic",
                        Some("most_played") => "media-playback-start-symbolic",
                        _ => "view-list-symbolic",
                    };
                    line.append(&gtk4::Image::from_icon_name(icon));
                    let title = match playlist.system_key.as_deref() {
                        Some("favorites") => crate::i18n::tr("Favorites").to_string(),
                        Some("recent") => crate::i18n::tr("Recently played").to_string(),
                        Some("most_played") => crate::i18n::tr("Most played").to_string(),
                        _ => playlist.name.clone(),
                    };
                    let label = gtk4::Label::new(Some(&title));
                    label.set_halign(gtk4::Align::Start);
                    label.set_hexpand(true);
                    line.append(&label);
                    row.set_child(Some(&line));
                    playlist_list.append(&row);
                    if available && first_available.is_none() {
                        first_available = Some(row);
                    }
                }
                if let Some(row) = first_available {
                    playlist_list.select_row(Some(&row));
                }
                let scroll = gtk4::ScrolledWindow::new();
                scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
                scroll.set_min_content_height(80);
                scroll.set_max_content_height(240);
                scroll.set_child(Some(&playlist_list));
                content.append(&scroll);
                let name = gtk4::Entry::new();
                name.set_placeholder_text(Some(&crate::i18n::tr("Or create a new playlist")));
                name.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr(
                    "New playlist name",
                ))]);
                content.append(&name);
                dialog.set_extra_child(Some(&content));
                let toast = toast.clone();
                dialog.connect_response(None, move |dialog, response| {
                    if response != "add" {
                        return;
                    }
                    let new_name = name.text().trim().to_string();
                    let selected = playlist_list
                        .selected_row()
                        .and_then(|row| playlists.get(row.index() as usize))
                        .cloned();
                    if new_name.is_empty() && selected.is_none() {
                        return;
                    }
                    let track_id = track.id;
                    let result_toast = toast.clone();
                    crate::background::library(
                        move |manager| {
                            let (id, label, system_key) = if new_name.is_empty() {
                                let playlist = selected
                                    .ok_or_else(|| "Nenhuma lista selecionada".to_string())?;
                                (playlist.id, playlist.name, playlist.system_key)
                            } else {
                                let id = manager
                                    .create_playlist(&new_name)
                                    .map_err(|error| error.to_string())?;
                                (id, new_name, None)
                            };
                            if system_key.as_deref() == Some("favorites") {
                                manager
                                    .set_favorite(track_id, true)
                                    .map_err(|error| error.to_string())?;
                            } else {
                                manager
                                    .add_playlist_track(id, track_id)
                                    .map_err(|error| error.to_string())?;
                            }
                            Ok::<String, String>(label)
                        },
                        move |result| match result {
                            Ok(label) => show_toast(
                                &result_toast,
                                &crate::i18n::tr("Added to playlist: {name}")
                                    .replace("{name}", &label),
                            ),
                            Err(error) => show_toast(
                                &result_toast,
                                &crate::i18n::tr("Could not add track to playlist: {error}")
                                    .replace("{error}", &error),
                            ),
                        },
                    );
                    dialog.close();
                });
                dialog.present();
            }
        },
    );
}

fn open_lyrics_file_dialog(
    parent: &adw::ApplicationWindow,
    toast: &adw::ToastOverlay,
    lyrics_view: &crate::views::LyricsView,
    track: Track,
) {
    let dialog = crate::file_chooser::dialog("Select lyrics file");
    let filter = gtk4::FileFilter::new();
    filter.set_name(Some(&crate::i18n::tr("LRC lyrics")));
    filter.add_pattern("*.lrc");
    filter.add_pattern("*.LRC");
    dialog.set_default_filter(Some(&filter));
    let parent = parent.clone();
    let toast = toast.clone();
    let lyrics_view = lyrics_view.clone();
    dialog.open(
        Some(&parent),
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
            let selected_track = track.clone();
            let view = lyrics_view.clone();
            let result_toast = toast.clone();
            crate::background::run(
                move || {
                    let content =
                        std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
                    crate::views::lyrics_view::store_lyrics(&selected_track, &content)?;
                    Ok::<_, String>(())
                },
                move |result| match result {
                    Ok(()) => {
                        view.set_track(&track);
                        show_toast(
                            &result_toast,
                            &crate::i18n::tr("Lyrics added for {title}")
                                .replace("{title}", &track.display_title()),
                        );
                    }
                    Err(error) => show_toast(
                        &result_toast,
                        &crate::i18n::tr("Could not add lyrics: {error}")
                            .replace("{error}", &error),
                    ),
                },
            );
        },
    );
}

fn paste_lyrics_dialog(
    parent: &adw::ApplicationWindow,
    toast: &adw::ToastOverlay,
    lyrics_view: &crate::views::LyricsView,
    track: Track,
) {
    let dialog = adw::MessageDialog::new(
        Some(parent),
        Some(&crate::i18n::tr("Paste lyrics")),
        Some(&track.display_title()),
    );
    dialog.add_response("cancel", &crate::i18n::tr("Cancel"));
    dialog.add_response("save", &crate::i18n::tr("Save lyrics"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);

    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    let note = gtk4::Label::new(Some(&crate::i18n::tr(
        "Pasted lyrics are saved as plain text without synchronization",
    )));
    note.set_wrap(true);
    note.set_halign(gtk4::Align::Start);
    let editor = gtk4::TextView::new();
    editor.set_wrap_mode(gtk4::WrapMode::WordChar);
    editor.set_monospace(true);
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_min_content_height(280);
    scroll.set_min_content_width(420);
    scroll.set_child(Some(&editor));
    content.append(&note);
    content.append(&scroll);
    dialog.set_extra_child(Some(&content));

    let lyrics_view = lyrics_view.clone();
    let toast = toast.clone();
    dialog.connect_response(None, move |dialog, response| {
        if response != "save" {
            return;
        }
        let buffer = editor.buffer();
        let (start, end) = buffer.bounds();
        let text = buffer.text(&start, &end, true).to_string();
        if text.trim().is_empty() {
            show_toast(&toast, &crate::i18n::tr("Enter lyrics before saving"));
            return;
        }
        let saved_track = track.clone();
        let updated_track = track.clone();
        let view = lyrics_view.clone();
        let result_toast = toast.clone();
        crate::background::run(
            move || crate::views::lyrics_view::store_lyrics(&saved_track, &text),
            move |result| match result {
                Ok(()) => {
                    view.set_track(&updated_track);
                    show_toast(
                        &result_toast,
                        &crate::i18n::tr("Lyrics saved for {title}")
                            .replace("{title}", &updated_track.display_title()),
                    );
                }
                Err(error) => show_toast(
                    &result_toast,
                    &crate::i18n::tr("Could not save lyrics: {error}").replace("{error}", &error),
                ),
            },
        );
        dialog.close();
    });
    dialog.present();
}

fn open_track_web_search(
    _parent: &adw::ApplicationWindow,
    toast: &adw::ToastOverlay,
    track: &Track,
    image_search: bool,
) {
    let query = if image_search {
        format!(
            "{} {} {} album cover",
            track.display_title(),
            track.display_artist(),
            track.metadata.album.as_deref().unwrap_or("")
        )
    } else {
        format!(
            "{} {} lyrics",
            track.display_title(),
            track.display_artist()
        )
    };
    let encoded = gtk4::glib::uri_escape_string(query, None::<&str>, true);
    let uri = if image_search {
        format!("https://duckduckgo.com/?q={encoded}&iax=images&ia=images")
    } else {
        format!("https://duckduckgo.com/?q={encoded}")
    };
    if let Err(error) =
        gtk4::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk4::gio::AppLaunchContext>)
    {
        show_toast(
            toast,
            &crate::i18n::tr("Could not open search: {error}")
                .replace("{error}", &error.to_string()),
        );
    }
}

fn show_toast(overlay: &adw::ToastOverlay, message: &str) {
    let toast = adw::Toast::new(message);

    toast.set_timeout(3);

    overlay.add_toast(toast);
}

pub(crate) fn database_path() -> Result<PathBuf, String> {
    let data_dir = match std::env::var_os("XDG_DATA_HOME") {
        Some(path) => PathBuf::from(path),
        None => {
            let home =
                std::env::var_os("HOME").ok_or("Não foi possível localizar o diretório HOME")?;

            PathBuf::from(home).join(".local/share")
        }
    };

    let fedplay_dir = data_dir.join("fedplay");

    fs::create_dir_all(&fedplay_dir)
        .map_err(|error| format!("Erro ao criar diretório de dados: {error}"))?;

    Ok(fedplay_dir.join("library.db"))
}
