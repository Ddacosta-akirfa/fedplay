use fedplay_core::{Database, LibraryManager};
use std::hint::black_box;
use std::time::Instant;

/// Executar com cargo test -p fedplay-core --test performance -- --ignored --nocapture.
#[test]
#[ignore = "Medição manual de desempenho"]
fn playlist_lookup_with_large_library() {
    let manager = LibraryManager::new(Database::new(":memory:").unwrap());
    let connection = manager.database().connection();
    connection
        .execute_batch(
            "
        INSERT INTO artists (id, name, name_sort, created_at, updated_at)
        VALUES (1, 'Artist', 'Artist', 0, 0);
        INSERT INTO albums (id, title, artist_id, created_at, updated_at)
        VALUES (1, 'Album', 1, 0, 0);
        WITH RECURSIVE numbers(n) AS (
            SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < 10000
        )
        INSERT INTO tracks (path, artist_id, album_id, title, created_at, updated_at)
        SELECT '/benchmark/' || n || '.mp3', 1, 1, 'Track ' || n, 0, 0 FROM numbers;
    ",
        )
        .unwrap();
    let id = manager.create_playlist("Benchmark").unwrap();
    connection
        .execute(
            "INSERT INTO playlist_tracks (playlist_id, track_id, position, created_at)
         SELECT ?1, id, id, 0 FROM tracks WHERE id <= 20",
            [id],
        )
        .unwrap();
    let playlist = manager
        .playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap();
    let start = Instant::now();
    for _ in 0..10 {
        assert_eq!(black_box(manager.get_tracks().unwrap()).len(), 10000);
    }
    let full = start.elapsed();
    let start = Instant::now();
    for _ in 0..10 {
        let tracks = black_box(manager.playlist_tracks(&playlist).unwrap());
        assert_eq!(tracks.len(), 20);
        assert_eq!(tracks[0].id, 1);
    }
    let selected = start.elapsed();
    eprintln!("10 leituras completas: {full:?}; 10 consultas de lista: {selected:?}");
}
