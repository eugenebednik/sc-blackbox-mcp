# Serving the site

This page is for whoever runs the web server of <https://blackbox.development.sc>. That server
is not in this repository. This page says what it must do, so that the site keeps what its
pages promise.

The files to serve are the folder `site/dist` of this repository, as they are. Nothing is
built on the server. The address is one setting: `ADDRESS` in `site/settings.mjs`. If the
site ever moves, change it there, run `node site/build.mjs`, and serve the new files.

## What the server does

- It serves `site/dist` at the top of the address, over https only. A request over http is
  sent on to https.
- It answers GET and HEAD. Anything else gets `405`.
- An address that ends in `/` is answered with the `index.html` of that folder. A folder's
  address without the `/` is sent on to the one with it.
- An address with no file behind it gets the status `404`, never the front page with `200`.
- Every reader gets the same bytes. The answer does not depend on who asks: not on the
  `User-Agent`, not on `Accept`, not on a cookie, not on the country.
- It changes no file on the way out, and nothing in front of it does: no banner, no
  rewritten address. Compression is fine. Two changes are made before, when the site is put
  up: the values of the facts on the front page, as
  [The facts on the front page](#the-facts-on-the-front-page) says, and one script for
  statistics on each page, Cloudflare Web Analytics, as
  [What belongs to the server](#what-belongs-to-the-server) says. No other script is added.

## Headers on every answer

| Header | Value |
|---|---|
| `Content-Security-Policy` | `default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'` |
| `X-Content-Type-Options` | `nosniff` |
| `X-Frame-Options` | `DENY` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` |
| `Strict-Transport-Security` | `max-age=31536000` |
| `Cache-Control` | `no-cache` |

`Content-Security-Policy` is the list of what a page may load. The one in the table is what
the pages need as the build makes them, and what `site/preview.mjs` sends. With it a page
loads its stylesheets and scripts from this site and nothing from anywhere else. The copy
button still works: its script is the file `/copy.js`, and no page has a script or a style
written into it. So the policy needs no `'unsafe-inline'`, and must never get one.
`frame-ancestors 'none'` and `X-Frame-Options` keep other sites from showing these pages
inside their own.

The live site needs a wider policy, because the script for statistics comes from Cloudflare
and sends what it counts there. The policy in the table would block it. This is what
<https://blackbox.development.sc> sent on 2026-12-23:

```text
default-src 'none'; style-src 'self'; script-src 'self' https://static.cloudflareinsights.com; connect-src 'self' https://cloudflareinsights.com; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

So a page there loads one script from another server besides its own files, and may load
nothing else from elsewhere. This policy also allows the site's own fonts and pictures
written into a page (`font-src 'self'` and `img-src 'self' data:`). A server that adds no
script for statistics sends the policy in the table.

`Strict-Transport-Security` is for this name only. Leave `includeSubDomains` out.

Send no `Set-Cookie`. The front page says that the site sets no cookie.

## The kind of each file

A server guesses the kind of a file from the end of its name, and most servers do not
know `.md`. Set these:

| Asked for | `Content-Type` |
|---|---|
| An address that ends in `/` | `text/html; charset=utf-8` |
| A name that ends in `.md`, and `/llms.txt` | `text/markdown; charset=utf-8` |
| `/robots.txt` | `text/plain; charset=utf-8` |
| `/sitemap.xml` | `application/xml; charset=utf-8` |
| `/site.css` | `text/css; charset=utf-8` |
| `/copy.js` | `text/javascript; charset=utf-8` |
| `/badges/coverage.json` | `application/json; charset=utf-8` |
| `/latest.json` | `application/json; charset=utf-8` |
| Under `/skill/`, a name that ends in `.png` | `image/png` |
| Under `/skill/`, any other file asked for by its name | `text/plain; charset=utf-8` |

Add `Access-Control-Allow-Origin: *` to the Markdown and text files. Then a tool that runs
inside a web page can read them too. They are public and the same for everyone.

A browser may offer to save a Markdown file instead of showing it. That does no harm:
those files are for agents, and the pages are for people.

## The folder `/skill/`

`/skill/` holds the skill's files as they are, for an agent that cannot run the program.
They are files to read. None of them is a page of this site, and none may run here.

- Under `/skill/`, only an address that ends in `/` is a page: the list of that folder's
  files, which the build wrote.
- Every file asked for by its name is sent as text, whatever its name ends in: the example
  app's script, stylesheet and picture in SVG too. The two PNG pictures are sent as
  pictures.
- One folder of the skill has an `index.html` of its own: the page of the example app,
  `/skill/assets/phone-dashboard/public/index.html`. Send it as text like the others, and
  answer the address of its folder with `404`. The list one folder up names its files.

## How long a copy may be kept

A correction to the install steps must reach every agent within the hour. So every file is
sent with `Cache-Control: no-cache`: a copy may be kept, but it is used only after asking
the server whether it is still the newest. Send an `ETag` or `Last-Modified` with each
file, so that the answer to that question can be a short "not changed" (`304`).

Never send `immutable` or a long `max-age` for a file of this site, the stylesheet and the
script included: their names stay the same when their contents change. A cache in front of
the server must follow the same rule.

## The facts on the front page

Under the sentence to say, the front page has a small row of facts about the project: the
newest release, how often the program was downloaded, whether the checks pass, and more.
The page loads nothing from another site, so their values cannot be fetched by the page.
The server fills them in when it puts the site up, from GitHub's API, and may fill them
in again as often as it likes. Every reader still gets the same bytes.

In `site/dist/index.html` the row is one `<aside class="facts" ...>`, and each value is an
empty element with the name of the fact, written exactly so:

```html
<span data-fact="release"></span>
```

The server replaces that element with the same element holding the value as text:

```html
<span data-fact="release">v0.1.0 (2026-12-20)</span>
```

The value is text, never HTML: write `&`, `<`, `>` and `"` in it as `&amp;`, `&lt;`, `&gt;`
and `&quot;`. Nothing else in the page changes. A value that the server cannot get, it
leaves out: then the element stays empty, and the page shows the fact's name as a link
without a number, which reads well too. Each name stands once in the page. The build stops
when one does not, and when this table leaves out a name of `FACTS` in
`site/settings.mjs`.

| Name | The value | Example | Where it comes from |
|---|---|---|---|
| `release` | The tag of the newest release, and in brackets the day it was published | `v0.1.0 (2026-12-20)` | `GET https://api.github.com/repos/eugenebednik/sc-blackbox-mcp/releases/latest`: `tag_name`, and the day of `published_at` |
| `downloads` | How often the program was downloaded: the sum of `download_count` of the program's archives, the files whose names start with `sc-blackbox-mcp-`, over every release. The skill, the SBOM, `coverage.json` and `SHA256SUMS` are not counted. | `1,234` | `GET https://api.github.com/repos/eugenebednik/sc-blackbox-mcp/releases?per_page=100`, every page: `assets[].name` and `assets[].download_count` |
| `checks` | `passing` when the last finished run of CI on `main` succeeded, `failing` when it failed. Anything else, such as a cancelled run, leaves it empty. | `passing` | `GET https://api.github.com/repos/eugenebednik/sc-blackbox-mcp/actions/workflows/ci.yml/runs?branch=main&event=push&status=completed&per_page=1`: `workflow_runs[0].conclusion`, which is `success` or `failure` |
| `coverage` | The `message` of the newest release's `coverage.json`: the share of lines of the Rust code that the tests run | `88%` | `https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest/download/coverage.json` |
| `scorecard` | The OpenSSF Scorecard score, with one decimal, and "of 10" | `7.4 of 10` | `GET https://api.scorecard.dev/projects/github.com/eugenebednik/sc-blackbox-mcp`: `score` |
| `best-practices` | The level of the OpenSSF Best Practices badge: `passing`, `silver` or `gold`. Anything else, such as `in_progress`, leaves it empty. | `passing` | `GET https://www.bestpractices.dev/projects/18380.json`: `badge_level` |
| `stars` | The number of stars | `12` | `GET https://api.github.com/repos/eugenebednik/sc-blackbox-mcp`: `stargazers_count` |
| `issues` | The number of open issues, pull requests not counted | `3` | `GET https://api.github.com/search/issues?q=repo:eugenebednik/sc-blackbox-mcp+type:issue+state:open`: `total_count`. The repository's `open_issues_count` counts open pull requests too. |
| `last-commit` | The day of the newest commit on `main` | `2026-12-20` | `GET https://api.github.com/repos/eugenebednik/sc-blackbox-mcp/commits/main`: the day of `commit.committer.date` |

A day is written as year, month and day, `2026-12-20`, in UTC. A number of a thousand or
more has a comma: `1,234`. Each fact's name in the page is a link to where a person sees
the same number on GitHub, at Scorecard or at OpenSSF Best Practices.

### `/badges/coverage.json`

The server also serves `/badges/coverage.json`: the newest release's `coverage.json`,
byte for byte, fetched with the facts. The coverage badge in `README.md` reads it through
shields.io, which wants a file in this form:

```json
{"schemaVersion":1,"label":"coverage","message":"88%","color":"green"}
```

Send it with the `Content-Type` in the table above and the headers of every answer. Until
there is a release, answer `404`; the badge then shows no number. The file is the
server's own and not in `site/dist`.

### `/latest.json`

The program's daily version check reads `/latest.json` (`LATEST_URL` in `src/version.rs`):
the newest release, written by the server from the same answer of GitHub as the fact
`release`, `GET https://api.github.com/repos/eugenebednik/sc-blackbox-mcp/releases/latest`.
One line, these three fields in this order, and nothing else:

```json
{"version":"0.2.0","url":"https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v0.2.0","published":"2026-12-20"}
```

- `version` is `tag_name` without its `v`. Only a tag of the form `v` and three numbers
  gives a file; for any other, answer `404`.
- `url` is the release's page, made from the repository and the tag.
- `published` is the day of `published_at`, written as the facts write a day.

The program reads `version` only, and at most 4 KiB. Send the file with the `Content-Type`
in the table above, the headers of every answer and `Cache-Control: no-cache` like every
other file, so that a new release reaches every program at its next check. Set no cookie
and keep no log of who asked: many programs ask once a day, and the request is all they
send. Until there is a release, answer `404`, which the program takes as no answer and
says nothing about. The file is the server's own and not in `site/dist`.

## Let robots and AI agents in

The readers of this site are programs. An agent fetches the front page with a small tool
that runs no script, keeps no cookie and often says little about itself.

- No check that a visitor is a person: no puzzle, no page that needs a script first, no
  waiting page.
- No rule that blocks AI agents, crawlers or unknown programs by their name. If a service
  in front of the server has a switch that blocks AI bots, switch it off for this name.
- No limit that an agent meets in normal use. One install is a handful of requests.
- `robots.txt` allows everything, and stays as the build writes it.

## What belongs to the server

These files are the server's, and every page names them:

| Address | What it is | Kind |
|---|---|---|
| `/favicon.ico`, `/favicon.svg`, `/apple-touch-icon.png` | The site's icons, made from the logo in `logo/` (its README says from which file) | `image/x-icon`, `image/svg+xml`, `image/png` |
| `/share.jpg` | The picture a shared link to any page shows, 1200 by 630 points (`SHARE_PICTURE` in `site/settings.mjs`) | `image/jpeg` |
| `/look/community/made-by-the-community.avif`, `.webp`, `.png` | The "Made by the Community" logo of the Star Citizen Fankit, 288 by 288 points, beside the Fankit's notice at the foot of every page (`COMMUNITY_LOGO`) | `image/avif`, `image/webp`, `image/png` |

When it puts the site up, the server of development.sc also adds one script to each page
of the site, Cloudflare Web Analytics, which counts visits; the "This site" part of the
front page says so, and development.sc's legal page says what it measures. The pages this
repository builds load nothing from another server, and its checks hold them to that.

The logo is CIG's, and this repository does not carry it. The Fankit Agreement lets a
non-commercial fan site show it unchanged; the server of development.sc serves the
Fankit's own file, only made smaller. A server that does not have these files answers
`404`: a page then shows the logo's words instead of the logo, and a shared link has no
picture. The notice itself is text on every page (`NOTICES`), and the legal page of
development.sc (`LEGAL`) covers this site too.

`/badges/coverage.json`, `/latest.json` and the values of the facts on the front page are
the server's too: [The facts on the front page](#the-facts-on-the-front-page) says where
they come from.

The look is in two files, `/site.css` and `/copy.js`, and the pages also load the moving
nebula of the home page from the server: `/look/drift/drift.css` and `/look/drift/drift.js`,
with the pictures beside them in `/look/drift/`. The server of development.sc serves that
folder from its own files, with `Cache-Control: no-cache` like every other file here. A
server that does not have them answers `404` for them, and the pages keep their dark ground. `LOOK` in `site/settings.mjs` says
which stylesheets and scripts a page loads, and every colour, font and measure is a
custom property at the top of `site/look/site.css`. Behind the content of each page is one
empty element, `<div class="drift">` (`LOOK.background`), for a background.

## Try it

`site/preview.mjs` is a small server for this computer that answers as this page asks.
Build the site, then start it:

```sh
node site/build.mjs
node site/preview.mjs
```

```text
Serving site/dist at http://127.0.0.1:8480
  Answered as site/serving.md asks of the real web server. Only this computer can reach it.
  Press Ctrl-C to stop.
```

In a second terminal, ask for one file of each kind:

```sh
for p in / /install.md /llms.txt /robots.txt /sitemap.xml /site.css /copy.js \
  /agents/claude-code.md /skill/ /skill/SKILL.md /skill/references/sdk/LICENSE \
  /skill/assets/phone-dashboard/public/index.html \
  /skill/assets/phone-dashboard/public/icon-180.png \
  /skill/assets/phone-dashboard/public/ /no-such-file; do
  curl -s -o /dev/null -w "%{http_code}  %{content_type}  $p\n" "http://127.0.0.1:8480$p"
done
```

```text
200  text/html; charset=utf-8  /
200  text/markdown; charset=utf-8  /install.md
200  text/markdown; charset=utf-8  /llms.txt
200  text/plain; charset=utf-8  /robots.txt
200  application/xml; charset=utf-8  /sitemap.xml
200  text/css; charset=utf-8  /site.css
200  text/javascript; charset=utf-8  /copy.js
200  text/markdown; charset=utf-8  /agents/claude-code.md
200  text/html; charset=utf-8  /skill/
200  text/markdown; charset=utf-8  /skill/SKILL.md
200  text/plain; charset=utf-8  /skill/references/sdk/LICENSE
200  text/plain; charset=utf-8  /skill/assets/phone-dashboard/public/index.html
200  image/png  /skill/assets/phone-dashboard/public/icon-180.png
404  text/plain; charset=utf-8  /skill/assets/phone-dashboard/public/
404  text/plain; charset=utf-8  /no-such-file
```

And the headers of one file:

```sh
curl -sI http://127.0.0.1:8480/install.md
```

```text
HTTP/1.1 200 OK
Content-Security-Policy: default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: strict-origin-when-cross-origin
Permissions-Policy: camera=(), geolocation=(), microphone=()
Cross-Origin-Opener-Policy: same-origin
Content-Type: text/markdown; charset=utf-8
Access-Control-Allow-Origin: *
Cache-Control: no-cache
ETag: "a74f9d0f3cda36db"
Content-Length: 83981
Date: Sat, 19 Dec 2026 00:37:07 GMT
Connection: keep-alive
Keep-Alive: timeout=5
```

The preview speaks plain http, so it sends no `Strict-Transport-Security`. Its two extra
headers, `Permissions-Policy` and `Cross-Origin-Opener-Policy`, are the ones the server of
the home page sends; they do no harm here and are not needed.

It worked when the real server gives the same status and the same `Content-Type` for each
of these addresses, and the headers of the table above on each, with the live site's own
`Content-Security-Policy`. On 2026-12-23, <https://blackbox.development.sc> gave the same
status and the same `Content-Type` for all fifteen. The headers were compared for `/` and
`/install.md`, and were those.
