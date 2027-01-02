//! Reads the videos of any RSS, Atom or JSON feed.

use chrono::{DateTime, Utc};
use feed_rs::model::{Entry, MediaContent};
use reqwest::{Url, blocking::Client};
use std::{collections::HashSet, io::Read};

/// Long-running feeds have several megabytes. Anything larger is no feed.
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const VIDEO_EXTENSIONS: [&str; 7] = ["mp4", "m4v", "webm", "mkv", "mov", "ogv", "m3u8"];

#[derive(Debug, thiserror::Error)]
pub enum FeedError {
    #[error("this is not a web address")]
    Address,
    #[error("the request failed: {0}")]
    Request(reqwest::Error),
    #[error("the download failed: {0}")]
    Download(#[from] std::io::Error),
    #[error("the feed is too large")]
    TooLarge,
    #[error("the address does not lead to a feed")]
    Parse(#[from] feed_rs::parser::ParseFeedError),
}

impl From<reqwest::Error> for FeedError {
    /// The user knows the address, and it makes the message hard to read.
    fn from(error: reqwest::Error) -> Self {
        Self::Request(error.without_url())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    pub title: String,
    /// Newest first. Entries without a playable video are left out.
    pub videos: Vec<FeedVideo>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeedVideo {
    /// Unique within its feed only.
    pub id: String,
    pub title: String,
    pub date: Option<DateTime<Utc>>,
    /// Zero if unknown.
    pub duration_seconds: u64,
    /// Plain text.
    pub description: String,
    pub thumbnail_url: Option<String>,
    pub url: String,
    /// Whether `url` is an HLS playlist.
    pub is_hls: bool,
}

/// Completes what was typed as the address of a feed. People leave out the
/// scheme.
pub fn feed_address(input: &str) -> Result<String, FeedError> {
    let input = input.trim();
    let address = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };

    match Url::parse(&address) {
        Ok(url) if is_web(&url) => Ok(url.into()),
        _ => Err(FeedError::Address),
    }
}

pub fn fetch_feed(url: &str) -> Result<Feed, FeedError> {
    let client = Client::builder()
        // Some servers refuse requests without one.
        .user_agent(concat!("rss-feed-video-player/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let response = client.get(url).send()?.error_for_status()?;
    let base = response.url().clone();

    let mut body = Vec::new();
    response.take(MAX_BYTES + 1).read_to_end(&mut body)?;
    if body.len() as u64 > MAX_BYTES {
        return Err(FeedError::TooLarge);
    }
    parse_feed(&body, &base)
}

fn parse_feed(body: &[u8], base: &Url) -> Result<Feed, FeedError> {
    let feed = feed_rs::parser::Builder::new()
        .base_uri(Some(base.as_str()))
        .build()
        .parse(body)?;

    let title = feed.title.map(|title| decode(&title.content));
    let mut videos: Vec<_> = feed
        .entries
        .into_iter()
        .filter_map(|entry| video(entry, base))
        .collect();
    videos.sort_by_key(|video| std::cmp::Reverse(video.date));
    let mut ids = HashSet::new();
    videos.retain(|video| ids.insert(video.id.clone()));

    Ok(Feed {
        title: title
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| base.host_str().unwrap_or(base.as_str()).to_owned()),
        videos,
    })
}

fn video(entry: Entry, base: &Url) -> Option<FeedVideo> {
    let media = entry.media.iter().flat_map(|media| {
        media.content.iter().filter_map(|content| {
            let url = content.url.clone()?;
            let is_hls = video_kind(&url, content_type(content).as_deref())?;
            Some((content.height.unwrap_or(0), url, is_hls, content.duration))
        })
    });
    // Atom has links instead of enclosures.
    let links = entry.links.iter().filter_map(|link| {
        let url = base.join(&link.href).ok()?;
        let is_enclosure = link.rel.as_deref() == Some("enclosure");
        let is_hls = video_kind(&url, link.media_type.as_deref()).filter(|_| is_enclosure)?;
        Some((0, url, is_hls, None))
    });
    // The first of several videos with the same height is the preferred one.
    let (_, url, is_hls, duration) = media
        .chain(links)
        .reduce(|best, other| if other.0 > best.0 { other } else { best })?;
    // Podcasts state the duration separately from the file. feed-rs only keeps
    // it next to an iTunes title or summary.
    let duration = duration.or_else(|| entry.media.iter().find_map(|media| media.duration));

    let thumbnail_url = entry
        .media
        .iter()
        .flat_map(|media| &media.thumbnails)
        .filter_map(|thumbnail| base.join(&thumbnail.image.uri).ok())
        .find(is_web)
        .map(String::from);

    let description = entry
        .summary
        .map(|summary| summary.content)
        .or_else(|| entry.content.and_then(|content| content.body))
        .or_else(|| {
            let mut media = entry.media.into_iter();
            media.find_map(|media| Some(media.description?.content))
        })
        .map(|html| plain_text(&html))
        .unwrap_or_default();
    let title = entry.title.map(|title| decode(&title.content));

    Some(FeedVideo {
        id: entry.id,
        title: title
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "Untitled".to_owned()),
        date: entry
            .published
            .or(entry.updated)
            .and_then(|date| DateTime::from_timestamp(date.timestamp().as_second(), 0)),
        duration_seconds: duration.map_or(0, |duration| duration.as_secs()),
        description,
        thumbnail_url,
        url: url.into(),
        is_hls,
    })
}

fn content_type(content: &MediaContent) -> Option<String> {
    Some(content.content_type.as_ref()?.to_string())
}

/// Returns whether a video is an HLS playlist, or `None` if it is no video.
fn video_kind(url: &Url, content_type: Option<&str>) -> Option<bool> {
    if !is_web(url) {
        return None;
    }

    let extension = url
        .path()
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .filter(|extension| VIDEO_EXTENSIONS.contains(&extension.as_str()));
    let content_type = content_type
        .and_then(|content_type| content_type.split(';').next())
        .map(|content_type| content_type.trim().to_ascii_lowercase());
    let is_video = match content_type.as_deref() {
        Some("application/vnd.apple.mpegurl" | "application/x-mpegurl") => return Some(true),
        None | Some("" | "application/octet-stream" | "binary/octet-stream") => extension.is_some(),
        Some(content_type) => content_type.starts_with("video/"),
    };
    is_video.then(|| extension.as_deref() == Some("m3u8"))
}

/// Feeds come from anywhere, so they must not open local files.
fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.has_host()
}

fn decode(text: &str) -> String {
    html_escape::decode_html_entities(text).trim().to_owned()
}

/// Descriptions are HTML or plain text, and feeds do not reliably say which.
fn plain_text(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];

        let name = rest[1..].trim_start_matches('/');
        let is_tag = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '!');
        let Some(end) = rest.find('>').filter(|_| is_tag) else {
            text.push('<');
            rest = &rest[1..];
            continue;
        };
        let name: String = name
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "br" | "p" | "div" | "li" | "ul" | "ol" | "tr" | "h1" | "h2" | "h3" | "h4"
        ) {
            text.push('\n');
        }
        rest = &rest[end + 1..];
    }
    text.push_str(rest);

    // At most one empty line in a row.
    let mut lines: Vec<&str> = Vec::new();
    let decoded = decode(&text);
    for line in decoded.lines().map(str::trim) {
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: &str) -> Feed {
        let base = Url::parse("https://example.com/feeds/all.xml").unwrap();
        parse_feed(body.as_bytes(), &base).unwrap()
    }

    #[test]
    fn reads_the_videos_of_a_podcast() {
        let feed = parse(
            r#"<?xml version="1.0"?>
            <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>
              <title>Talks &amp;amp; more</title>
              <item><title>Older</title><guid>1</guid>
                <pubDate>Fri, 01 Jan 2027 10:00:00 +0100</pubDate>
                <description>&lt;p&gt;First&lt;/p&gt;&lt;p&gt;Tom &amp;amp; 1 &lt; 2&lt;/p&gt;</description>
                <itunes:summary>First</itunes:summary>
                <itunes:duration>01:02:03</itunes:duration>
                <itunes:image href="https://example.com/1.jpg"/>
                <enclosure url="https://example.com/1.mp4" length="1" type="video/mp4"/></item>
              <item><title>Newer</title><guid>2</guid>
                <pubDate>Sat, 02 Jan 2027 10:00:00 +0100</pubDate>
                <enclosure url="https://example.com/2?file" length="1" type="video/webm"/></item>
              <item><title>Audio</title><guid>3</guid>
                <enclosure url="https://example.com/3.mp3" length="1" type="audio/mpeg"/></item>
              <item><title>Local file</title><guid>4</guid>
                <enclosure url="file:///etc/4.mp4" length="1" type="video/mp4"/></item>
              <item><title>Repeated</title><guid>1</guid>
                <enclosure url="https://example.com/5.mp4" length="1" type="video/mp4"/></item>
              <item><title>Article</title><guid>5</guid></item>
            </channel></rss>"#,
        );

        assert_eq!(feed.title, "Talks & more");
        let titles: Vec<_> = feed.videos.iter().map(|v| v.title.as_str()).collect();
        assert_eq!(titles, ["Newer", "Older"]);
        assert_eq!(feed.videos[0].url, "https://example.com/2?file");

        let older = &feed.videos[1];
        assert_eq!(older.id, "1");
        assert_eq!(older.duration_seconds, 3_723);
        assert_eq!(
            older.thumbnail_url.as_deref(),
            Some("https://example.com/1.jpg")
        );
        assert_eq!(older.description, "First\n\nTom & 1 < 2");
        assert_eq!(
            older.date.unwrap().to_rfc3339(),
            "2027-01-01T09:00:00+00:00"
        );
    }

    #[test]
    fn chooses_the_best_quality_of_media_rss() {
        let feed = parse(
            r#"<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel>
              <title>Media</title>
              <item><title>Video</title><guid>1</guid><media:group>
                <media:content url="https://example.com/360.mp4" type="video/mp4" height="360"/>
                <media:content url="https://example.com/1080.mp4" type="video/mp4" height="1080"/>
                <media:content url="https://example.com/720.mp4" type="video/mp4" height="720"/>
              </media:group></item>
              <item><title>Live</title><guid>2</guid>
                <media:content url="https://example.com/live.m3u8" type="application/x-mpegURL"/></item>
            </channel></rss>"#,
        );

        let videos: Vec<_> = feed.videos.iter().map(|v| (&*v.url, v.is_hls)).collect();
        assert_eq!(
            videos,
            [
                ("https://example.com/1080.mp4", false),
                ("https://example.com/live.m3u8", true)
            ]
        );
    }

    #[test]
    fn reads_atom_enclosures() {
        let feed = parse(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Atom</title><id>f</id>
              <updated>2027-01-01T00:00:00Z</updated>
              <entry><title>Video</title><id>e</id><updated>2027-01-01T00:00:00Z</updated>
                <link href="https://example.com/page.mp4"/>
                <link rel="enclosure" type="video/mp4" href="/files/v.mp4"/></entry>
            </feed>"#,
        );

        assert_eq!(feed.videos.len(), 1);
        assert_eq!(feed.videos[0].url, "https://example.com/files/v.mp4");
    }

    #[test]
    fn rejects_other_documents() {
        let base = Url::parse("https://example.com").unwrap();
        assert!(parse_feed(b"<html><body>Hello</body></html>", &base).is_err());
        assert!(parse_feed(b"", &base).is_err());
    }

    #[test]
    fn completes_addresses() {
        let address = |input| feed_address(input).ok();
        assert_eq!(
            address(" example.com/feed.xml ").as_deref(),
            Some("https://example.com/feed.xml")
        );
        assert_eq!(
            address("http://example.com/a").as_deref(),
            Some("http://example.com/a")
        );
        assert_eq!(address(""), None);
        assert_eq!(address("file:///etc/passwd"), None);
    }
}
