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
    pub volume: f64,
    pub shuffle: bool,
    pub loop_status: String,
    pub art_url: Option<String>,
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
            volume: 1.0,
            shuffle: false,
            loop_status: "None".into(),
            art_url: None,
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
            ..Self::default()
        }
    }
}

#[derive(Debug)]
pub enum Command {
    Raise,
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    Seek(i64),
    SetPosition(i64),
    OpenUri(String),
    SetVolume(f64),
    SetShuffle(bool),
    SetLoopStatus(String),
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

struct RootInterface {
    commands: mpsc::Sender<Command>,
}

#[zbus::dbus_interface(name = "org.mpris.MediaPlayer2")]
impl RootInterface {
    fn raise(&self) {
        let _ = self.commands.send(Command::Raise);
    }
    fn quit(&self) {}
    #[dbus_interface(property)]
    fn can_quit(&self) -> bool {
        false
    }
    #[dbus_interface(property)]
    fn can_raise(&self) -> bool {
        true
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
    fn desktop_entry(&self) -> &str {
        "com.github.fedplay.Fedplay"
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
    #[dbus_interface(signal)]
    async fn seeked(context: &zbus::SignalContext<'_>, position: i64) -> zbus::Result<()>;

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
        metadata_values(self.snapshot())
    }
    #[dbus_interface(property)]
    fn volume(&self) -> f64 {
        self.snapshot().volume
    }
    #[dbus_interface(property)]
    fn set_volume(&mut self, volume: f64) -> zbus::fdo::Result<()> {
        if !volume.is_finite() || volume < 0.0 {
            return Err(zbus::fdo::Error::InvalidArgs("Invalid volume".into()));
        }
        let volume = volume.min(1.0);
        if let Ok(mut state) = self.state.lock() {
            state.volume = volume;
        }
        self.send(Command::SetVolume(volume));
        Ok(())
    }
    #[dbus_interface(property)]
    fn shuffle(&self) -> bool {
        self.snapshot().shuffle
    }
    #[dbus_interface(property)]
    fn set_shuffle(&mut self, shuffle: bool) {
        if let Ok(mut state) = self.state.lock() {
            state.shuffle = shuffle;
        }
        self.send(Command::SetShuffle(shuffle));
    }
    #[dbus_interface(property)]
    fn loop_status(&self) -> String {
        self.snapshot().loop_status
    }
    #[dbus_interface(property)]
    fn set_loop_status(&mut self, status: &str) -> zbus::fdo::Result<()> {
        if !matches!(status, "None" | "Track" | "Playlist") {
            return Err(zbus::fdo::Error::InvalidArgs("Invalid loop status".into()));
        }
        if let Ok(mut state) = self.state.lock() {
            state.loop_status = status.into();
        }
        self.send(Command::SetLoopStatus(status.into()));
        Ok(())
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
    fn set_rate(&mut self, rate: f64) -> zbus::fdo::Result<()> {
        if rate == 1.0 {
            Ok(())
        } else {
            Err(zbus::fdo::Error::InvalidArgs("Unsupported rate".into()))
        }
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

fn metadata_values(snapshot: Snapshot) -> HashMap<String, OwnedValue> {
    let mut values = HashMap::new();
    if snapshot.track_id == 0 {
        return values;
    }
    if let Some(url) = snapshot.art_url.as_deref() {
        values.insert("mpris:artUrl".into(), Str::from(url).into());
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

pub struct Service {
    state: Arc<Mutex<Snapshot>>,
    updates: mpsc::Sender<Update>,
    pub commands: mpsc::Receiver<Command>,
}

enum Update {
    Properties(HashMap<String, OwnedValue>),
    Seeked(i64),
}

impl Service {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let (commands, receiver) = mpsc::channel();
        let (updates, update_rx) = mpsc::channel();
        let interface = PlayerInterface {
            state: Arc::clone(&state),
            commands: commands.clone(),
        };
        let root = RootInterface { commands };
        std::thread::spawn(move || {
            let connection = (|| {
                zbus::blocking::ConnectionBuilder::session()?
                    .name("org.mpris.MediaPlayer2.Fedplay")?
                    .serve_at("/org/mpris/MediaPlayer2", root)?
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
                let update = match update_rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(update) => update,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                match update {
                    Update::Properties(changed) => {
                        let _ = connection.emit_signal(
                            None::<&str>,
                            "/org/mpris/MediaPlayer2",
                            "org.freedesktop.DBus.Properties",
                            "PropertiesChanged",
                            &("org.mpris.MediaPlayer2.Player", changed, Vec::<&str>::new()),
                        );
                    }
                    Update::Seeked(position) => {
                        let _ = connection.emit_signal(
                            None::<&str>,
                            "/org/mpris/MediaPlayer2",
                            "org.mpris.MediaPlayer2.Player",
                            "Seeked",
                            &(position,),
                        );
                    }
                }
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
            let mut changed = HashMap::new();
            if state.status != snapshot.status {
                changed.insert(
                    "PlaybackStatus".into(),
                    Str::from(snapshot.status.as_str()).into(),
                );
            }
            if state.track_id != snapshot.track_id
                || state.title != snapshot.title
                || state.album != snapshot.album
                || state.artist != snapshot.artist
                || state.duration_ms != snapshot.duration_ms
                || state.art_url != snapshot.art_url
            {
                let metadata: HashMap<String, zbus::zvariant::Value<'_>> =
                    metadata_values(snapshot.clone())
                        .into_iter()
                        .map(|(k, v)| (k, v.into()))
                        .collect();
                changed.insert(
                    "Metadata".into(),
                    zbus::zvariant::Value::from(metadata).to_owned().into(),
                );
            }
            if state.volume != snapshot.volume {
                changed.insert("Volume".into(), snapshot.volume.into());
            }
            if state.shuffle != snapshot.shuffle {
                changed.insert("Shuffle".into(), snapshot.shuffle.into());
            }
            if state.loop_status != snapshot.loop_status {
                changed.insert(
                    "LoopStatus".into(),
                    Str::from(snapshot.loop_status.as_str()).into(),
                );
            }
            *state = snapshot;
            if !changed.is_empty() {
                let _ = self.updates.send(Update::Properties(changed));
            }
        }
    }

    /// Notifica saltos explícitos de posição em microssegundos MPRIS.
    pub fn seeked(&self, position_ms: u64) {
        let _ = self.updates.send(Update::Seeked(
            position_ms.saturating_mul(1000).min(i64::MAX as u64) as i64,
        ));
    }
}
