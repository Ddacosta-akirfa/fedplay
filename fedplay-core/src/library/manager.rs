use crate::TrackMetadata;
use crate::{Database, DirectoryScanner, ScannedFile, ScannerError, Track};
use rusqlite::{OptionalExtension, Transaction, params};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error(transparent)]
    Scanner(#[from] ScannerError),

    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

#[derive(Debug, Default)]
pub struct ImportSummary {
    pub tracks_found: usize,
    pub tracks_saved: usize,
    pub tracks_added: usize,
    pub tracks_updated: usize,
    pub tracks_unchanged: usize,
    pub tracks_restored: usize,
    pub ignored_files: usize,
}

#[derive(Debug)]
struct ExistingTrack {
    file_size: Option<i64>,
    file_mtime: Option<i64>,
    is_missing: bool,
    needs_metadata: bool,
}

pub struct LibraryManager {
    database: Database,
    scanner: DirectoryScanner,
}

impl LibraryManager {
    /// Executa a reparação de bibliotecas criadas antes da normalização.
    pub fn repair_legacy_library(&self) -> Result<usize, LibraryError> {
        let connection = self.database.connection();
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS maintenance_steps (name TEXT PRIMARY KEY NOT NULL)",
        )?;
        let paths_done: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM maintenance_steps WHERE name = 'paths_v2')",
            [],
            |row| row.get(0),
        )?;
        let mut changed = 0;
        if !paths_done {
            changed += self.reconcile_paths()?;
            changed += self.hide_unavailable_paths()?;
            connection.execute(
                "INSERT OR IGNORE INTO maintenance_steps (name) VALUES ('paths_v2')",
                [],
            )?;
        }
        changed += self.repair_legacy_metadata()?;
        Ok(changed)
    }

    /// Mantém os registos de ficheiros indisponíveis para possível recuperação.
    fn hide_unavailable_paths(&self) -> Result<usize, LibraryError> {
        let connection = self.database.connection();
        let paths: Vec<(i64, String)> = {
            let mut query =
                connection.prepare("SELECT id, path FROM tracks WHERE missing_since IS NULL")?;
            let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        let transaction = connection.unchecked_transaction()?;
        let mut count = 0;
        for (id, path) in paths {
            if matches!(Path::new(&path).try_exists(), Ok(false)) {
                count += transaction.execute(
                    "UPDATE tracks SET missing_since = ?1 WHERE id = ?2 AND path = ?3",
                    params![current_timestamp(), id, path],
                )?;
            }
        }
        transaction.commit()?;
        Ok(count)
    }

    /// Normaliza caminhos antigos e reúne referências à mesma faixa.
    /// Ficheiros indisponíveis são mantidos para uma futura importação.
    pub fn reconcile_paths(&self) -> Result<usize, LibraryError> {
        let connection = self.database.connection();
        let paths: Vec<(i64, String)> = {
            let mut query = connection.prepare("SELECT id, path FROM tracks")?;
            query
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        let transaction = connection.unchecked_transaction()?;
        let mut changed = 0;
        for (id, path) in paths {
            let Ok(canonical) = Path::new(&path).canonicalize() else {
                continue;
            };
            let canonical = canonical.to_string_lossy();
            if canonical == path {
                continue;
            }
            let target: Option<i64> = transaction
                .query_row(
                    "SELECT id FROM tracks WHERE path = ?1",
                    [canonical.as_ref()],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(target) = target {
                transaction.execute(
                    "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, created_at)
                     SELECT playlist_id, ?1, position, created_at FROM playlist_tracks WHERE track_id = ?2",
                    params![target, id],
                )?;
                transaction.execute(
                    "INSERT OR IGNORE INTO favorites (track_id, created_at)
                     SELECT ?1, created_at FROM favorites WHERE track_id = ?2",
                    params![target, id],
                )?;
                transaction.execute(
                    "UPDATE playback_history SET track_id = ?1 WHERE track_id = ?2",
                    params![target, id],
                )?;
                transaction.execute("DELETE FROM tracks WHERE id = ?1", [id])?;
            } else {
                transaction.execute(
                    "UPDATE tracks SET path = ?1 WHERE id = ?2",
                    params![canonical.as_ref(), id],
                )?;
            }
            changed += 1;
        }
        transaction.commit()?;
        Ok(changed)
    }

    /// Recupera tags de entradas antigas uma vez, preservando os IDs e relações.
    pub fn repair_legacy_metadata(&self) -> Result<usize, LibraryError> {
        let connection = self.database.connection();
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS maintenance_steps (name TEXT PRIMARY KEY NOT NULL)",
        )?;
        let completed: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM maintenance_steps WHERE name = 'metadata_v2')",
            [],
            |row| row.get(0),
        )?;
        if completed {
            return Ok(0);
        }
        let entries: Vec<(i64, String, Option<i64>, i64, i64, i64)> = {
            let mut query = connection.prepare(
                "SELECT id, path, directory_id, COALESCE(file_size, 0),
                        COALESCE(file_mtime, 0), updated_at FROM tracks",
            )?;
            let rows = query.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?;
            rows.collect::<Result<_, _>>()?
        };
        let mut recovered = Vec::new();
        for (id, path, directory, size, mtime, updated) in entries {
            let path = std::path::PathBuf::from(path);
            let Ok(mut metadata) = crate::read_metadata(&path) else {
                continue;
            };
            if metadata.title.is_none()
                && metadata.artist.is_none()
                && metadata.album.is_none()
                && metadata.genre.is_none()
                && metadata.track_number.is_none()
                && metadata.year.is_none()
            {
                continue;
            }
            if metadata.title.is_none() {
                metadata.title = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            }
            recovered.push((
                id,
                Track::new(id as u64, path, metadata),
                directory,
                size,
                mtime,
                updated,
            ));
        }
        let transaction = connection.unchecked_transaction()?;
        let mut count = 0;
        for (id, track, directory, size, mtime, updated) in recovered {
            let current: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM tracks WHERE id = ?1 AND path = ?2 AND updated_at = ?3)",
                params![id, track.path.to_string_lossy().as_ref(), updated], |r| r.get(0),
            )?;
            if current {
                Self::save_track(
                    &transaction,
                    &track,
                    size,
                    mtime,
                    directory,
                    current_timestamp(),
                )?;
                count += 1;
            }
        }
        transaction.execute(
            "INSERT OR IGNORE INTO maintenance_steps (name) VALUES ('metadata_v2')",
            [],
        )?;
        transaction.commit()?;
        Ok(count)
    }

    pub fn get_tracks(&self) -> Result<Vec<Track>, LibraryError> {
        let connection = self.database.connection();

        let mut statement = connection.prepare(
            "
        SELECT
            id,
            path,
            title,
            artist_name,
            album_title,
            track_number,
            year,
            genre,
            duration_ms
        FROM v_tracks
        WHERE missing_since IS NULL
        ORDER BY
            artist_name COLLATE NOCASE,
            album_title COLLATE NOCASE,
            track_number,
            title COLLATE NOCASE
        ",
        )?;

        let tracks = statement
            .query_map([], |row| {
                let id: i64 = row.get(0)?;
                let path: String = row.get(1)?;

                let metadata = map_track_metadata(row)?;

                Ok(Track::new(
                    u64::try_from(id).unwrap_or_default(),
                    Path::new(&path).to_path_buf(),
                    metadata,
                ))
            })?
            .collect::<Result<Vec<_>, rusqlite::Error>>()?;

        Ok(tracks)
    }

    /// Reexamina as pastas monitorizadas, descobrindo faixas novas e ocultando as removidas.
    pub fn refresh_watched_directories(&self) -> Result<(), LibraryError> {
        let directories: Vec<(i64, String)> = {
            let connection = self.database.connection();
            let mut statement = connection.prepare("SELECT id, path FROM watched_directories")?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?
        };

        if directories.is_empty() {
            if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
                let candidates = [home.join("Music"), home.join("Músicas")];
                if let Some(default_directory) = candidates.iter().find(|path| path.is_dir()) {
                    self.import_directory(default_directory)?;
                    return Ok(());
                }
            }
        }

        for (id, raw_path) in directories {
            let path = Path::new(&raw_path);
            match std::fs::metadata(path) {
                Ok(metadata) if metadata.is_dir() => {
                    self.import_directory(path)?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    self.database.connection().execute(
                        "UPDATE tracks
                         SET missing_since = ?1, updated_at = ?1
                         WHERE directory_id = ?2 AND missing_since IS NULL",
                        params![current_timestamp(), id],
                    )?;
                }
                // Uma pasta inacessível ou substituída por um ficheiro não deve
                // fazer desaparecer todas as suas faixas da biblioteca.
                _ => {}
            }
        }
        Ok(())
    }

    /// Obtém a pasta de origem mais recente, reduzida ao primeiro nível da home.
    pub fn current_music_folder(&self) -> Result<Option<std::path::PathBuf>, LibraryError> {
        let connection = self.database.connection();
        let path = connection
            .query_row(
                "SELECT path FROM watched_directories
                 ORDER BY last_scan DESC, id DESC LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        let Some(path) = path else {
            return Ok(None);
        };
        let path = std::path::PathBuf::from(path);
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            return Ok(Some(path));
        };
        let Ok(relative) = path.strip_prefix(&home) else {
            return Ok(Some(path));
        };
        let mut components = relative.components();
        let Some(first) = components.next() else {
            return Ok(Some(path));
        };
        if components.next().is_some() {
            Ok(Some(home.join(first.as_os_str())))
        } else {
            Ok(Some(path))
        }
    }

    /// Obtém apenas as faixas pedidas, preservando a ordem dos IDs.
    pub(super) fn tracks_by_ids(&self, ids: &[i64]) -> Result<Vec<Track>, LibraryError> {
        use std::collections::HashMap;
        let mut found = HashMap::new();
        for chunk in ids.chunks(500) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT id, path, title, artist_name, album_title, track_number, year, genre, duration_ms
                 FROM v_tracks WHERE id IN ({placeholders})"
            );
            let mut statement = self.database.connection().prepare(&sql)?;
            let rows = statement.query_map(rusqlite::params_from_iter(chunk.iter()), |row| {
                let id: i64 = row.get(0)?;
                let path: String = row.get(1)?;
                Ok((
                    id,
                    Track::new(
                        u64::try_from(id).unwrap_or_default(),
                        path.into(),
                        map_track_metadata(row)?,
                    ),
                ))
            })?;
            for row in rows {
                let (id, track) = row?;
                found.insert(id, track);
            }
        }
        Ok(ids.iter().filter_map(|id| found.get(id).cloned()).collect())
    }

    pub fn new(database: Database) -> Self {
        Self {
            database,
            scanner: DirectoryScanner::new(),
        }
    }

    pub fn import_directory(&self, path: &Path) -> Result<ImportSummary, LibraryError> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let path = canonical.as_path();
        // 1. Descobrir ficheiros sem extrair metadados.
        let scan = self.scanner.scan_directory_files(path)?;

        let now = current_timestamp();
        let directory_path = path.to_string_lossy().into_owned();

        // 2. Iniciar uma transação.
        let transaction = self.database.connection().unchecked_transaction()?;

        // 3. Registar o diretório monitorizado.
        transaction.execute(
            "INSERT OR IGNORE INTO watched_directories (path, created_at)
             VALUES (?1, ?2)",
            params![directory_path, now],
        )?;

        let directory_id: i64 = transaction.query_row(
            "SELECT id FROM watched_directories WHERE path = ?1",
            params![directory_path],
            |row| row.get(0),
        )?;

        transaction.execute(
            "UPDATE watched_directories
             SET last_scan = ?1
             WHERE id = ?2",
            params![now, directory_id],
        )?;

        let mut summary = ImportSummary {
            tracks_found: scan.files.len(),
            ignored_files: scan.unsupported_files,
            ..Default::default()
        };

        // 4. Processar apenas ficheiros novos ou alterados.
        for file in &scan.files {
            let existing = Self::find_existing_file(&transaction, file)?;

            match existing {
                None => {
                    Self::process_track(&self.scanner, &transaction, file, directory_id, now)?;
                    summary.tracks_added += 1;
                }

                Some(existing)
                    if existing.file_size == Some(file.file_size)
                        && existing.file_mtime == Some(file.file_mtime)
                        && !existing.needs_metadata =>
                {
                    Self::restore_unchanged_track(&transaction, file, directory_id, now)?;

                    if existing.is_missing {
                        // A faixa existia, desapareceu e agora foi restaurada.
                        summary.tracks_restored += 1;
                    } else {
                        summary.tracks_unchanged += 1;
                    }
                }

                Some(_) => {
                    Self::process_track(&self.scanner, &transaction, file, directory_id, now)?;
                    summary.tracks_updated += 1;
                }
            }
        }

        // 5. Marcar como ausentes os ficheiros que desapareceram.
        Self::mark_missing_tracks(&transaction, directory_id, now, &scan.files)?;

        // 6. Confirmar todas as operações.
        transaction.commit()?;

        summary.tracks_saved = summary.tracks_added + summary.tracks_updated;

        Ok(summary)
    }

    /// Importa ficheiros individuais e diretórios, mantendo a associação dos ficheiros existentes.
    pub fn import_paths(&self, paths: &[&Path]) -> Result<ImportSummary, LibraryError> {
        let mut total = ImportSummary::default();
        for path in paths {
            if path.is_dir() {
                let result = self.import_directory(path)?;
                total.tracks_found += result.tracks_found;
                total.tracks_saved += result.tracks_saved;
                total.tracks_added += result.tracks_added;
                total.tracks_updated += result.tracks_updated;
                total.tracks_unchanged += result.tracks_unchanged;
                total.tracks_restored += result.tracks_restored;
                total.ignored_files += result.ignored_files;
            } else if path.is_file() && DirectoryScanner::is_audio_file(path) {
                let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
                let path = canonical.as_path();
                let connection = self.database.connection();
                let transaction = connection.unchecked_transaction()?;
                let path_string = path.to_string_lossy();
                let existing: Option<Option<i64>> = transaction
                    .query_row(
                        "SELECT directory_id FROM tracks WHERE path = ?1",
                        [path_string.as_ref()],
                        |row| row.get(0),
                    )
                    .optional()?;
                let file = std::fs::metadata(path).ok();
                let size = file
                    .as_ref()
                    .and_then(|m| i64::try_from(m.len()).ok())
                    .unwrap_or(0);
                let mtime = file
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .and_then(|d| i64::try_from(d.as_nanos()).ok())
                    .unwrap_or(0);
                let track = Track::new(
                    0,
                    path.to_path_buf(),
                    DirectoryScanner::extract_metadata(path),
                );
                Self::save_track(
                    &transaction,
                    &track,
                    size,
                    mtime,
                    existing.flatten(),
                    current_timestamp(),
                )?;
                transaction.commit()?;
                total.tracks_found += 1;
                total.tracks_saved += 1;
                if existing.is_some() {
                    total.tracks_updated += 1;
                } else {
                    total.tracks_added += 1;
                }
            } else {
                total.ignored_files += 1;
            }
        }
        Ok(total)
    }

    fn find_existing_file(
        transaction: &Transaction<'_>,
        file: &ScannedFile,
    ) -> Result<Option<ExistingTrack>, rusqlite::Error> {
        let file_path = file.path.to_string_lossy();

        transaction
            .query_row(
                "SELECT t.file_size, t.file_mtime, t.missing_since IS NOT NULL,
                        (ar.name = 'Artista Desconhecido' OR al.title = 'Álbum Desconhecido'
                         OR t.title IS NULL OR t.genre IS NULL)
                 FROM tracks t JOIN artists ar ON ar.id = t.artist_id
                 JOIN albums al ON al.id = t.album_id WHERE t.path = ?1",
                params![file_path.as_ref()],
                |row| {
                    Ok(ExistingTrack {
                        file_size: row.get(0)?,
                        file_mtime: row.get(1)?,
                        is_missing: row.get(2)?,
                        needs_metadata: row.get(3)?,
                    })
                },
            )
            .optional()
    }

    fn process_track(
        scanner: &DirectoryScanner,
        transaction: &Transaction<'_>,
        file: &ScannedFile,
        directory_id: i64,
        now: i64,
    ) -> Result<(), LibraryError> {
        let metadata = DirectoryScanner::extract_metadata(&file.path);

        let track = Track::new(0, file.path.clone(), metadata);

        Self::save_track(
            transaction,
            &track,
            file.file_size,
            file.file_mtime,
            Some(directory_id),
            now,
        )?;

        // Mantém scanner como dependência do processo e permite evolução futura.
        let _ = scanner;

        Ok(())
    }

    fn restore_unchanged_track(
        transaction: &Transaction<'_>,
        file: &ScannedFile,
        directory_id: i64,
        now: i64,
    ) -> Result<(), rusqlite::Error> {
        let file_path = file.path.to_string_lossy();

        transaction.execute(
            "UPDATE tracks
             SET directory_id = ?1,
                 missing_since = NULL,
                 updated_at = ?2
             WHERE path = ?3
               AND (directory_id != ?1 OR missing_since IS NOT NULL)",
            params![directory_id, now, file_path.as_ref()],
        )?;

        Ok(())
    }

    fn save_track(
        transaction: &Transaction<'_>,
        track: &Track,
        file_size: i64,
        file_mtime: i64,
        directory_id: Option<i64>,
        now: i64,
    ) -> Result<(), rusqlite::Error> {
        let metadata = &track.metadata;

        let artist_name = metadata
            .artist
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Artista Desconhecido");

        let album_title = metadata
            .album
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Álbum Desconhecido");

        let artist_id = Self::get_or_create_artist(transaction, artist_name, now)?;

        let album_id = Self::get_or_create_album(
            transaction,
            album_title,
            artist_id,
            metadata.year.map(i64::from),
            now,
        )?;

        let file_path = track.path.to_string_lossy().into_owned();

        transaction.execute(
            "INSERT INTO tracks (
                path, directory_id, artist_id, album_id,
                title, track_number, genre, duration_ms,
                file_size, file_mtime,
                created_at, updated_at
            )
            VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11
            )
            ON CONFLICT(path) DO UPDATE SET
                directory_id = excluded.directory_id,
                artist_id = excluded.artist_id,
                album_id = excluded.album_id,
                title = excluded.title,
                track_number = excluded.track_number,
                genre = excluded.genre,
                duration_ms = excluded.duration_ms,
                file_size = excluded.file_size,
                file_mtime = excluded.file_mtime,
                missing_since = NULL,
                updated_at = excluded.updated_at",
            params![
                file_path,
                directory_id,
                artist_id,
                album_id,
                metadata.title,
                metadata.track_number.map(i64::from),
                metadata.genre,
                metadata.duration_ms.and_then(|v| i64::try_from(v).ok()),
                file_size,
                file_mtime,
                now,
            ],
        )?;

        Ok(())
    }

    fn get_or_create_artist(
        transaction: &Transaction<'_>,
        name: &str,
        now: i64,
    ) -> Result<i64, rusqlite::Error> {
        transaction.execute(
            "INSERT OR IGNORE INTO artists (
                name, name_sort, created_at, updated_at
            ) VALUES (?1, ?1, ?2, ?2)",
            params![name, now],
        )?;

        transaction.query_row(
            "SELECT id FROM artists WHERE name = ?1",
            params![name],
            |row| row.get(0),
        )
    }

    fn get_or_create_album(
        transaction: &Transaction<'_>,
        title: &str,
        artist_id: i64,
        year: Option<i64>,
        now: i64,
    ) -> Result<i64, rusqlite::Error> {
        transaction.execute(
            "INSERT OR IGNORE INTO albums (
                title, artist_id, year, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![title, artist_id, year, now],
        )?;

        let album_id: i64 = transaction.query_row(
            "SELECT id FROM albums
             WHERE title = ?1 AND artist_id = ?2",
            params![title, artist_id],
            |row| row.get(0),
        )?;

        transaction.execute(
            "UPDATE albums
             SET year = COALESCE(year, ?1),
                 updated_at = ?2
             WHERE id = ?3",
            params![year, now, album_id],
        )?;

        Ok(album_id)
    }

    /// Atualiza a biblioteca após uma edição do ficheiro, preservando a pasta de origem.
    pub fn update_track_metadata(&self, track: &Track) -> Result<(), LibraryError> {
        let transaction = self.database.connection().unchecked_transaction()?;
        let directory_id: Option<i64> = transaction.query_row(
            "SELECT directory_id FROM tracks WHERE id = ?1 AND path = ?2",
            params![track.id as i64, track.path.to_string_lossy().as_ref()],
            |row| row.get(0),
        )?;
        let file = std::fs::metadata(&track.path).ok();
        let size = file.as_ref().and_then(|m| i64::try_from(m.len()).ok());
        let mtime = file
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .and_then(|d| i64::try_from(d.as_nanos()).ok());
        Self::save_track(
            &transaction,
            track,
            size.unwrap_or(0),
            mtime.unwrap_or(0),
            directory_id,
            current_timestamp(),
        )?;
        transaction.execute(
            "UPDATE albums SET year = ?1, updated_at = ?2
             WHERE id = (SELECT album_id FROM tracks WHERE id = ?3)",
            params![
                track.metadata.year.map(i64::from),
                current_timestamp(),
                track.id as i64
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn database(&self) -> &Database {
        &self.database
    }

    fn mark_missing_tracks(
        transaction: &Transaction<'_>,
        directory_id: i64,
        now: i64,
        files: &[ScannedFile],
    ) -> Result<(), rusqlite::Error> {
        transaction.execute_batch(
            "
            CREATE TEMP TABLE IF NOT EXISTS scanned_paths (
                path TEXT PRIMARY KEY
            ) WITHOUT ROWID;

            DELETE FROM scanned_paths;
            ",
        )?;

        {
            let mut statement =
                transaction.prepare("INSERT INTO scanned_paths (path) VALUES (?1)")?;

            for file in files {
                let path = file.path.to_string_lossy();
                statement.execute(params![path.as_ref()])?;
            }
        }

        transaction.execute(
            "UPDATE tracks
             SET missing_since = ?1,
                 updated_at = ?1
             WHERE directory_id = ?2
               AND missing_since IS NULL
               AND path NOT IN (
                   SELECT path FROM scanned_paths
               )",
            params![now, directory_id],
        )?;

        Ok(())
    }
}

fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn map_track_metadata(row: &rusqlite::Row<'_>) -> Result<TrackMetadata, rusqlite::Error> {
    let track_number: Option<i64> = row.get(5)?;
    let year: Option<i64> = row.get(6)?;
    let duration_ms: Option<i64> = row.get(8)?;

    Ok(TrackMetadata {
        title: row.get(2)?,
        artist: row.get(3)?,
        album: row.get(4)?,
        track_number: track_number.and_then(|value| u32::try_from(value).ok()),
        year: year.and_then(|value| u32::try_from(value).ok()),
        genre: row.get(7)?,
        duration_ms: duration_ms.and_then(|value| u64::try_from(value).ok()),
    })
}
