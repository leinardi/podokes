# Releases

How a release of Podokes is versioned, built and published, what to do when a step fails, and what
the application shows of itself in a store. The commands alone are in
[RELEASING.md](../../RELEASING.md).

## The pipeline

Two workflows here and the shared ones they call, driven end to end by `make release` on the
maintainer's computer:

| Workflow | Runs on | Does |
| --- | --- | --- |
| `release.yaml` | dispatch | the version policy, then the bump pull request; a dry run gates the bumped tree and collects its assets instead |
| `release-publish.yaml` | a push to `main` that changes a file of the version | decides whether the push is a release, gates it, checks the payload, collects the assets, tags and publishes |

`scripts/release.sh` (`make release`) runs with the maintainer's own login of `gh`. No token is
stored anywhere. The shared parts are pinned as [shared-code.md](shared-code.md) says: the called
workflows are those of `gh-reusable-workflows`, the scripts and make targets those of `make-common`.
Both read what is Podokes's from `build-aux/release.conf`: the application ID, the module, the
repository and the version policy. `meta/tests/release_conf.rs` holds that file against the
manifests and packages, and `meta/tests/release_workflows.rs` the two workflows against each other.

A release leaves behind:

- a merged pull request `chore(release): bump version to X.Y.Z` of one commit, which changes the
  version in `Cargo.toml`, `Cargo.lock`, `meson.build` and the metainfo, and nothing else;
- the tag `vX.Y.Z` on the merge commit, made only after the gate has passed;
- a GitHub release with three files built from that commit: `podokes-x86_64.flatpak`,
  `podokes-aarch64.flatpak` and `flathub-payload.tar`. A `0.x` is a pre-release, so
  `releases/latest` does not find it. From `1.0.0` on, the shared workflow also moves the tags `v1`
  (the major version) and `latest` to the newest release; only `vX.Y.Z` stays where it is.

### Versions

- Tags are `vX.Y.Z`. While none is `1.0.0` or higher, `scripts/release-policy.sh` wants the version
  to be given and takes only `0.x.y` and `1.0.0`.
- From `1.0.0` on, a run without a version derives it from the types of the commits since the last
  release ([AGENTS.md](../../AGENTS.md#commit-messages)). With nothing that ships, it fails.
- A version is higher than every tag and than the one the tree carries. A tag `vX.Y.Z` is never
  moved or deleted, so a number never stands for two states of the code.

### The gate

`flatpak-release-gate` checks the tree that would be published, on both architectures, before there
is a tag. It builds the stable manifest offline, as Flathub does, from a `cargo-sources.json` made
from the tree's `Cargo.lock`, and runs `meson test` in it. The option `fio_check` is on, so the
bundled fio runs directly, with io_uring or libaio, and does every job of the three tests. Then
`flatpak-builder-lint` checks the manifest and the exported repository, with the screenshots
fetched. Its audit reads the advisories, which CI leaves out on a push.

### The payload

`flathub-check` writes what a repository on Flathub would hold: the manifest, with the tag in place
of the checkout, and every file it names. A dry run also builds it on both architectures from a
clean folder, which nothing else does. While Flathub has no repository there is nothing to compare
it with, and that step says so. The payload is attached to the release and pushed nowhere.

### Flathub

A release goes to GitHub only. Two things say so, and `meta/tests/release_conf.rs` refuses one
without the other:

- `build-aux/flathub/first-submission`, a marker that the shared scripts and workflows read: Flathub
  has no repository for the application;
- `FLATHUB := none` in the `Makefile`, before the fragments, so `make release` needs no word more.

Podokes is not submitted with `1.0.0`; the reason is in the [roadmap](roadmap.md#gate-for-100). If
that changes, both go, and `flathub.mk` and `flathub-release.sh` of make-common come.

### A dry run

`make release-dry-run VERSION=X.Y.Z` runs `release.yaml` on the current branch, as it is on GitHub.
It resolves the version and makes the bump as a patch, then runs the gate, the check and build of
the payload and the collection of the assets on the bumped tree. It pushes and opens nothing. Its
summary has the three results, and it fails unless all passed.

### When a step fails

After each, `make release VERSION=X.Y.Z` goes on from where it stopped.

| Failed | What there is | What to do |
| --- | --- | --- |
| The policy or the bump | nothing | correct the version, or what the run says |
| CI of the bump pull request, which is shown and not waited for | an open pull request | decline the merge and fix the cause on `main`; the next run refreshes the pull request |
| Deciding | the bump is merged, no tag | re-run if CI or GitHub failed for a moment; if CI really fails on the merge commit, running the same command again finds the same failed run, so fix it on `main` and release the next patch version; if the push was not the one bump commit, revert it and release again |
| The gate or the payload | the bump is merged, no tag | re-run if a runner or the network failed; otherwise fix it on `main` and release the next patch version, whose bump drops the entry that was never published |
| Publishing | the gate has passed | re-run: a draft or a published release is finished, never replaced |
| `release-publish.yaml` was cancelled while it waited | the bump is merged, no tag | "Re-run all jobs": a later push of a version file took its place |

### Set up once

- `main` is protected: a pull request and a green `ci-result`. The bump comes as a pull request too,
  but `make release` merges it with `gh pr merge --admin`, before its CI has ended, so the rules of
  the branch have to let the maintainer bypass them as an admin. What stands in for that CI is the one
  on the merge commit, which `release-publish.yaml` waits for before it gates or tags anything.
- GitHub Actions may open pull requests. No environment and no secret serves a release.
- The runtime, fio and libaio of the manifests are nothing that Dependabot knows. The weekly
  `scheduled-scan.yaml` fails when a newer one is out, and they are moved by hand.

The metainfo, which the rest of this page is about, is
`data/com.leinardi.Podokes.metainfo.xml.in.in`.

## The store listing

[Flathub's quality
guidelines](https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines/quality-guidelines)
are followed whether or not a submission comes. `meta/tests/metainfo.rs` checks the rules that can
be counted and `appstreamcli` does not know, `meta/tests/screenshots.rs` the pictures. The answers,
as of 2026-12-25:

| Guideline | Answer |
| --- | --- |
| No trademark violations | "Podokes" is a Greek word ("swift-footed"); the icon is drawn for it |
| Runtime not end-of-life | GNOME 51, the newest |
| Managed by the author | the ID is a domain of the author; verified on Flathub if a submission comes |
| Brand colours | a light and a dark purple, [below](#brand-colours) |
| Icon: size, footprint, contrast, detail, no shadow, style | a square SVG of 128 × 128 by GNOME's icon guidelines, chosen on 2026-12-25 out of seven designs and looked at on a light and on a dark background |
| Name: short, only the name, plain | "Podokes", 7 characters |
| Summary: at most 35 characters, not technical, sentence case, no name, no article | "Benchmark your drives", 21 characters |
| Description: does not repeat the summary, neither short nor long, no long list | three short paragraphs and a list of the three tests, each as the question it answers; what "verified" means and where a result is not; what a test writes; fio |
| Screenshots: 3 to 6, the best first, captions | six, the quick test first and its grid after it; each has one sentence without a full stop |
| Screenshots: English, tagged | taken in English, the language of the untagged ones |
| Screenshots: only the window, its shadow and corners, on Linux, default settings, at most 1000 × 700 | taken so by `make screenshots`, [below](#screenshots) |
| Screenshots: good content, up to date | the made-up computers of the demo, with results; taken again when what they show changes |
| Release notes: for every release, short, no boilerplate | written by `make release-bump`, those of `0.9.0` and `1.0.0` in `build-aux/release-notes/` |
| Age rating | OARS 1.1 with nothing that applies: no content of others, no network |

No other product is named, but fio: it is a part of the application, and does the reading and
writing. The models of drives in the screenshots are what the made-up computers have in them, as the
application shows the model of every drive.

## Brand colours

A store shows the icon on a banner of the brand colour, so the colour has to stand apart from the
icon and be neither near white nor near black. The icon is purple, and so are the colours: light
`#e5b8ee`, dark `#3d1a4f`. The contrast of the drive's purples with them, and with two that were
not taken:

| Colour | `#9141ac`, the body | `#813d9c`, its side |  |
| --- | --- | --- | --- |
| `#e5b8ee` | 3.5 : 1 | 4.0 : 1 | light |
| `#3d1a4f` | 2.4 : 1 | 2.1 : 1 | dark |
| `#dc8add` | 2.5 : 1 | 2.8 : 1 | too close to the icon |
| `#2e1240` | 2.8 : 1 | 2.4 : 1 | nearly black |

## Screenshots

`make screenshots` takes them into `data/screenshots/`: it installs the Devel Flatpak and runs
`scripts/demo-capture.sh --store`, which takes the pictures of `STORE` in
`src/demo/capture/manifest.rs` on a headless compositor. They show the demo's made-up computers in a
window of 1000 × 700, light, in English, without the stripes of the Devel build. The script refuses
a list that is not that of the metainfo, in its order, and two runs give the same files byte for
byte.

It then takes the same pictures in the dark style, with `--store-dark`, into
`data/screenshots-dark/`. The listing does not have them: they are for the home page of the site and
the README, which show the one that fits the reader's style.

They are committed with the change that alters what they show, after a look at them. The addresses
in the metainfo are those of `main`, not of a tag, because a release is checked before its tag
exists.

## Release notes

`make release-bump` writes the entry of a new version. The notes of the first release are
`build-aux/release-notes/first.txt`, one line for each thing that a new user can do. Those of `1.0.0`
are `first-stable.txt` beside it, in place of the subjects of its commits. Those of every later one
are the subjects of the `feat` and `fix` commits since the last tag.

## The linter

`make flatpak-lint-manifest` checks both manifests, and `make flatpak-lint-repo` the repository that
`make flatpak-build` exported. The first is a hook too. The second fetches the screenshots from
`main` on GitHub, so it reports a new one until its pull request is merged, and before the first
release it reports that there is no `<release>`.
