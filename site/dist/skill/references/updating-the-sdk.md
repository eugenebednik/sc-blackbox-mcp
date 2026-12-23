---
title: Updating to a new SDK release
summary: Read this only when you work on SC Blackbox itself and CIG released a new version of its SDK. How to find out, see what changed, copy CIG's files and pin the crates to the new release, check everything, and release this project again.
order: 80
---
# Updating to a new SDK release

This guide is for people and agents who work on SC Blackbox itself. If you are building
an app, you do not need it: the guide `versions` says how an app moves to a new release.

CIG publishes its SDK in releases. Each release has a tag, `sc-` and a version, such as
`sc-5.0.4`. Everything this project takes from the SDK comes from one release:

- the copies of CIG's documents and schema files in `sdk/<tag>/`, which the server serves
  and compiles;
- CIG's four Rust crates, which `Cargo.toml` pins to the tag;
- the copies of the schema files in each example under `examples/`, and in the skill.

Moving to a new release means moving all of them at once, in one pull request. This guide
has every step, with the command to type and what it prints at its end. If the new release
also brings a new API, this move comes first, and the guide `adding-an-api` second, in a
pull request of its own.

The guide was followed from start to end on macOS on 2026-12-18, in a working copy of the
repository, moving from `sc-5.0.4` to `sc-5.0.4` again, because no newer release existed.
The outputs below are from that run, unless a step says otherwise. To see what a real move
changes, steps 2 to 8 were also followed in a throwaway copy moving back to `sc-5.0.3`, the
release before. Nothing was run on Windows or Linux.

## Before you start

You need what `docs/development.md` lists: Rust, `protoc`, Git, Python 3 and Node.js 22.18
or newer. You also need `curl`, `unzip` and `shasum`, which macOS has, and the internet.

Start on a branch of its own, made from the newest `main`, with the new tag in its name:

```
git switch -c sdk-sc-5.0.5
```

```
Switched to a new branch 'sdk-sc-5.0.5'
```

Nothing may be changed yet: `git status --short` must print nothing.

Then, in the same terminal at the top of the repository, give three names that the later
steps use. `OLD` is read from `Cargo.toml`. Type the new tag for `NEW`. `WORK` is a new,
empty folder outside the repository, for what you download:

```
OLD="$(sed -n 's/^sc-telemetry-proto = .*tag = "\([^"]*\)".*/\1/p' Cargo.toml)"
NEW=sc-5.0.5
WORK="$(mktemp -d)"
echo "from $OLD to $NEW"
```

```
from sc-5.0.4 to sc-5.0.4
```

Keep this terminal open until the end. The commands work in bash and in zsh. If you close
the terminal, give the three names again, and do step 2 again: `WORK` is then a new, empty
folder.

## 1. Find out that there is a new release

Three ways, from the least work to the most:

- **The weekly check.** Each Monday the workflow `.github/workflows/sdk-watch.yml` compares
  CIG's newest release with the tag in `Cargo.toml`. When CIG's is newer, it opens an issue
  titled `New SDK release: sc-5.0.5`, with the steps of this guide as a checklist. It opens
  one issue for each release, never a second.
- **The same check by hand**, at the top of the repository:

  ```
  node scripts/ci/sdk-watch.mjs
  ```

  ```
  Cargo.toml pins CIG's crates to sc-5.0.4.
  CIG's newest release is sc-5.0.4, published on 2026-12-18.
  Crates in sc-5.0.4: sc-field-catalog, sc-telemetry-client, sc-telemetry-mock, sc-telemetry-proto. The server uses each of them.
  Schema packages in sc-5.0.4: sc.game.telemetry.v1. The server covers each of them.
  Nothing to do: this project is on CIG's newest release and covers all of it.
  ```

  When CIG's release is newer, the last lines start with `To do:` and name this guide. They
  also name every reading, every value of a state and every action that the new release adds,
  each of which step 6 adds to the fake game. The issue of the weekly check lists the same
  names. CIG's full list of actions comes from elsewhere: see
  [the last part of this guide](#when-only-cigs-list-of-actions-is-new).
- **CIG's own list.** The releases are at
  <https://github.com/cig-oss/starcitizen-sdk/releases>. The tags, with no browser:

  ```
  git ls-remote --tags https://github.com/cig-oss/starcitizen-sdk
  ```

  It prints two lines for each tag. The newest release is the highest number. The last four
  lines on 2026-12-18:

  ```
  c2ad7669f50951253dd1bc058abd28b18edbf0ad	refs/tags/sc-5.0.3
  2c75e26e704ef9e781f5554630f9826b2fdeb732	refs/tags/sc-5.0.3^{}
  f4914974f3db49ba12dbe323d1e8f0a205019339	refs/tags/sc-5.0.4
  6142464dc436238ea2b69ba714de5605272742ea	refs/tags/sc-5.0.4^{}
  ```

A release marked "Pre-release" on CIG's page is left out by the weekly check. Move to one
only when the person who maintains this project asks for it.

## 2. Get the release, and check it

First fetch CIG's repository, with every release in it. Step 3 compares two releases in it:

```
git clone --quiet https://github.com/cig-oss/starcitizen-sdk "$WORK/cig"
git -C "$WORK/cig" rev-parse "$NEW^{commit}"
```

The first line prints nothing. The second prints the commit of the new release. Step 6
checks that `Cargo.lock` names the same one.

```
6142464dc436238ea2b69ba714de5605272742ea
```

Then download the release's archive and CIG's checksum file, check the archive, and unpack
it:

```
curl -fsSL -o "$WORK/starcitizen-sdk-$NEW.zip" "https://github.com/cig-oss/starcitizen-sdk/releases/download/$NEW/starcitizen-sdk-$NEW.zip"
curl -fsSL -o "$WORK/SHA256SUMS" "https://github.com/cig-oss/starcitizen-sdk/releases/download/$NEW/SHA256SUMS"
(cd "$WORK" && shasum -a 256 -c SHA256SUMS)
unzip -q -d "$WORK" "$WORK/starcitizen-sdk-$NEW.zip"
SDK="$WORK/starcitizen-sdk-$NEW"
```

Only the check prints something. It must say `OK`:

```
starcitizen-sdk-sc-5.0.4.zip: OK
```

If it says `FAILED`, stop: the download is not what CIG published. Download it again.

If `curl` says `The requested URL returned error: 404`, the release has no archive: CIG's
release `sc-5.0.1` has none, for example. Take the files from the tag instead, and say so in
step 5:

```
git -C "$WORK/cig" archive --prefix="starcitizen-sdk-$NEW/" "$NEW" | tar -x -C "$WORK"
SDK="$WORK/starcitizen-sdk-$NEW"
```

Both lines print nothing. For `sc-5.0.4` the archive and the tag held the same files, except
the folder `bin/`, which only the archive has: CIG's viewer as a ready program.

Last, read which game version the release is for:

```
cat "$SDK/SDK_VERSION.md"
```

```
# SDK version

| Item | Value |
|---|---|
| Game version | Star Citizen Alpha 5.0.0 |
| Telemetry schema | `sc.game.telemetry.v1` |
| Rust crates | 0.2.0 |
| Telemetry Viewer | 0.2.0 |
...
```

## 3. See what changed

The guide `versions` says what may change between two releases, in the words of CIG's
`SCHEMAS.md`: fields can be added, deprecated and removed inside one schema version, and a
new package version breaks clients. Now see what did change. List every file that differs
between the two releases:

```
git -C "$WORK/cig" diff --name-status "$OLD" "$NEW"
```

It prints one line for each file: `A` added, `M` changed, `D` removed, `R` moved. In the run
for this guide it printed nothing, because both tags were the same. Between `sc-5.0.3` and
`sc-5.0.4` it printed:

```
M	README.md
M	crates/sc-field-catalog/build.rs
M	crates/sc-field-catalog/fields.toml
M	crates/sc-telemetry-client/examples/quickstart.rs
M	crates/sc-telemetry-client/src/auth.rs
M	crates/sc-telemetry-client/src/conn.rs
M	crates/sc-telemetry-client/src/lib.rs
M	crates/sc-telemetry-client/src/stream.rs
M	crates/sc-telemetry-client/tests/integration.rs
M	crates/sc-telemetry-mock/src/lib.rs
M	crates/sc-telemetry-mock/src/state.rs
A	docs/images/telemetry-options.png
M	docs/rust-crates.md
M	docs/telemetry-service.md
M	docs/telemetry-viewer.md
M	tools/telemetry-viewer/src-tauri/src/grpc.rs
M	tools/telemetry-viewer/src/launch.ts
M	tools/telemetry-viewer/src/passphrase.ts
```

Then look at the changes that matter most, one part at a time. Each command prints the
changed lines, with `-` before an old line and `+` before a new one, and prints nothing when
that part did not change:

```
git -C "$WORK/cig" diff "$OLD" "$NEW" -- '*.proto'
git -C "$WORK/cig" diff "$OLD" "$NEW" -- SDK_VERSION.md SCHEMAS.md LICENSE NOTICE
git -C "$WORK/cig" diff "$OLD" "$NEW" -- crates/sc-telemetry-client/src crates/sc-field-catalog/fields.toml
```

The schema files did not change in any release from `sc-5.0.0` to `sc-5.0.4`. Between
`sc-5.0.3` and `sc-5.0.4` the third command showed, among other lines, a new text of
`PASSPHRASE_HINT` in `crates/sc-telemetry-client/src/auth.rs`, a text that the examples
copy.

Last, list the crates and the schema packages of the new release:

```
ls "$SDK/crates"
grep -rh --include='*.proto' '^package ' "$SDK" | sort -u
```

```
sc-field-catalog
sc-telemetry-client
sc-telemetry-mock
sc-telemetry-proto
package sc.game.telemetry.v1;
```

`Cargo.toml` names the crates that the server uses, and `sdk_overview` lists under
`schema_packages` the packages it covers. Today these are the four crates above and
`sc.game.telemetry.v1`.

Now sort what you found. Write the list into the pull request's description, so that a
reviewer sees it too.

| What changed | What it means | What to do |
|---|---|---|
| A schema file gained a message, a field, an enum value or a call | Added. Nothing breaks. | Add each field and each enum value to the fake game: step 6 says where, and the tests fail until it is done. `sdk_reference_search` and `sdk_describe` know it without more work. If a guide or a tool should use it, that is a change of its own, after the move. |
| CIG names an action that it did not name before, in `fields.toml` or in a comment | Added. Nothing breaks. | The fake game lists it by itself when the field catalog binds it to a field. Add any other one: step 6. |
| A schema file changed a comment, a name or a type | Changed. | Look for each name in this project: `git grep -n NAME`. The build and the tests show what breaks (step 10). |
| A schema file lost a field, or reserved its number | Removed. Code that reads it no longer compiles. | The same as above. A guide that names the field must change too. |
| A new package version of an API the server covers, such as `sc.game.telemetry.v2` | A change that breaks every client. | Stop and open an issue first. This has not happened yet, and no step here covers it. |
| A new schema package under another name, or a new folder under `crates/` | A new API. | Finish this move first. Then follow the guide `adding-an-api`, in a pull request of its own. |
| A crate's code: `crates/*/src/`, `fields.toml` | Changed. | The program builds against it (step 6). The examples copy its numbers (step 7). The guides `connection` and `fields` quote it. |
| One of CIG's documents that the server serves (the list in step 4) | Changed. | Nothing for the copy itself. The guides quote these documents by line: step 8. |
| `LICENSE` or `NOTICE` | Changed. | Read the whole new licence before you go on. If it no longer allows what this project does, stop and tell the person who maintains it. Step 8 says what else follows. |
| Files that nothing here copies: `tools/`, `assets/`, `docs/telemetry-viewer.md` | Changed. | The guide `cig-tools` quotes CIG's viewer with file and line. Check those quotes. |

## 4. Copy CIG's files into the new folder

`sdk/<tag>/PROVENANCE.md` lists every file that this project copies from the SDK. Write that
list into a file, and count it:

```
git show "HEAD:sdk/$OLD/PROVENANCE.md" | sed -n 's/^| `\([^`]*\)` | `[0-9a-f]\{64\}` |$/\1/p' > "$WORK/files.txt"
wc -l < "$WORK/files.txt"
```

```
      11
```

If step 3 found a new document or schema file of an API the server covers, and the server
should serve it, add its path to `$WORK/files.txt`. If the new release no longer has a file
of the list, take it out. Step 6 says what changes in the code for each.

Then remove the old folder, and copy the files of the new release, each under the path it
has in the SDK:

```
git rm -r -q "sdk/$OLD"
while read -r file; do mkdir -p "sdk/$NEW/$(dirname "$file")" && cp "$SDK/$file" "sdk/$NEW/$file"; done < "$WORK/files.txt"
```

Both lines print nothing. A line `cp: ...: No such file or directory` names a file that the
new release does not have.

The old folder goes. The server serves one release, the build compiles the schemas of one
release, and `tests/skill_copies.rs` fails when `sdk/` holds two folders that start with
`sc-`. Git keeps the old files in the history. The folder `stardeck-<tag>` stays: the last
part of this guide is about it.

Copy every file as it is. Do not correct a typo, change a line ending or reformat anything:
`.gitattributes` keeps Git from changing the line endings under `sdk/`, and a test compares
each copy with CIG's file byte for byte.

## 5. Write the folder's PROVENANCE.md

`PROVENANCE.md` is the one file in the folder that this project writes. It says where the
copies come from, with the SHA-256 of each. Start from the old one, with the new tag in it:

```
git show "HEAD:sdk/$OLD/PROVENANCE.md" | sed "s/$OLD/$NEW/g" > "sdk/$NEW/PROVENANCE.md"
```

Then print the rows of its table for the new copies:

```
(cd "sdk/$NEW" && while read -r file; do printf '| `%s` | `%s` |\n' "$file" "$(shasum -a 256 "$file" | cut -d ' ' -f 1)"; done < "$WORK/files.txt")
```

```
| `LICENSE` | `0c8c5653507da2702ba365acb91acfc7faa9aba90262e61e332877b484e52cfa` |
| `NOTICE` | `2768e0b52437138d59fc10339c6837956302ba7eb9d89cd0b0b38fa206da678f` |
...
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto` | `52d0aa4ed484207633dca653a7a72a3fbc09ceac88e0cec52b2a4676f3c22eca` |
```

Open `sdk/$NEW/PROVENANCE.md` and put these rows in place of the rows of its table. Then
read the whole file once:

- It names the archive the files were taken from. If you took them from the tag in step 2,
  say that instead.
- "What was not copied" lists what this project leaves out. Correct it when step 3 found
  files added or removed. In the move back to `sc-5.0.3`, it named
  `docs/images/telemetry-options.png`, which that release does not have.
- Leave the last section, "Updating to a new SDK release", as it is.

Check that the table and the files agree:

```
(cd "sdk/$NEW" && sed -n 's/^| `\([^`]*\)` | `\([0-9a-f]\{64\}\)` |$/\2  \1/p' PROVENANCE.md | shasum -a 256 -c)
```

It prints one line for each file, and each must end in `OK`:

```
LICENSE: OK
NOTICE: OK
...
crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto: OK
```

Then put the folder into the next commit, and look at what Git sees:

```
git add sdk
git status --short sdk
```

With the same tag it printed nothing. In the move back to `sc-5.0.3` it printed one line for
each file, such as:

```
R  sdk/sc-5.0.4/LICENSE -> sdk/sc-5.0.3/LICENSE
```

## 6. Point the program at the new release

Four places in the code name the release. List them:

```
git grep -n -F "$OLD" -- Cargo.toml build.rs src
```

```
Cargo.toml:27:sc-telemetry-client = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
Cargo.toml:28:sc-field-catalog = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
Cargo.toml:29:sc-telemetry-mock = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
Cargo.toml:30:sc-telemetry-proto = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
build.rs:28:    proto_root: "sdk/sc-5.0.4/crates/sc-telemetry-proto/proto",
src/api.rs:117:    /// The SDK release the schemas and documents were copied from, such as `sc-5.0.4`.
src/telemetry/mod.rs:77:pub const SDK_RELEASE: &str = "sc-5.0.4";
src/telemetry/mod.rs:87:        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/sdk/sc-5.0.4/", $path))
```

Change the tag in each of these lines. The four crates must have the same tag. When you are
done, the same command prints nothing.

If step 4 added or removed a file:

- A schema file: add it to, or take it from, `files` in `SCHEMA_SETS` in `build.rs`.
- A document: add a `Document` to, or take one from, `documents()` in
  `src/telemetry/mod.rs`. Every copied file is served as a document, and
  `tests/reference.rs` fails when one is not.

Then build once without `--locked`, so that Cargo writes the new release's commit into
`Cargo.lock`:

```
cargo build
```

It ends with a line that starts with `Finished`. Then look at what changed in the lock file,
and at the commit it now names:

```
git diff --stat Cargo.lock
grep -m 1 "starcitizen-sdk?tag=$NEW" Cargo.lock
```

```
source = "git+https://github.com/cig-oss/starcitizen-sdk?tag=sc-5.0.4#6142464dc436238ea2b69ba714de5605272742ea"
```

The part after `#` must be the commit that step 2 printed. `git diff --stat` printed nothing
here, because nothing changed. In the move back to `sc-5.0.3` it printed
`1 file changed, 4 insertions(+), 4 deletions(-)`: the four lines of CIG's crates. When a new
release needs other versions of the crates it depends on, more lines change. Read them:
step 10 checks the licence of every crate that came in or changed.

If the build fails, the Rust interface of CIG's crates changed. Each error names a file and
a line in `src/`: change the code there, and look at what changed in the crate with
`git -C "$WORK/cig" diff "$OLD" "$NEW" -- crates/`. In the move back to `sc-5.0.3`, the
build stopped with six errors in `src/telemetry/mock.rs`: the mock of `sc-5.0.3` does not
have `ListActions::Hang` and `wait_for_trigger_calls`, which `sc-5.0.4` added. Also
`src/telemetry/constants.rs` lists every connection status of the SDK on purpose, so that a
new one stops the build until its meaning is written there.

Then add what is new to the fake game, so that people can build with it before they have it
in the game. Step 1 listed the names:

- **A reading or a value of a state**: give it data in `all_readings_frame` in
  `src/telemetry/scenario.rs`. That scenario carries everything that the schemas define. A
  test walks the schemas and names each one that is missing. When a flight or a person on
  foot would have it too, add it to those scenarios as well.
- **An action**: look for it in `sdk/stardeck-<tag>/actions.toml`, CIG's list of actions. The
  fake game has every action of that file already. One that is not there goes into
  `NAMED_ACTIONS` in `src/telemetry/mock.rs`. A test names the ones from the schema files and
  from the field catalog. The ones in the comments of `fields.toml` are only in the list of
  step 1, because the program does not carry that file.

```
cargo test --lib telemetry::
```

It ends with a line that starts with `test result: ok`.

## 7. Move the examples to the new release

Each of the two examples in `examples/` carries its own copy of four of CIG's files, with a
`PROVENANCE.md` of its own, in `sdk/<tag>/`. Move both:

```
for example in typescript phone-dashboard; do
  folder="examples/$example/sdk"
  git show "HEAD:$folder/$OLD/PROVENANCE.md" | sed "s/$OLD/$NEW/g" > "$WORK/$example-PROVENANCE.md"
  git rm -r -q "$folder/$OLD"
  mkdir -p "$folder/$NEW/crates/sc-telemetry-proto"
  cp "sdk/$NEW/LICENSE" "sdk/$NEW/NOTICE" "$folder/$NEW/"
  cp -R "sdk/$NEW/crates/sc-telemetry-proto/proto" "$folder/$NEW/crates/sc-telemetry-proto/"
  mv "$WORK/$example-PROVENANCE.md" "$folder/$NEW/PROVENANCE.md"
done
```

It prints nothing. The four rows of each example's table are the same as four rows of the
table in step 5. Print them:

```
grep -E '^\| `(LICENSE|NOTICE|crates/[^`]*\.proto)` \|' "sdk/$NEW/PROVENANCE.md"
```

```
| `LICENSE` | `0c8c5653507da2702ba365acb91acfc7faa9aba90262e61e332877b484e52cfa` |
| `NOTICE` | `2768e0b52437138d59fc10339c6837956302ba7eb9d89cd0b0b38fa206da678f` |
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto` | `85c348cc15324809d43e403554faf7ef18e73f792a7d3105b565582a6a8b1544` |
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto` | `52d0aa4ed484207633dca653a7a72a3fbc09ceac88e0cec52b2a4676f3c22eca` |
```

Put them in place of the rows in `examples/typescript/sdk/$NEW/PROVENANCE.md` and in
`examples/phone-dashboard/sdk/$NEW/PROVENANCE.md`. If the new release has a third schema
file in the same package, `cp -R` copied it too: give it a row of its own, and change the
number of rows that each example's test expects, in `examples/*/test/run.ts`.

Then the examples' code. Both examples have the same `src/telemetry-client.ts`, and a test
fails when the two differ. Change it in `examples/typescript`:

- the five lines that name the tag: `SDK_RELEASE`, `PROTO_ROOT` and three comments;
- each number whose comment names a file and a line of `crates/sc-telemetry-client/src/`,
  when step 3 showed that file changed: compare the number, the text and the line with the
  new file.

Then copy it to the other example:

```
cp examples/typescript/src/telemetry-client.ts examples/phone-dashboard/src/telemetry-client.ts
```

It prints nothing. `examples/phone-dashboard/test/run.ts` names the tag twice: change both.
`examples/phone-dashboard/src/format.ts` follows the formatting rules of
`crates/sc-field-catalog`: check it when step 3 showed `fields.toml` or that crate's code
changed. The examples' tests in step 10 compare the copies with `sdk/$NEW/`, and the numbers
with what the server reads from the new crates.

## 8. Change every other place that names the old release

```
git grep -n -F "$OLD" -- . ':!site/dist' ':!skills/sc-blackbox/references' ':!skills/sc-blackbox/assets' ':!Cargo.lock' ':!guides/general/updating-the-sdk.md'
```

It leaves out the built site and the copies in the skill, which step 9 writes again, and
this guide, whose outputs are from the runs it names. In the move back to `sc-5.0.3`, after
steps 4 to 7, it printed 55 lines in 23 files, of these kinds:

| Where | What to do |
|---|---|
| `tests/sdk_copies.rs`, `tests/reference.rs`, `tests/cli.rs`, `tests/fake_game.rs`, `tests/skill_copies.rs` | Change the tag. |
| `skills/sc-blackbox/SKILL.md`: the `sdk-release` in its front matter, and the copy commands | Change the tag. This file and `skills/sc-blackbox/references/sdk/README.md` are written for the skill, not copied, and a test checks that both name the release. |
| `README.md`, `LICENSING.md`, `CONTRIBUTING.md`, `deny.toml`, `.github/ISSUE_TEMPLATE/feature.yml`, both examples' `README.md`, `examples/phone-dashboard/src/format.ts`, and the guides `versions`, `building-apps`, `licence-checklist`, `connection`, `other-languages` and `cig-tools` | Change the tag where the text says which release this project uses. |
| `docs/tools.md`, `docs/usage.md`, `docs/install.md` | These show what the program printed. Run the same command again and copy its new answer. `docs/development.md` says how for `docs/tools.md`. |

Some things change with the SDK without naming its tag. Look at them for each file that step
3 listed as changed:

- **Quotes with a line number.** The guides quote CIG's files with their lines, such as
  "(SDK, `SCHEMAS.md`, lines 15 to 17)". For each changed document, list the quotes and
  compare each with the new file:

  ```
  git grep -n -F 'docs/telemetry-service.md' -- guides docs README.md
  ```

- **Counts.** The documents say how many values the field catalog has (138) and how many
  actions the fake game lists (194). If step 3 showed `fields.toml` or the mock changed, ask
  the server in step 10 and correct each count.
- **Sentences about what the SDK does.** `src/telemetry/constants.rs` and the guides
  `connection`, `passphrase` and `fields` describe the client's behaviour, checked against
  one release. Read them again where step 3 showed a change in the crate they describe.
- **CIG's licence.** When `LICENSE` changed: `deny.toml` holds a hash of it, which its
  comment says how to renew after you read the new licence. The guide `licence-checklist`
  and `LICENSING.md` quote the licence by line: compare every quote.

## 9. Write the copies and the site again

The skill carries copies of the guides, of CIG's schema files with CIG's licence and notice,
and of the example `phone-dashboard`. Write them again from their sources:

```
cargo test --test skill_copies -- --ignored write_the_copies
```

It ends with:

```
test write_the_copies ... ok
```

Then build the site, which is made from the documents and the skill:

```
node site/build.mjs
```

Its first line ends with `Nothing had changed.` when no document changed, as in the run for
this guide, and else counts the files it wrote anew:

```
Built site/dist: 94 files, 839 kB. Nothing had changed.
```

## 10. Run every check

The examples' tests and the check of the documents look for the program in `target/release`
first. An old build there would answer for the old release, so name the one you just built:

```
export SC_BLACKBOX_MCP="$PWD/target/debug/sc-blackbox-mcp"
```

It prints nothing. Then run what CI runs. Each ends as `docs/development.md` says:

```
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

`cargo fmt --check` prints nothing. `cargo clippy` ends with a line that starts with
`Finished`. Every line of the tests that starts with `test result:` says `ok` and
`0 failed`.

The examples, each in its own folder:

```
(cd examples/typescript && npm ci --ignore-scripts && npm run typecheck && npm test)
(cd examples/phone-dashboard && npm ci --ignore-scripts && npm run typecheck && npm test)
```

The last lines of each name the numbers. Every test must pass:

```
ℹ pass 26
ℹ fail 0
```

That is `examples/typescript`; `examples/phone-dashboard` said `pass 33`. Its tests also save
a picture of each state of its page in `examples/phone-dashboard/screenshots/`, and the
pictures come out a little different each time. When the page did not change, put the old
ones back:

```
git restore examples/phone-dashboard/screenshots
```

The documents and the site:

```
python3 scripts/check-docs.py
node scripts/ci/check-links.mjs
node scripts/ci/check-release-names.mjs
node scripts/ci/check-site.mjs
node --test scripts/ci/sdk-watch.test.mjs scripts/ci/actions-watch.test.mjs
```

Each ends with a line that says that everything matches, as `docs/development.md` shows,
and the last with `fail 0`.

Last, start the server as an agent does, and ask it which release it serves. The same
script plays the agent: it starts the program, calls the tools in order over MCP, and
prints each answer:

```
python3 scripts/check-docs.py --call sdk_overview telemetry_mock_start telemetry_connect '{"target": "mock"}' telemetry_fields '{"ids": ["speed"]}' telemetry_disconnect telemetry_mock_stop
```

```
--- sdk_overview {}
{
  "server": "sc-blackbox-mcp 0.1.0",
  ...
      "sdk_release": "sc-5.0.4",
...
--- telemetry_fields {"ids": ["speed"]}
{
  "from": "mock",
  ...
  "fields": {"speed": {"text": "0.0 km/h", "value": 0.0, "unit": "km/h"}},
...
```

`sdk_release` must be the new tag. The fake game of the new release must start, connect and
send a value.

CI also runs `cargo deny check` in the job `dependencies`: it checks the licences of the
crates that step 6 brought in. If you have cargo-deny, run it too. It was not run for this
guide.

## 11. Release a new version of this project

A new SDK release changes what the server answers, so it gets a new version of this
project. Raise the middle number, for example from `0.1.0` to `0.2.0`, in the line `version`
of `Cargo.toml`. Then run the test that names every other file with the version:

```
cargo test --test agent_files
```

It writes the version into `Cargo.lock`, and fails until each file has it:

```
Cargo.toml has version 0.2.0. Set it in these files too:
  .claude-plugin/plugin.json: "version" is "0.1.0"
  plugin.json: "version" is "0.1.0"
  gemini-extension.json: "version" is "0.1.0"
  skills/sc-blackbox/SKILL.md: metadata.version in the front matter
```

Set it there, write the copies and the site again (step 9), and run it once more.

Then open the pull request. Its title says what changes, such as "Move to CIG's SDK release
sc-5.0.5". Its description has the list from step 3, what you ran, and `Closes #` with the
number of the issue that the weekly check opened. `CONTRIBUTING.md` says how a change gets
in.

When it is merged, the person who maintains the project makes the release, as
`CONTRIBUTING.md` says under "How a release is made". The tag's message becomes the release
notes: name the new SDK release, the game version from `SDK_VERSION.md`, and what changed
for an app.

People then update their own copy as `docs/install.md` says under "Update": a new program,
and the skill written again. `sdk_overview` then names the new release. Apps that people
built keep their own copy of the schema files: the guide `versions` says how they move.

## The rules

- **CIG's files stay as CIG released them.** Never change a copy under `sdk/`, under
  `examples/*/sdk/` or under `skills/sc-blackbox/references/sdk/`. A correction belongs in a
  guide, with the file and the line it is about.
- **CIG's `LICENSE` and `NOTICE` lie beside every set of copies**, unchanged: in
  `sdk/<tag>/`, in each example's `sdk/<tag>/`, and in the skill's `references/sdk/`. Each
  release archive of this project carries them too: `scripts/ci/package.sh` takes them from
  `sdk/<tag>/`.
- **Every copy has a row with its SHA-256** in the `PROVENANCE.md` beside it. Tests fail
  when a copy and its row differ.
- **This project stays unofficial.** Every page keeps the line that says it is neither
  endorsed nor supported by Roberts Space Industries or Cloud Imperium Games. No name of
  CIG's goes into a name of this project, and no logo or artwork of CIG's into the
  repository.
- **A weakness is not written down here.** If you notice one in the SDK or the game while
  you compare, tell the person who maintains this project, and report it to CIG privately:
  `SECURITY.md` says where. Not in an issue, a commit or a guide.
- **One move, one pull request.** A new API comes after it, in a pull request of its own.

## What typically breaks, and where to look

The first three rows were seen in the runs for this guide. The others say what each check
compares, read from its code; they were not seen failing.

| What fails | Why | Where to look |
|---|---|---|
| `curl` says `404` in step 2 | The release has no archive, as `sc-5.0.1`. | Take the files from the tag (step 2). |
| `cargo build` stops with errors in `src/` | CIG's crates changed their Rust interface, as the mock between `sc-5.0.3` and `sc-5.0.4`. | Each error's file and line, and `git -C "$WORK/cig" diff "$OLD" "$NEW" -- crates/` (step 6). |
| The pictures of `examples/phone-dashboard` show as changed | Its tests save them on every run. | Step 10. |
| A `cp: ... No such file` line in step 4 | The new release no longer has a file of the list. | Step 3's list: was it moved or removed? Take it out of `$WORK/files.txt`, and its document out of `src/telemetry/mod.rs`. |
| `tests/sdk_copies.rs` | A copy or a row of `PROVENANCE.md` is wrong, the folder holds a file that the table does not list, or `Cargo.toml` and the folder name different tags. | Steps 4 to 6. |
| `tests/reference.rs` | A copied file has no document in `src/telemetry/mod.rs`, or a tag or a count in the test is the old release's. | Steps 6 and 8. |
| `tests/skill_copies.rs` | A copy in the skill is old, `sdk/` holds two folders that start with `sc-`, or `SKILL.md` names the old tag. | Steps 4, 8 and 9. |
| A test names a value of the fake game, such as a field, an action or a count | The new mock sends other values. | Ask the server (step 10), then change the test and every document that shows the value. |
| The examples' test "the numbers are the SDK's own" | A number in `telemetry-client.ts` is the old release's, or the test asked an old program. | Step 7, and `SC_BLACKBOX_MCP` in step 10. |
| The examples' test of the schema files | A copy or a row of an example's `PROVENANCE.md` is wrong, or the two examples differ. | Step 7. |
| `check-site.mjs` | The site was not built again. | Step 9. |
| `cargo deny` in the job `dependencies` | CIG's `LICENSE` changed, or the new release brought a crate under a licence that `deny.toml` does not allow. | Step 8, "CIG's licence". |

## When the release has a new API

The weekly check names a crate or a schema package that the server does not cover, and
step 3 shows it. Finish this move first, with nothing of the new API in it. Then follow the
guide `adding-an-api`, in a new pull request. Its step 1 copies the new API's files into the
same `sdk/<tag>/` folder that this guide made.

## When only CIG's list of actions is new

The SDK names a few of the game's actions. CIG's longer list is a file of its Stream Deck
plugin, StarDeck, which has releases of its own: `actions.toml` in
<https://github.com/cig-oss/sc-stardeck-plugin>. The folder `sdk/stardeck-<tag>/` has an
unchanged copy of it, with CIG's licence and notice. The fake game lists every action in it,
and `sdk_reference_search` finds them.

Each Monday the same workflow compares the copy with the newest release of StarDeck. When the
list has changed, it opens an issue titled `New list of actions: StarDeck v1.0.2` that names
every new action. The same check by hand:

```
node scripts/ci/actions-watch.mjs
```

```
The fake game lists the 193 actions of StarDeck v1.0.1.
CIG's newest release of StarDeck is v1.0.1.
Nothing to do: this project has CIG's newest list of actions.
```

To take over a new list, start on a branch of its own. Type the new tag for `NEW`:

```
OLD="$(ls sdk | sed -n 's/^stardeck-//p')"
NEW=v1.0.2
git mv "sdk/stardeck-$OLD" "sdk/stardeck-$NEW"
for file in actions.toml LICENSE NOTICE; do
  curl -fsSL -o "sdk/stardeck-$NEW/$file" "https://raw.githubusercontent.com/cig-oss/sc-stardeck-plugin/$NEW/$file"
done
git diff --stat HEAD -M -- sdk
(cd "sdk/stardeck-$NEW" && shasum -a 256 actions.toml LICENSE NOTICE)
```

The last two commands print what changed and the three new hashes. Then:

1. Write the tag and the hashes into `sdk/stardeck-<tag>/PROVENANCE.md`.
2. Change the tag in `src/telemetry/published.rs`, `tests/sdk_copies.rs` and `LICENSING.md`,
   and beside the name `actions.toml` in `guides/telemetry/actions.md` and
   `guides/telemetry/testing.md`. The other places in the guides that name a release of
   StarDeck quote other files of it: leave them.
3. When `LICENSE` or `NOTICE` changed, read it, and do what step 8 says about CIG's licence.
4. Run `cargo test`. The tests that count the actions fail with the new number: correct them.
   Another one names each action of `NAMED_ACTIONS` that CIG's list has now: take it out
   there.
5. Correct the numbers in the documents too:
   `git grep -n -w -E '193|194' -- docs guides examples` finds them. 193 is the number on
   CIG's list. 194 is that and one more, `v_master_mode_set_stealth`, which only the SDK
   names. Where a document shows a whole answer, as `docs/usage.md` and
   `examples/typescript/README.md` do, copy the new answer: its other numbers change too.
6. Do steps 9 to 11 above.

The commands and points 1, 2 and 4 were tried on macOS on 2026-12-23 in a throwaway copy,
back to `v1.0.0`, the release before. Its list is the same, so two made-up lines were added
to see which tests fail.

GitHub switches the weekly checks off when nothing has happened in the repository for 60
days: "In a public repository, scheduled workflows are automatically disabled when no
repository activity has occurred in 60 days." ([GitHub's
documentation](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule))
After such a pause, look whether the workflow **SDK watch** is still switched on.
