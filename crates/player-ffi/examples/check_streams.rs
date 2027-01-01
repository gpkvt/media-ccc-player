//! Lists gronkh.tv streams from the live service, as the Android app does.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let query = std::env::args().nth(1).unwrap_or_default();
    for page in 1..=2 {
        let result = player_ffi::fetch_streams(&query, page)?;
        println!(
            "page {page} · {} streams · more: {}",
            result.streams.len(),
            result.has_more
        );
        for stream in result.streams.iter().take(3) {
            println!(
                "{:?} · {:?} · {} min · {} chapters · {}",
                stream.episode,
                stream.date,
                stream.duration_ms / 60_000,
                stream.chapters.len(),
                stream.title
            );
        }
    }
    Ok(())
}
