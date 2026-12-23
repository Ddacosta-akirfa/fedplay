use super::LibraryManager;
use crate::Track;
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub system_key: Option<String>,
}

impl LibraryManager {
    pub fn playlists(&self) -> rusqlite::Result<Vec<Playlist>> {
        let connection = self.database().connection();
        let mut statement = connection.prepare(
            "SELECT id, name, system_key FROM playlists ORDER BY is_smart DESC, name COLLATE NOCASE")?;
        let rows = statement.query_map([], |row| {
            Ok(Playlist {
                id: row.get(0)?,
                name: row.get(1)?,
                system_key: row.get(2)?,
            })
        })?;
        rows.collect()
    }

    pub fn create_playlist(&self, name: &str) -> rusqlite::Result<i64> {
        let connection = self.database().connection();
        connection.execute(
            "INSERT INTO playlists (name, created_at, updated_at)
            VALUES (?1, unixepoch(), unixepoch())",
            [name.trim()],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> rusqlite::Result<()> {
        self.database().connection().execute(
            "UPDATE playlists SET name = ?1, updated_at = unixepoch() WHERE id = ?2 AND is_smart = 0",
            params![name.trim(), id])?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> rusqlite::Result<()> {
        self.database()
            .connection()
            .execute("DELETE FROM playlists WHERE id = ?1 AND is_smart = 0", [id])?;
        Ok(())
    }

    pub fn playlist_tracks(&self, playlist: &Playlist) -> Result<Vec<Track>, String> {
        let connection = self.database().connection();
        let (sql, parameter) = match playlist.system_key.as_deref() {
            Some("favorites") => (
                "SELECT track_id FROM favorites ORDER BY created_at DESC",
                None,
            ),
            Some("recent") => (
                "SELECT track_id FROM playback_history GROUP BY track_id ORDER BY MAX(played_at) DESC LIMIT 50",
                None,
            ),
            Some("most_played") => (
                "SELECT track_id FROM playback_history GROUP BY track_id ORDER BY COUNT(*) DESC, MAX(played_at) DESC LIMIT 50",
                None,
            ),
            _ => (
                "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
                Some(playlist.id),
            ),
        };
        let mut statement = connection.prepare(sql).map_err(|e| e.to_string())?;
        let map = |row: &rusqlite::Row<'_>| row.get::<_, i64>(0);
        let ids: Vec<i64> = if let Some(id) = parameter {
            statement
                .query_map([id], map)
                .map_err(|e| e.to_string())?
                .collect::<rusqlite::Result<_>>()
                .map_err(|e| e.to_string())?
        } else {
            statement
                .query_map([], map)
                .map_err(|e| e.to_string())?
                .collect::<rusqlite::Result<_>>()
                .map_err(|e| e.to_string())?
        };
        self.tracks_by_ids(&ids).map_err(|e| e.to_string())
    }

    pub fn add_playlist_track(&self, playlist: i64, track: u64) -> rusqlite::Result<()> {
        self.database().connection().execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, created_at)
             SELECT ?1, ?2, COALESCE(MAX(position), -1) + 1, unixepoch()
             FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist, track as i64],
        )?;
        Ok(())
    }

    pub fn remove_playlist_track(&self, playlist: i64, track: u64) -> rusqlite::Result<()> {
        self.database().connection().execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist, track as i64],
        )?;
        Ok(())
    }

    pub fn reorder_playlist(&self, playlist: i64, ids: &[u64]) -> rusqlite::Result<()> {
        let transaction = self.database().connection().unchecked_transaction()?;
        for (position, id) in ids.iter().enumerate() {
            transaction.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND track_id = ?3",
                params![position as i64, playlist, *id as i64],
            )?;
        }
        transaction.commit()
    }

    /// Importa referências M3U8 que já existem na biblioteca.
    pub fn import_m3u8(&self, path: &std::path::Path, name: &str) -> Result<(i64, usize), String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let tracks = self.get_tracks().map_err(|e| e.to_string())?;
        let id = self.create_playlist(name).map_err(|e| e.to_string())?;
        let mut skipped = 0;
        for line in text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            let candidate = std::path::Path::new(line);
            let candidate = if candidate.is_absolute() {
                candidate.to_path_buf()
            } else {
                path.parent()
                    .unwrap_or(std::path::Path::new("."))
                    .join(candidate)
            };
            let resolved = candidate.canonicalize().unwrap_or(candidate);
            if let Some(track) = tracks
                .iter()
                .find(|t| t.path.canonicalize().unwrap_or_else(|_| t.path.clone()) == resolved)
            {
                self.add_playlist_track(id, track.id)
                    .map_err(|e| e.to_string())?;
            } else {
                skipped += 1;
            }
        }
        Ok((id, skipped))
    }

    pub fn export_m3u8(&self, playlist: &Playlist, path: &std::path::Path) -> Result<(), String> {
        let mut text = String::from("#EXTM3U\n");
        for track in self.playlist_tracks(playlist)? {
            let title = track.display_title().replace(['\n', '\r'], " ");
            let artist = track.display_artist().replace(['\n', '\r'], " ");
            let seconds = track.metadata.duration_ms.map_or(-1, |d| (d / 1000) as i64);
            text.push_str(&format!("#EXTINF:{seconds},{artist} - {title}\n"));
            text.push_str(&track.path.to_string_lossy());
            text.push('\n');
        }
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn is_favorite(&self, track: u64) -> rusqlite::Result<bool> {
        self.database()
            .connection()
            .query_row(
                "SELECT 1 FROM favorites WHERE track_id = ?1",
                [track as i64],
                |_| Ok(()),
            )
            .optional()
            .map(|value| value.is_some())
    }

    pub fn set_favorite(&self, track: u64, favorite: bool) -> rusqlite::Result<()> {
        let connection = self.database().connection();
        if favorite {
            connection.execute(
                "INSERT OR IGNORE INTO favorites (track_id, created_at) VALUES (?1, unixepoch())",
                [track as i64],
            )?;
        } else {
            connection.execute("DELETE FROM favorites WHERE track_id = ?1", [track as i64])?;
        }
        Ok(())
    }

    pub fn record_play(&self, track: u64) -> rusqlite::Result<()> {
        self.database().connection().execute(
            "INSERT INTO playback_history (track_id, played_at) SELECT id, unixepoch() FROM tracks WHERE id = ?1",
            [track as i64])?;
        Ok(())
    }
}
