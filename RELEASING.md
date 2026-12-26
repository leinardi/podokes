# Releasing

The short version. How it works, the one-time setup and what to do when a step fails are in
[docs/internal/release.md](docs/internal/release.md).

Needs `gh` logged in as the maintainer, and `jq`. Run everything from the trunk, `main`, up to date.

## A release

```bash
make audit-deps                       # the advisories, which CI does not read on a push
make release-dry-run VERSION=X.Y.Z    # the dry run of the current branch; see below when it is needed
make release VERSION=X.Y.Z            # dispatch, bump pull request, [y/N] merge, publish on GitHub
```

Before `1.0.0` the version is always given, and is a `0.x.y`. From `1.0.0` on, a run without `VERSION`
derives it from the Conventional Commits since the last release, and `make release` reads it back from
the bump pull request it opens; check it in the diff before you confirm the merge.

A release goes to GitHub only: `FLATHUB` is `none` in the `Makefile` as long as
[Flathub has no repository for Podokes](docs/internal/release.md#flathub).

The dry run pushes and opens nothing. It is the only build of the payload before the tag. Run it before
the first release, and before every one that changes `Cargo.lock`, the manifests or anything in
`build-aux/` since the last; otherwise it is optional.

## Test what was released

Download the bundle of this computer from the release, then:

```bash
scripts/smoke-test.sh --stable podokes-x86_64.flatpak
```

It installs the bundle for itself alone, starts it, runs a short test and leaves nothing behind.

## When something fails

Fix the cause, then run **the same `make release` command again**. It reads from GitHub what is already
done and continues from there: it never dispatches, merges or publishes twice. A failed or cancelled
workflow run is offered one re-run of its failed jobs. To fix a real bug first, decline the merge and
fix it on the trunk: the next run refreshes the pull request onto it. Each step is in [the
table](docs/internal/release.md#when-a-step-fails).

`ASSUME_YES=1` answers every `[y/N]` with yes, `ASSUME_YES=0` with no.
