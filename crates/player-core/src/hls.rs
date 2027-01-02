//! Chooses one quality of an HLS stream.

use reqwest::blocking::Client;

/// Returns the playlist of the best quality in the HLS playlist `url`.
pub fn fetch_best_playlist(url: &str) -> Result<String, reqwest::Error> {
    let response = Client::new().get(url).send()?.error_for_status()?;
    let base = response.url().clone();

    Ok(best_variant(&response.text()?)
        .and_then(|uri| base.join(uri).ok())
        .map_or_else(|| url.to_owned(), String::from))
}

/// Finds the URI with the highest bandwidth in an HLS playlist.
fn best_variant(playlist: &str) -> Option<&str> {
    let mut best = None;
    let mut bandwidth = None;
    for line in playlist.lines().map(str::trim) {
        if let Some(attributes) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            bandwidth = attributes
                .split(',')
                .find_map(|attribute| attribute.trim().strip_prefix("BANDWIDTH="))
                .and_then(|value| value.parse::<u64>().ok());
        } else if !line.is_empty()
            && !line.starts_with('#')
            && let Some(bandwidth) = bandwidth.take()
            && best.is_none_or(|(highest, _)| bandwidth > highest)
        {
            best = Some((bandwidth, line));
        }
    }
    best.map(|(_, uri)| uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_best_quality() {
        let playlist = "#EXTM3U\n\
            #EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=9000000,BANDWIDTH=1000000,CODECS=\"avc1,mp4a\"\n\
            https://example.com/360p\n\
            #EXT-X-STREAM-INF:BANDWIDTH=2600000,RESOLUTION=1280x720\n\
            720p/playlist.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=500000\n\
            https://example.com/160p\n";
        assert_eq!(best_variant(playlist), Some("720p/playlist.m3u8"));

        // A playlist with a single quality lists its segments directly.
        assert_eq!(best_variant("#EXTM3U\n#EXTINF:10,\n0.ts\n"), None);
    }
}
