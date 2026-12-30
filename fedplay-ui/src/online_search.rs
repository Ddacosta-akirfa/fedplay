//! Online lyric search. Requests are made by background workers.

use fedplay_core::Track;
use reqwest::blocking::Client;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct LyricsCandidate {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Option<u64>,
    pub content: String,
    pub synchronized: bool,
}

#[derive(Debug)]
pub enum SearchError {
    NoResults,
    RateLimited,
    Network,
    Service,
}

fn client() -> Result<Client, SearchError> {
    Client::builder()
        .user_agent(concat!("Fedplay/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(18))
        .build()
        .map_err(|_| SearchError::Network)
}

fn check_response(
    response: reqwest::blocking::Response,
) -> Result<reqwest::blocking::Response, SearchError> {
    if matches!(response.status().as_u16(), 429 | 503) {
        return Err(SearchError::RateLimited);
    }
    if response.status().is_client_error() && response.status().as_u16() == 404 {
        return Err(SearchError::NoResults);
    }
    if !response.status().is_success() {
        return Err(SearchError::Service);
    }
    Ok(response)
}

pub fn search_lyrics(track: &Track) -> Result<Vec<LyricsCandidate>, SearchError> {
    let client = client()?;
    let mut request = client.get("https://lrclib.net/api/search").query(&[
        ("track_name", track.display_title()),
        ("artist_name", track.display_artist()),
    ]);
    if let Some(album) = track
        .metadata
        .album
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        request = request.query(&[("album_name", album)]);
    }
    if let Some(duration) = track.metadata.duration_ms {
        request = request.query(&[("duration", (duration / 1000).to_string())]);
    }
    let response = request.send().map_err(|_| SearchError::Network)?;
    let items = check_response(response)?
        .json::<Vec<Value>>()
        .map_err(|_| SearchError::Service)?;
    let candidates = items
        .into_iter()
        .filter_map(|item| {
            let synced = item
                .get("syncedLyrics")
                .and_then(Value::as_str)
                .filter(|text| !text.trim().is_empty());
            let plain = item
                .get("plainLyrics")
                .and_then(Value::as_str)
                .filter(|text| !text.trim().is_empty());
            let (content, synchronized) = synced
                .map(|text| (text, true))
                .or_else(|| plain.map(|text| (text, false)))?;
            Some(LyricsCandidate {
                title: item
                    .get("trackName")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown title")
                    .to_string(),
                artist: item
                    .get("artistName")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown artist")
                    .to_string(),
                album: item
                    .get("albumName")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown album")
                    .to_string(),
                duration: item
                    .get("duration")
                    .and_then(Value::as_f64)
                    .map(|seconds| (seconds * 1000.0) as u64),
                content: content.to_string(),
                synchronized,
            })
        })
        .take(30)
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        Err(SearchError::NoResults)
    } else {
        Ok(candidates)
    }
}
