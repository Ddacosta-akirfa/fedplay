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
fn multiple_tracks_keep_individual_tags_and_covers_after_reopening() {
    let dir = std::env::temp_dir().join(format!("fedplay-batch-tags-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cover = std::fs::read(fixture("cover.png")).unwrap();
    let mut tracks = Vec::new();

    for (name, title) in [("tone-8k.mp3", "Faixa MP3"), ("tone-48k.m4a", "Faixa M4A")] {
        let path = dir.join(name);
        std::fs::copy(fixture(name), &path).unwrap();
        let metadata = TrackMetadata {
            title: Some(title.into()),
            artist: Some("Artista".into()),
            ..Default::default()
        };
        write_metadata(&path, &metadata).unwrap();
        write_cover(&path, &cover).unwrap();
        tracks.push((path, title));
    }

    for (path, _) in &tracks {
        let mut metadata = read_metadata(path).unwrap();
        metadata.album = Some("Álbum comum".into());
        metadata.year = Some(2026);
        write_metadata(path, &metadata).unwrap();
    }

    for (path, title) in &tracks {
        let metadata = read_metadata(path).unwrap();
        assert_eq!(metadata.title.as_deref(), Some(*title));
        assert_eq!(metadata.artist.as_deref(), Some("Artista"));
        assert_eq!(metadata.album.as_deref(), Some("Álbum comum"));
        assert_eq!(metadata.year, Some(2026));
        assert_eq!(read_cover(path).unwrap().as_deref(), Some(cover.as_slice()));
    }
    std::fs::remove_dir_all(dir).unwrap();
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

#[test]
fn aliases_and_legacy_metadata_are_repaired_without_losing_links() {
    let dir = std::env::temp_dir().join(format!("fedplay-repair-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("song.mp3");
    std::fs::copy(fixture("tone-8k.mp3"), &path).unwrap();
    let metadata = TrackMetadata {
        title: Some("Título real".into()),
        artist: Some("Artista real".into()),
        album: Some("Álbum real".into()),
        genre: Some("Jazz".into()),
        ..Default::default()
    };
    write_metadata(&path, &metadata).unwrap();
    let manager = LibraryManager::new(Database::new(":memory:").unwrap());
    let alias = dir.join(".").join("song.mp3");
    assert_eq!(
        manager.import_paths(&[&path, &alias]).unwrap().tracks_added,
        1
    );
    let track = manager.get_tracks().unwrap().remove(0);
    assert_eq!(track.metadata.title, metadata.title);
    let playlist = manager.create_playlist("Teste").unwrap();
    let connection = manager.database().connection();
    // Um caminho alternativo válido para o mesmo ficheiro.
    let legacy = alias.to_string_lossy().into_owned();
    connection
        .execute(
            "INSERT INTO tracks (path, artist_id, album_id, title, created_at, updated_at)
         SELECT ?1, artist_id, album_id, 'Errado', 0, 0 FROM tracks WHERE id = ?2",
            rusqlite::params![legacy, track.id as i64],
        )
        .unwrap();
    let duplicate = connection.last_insert_rowid();
    manager
        .add_playlist_track(playlist, duplicate as u64)
        .unwrap();
    manager.set_favorite(duplicate as u64, true).unwrap();
    manager.record_play(duplicate as u64).unwrap();
    connection
        .execute(
            "UPDATE tracks SET title = 'Errado', genre = NULL WHERE id = ?1",
            [track.id as i64],
        )
        .unwrap();
    assert!(manager.repair_legacy_library().unwrap() > 0);
    let tracks = manager.get_tracks().unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].metadata.title, metadata.title);
    assert_eq!(tracks[0].metadata.genre, metadata.genre);
    assert!(manager.is_favorite(track.id).unwrap());
    let history_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM playback_history WHERE track_id = ?1",
            [track.id as i64],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(history_count, 1);
    let playlist = manager
        .playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.id == playlist)
        .unwrap();
    assert_eq!(manager.playlist_tracks(&playlist).unwrap()[0].id, track.id);
    assert_eq!(manager.repair_legacy_library().unwrap(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reads_fields_from_secondary_tags() {
    use lofty::{Accessor, AudioFile, Tag, TagType, TaggedFileExt};
    let path = std::env::temp_dir().join(format!("fedplay-secondary-{}.mp3", std::process::id()));
    std::fs::copy(fixture("tone-8k.mp3"), &path).unwrap();
    let mut file = lofty::read_from_path(&path).unwrap();
    let mut primary = Tag::new(TagType::Id3v2);
    primary.set_title("Título principal".into());
    let mut secondary = Tag::new(TagType::Id3v1);
    secondary.set_artist("Artista secundario".into());
    file.insert_tag(primary);
    file.insert_tag(secondary);
    file.save_to_path(&path).unwrap();
    let metadata = read_metadata(&path).unwrap();
    assert_eq!(metadata.title.as_deref(), Some("Título principal"));
    assert_eq!(metadata.artist.as_deref(), Some("Artista secundario"));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn recovers_metadata_and_cover_from_malformed_id3_text() {
    fn syncsafe(n: usize) -> [u8; 4] {
        [
            ((n >> 21) & 127) as u8,
            ((n >> 14) & 127) as u8,
            ((n >> 7) & 127) as u8,
            (n & 127) as u8,
        ]
    }
    fn frame(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(id);
        out.extend_from_slice(&syncsafe(data.len()));
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(data);
        out
    }
    let mut frames = frame(b"TIT2", b"\x03Mockingbird");
    frames.extend(frame(b"TPE1", b"\x03Eminem"));
    frames.extend(frame(b"TALB", b"\x03Curtain Call: The Hits"));
    let image = std::fs::read(fixture("cover.png")).unwrap();
    let mut picture = b"\x03image/png\0\x03\xff\0".to_vec();
    picture.extend_from_slice(&image);
    frames.extend(frame(b"APIC", &picture));
    let mut bytes = b"ID3\x04\0\0".to_vec();
    bytes.extend_from_slice(&syncsafe(frames.len()));
    bytes.extend(frames);
    bytes.extend(std::fs::read(fixture("tone-8k.mp3")).unwrap());
    let path = std::env::temp_dir().join(format!("fedplay-malformed-{}.mp3", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    assert!(lofty::read_from_path(&path).is_err());
    let metadata = read_metadata(&path).unwrap();
    assert_eq!(metadata.title.as_deref(), Some("Mockingbird"));
    assert_eq!(metadata.artist.as_deref(), Some("Eminem"));
    assert_eq!(read_cover(&path).unwrap().unwrap(), image);
    std::fs::remove_file(path).unwrap();
}
