//! Leitura tolerante de campos ID3v2 quando o leitor principal rejeita uma tag.
use crate::TrackMetadata;
use std::io::{Read, Result};
use std::path::Path;

const MAX_TAG_SIZE: usize = 32 * 1024 * 1024;

fn syncsafe(bytes: &[u8]) -> Option<usize> {
    if bytes.len() != 4 || bytes.iter().any(|b| b & 0x80 != 0) {
        return None;
    }
    Some(bytes.iter().fold(0, |n, b| (n << 7) | usize::from(*b)))
}

fn deunsync(bytes: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        result.push(bytes[i]);
        if bytes[i] == 0xff && bytes.get(i + 1) == Some(&0) {
            i += 1;
        }
        i += 1;
    }
    result
}

fn text(data: &[u8]) -> Option<String> {
    let (&encoding, value) = data.split_first()?;
    let decoded = match encoding {
        0 => value.iter().map(|b| char::from(*b)).collect(),
        3 => String::from_utf8_lossy(value).into_owned(),
        1 | 2 => {
            let (little, value) = if value.starts_with(&[0xff, 0xfe]) {
                (true, &value[2..])
            } else if value.starts_with(&[0xfe, 0xff]) {
                (false, &value[2..])
            } else {
                (false, value)
            };
            let words = value.chunks_exact(2).map(|b| {
                if little {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            });
            char::decode_utf16(words)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect()
        }
        _ => return None,
    };
    let cleaned = decoded.trim_matches(|c: char| c == '\0' || c == '\u{feff}' || c.is_whitespace());
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn picture(data: &[u8]) -> Option<(u8, Vec<u8>)> {
    let (&encoding, rest) = data.split_first()?;
    let mime_end = rest.iter().position(|b| *b == 0)?;
    let rest = rest.get(mime_end + 1..)?;
    let (&kind, description) = rest.split_first()?;
    let start = if encoding == 1 || encoding == 2 {
        description.chunks_exact(2).position(|b| b == [0, 0])? * 2 + 2
    } else {
        description.iter().position(|b| *b == 0)? + 1
    };
    let image = description.get(start..)?;
    if image.is_empty() {
        return None;
    }
    Some((kind, image.to_vec()))
}

pub(crate) fn read(path: &Path) -> Result<Option<(TrackMetadata, Option<Vec<u8>>)>> {
    let mut file = std::fs::File::open(path)?;
    let mut header = [0; 10];
    if file.read_exact(&mut header).is_err()
        || &header[..3] != b"ID3"
        || !matches!(header[3], 3 | 4)
    {
        return Ok(None);
    }
    let Some(size) = syncsafe(&header[6..10]).filter(|n| *n <= MAX_TAG_SIZE) else {
        return Ok(None);
    };
    let mut body = vec![0; size];
    file.read_exact(&mut body)?;
    if header[5] & 0x80 != 0 {
        body = deunsync(&body);
    }
    let version = header[3];
    let mut offset = 0;
    if header[5] & 0x40 != 0 {
        let Some(ext) = body.get(..4) else {
            return Ok(None);
        };
        let n = if version == 4 {
            syncsafe(ext).unwrap_or(0)
        } else {
            u32::from_be_bytes(ext.try_into().unwrap()) as usize + 4
        };
        if n < 4 || n > body.len() {
            return Ok(None);
        }
        offset = n;
    }
    let mut metadata = TrackMetadata::default();
    let mut cover: Option<(u8, Vec<u8>)> = None;
    while let Some(frame) = body.get(offset..offset.saturating_add(10)) {
        let id = &frame[..4];
        if !id
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            break;
        }
        let length = if version == 4 {
            syncsafe(&frame[4..8])
        } else {
            Some(u32::from_be_bytes(frame[4..8].try_into().unwrap()) as usize)
        };
        let Some(length) = length else { break };
        offset += 10;
        let Some(data) = body.get(offset..offset.saturating_add(length)) else {
            break;
        };
        offset += length;
        // Frames comprimidos, cifrados ou com prefixos adicionais não são interpretados.
        if (version == 4 && frame[9] & 0x4d != 0) || (version == 3 && frame[9] & 0xe0 != 0) {
            continue;
        }
        let decoded;
        let data = if version == 4 && frame[9] & 0x02 != 0 {
            decoded = deunsync(data);
            decoded.as_slice()
        } else {
            data
        };
        match id {
            b"TIT2" => metadata.title = text(data),
            b"TPE1" => metadata.artist = text(data),
            b"TALB" => metadata.album = text(data),
            b"TCON" => metadata.genre = text(data),
            b"TRCK" => {
                metadata.track_number =
                    text(data).and_then(|s| s.split('/').next()?.trim().parse().ok())
            }
            b"TYER" | b"TDRC" => metadata.year = text(data).and_then(|s| s.get(..4)?.parse().ok()),
            b"TLEN" => metadata.duration_ms = text(data).and_then(|s| s.parse().ok()),
            b"APIC" => {
                if let Some(pic) = picture(data) {
                    if cover.as_ref().is_none_or(|(kind, _)| *kind != 3) {
                        cover = Some(pic);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(Some((metadata, cover.map(|(_, bytes)| bytes))))
}
