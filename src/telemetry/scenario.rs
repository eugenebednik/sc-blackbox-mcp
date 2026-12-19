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

use sc_telemetry_proto::v1::TelemetryStreamResponse;
use serde_json::{json, Value};

use super::frames;

/// A named set of made-up frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenario {
    /// The name used in tool arguments.
    pub name: &'static str,
    /// What the frames show.
    pub summary: &'static str,
    /// How many frames it has.
    pub frames: usize,
}

/// The scenarios, the default first.
pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "flight",
        summary: "A ship takes off, climbs out of the atmosphere (altitude becomes absent), \
                  spools its quantum drive and travels; a tracked contract appears and changes.",
        frames: 60,
    },
    Scenario {
        name: "on_foot",
        summary: "On foot in a station with no vehicle (the vehicle part is absent); vitals \
                  fall, then the events downed, dead and respawn arrive.",
        frames: 40,
    },
];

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
        _ => on_foot_frame,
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
    let speed = if index < 50 {
        ramp(index, 10, 40, 0.0, 220.0)
    } else {
        ramp(index, 50, 54, 220.0, 1_050.0)
    };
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
            json!(round(ramp(index, 50, 59, 4.2e10, 4.18e10), 0))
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
}
