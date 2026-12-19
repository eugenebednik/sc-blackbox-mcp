// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Finding the passphrase in the game's own profile.
//!
//! Every game folder here is made up, in a temporary directory, and the finder is handed
//! the places to look. No test reads a real game folder or the real list of running
//! programs, and none asks the key store for anything.

mod common;

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use common::{
    counted, passphrase_row, profile_xml, scratch_settings, write_passphrase_into,
    write_profile_into, MadeUpGame, MemoryStore,
};
use sc_blackbox_mcp::{
    game_profile::{find, look_up, Found, Miss, Places, ProfileLookup, Via},
    redact::Redactor,
    secrets::{game_passphrase, PassphraseProblem, PassphraseSource, Secret},
    settings::Settings,
};

/// Made-up passphrases in the shape the game makes them. They are no real ones.
const PASSPHRASE: &str = "copper-atlas-2260-saffron";
const OTHER_PASSPHRASE: &str = "willow-anchor-7731-cobalt-north";

fn named(folder: &Path) -> Places {
    Places {
        searched: false,
        running_game: None,
        usual_folders: Vec::new(),
        named_folder: Some(folder.to_path_buf()),
    }
}

fn found_in(places: &Places) -> Found {
    find(places, &Redactor::new()).unwrap_or_else(|miss| panic!("not found: {miss:?}"))
}

fn missed_in(places: &Places) -> Miss {
    match find(places, &Redactor::new()) {
        Ok(found) => panic!("found, but a miss was expected: {found:?}"),
        Err(miss) => miss,
    }
}

/// Sets the time a file was last changed.
fn set_changed(file: &Path, when: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(file)
        .expect("the made-up profile opens")
        .set_modified(when)
        .expect("the time is set");
}

#[test]
fn the_running_games_program_leads_to_its_profile() {
    let game = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    let redactor = Redactor::new();

    let found = find(&game.running(), &redactor).expect("found");

    assert!(*found.passphrase() == common::parsed(PASSPHRASE));
    assert_eq!(found.channel, "LIVE");
    assert_eq!(found.folder, game.folder);
    assert_eq!(found.file, game.profile());
    assert_eq!(found.via, Via::RunningGame);
    assert_eq!(found.describe(), "the game's own profile (LIVE)");
    // What was read is known to the redactor at once.
    assert_eq!(
        redactor.scrub(&format!("before {PASSPHRASE} after")),
        "before [passphrase removed] after"
    );
}

#[test]
fn a_usual_folder_and_a_named_folder_lead_to_the_profile_too() {
    let game = MadeUpGame::with_passphrase("PTU", PASSPHRASE);

    let found = found_in(&game.installed());
    assert_eq!(
        (found.channel.as_str(), found.via),
        ("PTU", Via::UsualFolder)
    );
    assert_eq!(found.folder, game.folder);

    let found = found_in(&named(&game.folder));
    assert_eq!(
        (found.channel.as_str(), found.via),
        ("PTU", Via::NamedFolder)
    );

    // A usual folder that does not exist is skipped, and the named one is looked into.
    let places = Places {
        searched: true,
        running_game: None,
        usual_folders: vec![game.root().join("not").join("here")],
        named_folder: Some(game.folder.clone()),
    };
    assert_eq!(found_in(&places).via, Via::NamedFolder);
}

#[test]
fn the_folder_above_the_game_and_a_folder_inside_it_may_be_named() {
    let game = MadeUpGame::with_passphrase("PTU", OTHER_PASSPHRASE);
    let install = game.folder.parent().expect("the install folder");

    // The folder above holds one channel.
    assert_eq!(found_in(&named(install)).channel, "PTU");

    // With several channels LIVE comes first, as it does among the usual folders.
    let live = install.join("LIVE");
    write_passphrase_into(&live, "0", PASSPHRASE);
    let found = found_in(&named(install));
    assert_eq!(found.channel, "LIVE");
    assert!(*found.passphrase() == common::parsed(PASSPHRASE));

    // A folder inside the game folder leads to the game folder above it.
    for inside in [
        game.folder.join("Bin64"),
        game.folder.join("USER").join("Client").join("0"),
    ] {
        let found = found_in(&named(&inside));
        assert_eq!(found.folder, game.folder, "{}", inside.display());
        assert_eq!(found.channel, "PTU");
    }
}

#[test]
fn folder_and_file_names_are_matched_without_regard_to_case() {
    let game = MadeUpGame::new("LIVE");
    let profile = game
        .folder
        .join("user")
        .join("client")
        .join("0")
        .join("profiles")
        .join("Default");
    std::fs::create_dir_all(&profile).expect("the folders");
    std::fs::write(
        profile.join("Attributes.XML"),
        profile_xml(&passphrase_row(PASSPHRASE)),
    )
    .expect("the profile");

    let found = found_in(&game.running());
    assert!(*found.passphrase() == common::parsed(PASSPHRASE));
}

#[test]
fn of_several_clients_the_profile_changed_last_comes_first() {
    let game = MadeUpGame::new("LIVE");
    write_passphrase_into(&game.folder, "0", OTHER_PASSPHRASE);
    write_passphrase_into(&game.folder, "1", PASSPHRASE);
    let profile_of = |client: &str| -> PathBuf {
        game.folder
            .join("USER")
            .join("Client")
            .join(client)
            .join("Profiles")
            .join("default")
            .join("attributes.xml")
    };
    let now = SystemTime::now();

    set_changed(&profile_of("0"), now - Duration::from_secs(3600));
    set_changed(&profile_of("1"), now);
    assert!(*found_in(&game.running()).passphrase() == common::parsed(PASSPHRASE));

    set_changed(&profile_of("0"), now);
    set_changed(&profile_of("1"), now - Duration::from_secs(3600));
    assert!(*found_in(&game.running()).passphrase() == common::parsed(OTHER_PASSPHRASE));

    // A client whose profile holds no passphrase does not hide the one that has one.
    write_profile_into(&game.folder, "2", &profile_xml(""));
    set_changed(&profile_of("2"), now + Duration::from_secs(60));
    assert!(*found_in(&game.running()).passphrase() == common::parsed(OTHER_PASSPHRASE));
}

#[test]
fn when_a_game_runs_only_its_own_profile_counts() {
    // The game that runs answers on the port. Another install's passphrase would be a
    // wrong try, so it is not taken.
    let running = MadeUpGame::new("PTU");
    running.write_profile(&profile_xml("<Attr name=\"Other\" value=\"1\"/>"));
    let closed = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    let places = Places {
        searched: true,
        running_game: Some(running.program()),
        usual_folders: vec![closed.folder.clone()],
        named_folder: Some(closed.folder.clone()),
    };

    let miss = missed_in(&places);
    assert_eq!(miss.kind(), "no_passphrase_yet");
    assert!(miss.what().contains("(PTU)"), "{}", miss.what());
}

#[test]
fn escaped_characters_in_the_file_are_read_as_the_game_wrote_them() {
    let with_marks = "a&b<c>\"d\" 'e'";
    let game = MadeUpGame::with_passphrase("LIVE", with_marks);

    let found = found_in(&game.running());
    assert!(*found.passphrase() == common::parsed(with_marks));
    let on_disk = std::fs::read_to_string(game.profile()).expect("the profile");
    assert!(
        on_disk.contains("a&amp;b&lt;c&gt;&quot;d&quot;"),
        "{on_disk}"
    );
}

#[test]
fn no_game_found_says_so_and_says_what_to_do() {
    // Searched, as on Windows: nothing runs and no usual folder exists.
    let scratch = tempfile::tempdir().expect("a temporary folder");
    let places = Places {
        searched: true,
        running_game: None,
        usual_folders: vec![scratch.path().join("LIVE"), scratch.path().join("PTU")],
        named_folder: None,
    };
    let miss = missed_in(&places);
    assert_eq!(miss.kind(), "no_game_found");
    assert!(miss.what().contains("No game was found on this computer"));
    assert!(miss.what().contains("is not running"));
    assert!(miss.fix().contains("Start the game"));
    assert!(miss
        .fix()
        .contains("sc-blackbox-mcp setup --game-folder <folder>"));

    // Searched, and the folder that was named is not there either: it is named.
    let gone = scratch.path().join("StarCitizen").join("LIVE");
    let miss = missed_in(&Places {
        named_folder: Some(gone.clone()),
        ..places
    });
    assert_eq!(miss.kind(), "no_game_found");
    assert!(miss.what().contains(&gone.display().to_string()));

    // Not searched, as on other systems: the folder has to be named.
    let miss = missed_in(&Places::nowhere());
    assert_eq!(miss.kind(), "no_game_found");
    assert!(
        miss.what().contains("here it has to be named"),
        "{}",
        miss.what()
    );
    assert!(miss.fix().contains("--game-folder"));
    assert!(miss.fix().contains("Bin64 and USER"));

    let miss = missed_in(&named(&gone));
    assert_eq!(miss.kind(), "no_game_found");
    assert_eq!(
        miss.what(),
        format!("The game folder {} is not there.", gone.display())
    );
}

#[test]
fn no_profile_found_says_so_and_says_what_to_do() {
    // The game's folder is there, but the game never wrote a profile into it.
    let game = MadeUpGame::new("LIVE");

    let miss = missed_in(&game.running());
    assert_eq!(miss.kind(), "no_profile_found");
    assert!(
        miss.what().contains("has no profile there yet"),
        "{}",
        miss.what()
    );
    assert!(miss.what().contains(&game.folder.display().to_string()));
    assert!(miss.fix().contains("Start the game"));
    assert!(miss.fix().contains("set Game Telemetry to Yes"));
    assert!(miss.fix().contains("sc-blackbox-mcp setup"));

    // A named folder that holds no game: the folder is named, and so is what to name.
    let miss = missed_in(&named(&game.folder));
    assert_eq!(miss.kind(), "no_profile_found");
    assert!(miss.what().starts_with("No profile of the game is in"));
    assert!(miss.fix().contains("--game-folder"));

    // The folders of a client are there, the file is not.
    std::fs::create_dir_all(
        game.folder
            .join("USER")
            .join("Client")
            .join("0")
            .join("Profiles")
            .join("default"),
    )
    .expect("the folders");
    assert_eq!(missed_in(&game.running()).kind(), "no_profile_found");
}

#[cfg(unix)]
#[test]
fn a_profile_that_may_not_be_read_says_so() {
    use std::os::unix::fs::PermissionsExt;

    let game = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    std::fs::set_permissions(game.profile(), std::fs::Permissions::from_mode(0o000))
        .expect("the rights are taken away");
    if std::fs::read(game.profile()).is_ok() {
        // This user may read everything; there is nothing to test.
        return;
    }

    let miss = missed_in(&game.running());
    assert_eq!(miss.kind(), "no_profile_found");
    assert!(miss.what().contains("could not be read"), "{}", miss.what());
    assert!(miss.what().contains("attributes.xml"));
    assert!(miss.fix().contains("may read that file"));
}

#[test]
fn no_passphrase_yet_says_so_and_says_what_to_do() {
    let game = MadeUpGame::new("LIVE");
    for xml in [
        // No such row.
        profile_xml("<Attr name=\"AutoZoomOnSelectedTarget\" value=\"1\"/>"),
        // The row is there and empty.
        profile_xml(&passphrase_row("")),
        profile_xml(&passphrase_row("   ")),
        // An empty file, and text that is not XML.
        String::new(),
        "this is not the game's file".to_owned(),
    ] {
        game.write_profile(&xml);
        let miss = missed_in(&game.running());
        assert_eq!(miss.kind(), "no_passphrase_yet", "{xml}");
        assert_eq!(
            miss.what(),
            "The game's profile (LIVE) holds no telemetry passphrase yet."
        );
        assert!(miss.fix().contains("set Game Telemetry to Yes"));
        assert!(miss
            .fix()
            .contains("Options > Comms, FOIP, VR & Head Tracking"));
        assert!(miss.fix().contains("sc-blackbox-mcp setup"));
    }

    // A row of blanks is no passphrase, and no secret either: the redactor that saw it
    // leaves blanks alone.
    game.write_profile(&profile_xml(&passphrase_row("   ")));
    let redactor = Redactor::new();
    assert!(find(&game.running(), &redactor).is_err());
    assert_eq!(redactor.scrub("a b   c"), "a b   c");
}

#[test]
fn a_passphrase_that_is_not_valid_says_so_and_never_shows_it() {
    let game = MadeUpGame::new("EPTU");
    let too_long = format!("too-long-{}", "q".repeat(140));
    let not_ascii = "caf\u{e9}-orbit-0042-lumen";
    for (text, rule) in [(too_long.as_str(), "128"), (not_ascii, "printable ASCII")] {
        game.write_passphrase(text);
        let redactor = Redactor::new();
        let miss = match find(&game.running(), &redactor) {
            Ok(found) => panic!("found: {found:?}"),
            Err(miss) => miss,
        };

        assert_eq!(miss.kind(), "passphrase_not_valid");
        assert!(miss.what().contains("(EPTU)"));
        assert!(miss.what().contains("cannot be sent"));
        assert!(miss.what().contains(rule), "{}", miss.what());
        assert!(miss.fix().contains("Regenerate"));
        assert!(miss.fix().contains("sc-blackbox-mcp setup"));
        // The text that was read is in no message and in no Debug form, and the redactor
        // knows it although it cannot be used.
        for shown in [miss.what(), miss.fix(), format!("{miss:?}")] {
            assert!(!shown.contains(text), "{shown}");
        }
        assert!(!redactor.scrub(&format!("x {text} y")).contains(text));
    }
}

#[test]
fn the_four_misses_stay_apart() {
    let no_profile = MadeUpGame::new("LIVE");
    let no_passphrase = MadeUpGame::new("LIVE");
    no_passphrase.write_profile(&profile_xml(""));
    let invalid = MadeUpGame::with_passphrase("LIVE", &"z".repeat(129));
    let misses = [
        missed_in(&Places {
            searched: true,
            ..Places::nowhere()
        }),
        missed_in(&no_profile.running()),
        missed_in(&no_passphrase.running()),
        missed_in(&invalid.running()),
    ];

    let kinds: Vec<&str> = misses.iter().map(Miss::kind).collect();
    assert_eq!(
        kinds,
        [
            "no_game_found",
            "no_profile_found",
            "no_passphrase_yet",
            "passphrase_not_valid"
        ]
    );
    // Each has a sentence of its own for what happened and for what to do, and each
    // names the command that looks again.
    for (index, miss) in misses.iter().enumerate() {
        assert!(miss.fix().contains("sc-blackbox-mcp setup"), "{miss:?}");
        for other in &misses[index + 1..] {
            assert_ne!(miss.what(), other.what());
            assert_ne!(miss.fix(), other.fix());
        }
    }
}

#[test]
fn a_usable_passphrase_wins_over_a_profile_without_one() {
    // LIVE has no passphrase yet, PTU has one: the one that can be used is taken.
    let live = MadeUpGame::new("LIVE");
    live.write_profile(&profile_xml(""));
    let ptu = MadeUpGame::with_passphrase("PTU", PASSPHRASE);
    let places = Places {
        searched: true,
        running_game: None,
        usual_folders: vec![live.folder.clone(), ptu.folder.clone()],
        named_folder: None,
    };

    assert_eq!(found_in(&places).channel, "PTU");
}

#[test]
fn the_passphrase_is_in_no_debug_form() {
    let game = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    let found = found_in(&game.running());

    let shown = format!("{found:?}");
    assert!(shown.contains("LIVE"), "{shown}");
    assert!(!shown.contains(PASSPHRASE), "{shown}");
    let lookup = ProfileLookup::Found(found.clone());
    assert!(!format!("{lookup:?}").contains(PASSPHRASE));
    assert!(!format!("{:?}", found.passphrase()).contains(PASSPHRASE));
    assert!(!found.describe().contains(PASSPHRASE));
}

#[test]
fn nothing_of_the_game_is_written_to() {
    let game = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    write_profile_into(&game.folder, "1", &profile_xml(""));
    write_passphrase_into(&game.folder, "2", &"y".repeat(200));
    let before = game.snapshot();
    assert!(before.len() > 15, "the made-up game has files and folders");

    let install = game.folder.parent().expect("the install folder");
    for places in [
        game.running(),
        game.installed(),
        named(&game.folder),
        named(install),
        named(&game.folder.join("Bin64")),
        named(&game.root().join("not-here")),
    ] {
        let _ = find(&places, &Redactor::new());
    }

    // Every file and folder is as it was: same bytes, same time of the last change, and
    // nothing was added or removed.
    assert!(game.snapshot() == before);
}

#[test]
fn the_profile_is_looked_for_only_after_the_person_chose_it() {
    let game = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    let (places, looks) = counted(game.running_places());
    let (_scratch, settings) = scratch_settings();
    let redactor = Redactor::new();
    let count = || looks.load(std::sync::atomic::Ordering::SeqCst);

    // No settings file: nothing was chosen, and nothing of the game is looked at.
    assert!(matches!(
        look_up(&settings, &places, &redactor, true),
        ProfileLookup::NotChosen
    ));
    assert_eq!(count(), 0);

    // The person said yes in setup.
    settings
        .save(&Settings {
            passphrase_from_game: true,
            game_folder: Some(game.folder.clone()),
            ..Settings::default()
        })
        .expect("the choice is saved");
    match look_up(&settings, &places, &redactor, true) {
        ProfileLookup::Found(found) => assert_eq!(found.channel, "LIVE"),
        other => panic!("found was expected: {other:?}"),
    }
    assert_eq!(count(), 1);

    // Settings that cannot be read: the choice is not known, and nothing is looked at.
    std::fs::write(settings.path().expect("a place"), "not JSON").expect("a broken file");
    match look_up(&settings, &places, &redactor, true) {
        ProfileLookup::Unknown(error) => {
            assert!(
                error.0.contains("sc-blackbox-mcp setup --forget"),
                "{error}"
            )
        }
        other => panic!("unknown was expected: {other:?}"),
    }
    assert_eq!(count(), 1);
}

#[test]
fn the_sources_are_asked_in_order_and_none_shows_the_passphrase() {
    let game = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    let found = found_in(&game.running());
    let redactor = Redactor::new();
    let reads = |store: &MemoryStore| store.reads.load(std::sync::atomic::Ordering::SeqCst);

    // The environment variable first: the profile is not looked for, the key store not
    // read.
    let store = MemoryStore::holding(OTHER_PASSPHRASE);
    let variable = Secret::new("variable-made-up-0001");
    let resolved = game_passphrase(
        Some(&variable),
        || panic!("the profile is not looked for"),
        &store,
        &redactor,
    )
    .expect("resolved");
    assert_eq!(resolved.source, PassphraseSource::Environment);
    assert_eq!(reads(&store), 0);

    // Then the game's profile: the key store is not read.
    let resolved = game_passphrase(
        None,
        || ProfileLookup::Found(found.clone()),
        &store,
        &redactor,
    )
    .expect("resolved");
    assert_eq!(
        resolved.source,
        PassphraseSource::GameProfile("LIVE".to_owned())
    );
    assert_eq!(resolved.source.describe(), "the game's own profile (LIVE)");
    assert!(resolved.passphrase == common::parsed(PASSPHRASE));
    assert_eq!(reads(&store), 0);
    assert!(!format!("{resolved:?}").contains(PASSPHRASE));

    // Then the key store: when the profile was not chosen, and as the fall-back when it
    // was chosen and gave nothing.
    let resolved =
        game_passphrase(None, || ProfileLookup::NotChosen, &store, &redactor).expect("resolved");
    assert_eq!(resolved.source, PassphraseSource::KeyStore);
    assert!(resolved.profile_miss.is_none());
    let miss = missed_in(&Places::nowhere());
    let resolved = game_passphrase(
        None,
        || ProfileLookup::Missed(miss.clone()),
        &store,
        &redactor,
    )
    .expect("resolved");
    assert_eq!(resolved.source, PassphraseSource::KeyStore);
    assert_eq!(resolved.profile_miss, Some(miss.clone()));
    assert!(!format!("{resolved:?}").contains(OTHER_PASSPHRASE));

    // Nothing anywhere: the problem is the profile's miss when the profile was chosen.
    let empty = MemoryStore::default();
    assert_eq!(
        game_passphrase(
            None,
            || ProfileLookup::Missed(miss.clone()),
            &empty,
            &redactor
        )
        .err(),
        Some(PassphraseProblem::Profile(miss))
    );
    assert_eq!(
        game_passphrase(None, || ProfileLookup::NotChosen, &empty, &redactor).err(),
        Some(PassphraseProblem::NotStored)
    );
}

#[test]
fn for_a_game_on_another_device_only_a_named_folder_counts() {
    // A game runs on this computer, and the passphrase is wanted for a game on another
    // device: the profile here belongs to another game, so it is not taken.
    let here = MadeUpGame::with_passphrase("LIVE", PASSPHRASE);
    let shared = MadeUpGame::with_passphrase("LIVE", OTHER_PASSPHRASE);
    let (_scratch, settings) = scratch_settings();
    let redactor = Redactor::new();
    let places = here.running_places_with_named();
    let choose = |folder: Option<&Path>| {
        settings
            .save(&Settings {
                passphrase_from_game: true,
                game_folder: folder.map(Path::to_path_buf),
                ..Settings::default()
            })
            .expect("the choice is saved");
    };

    // No folder was named: nothing is found, and the miss says that it has to be named.
    choose(None);
    match look_up(&settings, &places, &redactor, false) {
        ProfileLookup::Missed(miss) => {
            assert_eq!(miss.kind(), "no_game_found");
            assert!(miss.what().contains("here it has to be named"));
        }
        other => panic!("a miss was expected: {other:?}"),
    }
    // The same places for a game on this computer give the running game's passphrase.
    match look_up(&settings, &places, &redactor, true) {
        ProfileLookup::Found(found) => {
            assert!(*found.passphrase() == common::parsed(PASSPHRASE))
        }
        other => panic!("found was expected: {other:?}"),
    }

    // The other device's game folder, shared with this computer, was named: it counts.
    choose(Some(&shared.folder));
    match look_up(&settings, &places, &redactor, false) {
        ProfileLookup::Found(found) => {
            assert!(*found.passphrase() == common::parsed(OTHER_PASSPHRASE));
            assert_eq!(found.via, Via::NamedFolder);
        }
        other => panic!("found was expected: {other:?}"),
    }
}
