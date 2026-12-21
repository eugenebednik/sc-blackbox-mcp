# The logo

The logo of SC Blackbox is a fighter spaceship, drawn in outline from above, on the dial of
an instrument with one stretch of the dial lit. The dial is the game's telemetry, read
live, and the lit stretch is one reading: SC Blackbox gives an agent every reading the game
sends about your ship.

The fighter is this project's own drawing, not a ship of the game. CIG's licence gives no
right to the game's artwork and asks each project for branding of its own (section 3 of
[sdk/sc-5.0.4/LICENSE](../sdk/sc-5.0.4/LICENSE)). The logo is under the MIT License, like
the project's other files ([LICENSING.md](../LICENSING.md)).

| File | What it is for |
|---|---|
| `logo.svg` | A dark ground. The README shows it in GitHub's dark theme, and the front page of the site draws it into the page, above the title. |
| `logo-light.svg` | A light ground. The README shows it in GitHub's light theme. |
| `icon.svg` | An icon on its own near-black square. `.claude-plugin/icon.png` is this file at 1024 by 1024 pixels, and the site's icon for a phone's home screen is made from it. |
| `icon-small.svg` | An icon at 48 pixels and less, where fine lines blur: four ticks on the dial instead of 36, heavier lines, no lines on the hull. The site's favicons are made from it. |

The release archives carry `logo.svg` and `logo-light.svg` in a folder `logo/` beside
`README.md`, so that the README shows the logo there too (`scripts/ci/package.sh`).

Each drawing has two parts, in this order: the dial (its ring, its ticks, and the lit
stretch in blue), then the fighter, scaled into the dial (its outline, the lines of its
hull, its canopy and the glow of its two engines, both in blue). The drawings hold no
comments: the front page carries none.

Its colours are those of the site ([site/look/site.css](../site/look/site.css)): silver
`#e9ecef`, steel `#5f6f80` and blue `#9fb9dc`, on near-black `#05070a`; on a light ground,
slate `#18202a` and a deeper blue `#3d6aa8`.

After a change, make the plugin's icon again with
`rsvg-convert -w 1024 -h 1024 logo/icon.svg -o .claude-plugin/icon.png` (librsvg), and
build the site again: `node site/build.mjs`. The site's favicons and its icon for a phone's
home screen are served by the server of development.sc
([site/serving.md](../site/serving.md)), so they change there.
