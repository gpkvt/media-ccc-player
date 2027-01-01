use player_core::{Fahrplan, MediaClient, ScheduleMediaCatalogue, VodStatus};

fn main() {
    let schedule = Fahrplan::fetch_default().expect("Failed to fetch Fahrplan");
    let media = MediaClient::new()
        .fetch_catalogue("40c3")
        .expect("Failed to fetch media catalogue");

    let combined = ScheduleMediaCatalogue::new(&schedule, &media);

    let mut available = 0;
    let mut no_recording = 0;
    let mut failed = 0;
    let mut not_in_catalogue = 0;
    let mut not_loaded = 0;

    for event in combined.events() {
        match event.vod_status {
            VodStatus::Available => available += 1,
            VodStatus::NoPlayableRecording => no_recording += 1,
            VodStatus::LoadFailed => failed += 1,
            VodStatus::NotInCatalogue => not_in_catalogue += 1,
            VodStatus::NotLoaded => not_loaded += 1,
        }
    }

    println!("Conference: {}", schedule.schedule.conference.title);
    println!("Schedule sessions: {}", schedule.schedule.events.len());
    println!("Media event summaries: {}", media.conference.events.len());
    println!("Loaded media details: {}", media.events.len());
    println!("Sessions with playable VOD: {available}");
    println!("Loaded details without playable media: {no_recording}");
    println!("Media detail failures: {failed}");
    println!("No matching media event: {not_in_catalogue}");
    println!("Matching details not loaded: {not_loaded}");
    println!("Total sessions retained: {}", combined.events().count());
}
