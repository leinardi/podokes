# Contributing

Bug reports, results from unusual drives, translations and pull requests are welcome. Podokes is
maintained in spare time, so reviews happen on a best-effort basis.

## Opening issues

Use the issue templates: a bug report, a feature request or a question. For a bug, give the version
of Podokes, how it was installed, the drive and how it is connected, the filesystem, and the
terminal output with `RUST_LOG=debug`. Leave out serial numbers.

Security issues go through private reporting, not a public issue: see [SECURITY.md](SECURITY.md).

## Prerequisites

- Linux with a C compiler, the development files of GTK 4.22, libadwaita 1.9 and GLib 2.88 or later,
  Meson, `blueprint-compiler` 0.16 or later, gettext and the two validators the build runs
  (`desktop-file-validate`, `appstreamcli`). To run a test from the uninstalled build, also fio 3.41
  or later; the Flatpak brings its own. On Ubuntu 26.04:

  ```bash
  sudo apt install build-essential libgtk-4-dev libadwaita-1-dev blueprint-compiler meson gettext \
    desktop-file-utils appstream fio
  ```

- Rust through `rustup`: `rust-toolchain.toml` pins the release and its components.
- [`pre-commit`](https://pre-commit.com/): install the hooks once with `make pre-commit-install` (it
  installs both the `pre-commit` and the `commit-msg` hook).
- For `make check`: [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny), and the
  `org.flatpak.Builder` Flatpak from Flathub, which checks the manifests.
- For the Flatpak builds: `flatpak` with the same `org.flatpak.Builder`, `uv` for the offline sources
  of the stable build, and `weston` for `make smoke-test`, `make demo-check` and the pictures of the
  demo.
- For `make demo-check`, which presses keys and reads what a screen reader gets:

  ```bash
  sudo apt install xvfb python3-xlib python3-gi gir1.2-atspi-2.0 at-spi2-core
  ```

## Building and running

The development build has the application ID `com.leinardi.Podokes.Devel`, so it installs next to
the stable application and keeps its own settings and data.

```bash
make meson-setup     # once: meson setup _build -Dprofile=development
make meson-compile   # build with Meson
make meson-run       # run uninstalled, with the compiled resources and schema
make flatpak-install # build the Devel Flatpak and install it for the user
flatpak run com.leinardi.Podokes.Devel
```

`make help` lists every target. How the application is put together is in
[docs/architecture.md](docs/architecture.md).

## Checks

```bash
make verify       # build, rustfmt check, clippy -D warnings, tests, rustdoc, meson test
make check        # the full pre-commit suite, the authoritative local gate
make check-stage  # the same on the staged files only
make smoke-test   # build the Devel Flatpak, start and quit it on a headless weston, run its fio
```

`make docs-build` builds the documentation site from `docs/` with `uv`, and refuses a broken link.

The table in [AGENTS.md](AGENTS.md#validation-matrix) says which extra checks a change to a given
file needs.

A few rules the tools do not enforce:

- Nothing blocks the GTK main thread: reading the drives, running fio and file I/O happen on worker
  threads.
- A result is only called verified when the drive's own counters agree with it.
- Every user-visible string is translatable, and every interactive widget has an accessible label.
- No serial number of a drive enters the repository, fixtures included.

## Branches and pull requests

Development happens on `main`, the trunk: open pull requests against it. Name branches
`<type>/<short-description>` (`fix/stop-before-cleanup`). Keep a pull request to one logical change.

Pull requests are merged with merge commits, so every commit lands on the trunk as it is: each
commit needs a correct message, not just the pull request.

An automatic reviewer comments on pull requests. On one from a fork, a maintainer starts it. If one
of its findings is wrong, say why in its conversation.

## Commit messages

All commits follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) with
a scope: `<type>(<scope>)[!]: <description>`, lower case and imperative. The `commit-msg` hook
enforces it.

```text
fix(runner): stop fio before the folder is removed
feat(history): compare two runs
docs(architecture): describe the run record
```

Types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`, `style`, `revert`.
Mark a breaking change with `!` before the colon or a `BREAKING CHANGE:` footer. Pick the type by
whether the change should ship: a refactor, a performance improvement or a revert that changes the
application users receive is a `fix` (or a `feat`). The `feat` and `fix` subjects become the release
notes.

## Translations

Every translatable source is listed in `po/POTFILES.in` (a test in `meta/` checks that the list is
complete). To add a language, add its code to `po/LINGUAS` and its `.po` file to `po/`. After a
change to the strings, refresh the template and the translations:

```bash
meson compile -C _build podokes-pot
meson compile -C _build podokes-update-po
```

## Reused code

A file adapted from another project of the same author keeps a provenance line below the licence
header (`Adapted from <repo>/<path> at <commit>, ...`). Keep it when changing the file.
