//! Integração MPRIS do leitor.
use fedplay_core::{PlaybackState, Track};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedValue, Str};

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub status: String,
    pub track_id: u64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub position_ms: u64,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            status: "Stopped".into(),
            track_id: 0,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            duration_ms: 0,
            position_ms: 0,
        }
    }
}

impl Snapshot {
    pub fn new(
        state: PlaybackState,
        track: Option<&Track>,
        position_ms: u64,
        duration_ms: u64,
    ) -> Self {
        Self {
            status: match state {
                PlaybackState::Playing => "Playing",
                PlaybackState::Paused => "Paused",
                PlaybackState::Stopped => "Stopped",
            }
            .into(),
            track_id: track.map_or(0, |t| {
                if t.id != 0 {
                    t.id
                } else {
                    use std::hash::{Hash, Hasher};
                    let mut hash = std::collections::hash_map::DefaultHasher::new();
                    t.path.hash(&mut hash);
                    hash.finish().max(1)
                }
            }),
            title: track.map_or_else(String::new, Track::display_title),
            artist: track.map_or_else(String::new, Track::display_artist),
            album: track
                .and_then(|t| t.metadata.album.clone())
                .unwrap_or_default(),
            duration_ms,
            position_ms,
        }
    }
}

#[derive(Debug)]
pub enum Command {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    Seek(i64),
    SetPosition(i64),
    OpenUri(String),
}

#[derive(Clone)]
struct PlayerInterface {
    state: Arc<Mutex<Snapshot>>,
    commands: mpsc::Sender<Command>,
}

impl PlayerInterface {
    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
    fn snapshot(&self) -> Snapshot {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

struct RootInterface;

#[zbus::dbus_interface(name = "org.mpris.MediaPlayer2")]
impl RootInterface {
    fn raise(&self) {}
    fn quit(&self) {}
    #[dbus_interface(property)]
    fn can_quit(&self) -> bool {
        false
    }
    #[dbus_interface(property)]
    fn can_raise(&self) -> bool {
        false
    }
    #[dbus_interface(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[dbus_interface(property)]
    fn identity(&self) -> &str {
        "Fedplay"
    }
    #[dbus_interface(property)]
    fn supported_uri_schemes(&self) -> Vec<&str> {
        vec!["file"]
    }
    #[dbus_interface(property)]
    fn supported_mime_types(&self) -> Vec<&str> {
        vec!["audio/mpeg", "audio/mp4"]
    }
}

#[zbus::dbus_interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerInterface {
    fn next(&self) {
        self.send(Command::Next);
    }
    fn previous(&self) {
        self.send(Command::Previous);
    }
    fn play(&self) {
        self.send(Command::Play);
    }
    fn pause(&self) {
        self.send(Command::Pause);
    }
    fn play_pause(&self) {
        self.send(Command::PlayPause);
    }
    fn stop(&self) {
        self.send(Command::Stop);
    }
    fn seek(&self, offset: i64) {
        self.send(Command::Seek(offset));
    }
    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        if track_id.as_str()
            == format!("/org/mpris/MediaPlayer2/Track/{}", self.snapshot().track_id)
        {
            self.send(Command::SetPosition(position));
        }
    }
    fn open_uri(&self, uri: &str) {
        self.send(Command::OpenUri(uri.to_owned()));
    }
    #[dbus_interface(property)]
    fn playback_status(&self) -> String {
        self.snapshot().status
    }
    #[dbus_interface(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let snapshot = self.snapshot();
        let mut values = HashMap::new();
        if snapshot.track_id == 0 {
            return values;
        }
        let path = format!("/org/mpris/MediaPlayer2/Track/{}", snapshot.track_id);
        if let Ok(path) = ObjectPath::try_from(path.as_str()) {
            values.insert("mpris:trackid".into(), path.to_owned().into());
        }
        values.insert(
            "mpris:length".into(),
            (snapshot.duration_ms as i64 * 1000).into(),
        );
        values.insert(
            "xesam:title".into(),
            Str::from(snapshot.title.as_str()).into(),
        );
        values.insert(
            "xesam:album".into(),
            Str::from(snapshot.album.as_str()).into(),
        );
        values.insert(
            "xesam:artist".into(),
            zbus::zvariant::Value::from(vec![snapshot.artist])
                .to_owned()
                .into(),
        );
        values
    }
    #[dbus_interface(property)]
    fn position(&self) -> i64 {
        self.snapshot().position_ms as i64 * 1000
    }
    #[dbus_interface(property)]
    fn can_control(&self) -> bool {
        true
    }
    #[dbus_interface(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[dbus_interface(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[dbus_interface(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[dbus_interface(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[dbus_interface(property)]
    fn can_seek(&self) -> bool {
        true
    }
    #[dbus_interface(property)]
    fn rate(&self) -> f64 {
        1.0
    }
    #[dbus_interface(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }
    #[dbus_interface(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }
}

pub struct Service {
    state: Arc<Mutex<Snapshot>>,
    updates: mpsc::Sender<()>,
    pub commands: mpsc::Receiver<Command>,
}

impl Service {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let (commands, receiver) = mpsc::channel();
        let (updates, update_rx) = mpsc::channel();
        let interface = PlayerInterface {
            state: Arc::clone(&state),
            commands,
        };
        std::thread::spawn(move || {
            let connection = (|| {
                zbus::blocking::ConnectionBuilder::session()?
                    .name("org.mpris.MediaPlayer2.Fedplay")?
                    .serve_at("/org/mpris/MediaPlayer2", RootInterface)?
                    .serve_at("/org/mpris/MediaPlayer2", interface)?
                    .build()
            })();
            let connection = match connection {
                Ok(connection) => connection,
                Err(error) => {
                    eprintln!("MPRIS: {error}");
                    return;
                }
            };
            loop {
                match update_rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(()) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
                let invalidated = vec!["PlaybackStatus", "Metadata"];
                let changed: HashMap<String, OwnedValue> = HashMap::new();
                let _ = connection.emit_signal(
                    None::<&str>,
                    "/org/mpris/MediaPlayer2",
                    "org.freedesktop.DBus.Properties",
                    "PropertiesChanged",
                    &("org.mpris.MediaPlayer2.Player", changed, invalidated),
                );
            }
        });
        Self {
            state,
            updates,
            commands: receiver,
        }
    }

    pub fn update(&self, snapshot: Snapshot) {
        if let Ok(mut state) = self.state.lock() {
            let changed = state.status != snapshot.status
                || state.track_id != snapshot.track_id
                || state.title != snapshot.title
                || state.album != snapshot.album
                || state.artist != snapshot.artist
                || state.duration_ms != snapshot.duration_ms;
            *state = snapshot;
            if changed {
                let _ = self.updates.send(());
            }
        }
    }
}
