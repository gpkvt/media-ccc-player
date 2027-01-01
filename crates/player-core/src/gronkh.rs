//! Client for the stream archive of gronkh.tv.
//!
//! The site has no documented API. This uses the public endpoints that its own
//! web page uses, so every field that is not essential is optional.

use chrono::{DateTime, FixedOffset};
use reqwest::blocking::Client;
use serde::Deserialize;

const API_BASE: &str = "https://backend.gronkh.tv/v3";

#[derive(Debug, thiserror::Error)]
pub enum GronkhError {
    #[error("gronkh.tv request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("invalid gronkh.tv response: {0}")]
    Parse(#[from] serde_json::Error),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub id: String,
    pub title: String,
    pub episode: Option<String>,
    pub date: Option<DateTime<FixedOffset>>,
    pub duration_seconds: u64,
    pub thumbnail_url: Option<String>,
    /// HLS playlist with all qualities.
    pub playlist_url: String,
    /// Ordered by start. A stream without changes of topic has one chapter.
    pub chapters: Vec<StreamChapter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StreamChapter {
    pub title: String,
    pub start_seconds: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StreamPage {
    pub streams: Vec<Stream>,
    pub has_more: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GronkhClient {
    http: Client,
}

impl GronkhClient {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fetches one page of streams, counted from 1. An empty query lists all
    /// streams, newest first.
    pub fn fetch_streams(&self, query: &str, page: u32) -> Result<StreamPage, GronkhError> {
        let query = query.trim();
        let body = if query.is_empty() {
            // Despite its name, this follows the release, also for other videos.
            serde_json::json!({ "order": "episode", "dir": "desc" })
        } else {
            serde_json::json!({ "query": query })
        };
        let response = self
            .http
            .post(format!("{API_BASE}/videos/search"))
            .query(&[("page", page)])
            .header("Accept", "application/json")
            .json(&body)
            .send()?
            .error_for_status()?;

        parse_page(&response.text()?)
    }
}

#[derive(Deserialize)]
struct ApiPage {
    data: Vec<serde_json::Value>,
    meta: ApiPageMeta,
}

#[derive(Deserialize)]
struct ApiPageMeta {
    current_page: u32,
    last_page: u32,
}

#[derive(Deserialize)]
struct ApiVideo {
    id: String,
    title: String,
    #[serde(default)]
    is_restricted: bool,
    meta: ApiVideoMeta,
    urls: ApiUrls,
    #[serde(default)]
    chapters: Vec<ApiChapter>,
    created_at: Option<String>,
}

#[derive(Deserialize)]
struct ApiVideoMeta {
    episode: Option<String>,
    duration: Option<f64>,
}

#[derive(Deserialize)]
struct ApiUrls {
    playlist: String,
    thumbnail: Option<String>,
}

#[derive(Deserialize)]
struct ApiChapter {
    title: Option<String>,
    category: Option<ApiCategory>,
    start_offset: f64,
}

#[derive(Deserialize)]
struct ApiCategory {
    title: Option<String>,
}

fn parse_page(json: &str) -> Result<StreamPage, GronkhError> {
    let page: ApiPage = serde_json::from_str(json)?;

    Ok(StreamPage {
        // One unexpected entry must not hide all others.
        streams: page
            .data
            .into_iter()
            .filter_map(|video| serde_json::from_value::<ApiVideo>(video).ok())
            .filter(|video| !video.is_restricted)
            .map(stream)
            .collect(),
        has_more: page.meta.current_page < page.meta.last_page,
    })
}

fn stream(video: ApiVideo) -> Stream {
    let mut chapters: Vec<_> = video
        .chapters
        .into_iter()
        .filter_map(|chapter| {
            let title = chapter
                .title
                .filter(|title| !title.trim().is_empty())
                .or_else(|| chapter.category?.title)?;
            Some(StreamChapter {
                title,
                start_seconds: chapter.start_offset.max(0.0) as u64,
            })
        })
        .collect();
    chapters.sort_by_key(|chapter| chapter.start_seconds);

    Stream {
        id: video.id,
        title: video.title,
        episode: video.meta.episode,
        date: video
            .created_at
            .and_then(|date| DateTime::parse_from_rfc3339(&date).ok()),
        duration_seconds: video.meta.duration.unwrap_or(0.0).max(0.0) as u64,
        thumbnail_url: video.urls.thumbnail,
        playlist_url: video.urls.playlist,
        chapters,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"{
        "data": [
            {"id": "a", "title": "Newest", "is_restricted": false,
             "meta": {"episode": "1138", "duration": 39798},
             "urls": {"playlist": "https://example.com/a", "thumbnail": "https://example.com/a.jpg"},
             "chapters": [
                {"title": null, "category": {"title": "Some Game"}, "start_offset": 9153},
                {"title": "Intro", "category": {"title": "Just Chatting"}, "start_offset": 0},
                {"title": null, "category": null, "start_offset": 20000}
             ],
             "created_at": "2026-12-20T17:31:52.000000Z"},
            {"id": "b", "title": "Members only", "is_restricted": true,
             "meta": {}, "urls": {"playlist": "https://example.com/b"}},
            {"unexpected": true},
            {"id": "c", "title": "Minimal", "meta": {}, "urls": {"playlist": "https://example.com/c"}}
        ],
        "meta": {"current_page": 1, "last_page": 2}
    }"#;

    #[test]
    fn parses_streams_with_ordered_chapters() {
        let page = parse_page(PAGE).unwrap();
        let ids: Vec<_> = page.streams.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["a", "c"]);
        assert!(page.has_more);

        let newest = &page.streams[0];
        assert_eq!(newest.episode.as_deref(), Some("1138"));
        assert_eq!(newest.duration_seconds, 39_798);
        assert!(newest.date.is_some());
        let chapters: Vec<_> = newest
            .chapters
            .iter()
            .map(|c| (c.start_seconds, c.title.as_str()))
            .collect();
        assert_eq!(chapters, [(0, "Intro"), (9153, "Some Game")]);

        assert_eq!(page.streams[1].duration_seconds, 0);
    }

    #[test]
    fn recognises_the_last_page_and_invalid_responses() {
        let last = r#"{"data": [], "meta": {"current_page": 2, "last_page": 2}}"#;
        assert!(!parse_page(last).unwrap().has_more);
        assert!(parse_page("<html>").is_err());
    }
}
