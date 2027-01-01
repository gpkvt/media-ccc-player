use player_core::MediaClient;

fn main() {
    let client = MediaClient::new();

    match client.fetch_catalogue("40c3") {
        Ok(catalogue) => {
            let summaries = catalogue.conference.events.len();
            let details = catalogue.events.len();
            let playable_events = catalogue
                .events
                .values()
                .filter(|event| event.has_playable_recordings())
                .count();
            let recordings: usize = catalogue
                .events
                .values()
                .map(|event| event.playable_recordings().count())
                .sum();

            println!(
                "Conference: {}",
                catalogue.conference.title.as_deref().unwrap_or("?")
            );
            println!("Event summaries: {summaries}");
            println!("Loaded details: {details}");
            println!("Events with playable recordings: {playable_events}");
            println!("Playable recording variants: {recordings}");
            println!("Detail failures: {}", catalogue.failures.len());

            for failure in &catalogue.failures {
                println!("FAILED {:?}: {}", failure.guid, failure.message);
            }
        }
        Err(error) => {
            eprintln!("Catalogue request failed: {error}");
            std::process::exit(1);
        }
    }
}
