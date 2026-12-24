---
title: What the real game sends
summary: Read this before you design a lamp, a gauge, a button or a warning, and again before the first try with the real game. What a real game sent and answered with two ships, where it differs from what the names suggest, and what an app does about it.
order: 55
---
# What the real game sends

The other guides were written against the fake game. This one says what a real game did.

**Where it comes from.** An app built with SC Blackbox, on the SDK's release sc-5.0.4, ran
against a real game on 2026-12-24. The app connected to the game itself, not through this
server. Its player sat at the PC and asked for the presses. Two small fighters were
flown, one of them landed and started from cold too, and one quantum travel was made.
Nobody tried a large ship, a ground vehicle, a turret, mining, salvage, refuelling, combat, a
passenger seat or a cutscene.

**How to use it.** These are observations, no promises: another ship or the next patch can
differ. Design for them, and let telemetry decide. Nothing here allows an app to act by
itself: one press by the player sends one action (guide `actions`).

## Five things to get right first

1. **`OK` means the game took the press. It does not mean something changed.** Show what
   telemetry reports. When nothing changed after about 4 seconds, say so: "The game said OK,
   but nothing changed."
2. **For an on/off system, read `active`, not `enabled`.** See "Switches", below.
3. **`speed` is not the ship's speed during quantum travel.** See "Quantum travel".
4. **Some controls work only in one master mode, or only on foot.** Say which one, before or
   after the press, in place of "failed".
5. **A reading can disappear at any moment** because the ship lost power, was left or was
   destroyed. Show "—", never the last value as if it were live.

## Switches: `enabled` and `active`

Twelve flight settings are an `Availability`, with `enabled` ("installed and can be toggled")
and `active`. In a flying ship eleven of them arrived like this. Nobody looked at the twelfth,
`ifcs_proximity_assist_landing`.

| Settings | On | Off |
|---|---|---|
| `ifcs_coupled`, `ifcs_g_safe`, `ifcs_gravity_compensation`, `ifcs_speed_limiter`, `ifcs_wind_compensation`, `ifcs_cruise_mode` | both true | **both false** |
| `ifcs_core`, `ifcs_stability`, `ifcs_esp`, `ifcs_proximity_assist`, `ifcs_command_behaviour` | both true, or `active` false | `enabled` stayed true all the time |

So `enabled: false` does not prove that a control is missing: a switched-off speed limiter
looks the same. Do not grey out its button and do not write "not installed". Take the lamp from
`active` alone, and leave the button usable.

The settings of the first row followed their action within 0.05 to 0.25 seconds. For the
second row the game answered `OK` and no reading changed.

## Actions: what followed `OK`

The real game listed 191 actions. The fake game's 194 also have `foip_pushtotalk`,
`foip_pushtotalk_proximity` and `v_master_mode_set_stealth`. No action on the list fires a
weapon, launches countermeasures, picks a target or moves shield power between the sides.

| Actions | What followed |
|---|---|
| The toggles of the settings in the first row above, `v_lights`, light amplification, gimbals, staggered fire, precision lines, the pips, magnified UI, advanced HUD | The reading changed within 0.25 seconds. |
| `v_toggle_landing_system`, `v_deploy_landing_system`, `v_retract_landing_system` | 3.4 seconds, with `DEPLOYING` or `RETRACTING` in between. |
| `v_open_all_doors`, `v_close_all_doors` | 0.5 to 0.9 seconds. |
| `v_power_toggle`, `_thrusters`, `_weapons`, `_shields`, and the one-way `v_power_set_…` | See "Power" and "Shields". |
| `v_master_mode_set_nav`, `v_master_mode_set_scm`, the cycle | The mode changed within 0.3 seconds. `spooled` was false for up to 5 seconds on the way to NAV, 0.3 to SCM. |
| `v_operator_mode_cycle_forward` and `_back`, `v_set_scan_mode`, `v_set_guns_mode` | `operator_mode` changed within 0.2 seconds, in SCM. |
| `v_ifcs_reset_gmeter_max` | `g_meter.max` fell back. After a spawn it had read 186 G: do not raise an alarm from it. |
| `v_starmap`, `v_invoke_ping`, `v_atc_request`, `v_vtol_toggle`, `mobiglas` | It happened in the game, and no reading tells you. |
| The lock actions for doors and ports, `v_ifcs_speed_limiter_up` and `_down`, `v_transform_cycle`, `v_toggle_docking_request`, `v_flightready`, `v_target_hail`, a mode the ship has no equipment for | No reading changed. |
| Seated in the pilot's seat: flashlight, helmet, gestures. Outside scan mode: the scan focus. | `MAP_INACTIVE` |

What an app does with this:

- **A control without a reading stays a button.** Write "No status from the game" on it, not
  "off".
- **Let a moving part come to rest.** A press while the doors or the gear still move can have
  no effect or only part of one. Show the movement, keep showing telemetry, and leave the next
  press to the player.
- **`MAP_INACTIVE` needs a reason.** "Not available right now. Some buttons only work on foot,
  others only in your ship."
- **Quantum travel took one plain press**: `v_toggle_qdrive_engagement` without `hold_ms`. CIG's
  published list does not mark it as holdable. An app can ask the player to hold its own button
  before it sends the press, as a guard against a slip.

## Power

`vehicle.state.power` has nine values, and "the ship is on" is none of them.

- A ship that its pilot had just entered, still off, sent powerplants, coolers and life
  support as true. Switched off in flight, all nine were false. So `powerplants` alone does
  not say that the ship is on. Look at engines, sensors and shields too.
- After `v_power_toggle` off and on again, **the engines stayed off** until they were switched
  on by themselves. Tell the player.
- From cold, the groups came one after the other within 2 seconds: sensors, shields and
  weapons, then engines. Show each as it comes.
- With the engines off, `quantum_fuel` was absent and `hydrogen_fuel` was 0. A zero there is no
  empty tank: show "—", and give no fuel warning.
- `gravity_generators` was false in both fighters, all the time. A group that is off is not
  always a fault.

## Shields

- NAV mode switches the shields off: generators and emitters read false, and the level fell
  from 100 % to 0 in about 4 seconds.
- The weapons do not fire in NAV mode either, and here no reading says so: `power.weapons` stays
  as it was. Take it from the master mode, and say: "Shields and weapons do not work in NAV
  mode."
- Back in SCM they come on by themselves, and the level climbs. It took between 2 and 17 seconds.
- After their power was switched on in SCM, the level waited 8 seconds at 0, then rose about
  5 % a second. A level of 0 with the generators on is a shield that recharges.
- **Do not send `v_power_toggle_shields` in NAV.** The game answers `OK`, nothing can be seen,
  and the shields may stay empty when the ship is back in SCM. Say: "Shields do not work in NAV
  mode. Switch Master Mode to SCM first."

## Warning lamps (annunciators)

- In a healthy ship in SCM, `wpn` was `MINOR_ON` the whole time, and on one of the ships `shld`
  too. A steady minor lamp is no news. Name a caution once, when it comes on or gets worse, and
  not again each time a screen opens.
- `shld` was `MAJOR_ON` while the level was 0, also while it recharged.
- `prox` was `MAJOR_ON` for 1.2 seconds at each take-off, and `thr` for half a second when the
  power came on.
- `qdrv` was `OFF` in SCM and `NOMINAL` in NAV.
- During quantum travel `thr` was `MAJOR_ON` for the first 65 and the last 10 seconds of 161.
  Give no thruster warning while the state is `ALIGNING` or `TRAVELING`.

## Quantum travel

One travel of 24.18 million km (24.18 Gm), 161 seconds:

| Moment | What was sent |
|---|---|
| In NAV, aimed at the target | `IDLE`, `spool_ratio` 1, `calibration_ratio` 1. No destination, no time, no distance. |
| The press | `ALIGNING`, with the destination |
| 1 to 2 seconds later | `TRAVELING`, with `eta_seconds` and `remaining_distance_m` |
| On the way | **`speed` kept the last value from before the travel**, 191 m/s. In an earlier session it was 0. |
| Arrival | `IDLE`, `COOLDOWN` 0.6 seconds later, `speed` 0. The new place came 3 seconds after that, and `quantum_fuel` fell in one step. |

- **Measure the speed yourself**: how much `remaining_distance_m` fell, divided by the time it
  took, over about one second. `header.game_time_unix_ms` is the clock for it. Until you have
  half a second of way, show "—" or a word such as "QUANTUM". The SDK's catalog shows `speed` as
  it is sent. The example `phone-dashboard` measures it: `QuantumSpeed` in its file
  `src/dashboard-model.ts`.
- This ship took about 11 seconds to reach 0.52 of the speed of light, went on at 0.52 to
  0.57, and slowed down for about 11 seconds. **A ship can carry another drive with another
  speed and other ramps.** Write none of these numbers into an app.
- `eta_seconds` counted the ramps in: time gone and time left always made 161.4 to 161.5
  seconds. Show it as it is. Do not work out a time from the distance and the speed.
- Leave room for the numbers: 157,000 km/s, or 0.52 c.

## Altitude and place

- `radar_altitude` is not marked `optional`. In space it held the largest number a `float` has.
  Treat such a value as absent.
- On the ground it read 2.6 m, and it was gone one second after take-off from a station.
- `altitude` was absent far from any planet. `heading` tells the player nothing there.
- `vtol` and `transformation` were absent on both fighters, although one of them has a control
  for VTOL that works.

## When the ship is lost, and when the game goes away

- After `v_self_destruct` no reading said that the countdown runs. The ship was destroyed about
  11 seconds later, `vehicle` was gone 0.1 seconds after that, and 42 seconds later every part
  was gone for about 5 seconds, until the player stood on foot again. An app must take all of
  it calmly: no error, no old values.
- **Local Services Access** is the game's setting for who may connect. Back from External to
  Local Only, every app on another device lost its connection at once. When it was External
  again, all came back by themselves. Name the setting in your message when a game on another
  computer does not answer.
- When the player clicks **Regenerate** beside the passphrase, the next try gets
  `UNAUTHENTICATED`. Ask for the new one, and never try the old one again.

## Before the first try with the real game

The person sits at the PC, in a ship they can afford to lose, away from other players. Then:

1. Compare the readings with the game's own display, first with actions switched off.
2. Press one harmless control, such as the lights. Look at the game, at the reading, and at
   what the app says.
3. Go on with one control at a time, once in SCM and once in NAV.
4. Switch the ship's power off and on. Leave the seat. Make one quantum travel.
5. Leave ejecting, self-destruct and dropping cargo to the end, or out. Each needs the
   player's own word.

The fake game cannot show most of this page. It answers `OK` and changes no reading, so your
"nothing changed" message can be tried with it at any time. To try the rest, send it frames of
your own: `frames: "json"` (guide `testing`).
