use fedplay_dbus::{Command, Service, Snapshot};
use std::time::{Duration, Instant};

#[test]
#[ignore = "Requires a D-Bus session"]
fn exposes_player_and_forwards_commands() {
    let service = Service::start();
    service.update(Snapshot {
        status: "Playing".into(),
        track_id: 42,
        title: "Teste".into(),
        art_url: Some("file:///tmp/cover.png".into()),
        ..Snapshot::default()
    });
    let connection = zbus::blocking::Connection::session().unwrap();
    let proxy = zbus::blocking::Proxy::new(
        &connection,
        "org.mpris.MediaPlayer2.Fedplay",
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let status: String = loop {
        match proxy.get_property("PlaybackStatus") {
            Ok(status) => break status,
            Err(error) if Instant::now() >= deadline => panic!("MPRIS indisponível: {error}"),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    assert_eq!(status, "Playing");
    let root = zbus::blocking::Proxy::new(
        &connection,
        "org.mpris.MediaPlayer2.Fedplay",
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2",
    )
    .unwrap();
    root.call_method("Raise", &()).unwrap();
    assert!(matches!(
        service.commands.recv_timeout(Duration::from_secs(2)),
        Ok(Command::Raise)
    ));
    proxy.call_method("Next", &()).unwrap();
    assert!(matches!(
        service.commands.recv_timeout(Duration::from_secs(2)),
        Ok(Command::Next)
    ));
    proxy.set_property("Volume", 0.5f64).unwrap();
    assert!(
        matches!(service.commands.recv_timeout(Duration::from_secs(2)), Ok(Command::SetVolume(v)) if v == 0.5)
    );
    proxy.set_property("Shuffle", true).unwrap();
    assert!(matches!(
        service.commands.recv_timeout(Duration::from_secs(2)),
        Ok(Command::SetShuffle(true))
    ));
    proxy.set_property("LoopStatus", "Track").unwrap();
    assert!(
        matches!(service.commands.recv_timeout(Duration::from_secs(2)), Ok(Command::SetLoopStatus(s)) if s == "Track")
    );
    assert!(proxy.set_property("LoopStatus", "Invalid").is_err());
    let metadata: std::collections::HashMap<String, zbus::zvariant::OwnedValue> =
        proxy.get_property("Metadata").unwrap();
    assert!(metadata.contains_key("mpris:trackid"));
    assert!(metadata.contains_key("mpris:artUrl"));

    let properties = zbus::blocking::Proxy::new(
        &connection,
        "org.mpris.MediaPlayer2.Fedplay",
        "/org/mpris/MediaPlayer2",
        "org.freedesktop.DBus.Properties",
    )
    .unwrap();
    let mut signals = properties.receive_signal("PropertiesChanged").unwrap();
    service.update(Snapshot {
        status: "Paused".into(),
        track_id: 43,
        title: "Outra faixa".into(),
        ..Snapshot::default()
    });
    loop {
        let signal = signals.next().expect("PropertiesChanged");
        let (interface, changes, _): (
            String,
            std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
            Vec<String>,
        ) = signal.body().unwrap();
        if interface == "org.mpris.MediaPlayer2.Player" && changes.contains_key("Metadata") {
            assert!(changes.contains_key("PlaybackStatus"));
            break;
        }
    }
    let mut seeks = proxy.receive_signal("Seeked").unwrap();
    service.seeked(1234);
    let (position,): (i64,) = seeks.next().unwrap().body().unwrap();
    assert_eq!(position, 1_234_000);
}
