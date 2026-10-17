# Shared code

The repository tooling of Podokes is shared with the author's other projects. Each piece lives in
one place and is pinned here:

| From | What | Pinned by |
| --- | --- | --- |
| [make-common](https://github.com/leinardi/make-common) v1.22.0 | the make fragments and the scripts named in the `Makefile` (`MK_COMMON_FILES`, `MK_COMMON_SCRIPTS`), and the `check-license-headers` hook | the committed copies and the commit in `.mk/.mk-common-version`; the hook's `rev` |

Two more come with the tasks of M0 that use them ([roadmap](roadmap.md#m0-project-setup)):
[rust-common](https://github.com/leinardi/rust-common) v4.3.0, whose `repo-meta` runs the checks of
the `meta` tests, pinned by its tag in `meta/Cargo.toml` and by its commit in `meta/Cargo.lock`
(task 2); and [gh-reusable-workflows](https://github.com/leinardi/gh-reusable-workflows) v1.9.0,
pinned by the full commit SHA of each `uses:` (task 5).

A change to any of them is made there and released, then the pin is moved here: `make
mk-common-update` for make-common, Dependabot or an edit for the others. Never edit a fetched file
here.

## Why rust-common is used in meta/ only

The application depends on none of rust-common's crates:

- Its crates other than `repo-meta` serve services: a settings file, an HTTP server, MQTT, Docker
  images. A GTK application has none of these, and rust-common holds no GTK code.
- A dependency of the application enters `Cargo.lock`, the licence and advisory policy of
  `deny.toml`, and `cargo-sources.json`, from which the Flatpak builds offline. A git dependency
  there needs a source entry of its own, for code the application would not run.

`meta/` is a workspace of its own for that reason ([architecture.md](../architecture.md#workspace)):
`repo-meta` and what it needs stay in `meta/Cargo.lock`.

## What stays here

- What is Podokes's in the shared tools: `build-aux/release.conf`, the parameters of each `meta`
  test, the inputs of each workflow call.
- The jobs and triggers of the workflows.
- The `meta` tests of rules only this repository has, next to the shared ones in `meta/tests/`. Each
  shared check is run on the real files and on altered copies of them, so a wrong parameter that
  makes it pass on nothing fails too.
- The release scripts that are not fetched yet (`release.sh`, `release-policy.sh` and those for
  Flathub) and the release workflows: they come with M7.
