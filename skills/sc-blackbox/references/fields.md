---
title: The field catalog and how to format values
summary: Read this before you show a value to the player. The SDK's catalog of 138 fields, how it reads and formats a value, its limits for warnings, and what to do in a language that has no catalog.
order: 40
---
# The field catalog and how to format values

The SDK has a catalog of 138 values a tool can show, the crate `sc-field-catalog`. Each
entry says where the value is in a frame, what to call it, its unit, when it is a warning,
and how to turn the number into text. "Use it instead of reading the frame fields yourself:
your tool then shows the same values as the Telemetry Viewer and StarDeck." (SDK,
`docs/rust-crates.md`, lines 231 to 233)

`telemetry_field_catalog` searches the catalog. `telemetry_fields` reads values through it
from this server's connection, so you see the exact text the SDK makes.

## One entry

`telemetry_field_catalog` with `query: "fuel"` and `details: true` answers, for one of its
two fields:

```
"id": "h2_fuel", "label": "H2 FUEL", "long_label": "Hydrogen Fuel", "unit": "%",
"kind": "ratio01", "kind_means": "a fraction from 0 to 1, usually shown as a percentage",
"source": { "path": "vehicle.state.flight.instruments.hydrogen_fuel" },
"access": { "kind": "read_only" }, "reads": "f32", "is_textual": false,
"precision": 0, "transform": { "multiply": 100.0 },
"low_limits": { "warning": 50.0, "danger": 20.0 }, "high_limits": null,
```

| In the answer | What it is |
|---|---|
| `id` | The stable name. Use it in your code, not the path. |
| `label` | 8 characters or fewer, for a small key. `long_label` is the full name. |
| `kind` | `scalar` (a number), `ratio01` (a fraction from 0 to 1), `gauge` (a current value with a maximum; the text shows the current one), `enum` (a word), `bool` (`ON` or `OFF`), `count` (a whole number, thousands grouped with commas). |
| `source.path` | Where the value is in the frame. |
| `access` | `read_only`, or the action that changes the field: `toggle` with one action, or `cycle` with one action for each direction. |
| `low_limits`, `high_limits` | The limits: `warning`, `danger`, `critical`, each optional. |

In the Rust crate the same parts are the fields of `FieldDef`. The kinds are `Kind::Scalar`
and so on, the access is `Access::ReadOnly`, `Toggle` or `Cycle`, and the limits are `low`
and `high` (SDK, `crates/sc-field-catalog/src/lib.rs`, lines 44 to 95 and 222 to 266).

## Read, then format

In Rust (`docs/rust-crates.md`, lines 235 to 243, and the example at the top of
`crates/sc-field-catalog/src/lib.rs`):

```rust
use sc_field_catalog::{field, format, Surface, NO_DATA};

let def = field("alt").expect("the id is in fields.toml");
// `None` means that the frame has no data for the field. It doesn't mean zero.
let text = def
    .read(frame)
    .map_or(NO_DATA.to_owned(), |value| format(def, value, Surface::Title));
```

- `def.read(&frame)` returns the value, or `None`. "A `None` doesn't mean zero. Show
  `NO_DATA` (`—`) for it."
- `format(def, value, surface)` makes the text. "Don't format the value again in your own
  code." (line 253)

The surface says how much room there is (`docs/rust-crates.md`, lines 245 to 249):

| Surface | Text | Seen with speed 100 m/s |
|---|---|---|
| `Title` | "Full text. A number shows its unit, except a scaled number such as `12.5k`." | `360.0 km/h` |
| `Touch` | "The same text as `Title`." | `360.0 km/h` |
| `Key` | "Compact text for a small display, such as a Stream Deck key, with no unit except `%`. Long words change to their short forms." | `360` |

## The rules, in order

The formatter applies a field's rules in this order (SDK,
`crates/sc-field-catalog/fields.toml`, lines 23 to 24):

```
sentinel -> transform -> deadband -> summarize -> precision -> unit
```

- **sentinel**: a raw value that stands for "unknown" is shown as a fixed text.
  `zero_sentinel` does this for zero, on fields where zero means "we do not know".
- **transform**: a multiplier. Speed is sent in m/s and shown in km/h (times 3.6). Fuel is
  sent from 0 to 1 and shown in percent (times 100).
- **deadband**: values this close to zero are shown as zero.
- **summarize**: a large number is shortened, such as `14.9k`; or a named rule prints a
  duration (`m:ss`) or a distance in the game's own units.
- **precision**: the number of decimals.
- **unit**: added last, after one space: `3.4 G`, `263.9 km/h`. A unit that starts with `°`
  or `%` follows the number with no space: `291.0°`, `96%`. A number that summarize
  shortened, such as `14.9k`, gets no unit, and on the surface `Key` only `%` is added
  (SDK, `crates/sc-field-catalog/src/format.rs`, lines 190 to 197).

An enum value the catalog does not know is shown as `UNKNOWN`, "NEVER as the zero member's
meaning" (`fields.toml`, line 33).

## Limits, for warnings and colours

"`low` and `high` are a gauge's default thresholds, in the units shown (after `transform`)
... `low` trips at or below, `high` at or above." (`fields.toml`, lines 54 to 55)

So hydrogen fuel, with `low = { warning = 50, danger = 20 }`, is a warning at 50% or below
and danger at 20% or below. Compare with the shown number (percent), not the raw one
(0 to 1). `telemetry_fields` with `ids` gives the shown number as `value` and the raw one
as `raw`, and adds `limit` to a value that crossed one.

## Fields that an action changes

A field with the access `toggle` or `cycle` names the action that changes it. This ties a
button to its lamp: send the action, then read the field.

`telemetry_field_catalog` with `access: "toggle"` lists them, for example:

```
{ "id": "gear", "label": "Landing Gear", "kind": "enum",
  "path": "vehicle.state.flight.state.gear",
  "access": { "kind": "toggle", "action": "v_toggle_landing_system", "invert": false,
              "note": "The action flips the field." } }
```

`invert: true` means the action names the opposite of what the field reads: the field
`ifcs_coupled` reads "coupled", and its action toggles "decoupled" (`lib.rs`, lines 82 to
83).

The game's own list of actions still decides what can be sent (guide `actions`).

## In a language without the catalog

The catalog is a Rust crate. In TypeScript, Go, Python or C# there is none, so you repeat
the rules for the values you show. Do it this way, so that your texts match CIG's tools:

1. Look each value up with `telemetry_field_catalog` and `details: true`. Copy its
   transform, precision, unit, limits and words.
2. Write one small function per kind of text, not one per screen.
3. Test your texts against the SDK's. Start the fake game, read the same frame with
   `telemetry_fields` and with your client, and compare. The example
   `examples/phone-dashboard` does this in its tests for every value it shows (guide
   `building-apps`, "Where the example's files are").

Four things to check, each seen with the SDK's formatter through `telemetry_fields`:

- Speed is shown in km/h. The frame has m/s: 277.75 m/s shows as `999.9 km/h`.
- The space before the unit: the heading shows as `291.0°` and hydrogen fuel as `96%`,
  with none, but the G-force as `3.4 G`, with one.
- The compact form of that speed, on the surface `key`, is `1000`.
- A value exactly half-way rounds to the even digit: an altitude of 2.5 m shows as `2 m`,
  and a radar altitude of 3.5 m shows on a key as `4`.

`telemetry_client_constants` shows a few of the catalog's number forms under
`field_catalog_numbers`: `fixed_point(1234567.891, 2, true)` gives `1,234,567.89`, and
`short(1234567, None)` gives `1.23M`.

## What the catalog does not cover

Not every field of a frame has an entry. The events part has none, for example. For those,
read the frame yourself: `sdk_describe` gives each field's type, unit and whether it can be
absent (guide `frames`).
