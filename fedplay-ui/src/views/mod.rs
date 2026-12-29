//! Views do Fedplay

pub mod collection_view;
pub mod empty_view;
pub mod library_view;
pub mod lyrics_view;
pub mod playlists_view;
pub mod tag_editor_view;

pub use empty_view::EmptyView;
pub use library_view::LibraryView;
pub use lyrics_view::LyricsView;
pub use playlists_view::PlaylistsView;
pub use tag_editor_view::TagEditorDialog;
