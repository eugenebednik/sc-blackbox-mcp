// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The daily version check: when it asks, what it keeps, the switches that keep it from
//! asking, and how the agent and the person hear of a newer version. The site is a
//! stand-in: no test reaches the network.

mod common;

use std::{path::Path, sync::Arc, time::Duration};

use clap::Parser;
use common::{
    connect_to, no_network, scratch_settings, MemoryStore, NoNetwork, ScriptedConfirm,
    ScriptedTerminal, ScriptedWeb,
};
use sc_blackbox_mcp::{
    cli::{self, build_server, Cli, Command, OnOff, ServeArgs, Services},
    game_profile::no_places,
    settings::{Settings, SettingsFile},
    version::{
        DailyCheck, Notice, Outcome, Record, RecordFile, Switch, Version, LATEST_URL, ONCE_A_DAY,
    },
    web::{Fetch, FetchError},
    VERSION,
};
use serde_json::{json, Value};

/// A day in December 2026, in seconds since 1970.
const NOW: u64 = 1_797_638_400;

const NEWER: &str = r#"{"version":"9.0.0","url":"https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v9.0.0","published":"2026-12-20"}"#;

fn check(web: Arc<dyn Fetch>, settings: &SettingsFile, environment: Option<&str>) -> DailyCheck {
    DailyCheck {
        fetch: web,
        settings: settings.clone(),
        record: RecordFile::beside(settings),
        environment: environment.map(str::to_owned),
    }
}

fn services(settings: SettingsFile, environment: Option<&str>) -> Services {
    Services {
        secrets: Arc::new(MemoryStore::default()),
        confirm: Arc::new(ScriptedConfirm::default()),
        env_passphrase: None,
        game_address: cli::default_game_address(),
        game_address_named: false,
        settings,
        game_places: no_places(),
        game_folder: None,
        web: no_network(),
        version_check_env: environment.map(str::to_owned),
        program: Err("the tests replace no program".to_owned()),
        home: None,
    }
}

#[test]
fn the_check_asks_at_most_once_a_day_and_keeps_what_the_site_said() {
    let (_scratch, settings) = scratch_settings();
    let web = Arc::new(ScriptedWeb::default());
    web.answer(LATEST_URL, NEWER);
    let daily = check(web.clone(), &settings, None);
    assert_eq!(daily.switch(), Switch::On, "on as it comes");

    let Outcome::Answered(record) = daily.run(NOW) else {
        panic!("the first start asks")
    };
    assert_eq!(record.newest, Version::parse("9.0.0"));
    assert_eq!(record.last_try, Some(NOW));
    assert_eq!(record.last_answer, Some(NOW));
    assert_eq!(
        RecordFile::beside(&settings).load(),
        record,
        "it is kept beside the settings"
    );
    let kept = RecordFile::beside(&settings);
    let folder = settings.path().and_then(Path::parent).expect("a folder");
    assert_eq!(
        kept.path(),
        Some(folder.join("version-check.json").as_path())
    );

    // Every start within the day asks nothing.
    for later in [1, 3600, ONCE_A_DAY - 1] {
        assert!(
            matches!(daily.run(NOW + later), Outcome::NotDue(_)),
            "{later}"
        );
    }
    assert_eq!(web.asked(), [LATEST_URL], "one request in a day");

    // A day later it asks again.
    assert!(matches!(daily.run(NOW + ONCE_A_DAY), Outcome::Answered(_)));
    assert_eq!(web.asked().len(), 2);
}

#[test]
fn a_site_that_does_not_answer_is_one_try_a_day_too_and_nothing_is_said() {
    let (_scratch, settings) = scratch_settings();
    let web = Arc::new(NoNetwork::default());
    let daily = check(web.clone(), &settings, None);
    let Outcome::NoAnswer(record, why) = daily.run(NOW) else {
        panic!("no answer")
    };
    assert!(why.contains("never reach the network"), "{why}");
    assert_eq!(record.last_try, Some(NOW), "the try is noted");
    assert_eq!(record.newest, None, "nothing is known");
    assert!(
        matches!(daily.run(NOW + 60), Outcome::NotDue(_)),
        "and not asked again at once"
    );
    assert_eq!(web.asked.lock().expect("lock").len(), 1);

    // An answer that holds no version is no answer either.
    let (_scratch, settings) = scratch_settings();
    let odd = Arc::new(ScriptedWeb::default());
    odd.answer(LATEST_URL, "<html>Not here</html>");
    let Outcome::NoAnswer(_, why) = check(odd, &settings, None).run(NOW) else {
        panic!("no version")
    };
    assert_eq!(why, "the answer held no version");
}

#[test]
fn the_variable_and_the_setting_each_switch_the_check_off_and_then_nothing_is_asked() {
    let web = Arc::new(ScriptedWeb::default());
    web.answer(LATEST_URL, NEWER);

    let (_scratch, settings) = scratch_settings();
    assert_eq!(
        check(web.clone(), &settings, Some("off")).run(NOW),
        Outcome::Off(Switch::OffByEnvironment)
    );

    settings
        .save(&Settings {
            version_check_off: true,
            ..Settings::default()
        })
        .expect("saved");
    assert_eq!(
        check(web.clone(), &settings, None).run(NOW),
        Outcome::Off(Switch::OffBySetup)
    );
    assert_eq!(
        check(web.clone(), &settings, Some("on")).run(NOW),
        Outcome::Off(Switch::OffBySetup),
        "either switch is enough"
    );

    // When the person's choice cannot be read, the check does not ask either.
    let path = settings.path().expect("a path").to_path_buf();
    std::fs::write(&path, "not what setup wrote").expect("written");
    assert_eq!(
        check(web.clone(), &settings, None).run(NOW),
        Outcome::Off(Switch::SettingsUnreadable)
    );

    assert!(web.asked().is_empty(), "nothing was asked");
    assert!(!RecordFile::beside(&settings)
        .path()
        .expect("a path")
        .exists());
}

#[test]
fn without_a_place_to_note_the_try_nothing_is_asked() {
    let web = Arc::new(ScriptedWeb::default());
    web.answer(LATEST_URL, NEWER);
    let settings = SettingsFile::unavailable("there is no folder to keep the choice in: test");
    let Outcome::NoAnswer(_, why) = check(web.clone(), &settings, None).run(NOW) else {
        panic!("nothing is asked")
    };
    assert!(why.contains("could not be noted"), "{why}");
    assert!(
        web.asked().is_empty(),
        "without the note it would ask at every start"
    );
}

/// The text blocks of a tool call's answer.
async fn blocks(
    client: &mut common::Client<
        tokio::io::ReadHalf<tokio::io::DuplexStream>,
        tokio::io::WriteHalf<tokio::io::DuplexStream>,
    >,
    tool: &str,
) -> Vec<String> {
    let response = client
        .request("tools/call", json!({"name": tool, "arguments": {}}))
        .await;
    response["result"]["content"]
        .as_array()
        .expect("content")
        .iter()
        .map(|block| {
            assert_eq!(block["type"], "text");
            block["text"].as_str().expect("text").to_owned()
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_agent_hears_of_a_newer_version_once_in_a_session() {
    let (_scratch, settings) = scratch_settings();
    let web = Arc::new(ScriptedWeb::default());
    web.answer(LATEST_URL, NEWER);
    let (server, telemetry, _env) =
        build_server(&ServeArgs::default(), services(settings.clone(), None)).expect("it builds");
    let notice: Arc<Notice> = server.notice();

    // As `serve` does: the check runs in a thread of its own while the server answers.
    check(web.clone(), &settings, None).start(notice);
    let record = RecordFile::beside(&settings);
    let mut waited = 0;
    while record.load().last_answer.is_none() {
        assert!(waited < 100, "the check did not finish within 5 seconds");
        tokio::time::sleep(Duration::from_millis(50)).await;
        waited += 1;
    }

    let mut client = connect_to(server).await;
    let first = blocks(&mut client, "sdk_overview").await;
    assert_eq!(first.len(), 2, "the answer, and the line for the person");
    let overview: Value =
        serde_json::from_str(&first[0]).expect("the answer's own block is JSON as before");
    assert!(overview.is_object());
    assert_eq!(
        first[1],
        format!(
            "SC Blackbox 9.0.0 is out (you have {VERSION}). Ask the person whether to update; with their yes, run `sc-blackbox-mcp update`."
        )
    );
    for tool in ["sdk_overview", "telemetry_status", "no_such_tool"] {
        assert_eq!(
            blocks(&mut client, tool).await.len(),
            1,
            "{tool}: once is enough"
        );
    }
    assert_eq!(web.asked(), [LATEST_URL]);
    telemetry.state().shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_line_is_added_when_nothing_newer_is_known() {
    let (_scratch, settings) = scratch_settings();
    let web = Arc::new(ScriptedWeb::default());
    web.answer(LATEST_URL, format!(r#"{{"version":"{VERSION}"}}"#));
    let (server, telemetry, _env) =
        build_server(&ServeArgs::default(), services(settings.clone(), None)).expect("it builds");
    let daily = check(web, &settings, None);
    assert!(matches!(daily.run(NOW), Outcome::Answered(_)));
    daily.start(server.notice());
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut client = connect_to(server).await;
    assert_eq!(blocks(&mut client, "sdk_overview").await.len(), 1);
    telemetry.state().shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_says_what_the_last_check_found_and_asks_nothing() {
    let doctor_lines = |printed: &str| -> Vec<String> {
        printed
            .lines()
            .filter(|line| line.contains("Version") || line.contains("sc-blackbox-mcp update"))
            .filter(|line| !line.starts_with("sc-blackbox-mcp "))
            .map(str::to_owned)
            .collect()
    };

    // Never asked yet.
    let (_scratch, settings) = scratch_settings();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    cli::doctor(&mut terminal, &services(settings.clone(), None), false).await;
    assert_eq!(
        doctor_lines(&terminal.printed()),
        ["[info] Version check: on. Once a day at most, when your agent starts the server, it asks https://blackbox.development.sc/latest.json for the newest version. No answer yet."]
    );

    // A newer version is known.
    RecordFile::beside(&settings)
        .save(&Record {
            last_try: Some(NOW),
            last_answer: Some(NOW),
            newest: Version::parse("9.0.0"),
        })
        .expect("saved");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let services_now = services(settings.clone(), None);
    cli::doctor(&mut terminal, &services_now, false).await;
    assert_eq!(
        doctor_lines(&terminal.printed()),
        [
            format!("[info] Version: 9.0.0 is out, and you have {VERSION} (the daily check of 2026-12-19)."),
            "       Next: run `sc-blackbox-mcp update`.".to_owned(),
        ]
    );
    assert_eq!(
        cli::newer_version_line(&services_now),
        Some(format!(
            "SC Blackbox 9.0.0 is out (you have {VERSION}). To update, run: sc-blackbox-mcp update"
        ))
    );

    // This version is the newest.
    RecordFile::beside(&settings)
        .save(&Record {
            last_try: Some(NOW),
            last_answer: Some(NOW),
            newest: Version::parse(VERSION),
        })
        .expect("saved");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    cli::doctor(&mut terminal, &services(settings.clone(), None), false).await;
    assert_eq!(
        doctor_lines(&terminal.printed()),
        [format!(
            "[ok]   Version: {VERSION} is the newest (the daily check of 2026-12-19)."
        )]
    );
    assert_eq!(
        cli::newer_version_line(&services(settings.clone(), None)),
        None
    );

    // Off: nothing of the record is shown.
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let off = services(settings.clone(), Some("off"));
    cli::doctor(&mut terminal, &off, false).await;
    assert_eq!(
        doctor_lines(&terminal.printed()),
        ["[info] Version check: off, because the environment variable SC_BLACKBOX_VERSION_CHECK switches it off. No site is asked."]
    );
    assert_eq!(cli::newer_version_line(&off), None);
}

#[test]
fn setup_switches_the_check_off_and_on_and_keeps_the_other_choices() {
    let (_scratch, settings) = scratch_settings();
    settings
        .save(&Settings {
            passphrase_from_game: true,
            game_folder: Some("/made-up/StarCitizen/LIVE".into()),
            ..Settings::default()
        })
        .expect("saved");
    let record = RecordFile::beside(&settings);
    record
        .save(&Record {
            last_try: Some(NOW),
            ..Record::default()
        })
        .expect("saved");
    let services_with = services;
    let services = services_with(settings.clone(), None);

    // Off: works where no person is at a terminal too, as it asks nothing.
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    terminal.interactive = false;
    assert!(cli::set_version_check(&mut terminal, &services, OnOff::Off));
    let kept = settings.load().expect("readable");
    assert!(kept.version_check_off);
    assert!(kept.passphrase_from_game, "the other choice stays");
    assert!(
        !record.path().expect("a path").exists(),
        "what earlier checks found is gone"
    );
    let printed = terminal.printed();
    assert!(
        printed.starts_with(
            "The daily version check is off: the program asks no site for the newest version."
        ),
        "{printed}"
    );
    assert!(
        printed.ends_with("To switch it on again: sc-blackbox-mcp setup --version-check on"),
        "{printed}"
    );
    assert_eq!(Switch::read(None, &settings), Switch::OffBySetup);

    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::set_version_check(&mut terminal, &services, OnOff::On));
    assert!(!settings.load().expect("readable").version_check_off);
    assert!(terminal
        .printed()
        .contains("It sends nothing about you or your game."));
    assert_eq!(Switch::read(None, &settings), Switch::On);

    // On, while the variable switches it off: the choice is kept, and the line says why the
    // check still does not run.
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let with_variable = services_with(settings.clone(), Some("off"));
    assert!(cli::set_version_check(
        &mut terminal,
        &with_variable,
        OnOff::On
    ));
    assert!(terminal.printed().starts_with("The choice is kept: the daily version check is on. But here the environment variable SC_BLACKBOX_VERSION_CHECK switches it off"), "{}", terminal.printed());

    // The command line: the switch stands alone.
    let parsed = Cli::try_parse_from(["sc-blackbox-mcp", "setup", "--version-check", "off"])
        .expect("parses");
    assert!(matches!(
        parsed.command,
        Some(Command::Setup {
            version_check: Some(OnOff::Off),
            ..
        })
    ));
    for together in [
        &["setup", "--version-check", "off", "--forget"][..],
        &["setup", "--version-check", "off", "--game-folder", "x"],
        &["setup", "--version-check", "maybe"],
    ] {
        assert!(
            Cli::try_parse_from(std::iter::once("sc-blackbox-mcp").chain(together.iter().copied()))
                .is_err(),
            "{together:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forget_removes_what_the_check_keeps_and_the_choice_to_switch_it_off() {
    let (scratch, settings) = scratch_settings();
    settings
        .save(&Settings {
            version_check_off: true,
            ..Settings::default()
        })
        .expect("saved");
    RecordFile::beside(&settings)
        .save(&Record {
            last_try: Some(NOW),
            ..Record::default()
        })
        .expect("saved");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::setup(&mut terminal, &services(settings.clone(), None), true).await);
    assert_eq!(
        terminal.printed(),
        "No passphrase was stored in the test's key store in memory, and the game's profile was not chosen.\n\
         What the daily version check found (version-check.json) was removed.\n\
         The choice to switch the daily version check off was removed with the rest. `sc-blackbox-mcp setup --version-check off` switches it off again.",
        "the choice of the version check is not the choice of the game's profile"
    );
    assert!(
        !scratch.path().join("sc-blackbox-mcp").exists(),
        "the program's settings folder is gone with everything in it"
    );
}

#[test]
fn the_programs_version_line_stays_alone_on_standard_output() {
    // The built program, with a settings folder of its own that holds a check's record.
    let scratch = tempfile::tempdir().expect("a temporary folder");
    let folder = if cfg!(windows) {
        scratch.path().join("sc-blackbox-mcp")
    } else if cfg!(target_os = "macos") {
        scratch
            .path()
            .join("Library")
            .join("Application Support")
            .join("sc-blackbox-mcp")
    } else {
        scratch.path().join(".config").join("sc-blackbox-mcp")
    };
    RecordFile::at(folder.join("version-check.json"))
        .save(&Record {
            last_try: Some(NOW),
            last_answer: Some(NOW),
            newest: Version::parse("9.0.0"),
        })
        .expect("saved");
    let run = |environment: Option<&str>| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_sc-blackbox-mcp"));
        command
            .arg("--version")
            .env("HOME", scratch.path())
            .env("APPDATA", scratch.path())
            .env_remove("SC_BLACKBOX_VERSION_CHECK");
        if let Some(value) = environment {
            command.env("SC_BLACKBOX_VERSION_CHECK", value);
        }
        let output = command.output().expect("the program runs");
        assert!(output.status.success());
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    let (out, err) = run(None);
    assert_eq!(
        out.trim_end(),
        format!("sc-blackbox-mcp {VERSION}"),
        "scripts read this line"
    );
    assert_eq!(
        err.trim_end(),
        format!(
            "SC Blackbox 9.0.0 is out (you have {VERSION}). To update, run: sc-blackbox-mcp update"
        )
    );
    let (out, err) = run(Some("off"));
    assert_eq!(out.trim_end(), format!("sc-blackbox-mcp {VERSION}"));
    assert_eq!(err, "", "off, nothing is said");
}

#[test]
fn an_unreachable_site_reads_as_a_plain_reason() {
    assert_eq!(
        FetchError::Status(404).to_string(),
        "the site answered with status 404"
    );
}
