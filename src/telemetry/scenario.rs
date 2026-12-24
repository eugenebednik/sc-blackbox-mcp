// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Made-up frames for the fake game.
//!
//! The SDK's own sample frames carry one value (a heart rate), which is right for the SDK's
//! tests but leaves a developer's screen empty. The scenarios here fill most of a frame and
//! change over time, so that a client under test has something to show.
//!
//! Everything in them is invented: the names, the places and the numbers. They are written
//! as JSON in the shape `telemetry_frame` returns and turned into frames through the
//! schemas, so a field name the schemas do not have fails at once (and in a test).
//!
//! Each scenario shows the cases a client must handle:
//!
//! - `flight`: a ship takes off and leaves a planet. The landing gear goes through its
//!   states, `altitude` becomes absent away from the planet (absent, not zero), the quantum
//!   drive spools, aligns and travels, and a tracked contract appears whose details come
//!   once per revision.
//! - `on_foot`: no vehicle at all (the vehicle part is absent), vitals change, and the
//!   events "downed", "dead" and "respawn" arrive, each in a single frame.
//! - `all_readings`: a test card. Every reading of the schemas has data, every number moves,
//!   every switch is on and off, and every state takes each of its values. No game is ever
//!   in such a state (seated, in a turret and in a loading screen at once): it is there so
//!   that a developer sees every reading once. A test walks the schemas and fails when a
//!   reading or a state of a newer SDK release is not in it yet.

use sc_telemetry_proto::v1::TelemetryStreamResponse;
use serde_json::{json, Value};

use super::frames;

/// A named set of made-up frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenario {
    /// The name used in tool arguments.
    pub name: &'static str,
    /// What the frames show, in a few words for the argument of a tool: see `setting_args`
    /// in `mock.rs` for why they are few.
    pub in_short: &'static str,
    /// How many frames it has.
    pub frames: usize,
}

/// The scenarios, the default first.
pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "flight",
        in_short: "a ship takes off, climbs until altitude is absent, and quantum travels.",
        frames: 60,
    },
    Scenario {
        name: "on_foot",
        in_short: "no vehicle; downed, dead, respawn.",
        frames: 40,
    },
    Scenario {
        name: ALL_READINGS,
        in_short: "a test card: every reading has data, every state takes each value.",
        frames: 200,
    },
];

/// The scenario that carries every reading.
pub const ALL_READINGS: &str = "all_readings";

/// The names of the scenarios.
pub fn names() -> Vec<&'static str> {
    SCENARIOS.iter().map(|scenario| scenario.name).collect()
}

/// The frames of a scenario, played `loops` times in a row, or `None` when there is no
/// scenario with that name. In every loop after the first, the sequence numbers and the
/// game clock go on rising, as they do in a game that keeps running.
pub fn frames(name: &str, loops: usize) -> Option<Result<Vec<TelemetryStreamResponse>, String>> {
    let scenario = SCENARIOS.iter().find(|scenario| scenario.name == name)?;
    let build: fn(usize) -> Value = match scenario.name {
        "flight" => flight_frame,
        "on_foot" => on_foot_frame,
        _ => all_readings_frame,
    };
    let once: Result<Vec<TelemetryStreamResponse>, String> = (0..scenario.frames)
        .map(|index| {
            frames::from_json(&build(index))
                .map_err(|error| format!("frame {index} of `{}`: {error}", scenario.name))
        })
        .collect();
    Some(once.map(|once| {
        let mut all = Vec::with_capacity(once.len() * loops.max(1));
        for turn in 0..loops.max(1) {
            let offset = (turn * scenario.frames) as u64;
            for frame in &once {
                let mut frame = frame.clone();
                if let Some(header) = frame.header.as_mut() {
                    header.sequence += offset;
                    header.game_time_unix_ms += FRAME_MS * offset as i64;
                }
                if let Some(debug) = frame.game.as_mut().and_then(|game| game.debug.as_mut()) {
                    debug.universe_time_unix_ms += FRAME_MS * offset as i64;
                }
                all.push(frame);
            }
        }
        all
    }))
}

/// The game clock moves this much from one frame of a scenario to the next.
const FRAME_MS: i64 = 50;

/// 2955-01-01 00:00:00 UTC, in milliseconds since the Unix epoch: a made-up game clock.
const GAME_CLOCK_START_MS: i64 = 31_083_609_600_000;
const FIRST_SEQUENCE: u64 = 1000;

fn header(index: usize) -> Value {
    json!({
        "sequence": FIRST_SEQUENCE + index as u64,
        "game_time_unix_ms": GAME_CLOCK_START_MS + FRAME_MS * index as i64,
    })
}

fn game() -> Value {
    json!({ "state": "GAME_STATE_IN_GAME", "menu_open": false, "game_mode": "SC_Default" })
}

fn round(value: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    (value * factor).round() / factor
}

/// A value that moves from `from` to `to` between the frames `start` and `end`.
fn ramp(index: usize, start: usize, end: usize, from: f64, to: f64) -> f64 {
    if index <= start {
        return from;
    }
    if index >= end {
        return to;
    }
    let part = (index - start) as f64 / (end - start) as f64;
    from + (to - from) * part
}

fn on(active: bool) -> Value {
    json!({ "enabled": true, "active": active })
}

fn location(place_id: &str, place_name: &str, armistice: bool) -> Value {
    json!({
        "hierarchy": [
            { "id": "mock_system", "display_name": "Mock System" },
            { "id": "mock_planet", "display_name": "Mock Planet" },
            { "id": place_id, "display_name": place_name },
        ],
        "jurisdiction": { "id": "mock_law", "display_name": "Mock Jurisdiction" },
        "armistice_zone": armistice,
    })
}

fn events(types: &[&str]) -> Value {
    if types.is_empty() {
        return Value::Null;
    }
    json!({
        "events": types.iter().map(|kind| json!({ "type": kind })).collect::<Vec<_>>(),
    })
}

/// The tracked contract of the flight scenario. Its details are sent once per revision:
/// in frame 40 for revision 1 and in frame 52 for revision 2. The frames between carry
/// the revision only, and a client must keep the details it has.
fn flight_contract(index: usize) -> Value {
    let details = |completed: u32, objective: &str| {
        json!({
            "contract_id": "mock_delivery_contract",
            "title": "Mock Delivery",
            "giver_name": "Mock Logistics",
            "current_objective": { "text": objective },
            "objectives_completed": completed,
            "objectives_total": 2,
            "ends_at_unix_ms": GAME_CLOCK_START_MS + 3_600_000,
        })
    };
    match index {
        0..=39 => Value::Null,
        40 => json!({ "revision": 1, "details": details(0, "Collect 0/3 boxes at Mock Depot") }),
        41..=51 => json!({ "revision": 1, "details": null }),
        52 => json!({ "revision": 2, "details": details(1, "Deliver 3/3 boxes to Mock Outpost") }),
        _ => json!({ "revision": 2, "details": null }),
    }
}

fn flight_frame(index: usize) -> Value {
    // 0-9 on the pad, 10-29 take-off and climb, 30-39 leaving the atmosphere,
    // 40-49 spooling and aligning, 50-59 quantum travel.
    let landed = index < 10;
    let gear = match index {
        0..=11 => "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED",
        12..=15 => "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTING",
        _ => "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTED",
    };
    // In quantum travel the instruments keep the last speed from before it, as a real game
    // did. A client measures the ship's speed from the distance left: 150,000 km/s here.
    let speed = ramp(index, 10, 40, 0.0, 220.0);
    // Sea-level altitude is sent only near the planet: from frame 35 it is absent.
    let altitude = if index < 35 {
        json!(round(ramp(index, 10, 35, 190.0, 61_500.0), 1))
    } else {
        Value::Null
    };
    let boosting = (20..30).contains(&index);
    let master_mode = if index < 40 {
        "VEHICLE_MASTER_MODE_SCM"
    } else {
        "VEHICLE_MASTER_MODE_NAVIGATION"
    };
    let quantum_state = match index {
        0..=39 => "QUANTUM_TRAVEL_STATE_IDLE",
        40..=49 => "QUANTUM_TRAVEL_STATE_ALIGNING",
        _ => "QUANTUM_TRAVEL_STATE_TRAVELING",
    };
    let traveling = index >= 50;
    let quantum = json!({
        "state": quantum_state,
        "spool_ratio": round(ramp(index, 40, 46, 0.0, 1.0), 2),
        "calibration_ratio": round(ramp(index, 42, 49, 0.0, 1.0), 2),
        "destination": if index >= 40 {
            json!({ "id": "mock_outpost", "display_name": "Mock Outpost" })
        } else {
            Value::Null
        },
        "eta_seconds": if traveling { json!(round(ramp(index, 50, 59, 95.0, 94.55), 2)) } else { Value::Null },
        "remaining_distance_m": if traveling {
            json!(round(ramp(index, 50, 59, 1.425e10, 1.418_25e10), 0))
        } else {
            Value::Null
        },
    });
    let nominal = "ANNUNCIATOR_STATE_NOMINAL";

    json!({
        "header": header(index),
        "game": game(),
        "events": match index {
            0 => events(&["GAME_EVENT_TYPE_ACTOR_SPAWN"]),
            2 => events(&["GAME_EVENT_TYPE_ACTOR_ENTER_SEAT"]),
            _ => Value::Null,
        },
        "actor": {
            "vitals": {
                "health": { "current": 100.0, "max": 100.0 },
                // The field catalog reads blood oxygen as a fraction from 0 to 1.
                "oxygen": { "current": 1.0, "max": 1.0 },
                "hunger": { "current": 82.0, "max": 100.0 },
                "thirst": { "current": 76.0, "max": 100.0 },
                "body_temperature": { "current": 36.6, "max": 45.0 },
                "heart_rate": round(ramp(index, 10, 30, 68.0, 96.0), 0),
                "gravity": round(ramp(index, 25, 40, 1.0, 0.0), 2),
                "pressure": round(ramp(index, 15, 35, 1.0, 0.0), 2),
                "intoxication_level": 0,
            },
            "state": {
                "locomotion": "ACTOR_LOCOMOTION_STATE_SEATED",
                "crew_role": "ACTOR_CREW_ROLE_PILOT",
                "seat_name": "Pilot seat",
                "uec_balance": 125_000,
                "operator_mode": if index < 40 {
                    "ACTOR_OPERATOR_MODE_FLIGHT"
                } else {
                    "ACTOR_OPERATOR_MODE_QUANTUM_NAVIGATION"
                },
                "location": location("mock_spaceport", "Mock Spaceport", index < 20),
                "tracked_contract": flight_contract(index),
                "crime_stat": 0,
                "player_name": "mock_pilot",
            },
            "environment": {
                "external_temperature": round(ramp(index, 10, 40, 15.0, -150.0), 1),
                "ambient_radiation_rate": 0.0,
                "breathable_atmosphere": index < 25,
            },
        },
        "vehicle": { "state": {
            "name": "Mock Runner",
            "class_name": "MOCK_Runner",
            "manufacturer": "Mock Aerospace",
            "type": "VEHICLE_TYPE_SPACESHIP",
            "lights_enabled": index < 16,
            "doors": {
                "open_state": "DOOR_OPEN_STATE_CLOSED",
                "lock_state": "DOOR_LOCK_STATE_LOCKED",
            },
            "annunciators": {
                "pwr": nominal, "wpn": nominal, "thr": nominal, "shld": nominal,
                "cool": nominal,
                "qdrv": if (40..46).contains(&index) { "ANNUNCIATOR_STATE_MINOR_FLASHING" } else { nominal },
                "radr": nominal, "prox": nominal, "hit": nominal, "misl": nominal,
            },
            "flight": {
                "state": {
                    "is_landed": landed,
                    "gear": gear,
                    // This ship has no VTOL thrusters and does not transform: both absent.
                    "vtol": null,
                    "transformation": null,
                },
                "settings": {
                    "ifcs_coupled": on(true),
                    "ifcs_esp": on(true),
                    "ifcs_gravity_compensation": on(true),
                    "ifcs_g_safe": on(true),
                    "ifcs_cruise_mode": on(index >= 30),
                    "ifcs_spacebreak_enables_boost": false,
                    "ifcs_speed_limiter": on(true),
                    "ifcs_proximity_assist": on(true),
                    "ifcs_proximity_assist_landing": on(index < 12),
                    "ifcs_stability": on(true),
                    "ifcs_core": on(true),
                    "advanced_hud_enabled_scm": true,
                    "advanced_hud_enabled_nav": true,
                    "advanced_hud_labels": false,
                    "course_prediction": true,
                    // Not installed on this ship: enabled is false.
                    "ifcs_wind_compensation": { "enabled": false, "active": false },
                    "ifcs_g_safe_disabled_by_boost": false,
                    "ifcs_command_behaviour": on(false),
                    "flight_light_amplification": false,
                },
                "instruments": {
                    "speed": round(speed, 1),
                    "hydrogen_fuel": round(ramp(index, 10, 59, 0.97, 0.93), 3),
                    "quantum_fuel": round(ramp(index, 50, 59, 0.88, 0.87), 3),
                    "g_meter": {
                        "current": round(if boosting { 3.4 } else { 1.0 }, 1),
                        "max": if index >= 20 { 3.4 } else { 1.0 },
                    },
                    "boost": {
                        "engaged": boosting,
                        "output": if boosting { 1.0 } else { 0.0 },
                        "reserves": round(ramp(index, 20, 30, 1.0, 0.62), 2),
                        "critical": false,
                    },
                    "altitude": altitude,
                    "radar_altitude": round(ramp(index, 10, 35, 0.0, 61_310.0), 1),
                    "vertical_speed_indicator": round(ramp(index, 10, 25, 0.0, 180.0), 1),
                    "atmospheric_density": round(ramp(index, 10, 35, 1.21, 0.0), 3),
                    "heading": round(ramp(index, 10, 30, 270.0, 312.0), 1),
                },
            },
            "power": {
                "powerplants": true, "engines": true, "weapons": true, "coolers": true,
                "life_support": true, "gravity_generators": true, "sensors": true,
                "shield_generators": true, "shield_emitters": true,
            },
            "shields": { "level": 1.0, "faces": [1.0, 1.0, 1.0, 1.0] },
            "health": 1.0,
            "master_mode": { "mode": master_mode, "spooled": !(40..44).contains(&index) },
            "quantum_travel": quantum,
        } },
        "weapons": {
            "settings": {
                "fallback_convergence_distance": false,
                "magnified_ui": false,
                "precision_lines": true,
                "staggered_fire": false,
                "use_lag_pips": true,
                "use_single_pips": false,
                "use_fading_pips": true,
                "gimbals_locked": false,
            },
            "preset_index": 0,
            "preset_name": "Mock preset",
            "weapons": [
                { "name": "Mock Laser Repeater", "is_powered": true, "ready_to_fire": index < 40, "contained_in_preset": true },
                { "name": "Mock Laser Repeater", "is_powered": true, "ready_to_fire": index < 40, "contained_in_preset": true },
                { "name": "Mock Missile Rack", "is_powered": true, "ready_to_fire": false, "contained_in_preset": false },
            ],
            "countermeasures": [
                { "type": "COUNTERMEASURE_TYPE_DECOY", "amount": 20 },
                { "type": "COUNTERMEASURE_TYPE_NOISE", "amount": 10 },
            ],
        },
        "force_feedback": {
            "angular": {
                "x": { "resistance": round(ramp(index, 10, 30, 0.0, 0.35), 2), "damping": 0.1 },
                "y": { "resistance": 0.0, "damping": 0.1 },
                "z": { "resistance": 0.0, "damping": 0.1 },
            },
            "linear": {
                "x": { "resistance": 0.0, "damping": 0.0 },
                "y": { "resistance": if boosting { 0.6 } else { 0.0 }, "damping": 0.0 },
                "z": { "resistance": 0.0, "damping": 0.0 },
            },
            "gunfire": 0.0,
            "stick_shaker": 0.0,
        },
        // Nobody sits in a turret: absent.
        "turret": null,
    })
}

fn on_foot_frame(index: usize) -> Value {
    // 0-19 walking, 20-27 hurt, 28 downed, 32 dead, 36 respawn.
    let alive = !(32..36).contains(&index);
    let health = match index {
        0..=19 => 100.0,
        20..=27 => round(ramp(index, 20, 27, 100.0, 12.0), 0),
        28..=31 => 5.0,
        32..=35 => 0.0,
        _ => 100.0,
    };
    json!({
        "header": header(index),
        "game": game(),
        "events": match index {
            0 => events(&["GAME_EVENT_TYPE_ACTOR_SPAWN"]),
            28 => events(&["GAME_EVENT_TYPE_ACTOR_DOWNED"]),
            32 => events(&["GAME_EVENT_TYPE_ACTOR_DEAD"]),
            36 => events(&["GAME_EVENT_TYPE_ACTOR_RESPAWN"]),
            _ => Value::Null,
        },
        "actor": {
            "vitals": {
                "health": { "current": health, "max": 100.0 },
                // The field catalog reads blood oxygen as a fraction from 0 to 1.
                "oxygen": { "current": round(ramp(index, 20, 31, 1.0, 0.4), 2), "max": 1.0 },
                "hunger": { "current": 64.0, "max": 100.0 },
                "thirst": { "current": 58.0, "max": 100.0 },
                "body_temperature": { "current": 36.8, "max": 45.0 },
                "heart_rate": if alive { round(ramp(index, 20, 31, 72.0, 138.0), 0) } else { 0.0 },
                "gravity": 1.0,
                "pressure": 1.0,
                "intoxication_level": 0,
            },
            "state": {
                "locomotion": "ACTOR_LOCOMOTION_STATE_ON_FOOT",
                // Not seated: no crew role, no seat, no operator mode.
                "crew_role": "ACTOR_CREW_ROLE_UNSPECIFIED",
                "seat_name": "",
                "uec_balance": 125_000,
                "operator_mode": null,
                "location": location("mock_station", "Mock Station", true),
                "tracked_contract": null,
                "crime_stat": 0,
                "player_name": "mock_pilot",
            },
            "environment": {
                "external_temperature": 21.0,
                "ambient_radiation_rate": 0.0,
                "breathable_atmosphere": true,
            },
        },
        // On foot there is no vehicle, no weapons, no turret and no force feedback: all
        // absent. A client must show "no data" for them, not zero.
        "vehicle": null,
        "weapons": null,
        "force_feedback": null,
        "turret": null,
    })
}

/// How long the test card stays on one value of a state: a second at the game's pace.
const CARD_STEP: usize = 20;

/// A number that goes from `from` to `to` in the first half of the test card and back in the
/// second, so that the card can be played again without a jump.
fn sweep(index: usize, from: f64, to: f64) -> f64 {
    let step = if index <= 100 { index } else { 200 - index };
    let part = step as f64 / 100.0;
    round(from + (to - from) * part, 3)
}

/// The value of `values` that is shown now: each for [`CARD_STEP`] frames, in order.
fn turn<'a>(index: usize, values: &[&'a str]) -> &'a str {
    values[(index / CARD_STEP) % values.len()]
}

/// A switch that is on for one step and off for the next. Switches with another `place`
/// change at another moment, so that a developer can tell neighbours apart.
fn switch(index: usize, place: usize) -> bool {
    ((index + place * 4) / CARD_STEP).is_multiple_of(2)
}

/// The three states of a setting that a ship may lack: not installed, off and on.
fn setting(index: usize, place: usize) -> Value {
    match ((index + place * 4) / CARD_STEP) % 3 {
        0 => json!({ "enabled": true, "active": true }),
        1 => json!({ "enabled": true, "active": false }),
        _ => json!({ "enabled": false, "active": false }),
    }
}

/// The test card. A new reading of a newer SDK release gets its line here.
fn all_readings_frame(index: usize) -> Value {
    const DEPLOYMENT: &[&str] = &[
        "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTED",
        "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYING",
        "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED",
        "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTING",
    ];
    const WEAPONS: &[&str] = &[
        "Mock Laser Repeater",
        "Mock Ballistic Cannon",
        "Mock Missile Rack",
        "Mock Tractor Beam",
    ];
    let preset = ["Mock guns", "Mock missiles", "Mock everything"][(index / 50) % 3];
    // Each light of the warning panel is one state ahead of the light before it.
    let light = |place: usize| {
        turn(
            index + place * CARD_STEP,
            &[
                "ANNUNCIATOR_STATE_NOMINAL",
                "ANNUNCIATOR_STATE_OFF",
                "ANNUNCIATOR_STATE_MINOR_FLASHING",
                "ANNUNCIATOR_STATE_MINOR_ON",
                "ANNUNCIATOR_STATE_MAJOR_FLASHING",
                "ANNUNCIATOR_STATE_MAJOR_ON",
            ],
        )
    };
    let axis = |place: usize| {
        json!({
            "resistance": sweep((index + place * 10) % 200, 0.05, 1.0),
            "damping": sweep((index + place * 10 + 50) % 200, 0.05, 1.0),
        })
    };
    let gauge =
        |from: f64, to: f64, max: f64| json!({ "current": sweep(index, from, to), "max": max });
    // The game sends the debug statistics anew about once a second.
    let second = index / CARD_STEP;
    let refreshed = second * CARD_STEP;
    // The details come once per revision, in its first frame, as the game sends them.
    let revision = index / 50 + 1;
    let contract = json!({
        "revision": revision,
        "details": if index.is_multiple_of(50) {
            json!({
                "contract_id": "mock_test_card_contract",
                "title": "Mock Test Card",
                "giver_name": "Mock Logistics",
                "current_objective": { "text": format!("Deliver {revision}/4 boxes to Mock Outpost") },
                "objectives_completed": revision,
                "objectives_total": revision + 1,
                "ends_at_unix_ms": GAME_CLOCK_START_MS + 3_600_000 * revision as i64,
            })
        } else {
            Value::Null
        },
    });

    json!({
        "header": header(index),
        "game": {
            "state": match index {
                0..=9 => "GAME_STATE_FRONT_END",
                10..=19 => "GAME_STATE_LOADING",
                _ => "GAME_STATE_IN_GAME",
            },
            "menu_open": (20..40).contains(&index),
            "game_mode": "SC_Default",
            "debug": {
                "fps": sweep(refreshed, 48.0, 120.0),
                "frame_time_ms": sweep(refreshed, 20.8, 8.3),
                "main_thread_ms": sweep(refreshed, 14.2, 6.1),
                "render_thread_ms": sweep(refreshed, 11.7, 5.4),
                "gpu_ms": sweep(refreshed, 19.5, 7.9),
                "vram": { "used_mb": 6_200 + 120 * second, "budget_mb": 15_000 + 10 * second },
                "network": {
                    "ping_ms": sweep(refreshed, 28.0, 140.0),
                    "packet_loss_percent": sweep(refreshed, 0.1, 3.5),
                    "bits_per_second_in": 900_000 + 25_000 * second,
                    "bits_per_second_out": 120_000 + 5_000 * second,
                },
                "server": {
                    "fps": sweep(refreshed, 30.0, 9.0),
                    "min_frame_time_ms": sweep(refreshed, 21.0, 60.0),
                    "max_frame_time_ms": sweep(refreshed, 45.0, 190.0),
                    "hitch_count": 1 + second,
                },
                "universe_time_unix_ms": GAME_CLOCK_START_MS + FRAME_MS * refreshed as i64,
                "shard_id": "mock_shard_001",
                "shard_name": "Mock Shard 001",
            },
        },
        "events": match index {
            4 => events(&["GAME_EVENT_TYPE_ACTOR_SPAWN"]),
            24 => events(&["GAME_EVENT_TYPE_ACTOR_ENTER_SEAT"]),
            84 => events(&["GAME_EVENT_TYPE_ACTOR_LEAVE_SEAT"]),
            104 => events(&["GAME_EVENT_TYPE_ACTOR_DOWNED"]),
            124 => events(&["GAME_EVENT_TYPE_ACTOR_DEAD"]),
            144 => events(&["GAME_EVENT_TYPE_ACTOR_RESPAWN"]),
            _ => Value::Null,
        },
        "actor": {
            "vitals": {
                "health": gauge(100.0, 5.0, 100.0),
                "oxygen": gauge(1.0, 0.1, 1.0),
                "hunger": gauge(95.0, 10.0, 100.0),
                "thirst": gauge(90.0, 5.0, 100.0),
                "body_temperature": gauge(36.6, 41.5, 45.0),
                "heart_rate": sweep(index, 60.0, 185.0),
                "gravity": sweep(index, 1.0, 0.1),
                "pressure": sweep(index, 1.0, 0.1),
                "intoxication_level": (index / 50) as i32,
            },
            "state": {
                "locomotion": turn(index, &[
                    "ACTOR_LOCOMOTION_STATE_ON_FOOT",
                    "ACTOR_LOCOMOTION_STATE_EVA",
                    "ACTOR_LOCOMOTION_STATE_SEATED",
                ]),
                "crew_role": turn(index, &[
                    "ACTOR_CREW_ROLE_PILOT",
                    "ACTOR_CREW_ROLE_GUNNER",
                    "ACTOR_CREW_ROLE_CREW",
                ]),
                "seat_name": "Mock seat",
                "uec_balance": 125_000 + 1_500 * index as i64,
                "operator_mode": turn(index, &[
                    "ACTOR_OPERATOR_MODE_INACTIVE",
                    "ACTOR_OPERATOR_MODE_FLIGHT",
                    "ACTOR_OPERATOR_MODE_COMBAT",
                    "ACTOR_OPERATOR_MODE_TURRET",
                    "ACTOR_OPERATOR_MODE_MISSILE",
                    "ACTOR_OPERATOR_MODE_SCANNING",
                    "ACTOR_OPERATOR_MODE_MINING",
                    "ACTOR_OPERATOR_MODE_QUANTUM_NAVIGATION",
                    "ACTOR_OPERATOR_MODE_REFUEL",
                    "ACTOR_OPERATOR_MODE_SALVAGE",
                ]),
                "location": location("mock_station", "Mock Station", switch(index, 0)),
                "tracked_contract": contract,
                "crime_stat": index / 40 + 1,
                "player_name": "mock_pilot",
            },
            "environment": {
                "external_temperature": sweep(index, 21.0, -150.0),
                "ambient_radiation_rate": sweep(index, 0.01, 4.0),
                "breathable_atmosphere": switch(index, 1),
            },
        },
        "vehicle": { "state": {
            "name": "Mock Runner",
            "class_name": "MOCK_Runner",
            "manufacturer": "Mock Aerospace",
            "type": turn(index, &[
                "VEHICLE_TYPE_SPACESHIP",
                "VEHICLE_TYPE_GROUND",
                "VEHICLE_TYPE_GRAVLEV",
                "VEHICLE_TYPE_BOAT",
            ]),
            "lights_enabled": switch(index, 0),
            "doors": {
                "open_state": turn(index, &["DOOR_OPEN_STATE_CLOSED", "DOOR_OPEN_STATE_OPENED"]),
                "lock_state": turn(index, &["DOOR_LOCK_STATE_LOCKED", "DOOR_LOCK_STATE_UNLOCKED"]),
            },
            "annunciators": {
                "pwr": light(0), "wpn": light(1), "thr": light(2), "shld": light(3),
                "cool": light(4), "qdrv": light(5), "radr": light(6), "prox": light(7),
                "hit": light(8), "misl": light(9),
            },
            "flight": {
                "state": {
                    "is_landed": switch(index, 0),
                    "gear": turn(index, DEPLOYMENT),
                    "vtol": turn(index + CARD_STEP, DEPLOYMENT),
                    "transformation": turn(index + 2 * CARD_STEP, DEPLOYMENT),
                },
                "settings": {
                    "ifcs_coupled": setting(index, 0),
                    "ifcs_esp": setting(index, 1),
                    "ifcs_gravity_compensation": setting(index, 2),
                    "ifcs_g_safe": setting(index, 3),
                    "ifcs_cruise_mode": setting(index, 4),
                    "ifcs_spacebreak_enables_boost": switch(index, 0),
                    "ifcs_speed_limiter": setting(index, 5),
                    "ifcs_proximity_assist": setting(index, 6),
                    "ifcs_proximity_assist_landing": setting(index, 7),
                    "ifcs_stability": setting(index, 8),
                    "ifcs_core": setting(index, 9),
                    "advanced_hud_enabled_scm": switch(index, 1),
                    "advanced_hud_enabled_nav": switch(index, 2),
                    "advanced_hud_labels": switch(index, 3),
                    "course_prediction": switch(index, 4),
                    "ifcs_wind_compensation": setting(index, 10),
                    "ifcs_g_safe_disabled_by_boost": switch(index, 5),
                    "ifcs_command_behaviour": setting(index, 11),
                    "flight_light_amplification": switch(index, 6),
                },
                "instruments": {
                    "speed": sweep(index, 5.0, 1_200.0),
                    "hydrogen_fuel": sweep(index, 1.0, 0.05),
                    "quantum_fuel": sweep(index, 1.0, 0.1),
                    "g_meter": {
                        "current": sweep(index, 1.0, 9.0),
                        // The peak so far, which does not fall with the current value.
                        "max": sweep(index.min(100), 1.0, 9.0),
                    },
                    "boost": {
                        "engaged": switch(index, 0),
                        "output": sweep(index, 0.05, 1.0),
                        "reserves": sweep(index, 1.0, 0.05),
                        "critical": (80..120).contains(&index),
                    },
                    "altitude": sweep(index, 120.0, 61_500.0),
                    "radar_altitude": sweep(index, 100.0, 61_310.0),
                    "vertical_speed_indicator": sweep(index, 180.0, -180.0),
                    "atmospheric_density": sweep(index, 1.21, 0.01),
                    "heading": round(index as f64 * 1.8, 1),
                },
            },
            "power": {
                "powerplants": switch(index, 0), "engines": switch(index, 1),
                "weapons": switch(index, 2), "coolers": switch(index, 3),
                "life_support": switch(index, 4), "gravity_generators": switch(index, 5),
                "sensors": switch(index, 6), "shield_generators": switch(index, 7),
                "shield_emitters": switch(index, 8),
            },
            "shields": {
                "level": sweep(index, 1.0, 0.05),
                // Front, back, left, right.
                "faces": [
                    sweep(index, 1.0, 0.05),
                    sweep((index + 50) % 200, 1.0, 0.05),
                    sweep((index + 100) % 200, 1.0, 0.05),
                    sweep((index + 150) % 200, 1.0, 0.05),
                ],
            },
            "health": sweep(index, 1.0, 0.05),
            "master_mode": {
                "mode": turn(index, &[
                    "VEHICLE_MASTER_MODE_SCM",
                    "VEHICLE_MASTER_MODE_NAVIGATION",
                    "VEHICLE_MASTER_MODE_STEALTH",
                ]),
                // Each mode spools for half of its step.
                "spooled": index % CARD_STEP >= CARD_STEP / 2,
            },
            "quantum_travel": {
                "state": turn(index, &[
                    "QUANTUM_TRAVEL_STATE_OFF",
                    "QUANTUM_TRAVEL_STATE_IDLE",
                    "QUANTUM_TRAVEL_STATE_ALIGNING",
                    "QUANTUM_TRAVEL_STATE_TRAVELING",
                    "QUANTUM_TRAVEL_STATE_COOLDOWN",
                ]),
                "spool_ratio": sweep(index, 0.05, 1.0),
                "calibration_ratio": sweep((index + 50) % 200, 0.05, 1.0),
                "destination": { "id": "mock_outpost", "display_name": "Mock Outpost" },
                "eta_seconds": sweep(index, 240.0, 5.0),
                "remaining_distance_m": sweep(index, 4.2e10, 1.5e6),
            },
        } },
        "weapons": {
            "settings": {
                "fallback_convergence_distance": switch(index, 0),
                "magnified_ui": switch(index, 1),
                "precision_lines": switch(index, 2),
                "staggered_fire": switch(index, 3),
                "use_lag_pips": switch(index, 4),
                "use_single_pips": switch(index, 5),
                "use_fading_pips": switch(index, 6),
                "gimbals_locked": switch(index, 7),
            },
            "preset_index": (index / 50) % 3,
            "preset_name": preset,
            "weapons": WEAPONS
                .iter()
                .enumerate()
                .map(|(place, name)| {
                    json!({
                        "name": name,
                        "is_powered": switch(index, place),
                        "ready_to_fire": switch(index, place + 1),
                        "contained_in_preset": switch(index, place + 2),
                    })
                })
                .collect::<Vec<_>>(),
            "countermeasures": [
                { "type": "COUNTERMEASURE_TYPE_DECOY", "amount": 24 - index / 10 },
                { "type": "COUNTERMEASURE_TYPE_NOISE", "amount": 21 - index / 10 },
            ],
        },
        "force_feedback": {
            "angular": { "x": axis(0), "y": axis(1), "z": axis(2) },
            "linear": { "x": axis(3), "y": axis(4), "z": axis(5) },
            "gunfire": sweep(index, 0.05, 1.0),
            "stick_shaker": sweep((index + 50) % 200, 0.05, 1.0),
        },
        "turret": { "light_amplification": switch(index, 0) },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_field_catalog::FIELDS;
    use sc_telemetry_client::{ContractLatch, LifeEvent, LifeEvents};

    fn scenario(name: &str) -> Vec<TelemetryStreamResponse> {
        frames(name, 1)
            .expect("the scenario exists")
            .expect("every frame matches the schemas")
    }

    #[test]
    fn every_scenario_builds_and_has_the_frames_it_says() {
        for listed in SCENARIOS {
            assert_eq!(
                scenario(listed.name).len(),
                listed.frames,
                "{}",
                listed.name
            );
        }
        assert!(frames("no_such_scenario", 1).is_none());
    }

    #[test]
    fn sequences_rise_by_one() {
        for listed in SCENARIOS {
            let sequences: Vec<u64> = scenario(listed.name)
                .iter()
                .map(|frame| frame.header.as_ref().expect("a header").sequence)
                .collect();
            assert!(sequences.windows(2).all(|pair| pair[1] == pair[0] + 1));
        }
    }

    /// What the guide `real-game` says of quantum travel, so that a client that measures the
    /// speed by the distance left can be tried with the flight.
    #[test]
    fn the_flight_travels_as_the_guide_says() {
        let frames = scenario("flight");
        let of = |index: usize| {
            let vehicle = frames[index].vehicle.as_ref().expect("a ship");
            let state = vehicle.state.as_ref().expect("its state");
            let travel = state.quantum_travel.as_ref().expect("a quantum drive");
            let flight = state.flight.as_ref().expect("its flight");
            let speed = flight.instruments.as_ref().expect("instruments").speed;
            (speed, travel.remaining_distance_m, travel.eta_seconds)
        };
        assert_eq!(of(49).1, None, "no distance before the travel");
        let ((before, ..), (at_the_end, ..)) = (of(49), of(59));
        assert_eq!(at_the_end, before, "the instruments keep the last speed");
        let ((_, far, long), (_, near, short)) = (of(50), of(59));
        let way = far.expect("a distance") - near.expect("a distance");
        let time = f64::from(long.expect("a time") - short.expect("a time"));
        let speed = way / time;
        assert!((1.4e8..1.6e8).contains(&speed), "{speed} m/s");
        let left = near.expect("a distance") / f64::from(short.expect("a time"));
        assert!((1.4e8..1.6e8).contains(&left), "{left} m/s for the rest");
    }

    #[test]
    fn played_again_the_sequence_and_the_clock_keep_rising() {
        let twice = frames("on_foot", 2)
            .expect("the scenario exists")
            .expect("every frame matches the schemas");
        assert_eq!(twice.len(), 80);
        let headers: Vec<(u64, i64)> = twice
            .iter()
            .map(|frame| {
                let header = frame.header.as_ref().expect("a header");
                (header.sequence, header.game_time_unix_ms)
            })
            .collect();
        assert!(headers
            .windows(2)
            .all(|pair| pair[1].0 == pair[0].0 + 1 && pair[1].1 == pair[0].1 + FRAME_MS));
        // The second turn carries the same data as the first.
        assert_eq!(twice[0].actor, twice[40].actor);

        // The universe's clock is a reading of its own, and goes on in the same way.
        let clocks: Vec<i64> = frames("all_readings", 2)
            .expect("the scenario exists")
            .expect("every frame matches the schemas")
            .iter()
            .filter_map(|frame| frame.game.as_ref()?.debug.as_ref())
            .map(|debug| debug.universe_time_unix_ms)
            .collect();
        assert!(clocks.len() > 200, "both turns have the clock");
        assert!(clocks.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn the_flight_fills_most_of_the_field_catalog() {
        let flight = scenario("flight");
        let with_data = FIELDS
            .iter()
            .filter(|def| flight.iter().any(|frame| def.read(frame).is_some()))
            .count();
        assert!(
            with_data * 10 >= FIELDS.len() * 8,
            "only {with_data} of {} catalog fields have data in the flight",
            FIELDS.len()
        );
    }

    #[test]
    fn altitude_is_absent_away_from_the_planet_not_zero() {
        let flight = scenario("flight");
        let altitude = sc_field_catalog::field("alt").expect("the catalog has alt");
        assert!(altitude.read(&flight[10]).is_some());
        assert!(altitude.read(&flight[45]).is_none());
    }

    #[test]
    fn the_contract_details_arrive_once_per_revision() {
        let flight = scenario("flight");
        let mut latch = ContractLatch::default();
        let mut details_frames = 0;
        for frame in &flight {
            let sent = frame
                .actor
                .as_ref()
                .and_then(|actor| actor.state.as_ref())
                .and_then(|state| state.tracked_contract.as_ref())
                .is_some_and(|contract| contract.details.is_some());
            details_frames += usize::from(sent);
            latch.absorb(frame);
        }
        assert_eq!(
            details_frames, 2,
            "one frame with details for each revision"
        );
        let kept = latch.current().expect("a contract is tracked at the end");
        assert_eq!(kept.revision, 2);
        assert!(!kept.pending());
        assert_eq!(
            kept.details
                .as_ref()
                .expect("details kept")
                .objectives_completed,
            1
        );
    }

    #[test]
    fn on_foot_has_no_vehicle_and_a_death_and_a_respawn() {
        let on_foot = scenario("on_foot");
        assert!(on_foot.iter().all(|frame| frame.vehicle.is_none()));
        let mut life = LifeEvents::default();
        for frame in &on_foot {
            life.absorb(frame);
        }
        assert_eq!(life.seq, 3, "spawn, dead, respawn");
        assert_eq!(life.last, Some(LifeEvent::Revived));
    }

    /// What one field of the schemas shows in the test card, over all of its frames.
    #[derive(Default)]
    struct Seen {
        /// Every different value, as text.
        values: std::collections::BTreeSet<String>,
    }

    /// Every reading that the schemas define below `message`, as a dotted path.
    fn readings(
        message: &prost_reflect::MessageDescriptor,
        path: &str,
        out: &mut Vec<(String, prost_reflect::Kind)>,
    ) {
        for field in message.fields() {
            let path = format!("{path}{}", field.name());
            match field.kind() {
                prost_reflect::Kind::Message(inner) => readings(&inner, &format!("{path}."), out),
                kind => out.push((path, kind)),
            }
        }
    }

    /// Collects every value that a frame's JSON holds, by the same dotted paths.
    fn collect(value: &Value, path: &str, out: &mut std::collections::BTreeMap<String, Seen>) {
        match value {
            Value::Null => {}
            Value::Object(map) => {
                for (name, value) in map {
                    let path = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}.{name}")
                    };
                    collect(value, &path, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, path, out)),
            single => {
                out.entry(path.to_owned())
                    .or_default()
                    .values
                    .insert(single.to_string());
            }
        }
    }

    #[test]
    fn the_test_card_has_every_reading_and_every_state_of_the_schemas() {
        let mut wanted = Vec::new();
        readings(&frames::frame_descriptor(), "", &mut wanted);
        assert!(
            wanted.len() > 150,
            "the schemas were walked: {}",
            wanted.len()
        );
        let mut seen = std::collections::BTreeMap::new();
        for frame in scenario(ALL_READINGS) {
            collect(&frames::to_json(&frame), "", &mut seen);
        }
        let mut missing = Vec::new();
        for (path, kind) in wanted {
            let values = seen.remove(&path).unwrap_or_default().values;
            match kind {
                // UNSPECIFIED is the schemas' word for "not known": no state of its own.
                prost_reflect::Kind::Enum(states) => {
                    for state in states.values().filter(|state| state.number() != 0) {
                        if !values.contains(&format!("\"{}\"", state.name())) {
                            missing.push(format!("{path} never is {}", state.name()));
                        }
                    }
                }
                prost_reflect::Kind::Bool if values.len() < 2 => {
                    missing.push(format!("{path} is never both on and off"));
                }
                prost_reflect::Kind::String if values.is_empty() || values.contains("\"\"") => {
                    missing.push(format!("{path} is empty"));
                }
                prost_reflect::Kind::Bool | prost_reflect::Kind::String => {}
                // A gauge's maximum stays the same while its current value moves.
                _ if path.ends_with(".max") && !values.is_empty() && !values.contains("0.0") => {}
                _ if values.len() < 2 => missing.push(format!("{path} never moves")),
                _ => {}
            }
        }
        assert!(
            missing.is_empty(),
            "The fake game does not send everything that the schemas define. Add these to \
             all_readings_frame in src/telemetry/scenario.rs:\n  {}\n",
            missing.join("\n  ")
        );
    }

    #[test]
    fn the_test_card_fills_the_whole_field_catalog_in_every_frame() {
        for (index, frame) in scenario(ALL_READINGS).iter().enumerate() {
            let empty: Vec<&str> = FIELDS
                .iter()
                .filter(|def| def.read(frame).is_none())
                .map(|def| def.id)
                .collect();
            assert!(
                empty.is_empty(),
                "frame {index} of the test card has no data for these catalog fields: {empty:?}. \
                 Add them to all_readings_frame in src/telemetry/scenario.rs."
            );
        }
    }

    #[test]
    fn the_test_card_keeps_to_the_contract_rule_and_ends_in_a_running_game() {
        let card = scenario(ALL_READINGS);
        let mut latch = ContractLatch::default();
        for frame in &card {
            latch.absorb(frame);
            let contract = latch.current().expect("a contract is tracked all the time");
            assert!(!contract.pending(), "the details came with their revision");
        }
        // The fake game repeats its last frame: a client must not end in a menu.
        let last = frames::to_json(card.last().expect("frames"));
        assert_eq!(last["game"]["state"], "GAME_STATE_IN_GAME");
        assert_eq!(last["game"]["menu_open"], false);
    }
}
