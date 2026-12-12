//! The element library as the program starts it (George 2026-12-06:
//! nothing may hang): in a process of its own, so that nothing was read
//! before. One thread writes the built-in items into the library folder
//! while another asks for every kind of item at once; neither may wait
//! on the other for good, the writer must not read the library while it
//! writes, and what is read is the built-in items.

use creabim_services::extlib;
use std::sync::mpsc;
use std::time::Duration;

/// Every kind of item the program reads from the library: how many.
fn everything() -> Vec<(&'static str, usize)> {
    use creabim_core::catalogue;
    use creabim_services::{
        circpump, extractfans, herzvalves, pipe_types, pipeinsul, recuperation,
    };
    let rec = recuperation::catalogue();
    let mut v = vec![
        ("pipe types", pipe_types::all().len()),
        ("objects", catalogue::all_starters().len()),
        ("radiators", catalogue::radiators::ranges().len()),
        ("towel radiators", catalogue::towels::ranges().len()),
        ("manifolds", catalogue::ufhmanifold::ranges().len()),
        ("systems", creabim_core::mep::systems().len()),
        ("valves", herzvalves::all().len()),
        ("pumps", circpump::all().len()),
        ("fans", extractfans::fans().len()),
        ("extract valves", extractfans::valves().len()),
        ("outlets", extractfans::outlets().len()),
        ("insulations", pipeinsul::products().len()),
        ("heat recovery units", rec.units.len()),
        ("room units", rec.room_units.len()),
        ("heat recovery parts", rec.items.len()),
    ];
    v.extend(
        extlib::device_counts()
            .into_iter()
            .map(|(cat, _, _, all)| (cat, all)),
    );
    v
}

/// The same counts of the built-in items alone.
fn built_in() -> Vec<(&'static str, usize)> {
    use creabim_core::catalogue;
    use creabim_services::{
        circpump, extractfans, herzvalves, pipe_types, pipeinsul, recuperation,
    };
    let rec = recuperation::built_in_catalogue();
    let mut v = vec![
        ("pipe types", pipe_types::built_in().len()),
        ("objects", catalogue::built_in_starters().len()),
        ("radiators", catalogue::radiators::built_in_ranges().len()),
        (
            "towel radiators",
            catalogue::towels::built_in_ranges().len(),
        ),
        ("manifolds", catalogue::ufhmanifold::built_in_ranges().len()),
        ("systems", creabim_core::mep::SYSTEMS.len()),
        ("valves", herzvalves::HERZ_VALVES.len()),
        ("pumps", circpump::PUMPS.len()),
        ("fans", extractfans::FANS.len()),
        ("extract valves", extractfans::VALVES.len()),
        ("outlets", extractfans::OUTLETS.len()),
        ("insulations", pipeinsul::built_in().len()),
        ("heat recovery units", rec.units.len()),
        ("room units", rec.room_units.len()),
        ("heat recovery parts", rec.items.len()),
    ];
    v.extend(
        extlib::device_counts()
            .into_iter()
            .map(|(cat, _, built, _)| (cat, built)),
    );
    v
}

#[test]
fn the_library_is_prepared_and_read_at_once_without_hanging() {
    let dir = std::env::temp_dir().join(format!("creabim-library-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // as the program starts: the folders and the catalogue's providers
    assert!(extlib::set_dirs(vec![dir.clone()]));
    creabim_core::catalogue::set_library(extlib::library_objects);
    creabim_core::catalogue::radiators::set_library(extlib::library_radiators);
    creabim_core::catalogue::towels::set_library(extlib::library_towels);
    creabim_core::catalogue::ufhmanifold::set_library(extlib::library_manifolds);
    creabim_core::skbase::set_library(extlib::library_base);
    creabim_services::libtables::set_providers();
    creabim_core::mep::set_library(extlib::library_systems);
    let preparing = extlib::Preparing::start();
    let (tx, rx) = mpsc::channel();
    let own = dir.clone();
    let writer = tx.clone();
    std::thread::spawn(move || {
        extlib::preparing_here();
        let w = extlib::write_built_in(&own, "test-build");
        drop(preparing);
        let _ = writer.send(("written", format!("{w:?}"), vec![]));
    });
    // read everything at once, from two threads, while it is written
    for who in ["reader 1", "reader 2"] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((who, String::new(), everything()));
        });
    }
    let mut read = vec![];
    for _ in 0..3 {
        let (who, text, counts) = rx
            .recv_timeout(Duration::from_secs(120))
            .expect("the library hung as it started");
        if who == "written" {
            assert!(text.starts_with("Ok("), "{text}");
            assert!(text.contains("failed: 0"), "{text}");
        } else {
            read.push(counts);
        }
    }
    assert_eq!(
        extlib::touched_while_preparing(),
        0,
        "the library was read while being prepared"
    );
    // what was read is the built-in items, the same for both readers
    assert_eq!(read[0], read[1]);
    assert_eq!(read[0], built_in());
    let notes = extlib::notes();
    assert!(!notes.is_empty());
    let odd: Vec<_> = notes
        .iter()
        .filter(|n| n.outcome != extlib::Outcome::Same)
        .collect();
    assert!(odd.is_empty(), "{odd:?}");
    // every file the program wrote was read (as the same as built in)
    let written = std::fs::read_to_string(dir.join(extlib::WRITTEN)).unwrap();
    let files = written
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with('@'))
        .count();
    assert_eq!(notes.len(), files);
    // asked again: at once, nothing read again
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(everything());
    });
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(10))
            .expect("asked again, the library hung"),
        built_in()
    );
    assert_eq!(extlib::notes().len(), notes.len());
    let _ = std::fs::remove_dir_all(&dir);
}
