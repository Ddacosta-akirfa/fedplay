use fedplay_core::{
    Database, LibraryManager, TrackMetadata, read_cover, read_metadata, write_cover, write_metadata,
};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn metadata_and_cover_round_trip() {
    for name in ["tone-8k.mp3", "tone-48k.m4a"] {
        let dir = std::env::temp_dir().join(format!("fedplay-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::copy(fixture(name), &path).unwrap();
        let metadata = TrackMetadata {
            title: Some("Canção".into()),
            artist: Some("Artista".into()),
            album: Some("Álbum".into()),
            genre: Some("Jazz".into()),
            track_number: Some(2),
            year: Some(2026),
            duration_ms: None,
        };
        write_metadata(&path, &metadata).unwrap();
        let read = read_metadata(&path).unwrap();
        assert_eq!(read.title, metadata.title);
        assert_eq!(read.artist, metadata.artist);
        assert_eq!(read.track_number, metadata.track_number);
        write_cover(&path, &std::fs::read(fixture("cover.png")).unwrap()).unwrap();
        assert!(read_cover(&path).unwrap().is_some());
        write_metadata(&path, &TrackMetadata::default()).unwrap();
        assert_eq!(read_metadata(&path).unwrap().title, None);
        assert!(read_cover(&path).unwrap().is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn collections_persist_and_reorder() {
    let manager = LibraryManager::new(Database::new(":memory:").unwrap());
    let a = fixture("tone-8k.mp3");
    let b = fixture("tone-48k.m4a");
    let summary = manager.import_paths(&[&a, &b]).unwrap();
    assert_eq!(summary.tracks_added, 2);
    let tracks = manager.get_tracks().unwrap();
    let id = manager.create_playlist("Teste").unwrap();
    manager.add_playlist_track(id, tracks[0].id).unwrap();
    manager.add_playlist_track(id, tracks[1].id).unwrap();
    manager
        .reorder_playlist(id, &[tracks[1].id, tracks[0].id])
        .unwrap();
    let playlist = manager
        .playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap();
    let ordered = manager.playlist_tracks(&playlist).unwrap();
    assert_eq!(ordered[0].id, tracks[1].id);
    manager.set_favorite(tracks[0].id, true).unwrap();
    manager.record_play(tracks[0].id).unwrap();
    assert!(manager.is_favorite(tracks[0].id).unwrap());
    let favorites = manager
        .playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.system_key.as_deref() == Some("favorites"))
        .unwrap();
    assert_eq!(
        manager.playlist_tracks(&favorites).unwrap()[0].id,
        tracks[0].id
    );
    manager.remove_playlist_track(id, tracks[0].id).unwrap();
    assert_eq!(manager.playlist_tracks(&playlist).unwrap().len(), 1);
    manager.delete_playlist(id).unwrap();
    assert!(!manager.playlists().unwrap().iter().any(|p| p.id == id));
}

#[test]
fn database_and_m3u8_survive_reopening() {
    let dir = std::env::temp_dir().join(format!("fedplay-persistence-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("library.db");
    let playlist_file = dir.join("list.m3u8");
    {
        let manager = LibraryManager::new(Database::new(&database).unwrap());
        let track = fixture("tone-8k.mp3");
        manager.import_paths(&[&track]).unwrap();
        let id = manager.create_playlist("Local").unwrap();
        let track_id = manager.get_tracks().unwrap()[0].id;
        manager.add_playlist_track(id, track_id).unwrap();
        manager.set_favorite(track_id, true).unwrap();
        manager.record_play(track_id).unwrap();
        let playlist = manager
            .playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap();
        manager.export_m3u8(&playlist, &playlist_file).unwrap();
    }
    {
        let manager = LibraryManager::new(Database::new(&database).unwrap());
        let track_id = manager.get_tracks().unwrap()[0].id;
        assert!(manager.is_favorite(track_id).unwrap());
        let (id, skipped) = manager.import_m3u8(&playlist_file, "Importada").unwrap();
        assert_eq!(skipped, 0);
        let playlist = manager
            .playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap();
        assert_eq!(manager.playlist_tracks(&playlist).unwrap()[0].id, track_id);
        let recent = manager
            .playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.system_key.as_deref() == Some("recent"))
            .unwrap();
        assert_eq!(manager.playlist_tracks(&recent).unwrap().len(), 1);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
