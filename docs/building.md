# Building from source

The [releases](https://github.com/leinardi/podokes/releases) have ready bundles. Build Podokes yourself
to change it, or to use it without Flatpak.

## With Meson

Podokes needs GTK 4.22, libadwaita 1.9 and GLib 2.88 or later, `blueprint-compiler` 0.16 or later, and
Rust through [`rustup`](https://rustup.rs/), which takes the release that `rust-toolchain.toml` names.
To run a test it also needs fio 3.41 or later. On Ubuntu 26.04:

```bash
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev \
  blueprint-compiler meson gettext desktop-file-utils appstream fio
git clone https://github.com/leinardi/podokes.git
cd podokes
make meson-setup
make meson-compile
make meson-run
```

This is the development version. It has a history and settings of its own, beside those of an installed
Podokes, and runs from the build folder without being installed.

A build outside of Flatpak lists every place that stores data, not only those below `/media`,
`/run/media` and `/mnt`.

## As a Flatpak

This needs `flatpak`, and `org.flatpak.Builder` from Flathub. It brings its own fio.

```bash
make flatpak-install
flatpak run com.leinardi.Podokes.Devel
```

The development version is installed as `com.leinardi.Podokes.Devel`, beside the stable one.
`make flatpak-build-stable` builds the stable one as a release does, offline and from a clean state;
it needs `uv` too.

## Look around without a drive

```bash
GSETTINGS_BACKEND=memory meson devenv -C _build ./src/podokes demo
```

The demo shows the real window with made-up drives, results and tests. It tests no drive.

## Next

[CONTRIBUTING.md](https://github.com/leinardi/podokes/blob/main/CONTRIBUTING.md) has the checks a
change has to pass, and the [architecture](architecture.md) says how the code is laid out.
