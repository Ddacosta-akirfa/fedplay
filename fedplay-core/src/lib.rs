//! Fedplay Core - Lógica de negócio e estruturas de dados
//!
//! Este módulo contém as estruturas fundamentais do Fedplay,
//! independentes de UI e backend de áudio.

pub mod database;
mod id3_fallback;
pub mod library;
pub mod metadata;
pub mod player;
pub mod queue;
pub mod track;

pub use database::Database;
pub use library::{
    DirectoryScanner, FileScanStats, ImportSummary, LibraryError, LibraryManager, Playlist,
    ScanStats, ScannedFile, ScannerError,
};
pub use metadata::{
    MetadataError, cached_cover, cached_cover_file, read_cover, read_metadata, write_cover,
    write_metadata,
};
pub use player::{PlaybackState, PlayerState};
pub use queue::{PlaybackQueue, QueueAction, RepeatMode};
pub use track::{Track, TrackMetadata};
