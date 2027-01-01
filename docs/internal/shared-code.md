# Shared code

The repository tooling of Podokes is shared with the author's other projects. Each piece lives in
one place and is pinned here:

| From | What | Pinned by |
| --- | --- | --- |
| [make-common](https://github.com/leinardi/make-common) v1.22.4 | the make fragments and the scripts named in the `Makefile` (`MK_COMMON_FILES`, `MK_COMMON_SCRIPTS`), and the `check-license-headers` hook | the committed copies and the commit in `.mk/.mk-common-version`; the hook's `rev` |
| [ai-code-review](https://github.com/leinardi/ai-code-review) | the review of every pull request (`ai-review.yaml`) | the tag `v1`, which every 1.x release moves, so there is no pin to move here |
| [rust-common](https://github.com/leinardi/rust-common) v5.0.0 | `repo-meta`, the repository checks the `meta` tests run | the tag in `meta/Cargo.toml` and the commit in `meta/Cargo.lock` |
| [gh-reusable-workflows](https://github.com/leinardi/gh-reusable-workflows) v1.9.0 | the warm-up of the pre-commit cache; `version-bump-pr`, `release-on-merge`, `simple-tag-and-release`, `flatpak-release-gate`, `flathub-check` and `flatpak-release-assets`, which make a [release](release.md) | the full commit SHA of the `uses:` in `.github/workflows/` |
| [gh-composite-actions](https://github.com/leinardi/gh-composite-actions) v1.6.1 | `ci-changes`, what a pull request may skip, `ci-result`, the verdict of a run, and `setup-cargo-deny` | the full commit SHA of each `uses:` |

A change to any of them is made there and released, then the pin is moved here: `make
mk-common-update` for make-common, Dependabot or an edit for the others. Never edit a fetched file
here.

The documentation site comes from the `zensical-site` skill of repo-docs-toolkit: its setup by way of
Cautes at `b931766`, its home page from version 1.2.0. `overrides/home.html` and
`docs/stylesheets/home.css` are used as shipped, and `docs/stylesheets/brand.css` has the colours of
Podokes. Zensical is pinned in `tools/docs/uv.lock`,
which Dependabot moves.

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
- The jobs and triggers of the workflows, and the reviewer's settings in `.ai-code-review.yaml`.
- The `meta` tests of rules only this repository has, next to the shared ones in `meta/tests/`. Each
  shared check is run on the real files and on altered copies of them, so a wrong parameter that
  makes it pass on nothing fails too.
- Two parts of make-common are not fetched, `flathub.mk` and `flathub-release.sh`: they open pull
  requests on Flathub, which has [no repository](release.md#flathub) for Podokes.
