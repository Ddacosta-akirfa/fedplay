use fedplay_dbus::{Command, Service, Snapshot};
use std::time::Duration;

#[test]
#[ignore = "Requires a D-Bus session"]
fn exposes_player_and_forwards_commands() {
    let service = Service::start();
    service.update(Snapshot {
        status: "Playing".into(),
        track_id: 42,
        title: "Teste".into(),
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
    let status: String = proxy.get_property("PlaybackStatus").unwrap();
    assert_eq!(status, "Playing");
    proxy.call_method("Next", &()).unwrap();
    assert!(matches!(
        service.commands.recv_timeout(Duration::from_secs(2)),
        Ok(Command::Next)
    ));
}
