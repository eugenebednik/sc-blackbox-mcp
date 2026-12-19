# Governance

This page says how decisions are made in SC Blackbox, who does what, how somebody becomes a
maintainer, and how the project goes on if the maintainer is gone. A maintainer is a person
who may merge changes and make releases.

## How decisions are made

SC Blackbox has one maintainer today: the GitHub account
[eugenebednik](https://github.com/eugenebednik), who is ENIGM4 in Star Citizen. The
maintainer makes the final decision on everything that the project decides itself:

- which changes are merged, and which are not;
- when a release is made, and what is in it;
- which issues are taken up, and what the [roadmap](ROADMAP.md) says;
- who else becomes a maintainer.

Decisions are made in the open, in issues and pull requests on GitHub. Before a larger
change, such as a new tool or a change in how the server behaves, somebody opens an issue
and says what they plan. Anybody may say what they think there. The maintainer reads it,
decides, and writes the decision and the reason into the issue or the pull request.

If you disagree with a decision, say why in the same issue or pull request. The maintainer
reads it and may decide again. A report about somebody's conduct goes the way the
[Code of Conduct](CODE_OF_CONDUCT.md) says, never into an issue.

Some things the project cannot decide, and nobody can change them here:

- CIG's terms. CIG is Cloud Imperium Games, the company that makes Star Citizen and the SDK
  that this project builds on. Its licence for the SDK sets rules 1 to 4 of
  ["Rules that may not be broken"](CONTRIBUTING.md#rules-that-may-not-be-broken).
- The Code of Conduct, which holds for everybody here, the maintainer included.

This page changes like any other file: with a pull request, which the maintainer approves.

## Who does what

| Role | What they do | Who has it now |
|---|---|---|
| Maintainer | Reviews and merges pull requests. Makes the releases. Answers issues. Keeps the rules on `main` and the settings of the repository. Moves the project to each new release of CIG's SDK when the weekly check opens an issue for it. Takes in the monthly updates of dependencies. Acts on reports under the Code of Conduct. | [eugenebednik](https://github.com/eugenebednik) |
| Code owner | Approves pull requests. The rules on `main` need a code owner's approval, given after the newest push, unless an administrator merges with GitHub's bypass. `.github/CODEOWNERS` names the code owners. | [eugenebednik](https://github.com/eugenebednik) |
| Security contact | Receives the private reports that [SECURITY.md](SECURITY.md) asks for, answers each within seven days, prepares the correction and publishes the advisory. Tells CIG when a problem puts players or the game at risk. | [eugenebednik](https://github.com/eugenebednik) |
| Contributor | Sends a change as a pull request, as [CONTRIBUTING.md](CONTRIBUTING.md) says. Answers the review, and keeps the pull request up to date with `main`. | Anybody with a GitHub account. [CONTRIBUTORS.md](CONTRIBUTORS.md) lists those who have. |
| Reporter | Tells the project about a bug, a wrong page, a wish or a question, with one of the forms at <https://github.com/eugenebednik/sc-blackbox-mcp/issues/new/choose>, and leaves out every passphrase and every recording of a real game. Reports a security problem privately instead. | Anybody with a GitHub account. |
| Successor | Takes over the repository and the site if the maintainer dies or cannot act, as [If the maintainer is gone](#if-the-maintainer-is-gone) says. | A person the maintainer chose, named in the maintainer's GitHub settings. This page does not name them. |

The maintainer is the only person who may write to the repository. So for now the
maintainer also has the roles of code owner and security contact.

## How somebody becomes a maintainer

Anybody can become a maintainer by taking part. The usual way is this:

1. You send changes that are merged, over some months, and you review other people's pull
   requests with care.
2. You show that you know the rules that may not be broken, and keep them.
3. The maintainer asks you, or you ask the maintainer, in an issue.
4. The maintainer decides, and says so in that issue.

A new maintainer then:

- signs in to GitHub with two-factor authentication;
- gets the right to write to the repository;
- is named in `.github/CODEOWNERS` for the files they look after;
- is named on this page, in the table above.

A maintainer is named here by their GitHub account, never by their real name.

## If the maintainer is gone

The project is meant to go on when the maintainer can no longer look after it, or no longer
wants to.

**If the maintainer stops by choice,** they first hand the project on: they transfer the
repository to a new owner on GitHub, or make somebody a maintainer as the part above says.

**If the maintainer dies or cannot act,** the successor takes over. The maintainer has named
a successor in the successor settings of their GitHub account. GitHub's pages say what
follows:

- [Maintaining ownership continuity of your personal account's repositories](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/repository-access-and-collaboration/maintaining-ownership-continuity-of-your-personal-accounts-repositories)
  says how a successor is named.
- [About successors](https://docs.github.com/en/repositories/creating-and-managing-repositories/access-to-repositories#about-successors)
  says what a successor may do: archive the maintainer's public repositories, or transfer
  them to their own account or to an organization. GitHub does not let a successor sign in
  to the maintainer's account. They ask through the GitHub Support portal, and may manage the
  repositories 7 days after they present a death certificate, or 21 days after they present
  an obituary.
- The [GitHub Deceased User Policy](https://docs.github.com/en/site-policy/other-site-policies/github-deceased-user-policy)
  says what GitHub Support may ask for, such as photo identification and a copy of the death
  certificate.

Outside GitHub, the successor has emergency access to the maintainer's sign-ins. With it,
they can keep the site at <https://blackbox.development.sc>, its domain and its hosting
running.

**After a transfer,** the new owner can administer the repository at once: its code,
issues, pull requests, releases and settings. Links to the old address lead to the new one.
GitHub's page [Transferring a repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository)
says so. The rules on `main` let an administrator merge a pull request once the check `ci`
has passed, so the new owner can take in changes. They then put their own account into
`.github/CODEOWNERS` and onto this page, and the repository's new address into the pages that
name the old one, with a pull request.

Releases keep working. The release workflow, `.github/workflows/release.yml`, has each file
signed through GitHub Actions and Sigstore, with a short-lived certificate for each run. It
uses no secret of its own: there is no private signing key to hand over. A new owner makes a
release the way [CONTRIBUTING.md](CONTRIBUTING.md#how-a-release-is-made) says.

**Anybody can go on without either of them.** The project's own files are under the MIT
License, so anybody may copy the repository and carry on with it under a name of their own.
CIG's files in it stay under CIG's licence, as [LICENSING.md](LICENSING.md) says.

**What can take longer than a week.** GitHub's own waiting times apply before the successor
may manage the repository: 7 days after a death certificate, 21 days after an obituary, and
however long GitHub Support takes to answer. GitHub's pages name no proof other than these
two, so for a maintainer who is alive but cannot act, they describe no way at all. Until the
transfer, the repository waits: anybody can still open an issue, and a copy of it can make
releases at once, at its own address.
