//! Manipulação de metadados de áudio usando lofty-rs

use crate::TrackMetadata;
use lofty::{Accessor, AudioFile, Picture, PictureType, Tag, TaggedFileExt};
use std::path::Path;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum MetadataError {
    #[error("Falha ao ler o arquivo de áudio: {0}")]
    ReadError(String),
    #[error("Falha ao salvar o arquivo de áudio: {0}")]
    SaveError(String),
    #[error("Nenhuma tag encontrada no arquivo")]
    NoTagsFound,
    #[error(
        "Codificação de texto incompatível nas tags (ex: Latin-1). Tente limpar as tags com outro programa primeiro."
    )]
    EncodingError,
}

/// Lê os metadados de um arquivo de áudio
pub fn read_metadata(path: &Path) -> Result<TrackMetadata, MetadataError> {
    let tagged_file = match lofty::read_from_path(path) {
        Ok(file) => file,
        Err(e) => {
            if let Ok(Some((metadata, _))) = crate::id3_fallback::read(path) {
                return Ok(metadata);
            }
            // Se o erro for de decodificação de texto, retornamos nosso erro customizado
            if e.to_string().contains("UTF-8") || e.to_string().contains("decoding") {
                return Err(MetadataError::EncodingError);
            }
            return Err(MetadataError::ReadError(e.to_string()));
        }
    };

    let primary = tagged_file.primary_tag();
    let tags = || primary.into_iter().chain(tagged_file.tags().iter());
    let duration_ms = tagged_file.properties().duration().as_millis() as u64;

    Ok(TrackMetadata {
        title: tags()
            .filter_map(|tag| tag.title())
            .find(|s| !s.trim().is_empty())
            .map(|s| s.to_string()),
        artist: tags()
            .filter_map(|tag| tag.artist())
            .find(|s| !s.trim().is_empty())
            .map(|s| s.to_string()),
        album: tags()
            .filter_map(|tag| tag.album())
            .find(|s| !s.trim().is_empty())
            .map(|s| s.to_string()),
        track_number: tags().find_map(|tag| tag.track()),
        year: tags().find_map(|tag| tag.year()),
        genre: tags()
            .filter_map(|tag| tag.genre())
            .find(|s| !s.trim().is_empty())
            .map(|s| s.to_string()),
        duration_ms: Some(duration_ms),
    })
}

/// Salva os metadados em um arquivo de áudio
pub fn write_metadata(path: &Path, metadata: &TrackMetadata) -> Result<(), MetadataError> {
    let mut tagged_file =
        lofty::read_from_path(path).map_err(|e| MetadataError::ReadError(e.to_string()))?;

    if tagged_file.primary_tag().is_none() {
        tagged_file.insert_tag(Tag::new(tagged_file.primary_tag_type()));
    }
    let tag = tagged_file
        .primary_tag_mut()
        .ok_or(MetadataError::NoTagsFound)?;

    match &metadata.title {
        Some(value) => tag.set_title(value.clone()),
        None => tag.remove_title(),
    }
    match &metadata.artist {
        Some(value) => tag.set_artist(value.clone()),
        None => tag.remove_artist(),
    }
    match &metadata.album {
        Some(value) => tag.set_album(value.clone()),
        None => tag.remove_album(),
    }
    match metadata.track_number {
        Some(value) => tag.set_track(value),
        None => tag.remove_track(),
    }
    match metadata.year {
        Some(value) => tag.set_year(value),
        None => tag.remove_year(),
    }
    match &metadata.genre {
        Some(value) => tag.set_genre(value.clone()),
        None => tag.remove_genre(),
    }

    tagged_file
        .save_to_path(path)
        .map_err(|e| MetadataError::SaveError(e.to_string()))?;

    Ok(())
}

/// Lê a capa incorporada na tag principal.
pub fn read_cover(path: &Path) -> Result<Option<Vec<u8>>, MetadataError> {
    let file = match lofty::read_from_path(path) {
        Ok(file) => file,
        Err(error) => {
            if let Ok(Some((_, cover))) = crate::id3_fallback::read(path) {
                return Ok(cover);
            }
            return Err(MetadataError::ReadError(error.to_string()));
        }
    };
    Ok(file
        .primary_tag()
        .and_then(|tag| tag.pictures().first())
        .map(|p| p.data().to_vec()))
}

/// Substitui a capa frontal mantendo as outras imagens da tag.
pub fn write_cover(path: &Path, bytes: &[u8]) -> Result<(), MetadataError> {
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(MetadataError::SaveError("A imagem excede 5 MB".into()));
    }
    let mut picture = Picture::from_reader(&mut std::io::Cursor::new(bytes))
        .map_err(|e| MetadataError::SaveError(e.to_string()))?;
    picture.set_pic_type(PictureType::CoverFront);
    let mut file =
        lofty::read_from_path(path).map_err(|e| MetadataError::ReadError(e.to_string()))?;
    if file.primary_tag().is_none() {
        file.insert_tag(Tag::new(file.primary_tag_type()));
    }
    let tag = file.primary_tag_mut().ok_or(MetadataError::NoTagsFound)?;
    tag.remove_picture_type(PictureType::CoverFront);
    tag.push_picture(picture);
    file.save_to_path(path)
        .map_err(|e| MetadataError::SaveError(e.to_string()))
}

/// Obtém a capa do cache local ou diretamente do ficheiro.
pub fn cached_cover(path: &Path) -> Result<Option<Vec<u8>>, MetadataError> {
    let Some(cache) = cover_cache_path(path) else {
        return read_cover(path);
    };
    if let Ok(bytes) = std::fs::read(&cache) {
        return Ok(Some(bytes));
    }
    let cover = read_cover(path)?;
    if let Some(bytes) = &cover {
        if let Some(directory) = cache.parent() {
            if std::fs::create_dir_all(directory).is_ok() {
                let _ = std::fs::write(cache, bytes);
            }
        }
    }
    Ok(cover)
}

fn cover_cache_path(path: &Path) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")));
    let root = root?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hash);
    if let Ok(meta) = std::fs::metadata(path) {
        meta.len().hash(&mut hash);
        meta.modified().ok().hash(&mut hash);
    }
    Some(
        root.join("fedplay/covers")
            .join(format!("{:016x}.img", hash.finish())),
    )
}

/// Disponibiliza a capa em cache para consumidores externos como MPRIS.
pub fn cached_cover_file(path: &Path) -> Result<Option<std::path::PathBuf>, MetadataError> {
    if cached_cover(path)?.is_none() {
        return Ok(None);
    }
    Ok(cover_cache_path(path).filter(|cache| cache.is_file()))
}
