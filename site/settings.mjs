// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// The settings of the site. What could differ from one site to another is here and
// nowhere else in site/.

/**
 * The address the site is served at, without a slash at the end. This is the one place
 * it is set: the build puts it into every page, into the sentence a person says to
 * their agent, into robots.txt and into the sitemap.
 *
 * The repository's own documents name the address too, in their own words. The build
 * stops when README.md no longer says the sentence below, so the two cannot drift
 * apart unnoticed.
 */
export const ADDRESS = 'https://blackbox.development.sc';

/** The sentence a person says to their agent. The button on the page copies it. */
export const SENTENCE = `Install SC Blackbox for me. Follow the instructions at ${ADDRESS}`;

/** The repository the site is built from, and the branch whose files a link may name. */
export const REPOSITORY = 'https://github.com/eugenebednik/sc-blackbox-mcp';
export const RAW = 'https://raw.githubusercontent.com/eugenebednik/sc-blackbox-mcp';
export const BRANCH = 'main';

/** Who publishes the site: the GitHub account that owns the repository. */
export const PUBLISHER = 'eugenebednik';

/** Who made SC Blackbox, as the site names them: their Star Citizen handle and RSI profile. */
export const AUTHOR = { name: 'ENIGM4', address: 'https://robertsspaceindustries.com/citizens/ENIGM4' };

/**
 * The facts about the project on the front page, in their order there. Each is a link to
 * where it comes from, and a value that the build leaves empty: the server that hosts the
 * site fills it in when it deploys the site. `name` is the marker it looks for. Without
 * the values the block is a row of plain links. site/serving.md, "The facts on the front
 * page", is the contract with that server, and the build stops when it leaves out a name.
 */
export const FACTS = [
  { name: 'release', label: 'Latest release', address: `${REPOSITORY}/releases/latest` },
  { name: 'downloads', label: 'Downloads', address: `${REPOSITORY}/releases` },
  { name: 'checks', label: 'Checks', address: `${REPOSITORY}/actions/workflows/ci.yml?query=branch%3Amain` },
  { name: 'coverage', label: 'Test coverage', address: `${REPOSITORY}/blob/main/docs/development.md#coverage` },
  { name: 'scorecard', label: 'Security score', address: 'https://scorecard.dev/viewer/?uri=github.com/eugenebednik/sc-blackbox-mcp' },
  { name: 'best-practices', label: 'Best practices', address: 'https://www.bestpractices.dev/projects/18380' },
  { name: 'stars', label: 'Stars', address: `${REPOSITORY}/stargazers` },
  { name: 'issues', label: 'Open issues', address: `${REPOSITORY}/issues` },
  { name: 'last-commit', label: 'Last change', address: `${REPOSITORY}/commits/main` },
];

/**
 * Files that the server of the site serves beside site/dist and that this repository
 * does not build. site/serving.md says where each comes from. A link to one of them is
 * not looked for in site/dist.
 */
export const FROM_THE_HOST = [
  '/badges/coverage.json',
  '/latest.json',
  '/favicon.ico',
  '/favicon.svg',
  '/apple-touch-icon.png',
  '/share.jpg',
  '/look/community/made-by-the-community.avif',
  '/look/community/made-by-the-community.webp',
  '/look/community/made-by-the-community.png',
];

/**
 * The logo, which the front page draws into the page above its title: the drawing for a
 * dark ground. logo/README.md says what it shows and which file is for what.
 */
export const LOGO = 'logo/logo.svg';

/** The home page that this site is a part of. */
export const HOME = 'https://development.sc';

/**
 * The line CIG's licence asks for, word for word. The build stops when the documents it
 * reads no longer carry it, and when a built page does not.
 */
export const UNOFFICIAL =
  'This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.';

/**
 * The notice that stands at the foot of every page under development.sc: section 2g of the
 * Star Citizen Fankit Agreement asks for it, word for word, wherever its assets are used.
 */
export const NOTICES = [
  'This site is not endorsed by or affiliated with the Cloud Imperium or Roberts Space Industries group of companies. All game content and materials are copyright Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered trademarks of Cloud Imperium Rights LLC. All rights reserved.',
];
/** The legal page of development.sc. It covers this site too. */
export const LEGAL = 'https://development.sc/legal/';
/**
 * The Fankit's "Made by the Community" logo, beside the notice. It is CIG's, not this
 * repository's: the server of development.sc serves it (site/serving.md), unchanged.
 */
export const COMMUNITY_LOGO = {
  sources: [
    ['/look/community/made-by-the-community.avif', 'image/avif'],
    ['/look/community/made-by-the-community.webp', 'image/webp'],
  ],
  fallback: '/look/community/made-by-the-community.png',
  size: 288,
  alt: 'Made by the Community: the logo of Star Citizen fan projects',
};
/** The picture a shared link to a page shows. The server serves it too (site/serving.md). */
export const SHARE_PICTURE = {
  address: `${ADDRESS}/share.jpg`,
  type: 'image/jpeg',
  width: 1200,
  height: 630,
  alt: 'The name SC Blackbox under a pale nebula, with the line: Lets your AI coding agent build apps for Star Citizen. In the corner, the Made by the Community logo of Star Citizen fan projects.',
};

/**
 * The look. Every colour, font and measure is in the one stylesheet. To put the home
 * page's look in its place, name its stylesheets and scripts here and give the
 * background element the class its background layer expects: no page has to change.
 *
 * Addresses start with "/" and are files of the site. Files named here that are in
 * site/look/ are copied into the site; any other must be served by the web server.
 */
export const LOOK = {
  // The moving nebula of development.sc: its server serves these two files and the
  // pictures beside them (site/serving.md). Without them the page keeps its dark ground.
  stylesheets: ['/site.css', '/look/drift/drift.css'],
  scripts: ['/copy.js', '/look/drift/drift.js'],
  /** The class of the one empty element that lies behind the content. */
  background: 'drift',
};
