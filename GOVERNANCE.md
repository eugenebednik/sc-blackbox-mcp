# Governance

This page says how decisions are made in SC Blackbox, who does what, how somebody becomes a
maintainer, and how the project goes on if a maintainer is gone. A maintainer is a person
who may approve and merge changes and make releases.

## How decisions are made

SC Blackbox has two maintainers, each named here by their GitHub account:

- [enigm4ticcode](https://github.com/enigm4ticcode), ENIGM4 in Star Citizen, leads the
  project and has the last word.
- [eugenebednik](https://github.com/eugenebednik) develops and maintains it with them, and
  owns the repository on GitHub.

The maintainers decide everything that the project decides itself:

- which changes are merged, and which are not;
- when a release is made, and what is in it;
- which issues are taken up, and what the [roadmap](ROADMAP.md) says;
- who else becomes a maintainer.

When the two do not agree, enigm4ticcode decides.

Decisions are made in the open, in issues and pull requests on GitHub. Before a larger
change, such as a new tool or a change in how the server behaves, somebody opens an issue
and says what they plan. Anybody may say what they think there. A maintainer decides, and
writes the decision and the reason into the issue or the pull request.

Every pull request needs the approval of a maintainer who did not write it, and nobody may
merge past the rules on `main`, the maintainers included.
[How main is protected](CONTRIBUTING.md#how-main-is-protected) has the rules.

If you disagree with a decision, say why in the same issue or pull request. The maintainers
read it and may decide again. A report about somebody's conduct goes the way the
[Code of Conduct](CODE_OF_CONDUCT.md) says, never into an issue.

Some things the project cannot decide, and nobody can change them here:

- CIG's terms. CIG is Cloud Imperium Games, the company that makes Star Citizen and the SDK
  that this project builds on. Its licence for the SDK sets rules 1 to 4 of
  ["Rules that may not be broken"](CONTRIBUTING.md#rules-that-may-not-be-broken).
- The Code of Conduct, which holds for everybody here, the maintainers included.

This page changes like any other file: with a pull request, which a maintainer who did not
write it approves.

## Who does what

| Role | What they do | Who has it now |
|---|---|---|
| Maintainer | Reviews, approves and merges pull requests. Makes the releases. Answers issues. Moves the project to each new release of CIG's SDK when the weekly check opens an issue for it. Takes in the monthly updates of dependencies. Acts on reports under the Code of Conduct. | [enigm4ticcode](https://github.com/enigm4ticcode) and [eugenebednik](https://github.com/eugenebednik) |
| Lead maintainer | Sets the direction of the project, and decides when the maintainers do not agree. | [enigm4ticcode](https://github.com/enigm4ticcode) |
| Owner of the repository | Keeps the settings of the repository and the rules on `main`, and decides who may write to it. The repository belongs to a personal account on GitHub, so only its owner has these rights; the people the owner invites may write to it, merge pull requests and make releases. | [eugenebednik](https://github.com/eugenebednik) |
| Code owner | Approves pull requests. The rules on `main` need a code owner's approval, given after the newest push, by somebody other than the person who pushed it. `.github/CODEOWNERS` names the code owners. | [enigm4ticcode](https://github.com/enigm4ticcode) and [eugenebednik](https://github.com/eugenebednik) |
| Security contact | Receives the private reports that [SECURITY.md](SECURITY.md) asks for, answers each within seven days, prepares the correction and publishes the advisory. Tells CIG when a problem puts players or the game at risk. On GitHub, only the owner of the repository can create its security advisories. | [eugenebednik](https://github.com/eugenebednik) |
| Contributor | Sends a change as a pull request, as [CONTRIBUTING.md](CONTRIBUTING.md) says. Answers the review, and keeps the pull request up to date with `main`. | Anybody with a GitHub account. [CONTRIBUTORS.md](CONTRIBUTORS.md) lists those who have. |
| Reporter | Tells the project about a bug, a wrong page, a wish or a question, with one of the forms at <https://github.com/eugenebednik/sc-blackbox-mcp/issues/new/choose>, and leaves out every passphrase and every recording of a real game. Reports a security problem privately instead. | Anybody with a GitHub account. |
| Successor | Takes over the repository and the site if the owner of the repository dies or cannot act, as [If a maintainer is gone](#if-a-maintainer-is-gone) says. | A person the owner chose, named in the owner's GitHub settings. This page does not name them. |

## How somebody becomes a maintainer

Anybody can become a maintainer by taking part. The usual way is this:

1. You send changes that are merged, over some months, and you review other people's pull
   requests with care.
2. You show that you know the rules that may not be broken, and keep them.
3. The maintainers ask you, or you ask them, in an issue.
4. The maintainers decide, and say so in that issue.

A new maintainer then:

- signs in to GitHub with two-factor authentication;
- gets the right to write to the repository;
- is named in `.github/CODEOWNERS` for the files they look after;
- is named on this page, in the table above.

A maintainer is named here by their GitHub account, never by their real name.

## If a maintainer is gone

The project is meant to go on when a maintainer can no longer look after it, or no longer
wants to.

**If a maintainer stops by choice,** they say so in an issue. If the owner of the
repository stops, they hand it on first: they transfer the repository to a new owner on
GitHub, or make somebody a maintainer as the part above says.

**If enigm4ticcode is gone,** eugenebednik goes on alone. As the owner, eugenebednik can
change the rules on `main` in the repository's settings, so that changes can be merged
without a second maintainer until there is one again.

**If eugenebednik is gone,** enigm4ticcode can still answer issues, approve and merge the
pull requests that other people wrote, and push the tag that makes a release once such a
pull request has set the new version. Their own pull requests wait, because each needs the approval of somebody who did not write it, and
only the owner can change that rule. The successor takes the repository over. The owner has
named a successor in the successor settings of their GitHub account. GitHub's pages say what
follows:

- [Maintaining ownership continuity of your personal account's repositories](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/repository-access-and-collaboration/maintaining-ownership-continuity-of-your-personal-accounts-repositories)
  says how a successor is named.
- [About successors](https://docs.github.com/en/repositories/creating-and-managing-repositories/access-to-repositories#about-successors)
  says what a successor may do: archive the owner's public repositories, or transfer them
  to their own account or to an organization. The process does not give the successor the
  owner's account. They ask through the GitHub Support portal, and may manage the
  repositories 7 days after they present a death certificate, or 21 days after they present
  an obituary.
- The [GitHub Deceased User Policy](https://docs.github.com/en/site-policy/other-site-policies/github-deceased-user-policy)
  says what GitHub Support may ask for, such as photo identification and a copy of the death
  certificate.

Outside GitHub, the successor has emergency access to the owner's sign-ins. With it, they
can keep the site at <https://blackbox.development.sc>, its domain and its hosting running.

**After a transfer,** the new owner can administer the repository at once: its code,
issues, pull requests, releases and settings. Links to the old address lead to the new one.
GitHub's page [Transferring a repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository)
says so. The new owner then sets the rules on `main` and `.github/CODEOWNERS` for the
maintainers who are left, and puts the repository's new address into the pages that name the
old one.

**Releases stop until the new owner can sign the programs.** The release workflow,
`.github/workflows/release.yml`, publishes nothing when a program could not be signed. What
it signs with belongs to the owner, not to the repository:

- **For Windows**, Microsoft Artifact Signing trusts this repository under this owner only.
  The new owner needs an Artifact Signing account of their own in Azure, and a federated
  credential there: the setting that says which repository the account trusts.
- **For macOS**, the certificate with its private key and the key for Apple's check are
  secrets of the repository's environment `release`. GitHub keeps a repository's secrets when
  it is transferred, but these belong to the earlier owner's membership of the Apple Developer
  Program. The new owner replaces them with those of their own membership.

[CONTRIBUTING.md](CONTRIBUTING.md#how-a-release-is-made) says how a release is made, and names
each account, variable and secret. The signed record of which workflow built each file needs
no stored key and goes on working: GitHub Actions and Sigstore make a short-lived certificate
for each run. A transfer was not tried.

**Anybody can go on without the maintainers.** The project's own files are under the MIT
License, so anybody may copy the repository and carry on with it under a name of their own.
CIG's files in it stay under CIG's licence, as [LICENSING.md](LICENSING.md) says.

**What can take longer than a week.** GitHub's own waiting times apply before the successor
may manage the repository: 7 days after a death certificate, 21 days after an obituary, and
however long GitHub Support takes to answer. GitHub's pages name no proof other than these
two, so for an owner who is alive but cannot act, they describe no way at all. Until the
transfer, the settings and the rules on `main` stay as they are, and the pull requests of
enigm4ticcode wait for a second approval.
