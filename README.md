<h1 align="center">
  <img alt="Podokes icon" width="96" src="data/icons/com.leinardi.Podokes.svg">
  <br>Podokes
</h1>

<p align="center"><strong>Find out how fast your drive really is, and whether you can trust the number.</strong></p>

<p align="center">
  <a href="https://github.com/leinardi/podokes/actions/workflows/ci.yaml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/leinardi/podokes/ci.yaml?branch=main&style=flat-square"></a>
  <a href="https://github.com/leinardi/podokes/actions/workflows/docs.yaml"><img alt="Docs" src="https://img.shields.io/github/actions/workflow/status/leinardi/podokes/docs.yaml?branch=main&label=docs&style=flat-square"></a>
  <a href="COPYING.txt"><img alt="License" src="https://img.shields.io/github/license/leinardi/podokes?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://leinardi.github.io/podokes/">Documentation</a> ·
  <a href="#-installation">Install</a> ·
  <a href="#-usage">Usage</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="data/screenshots-dark/quick-test.png">
    <img alt="A finished quick test: reading and writing speeds, verified by the drive's own counters"
      src="data/screenshots/quick-test.png" width="800">
  </picture>
</p>

Podokes is a GNOME application that measures how fast a drive reads and writes. A speed can come from
the computer's memory instead of the drive, so Podokes compares each result with what the drive itself
counted, and calls it verified only when the two agree.
[Can the result be trusted?](https://leinardi.github.io/podokes/trust/) says what that proves, and what
it does not.

## ✨ Features

- **Results you can trust:** checked against the drive's own counters, and marked when they varied or
  another program was in the way.
- **Three tests, three questions:** how fast is the drive, which block size reaches full speed, and
  does a long write slow down?
- **What held it back:** a slow slot, a USB 2.0 connection, encryption or a busy processor, where that
  is known.
- **History and sharing:** compare before and after a change, and share a result as an image, as text
  for a forum, or as JSON and CSV.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="data/screenshots-dark/sustained-write.png">
    <img alt="A sustained write that fell from 3,390 to 1,550 MB/s after about 101 GB"
      src="data/screenshots/sustained-write.png" width="800">
  </picture>
</p>

## 📦 Installation

Podokes is a Flatpak for x86-64 and aarch64. Download the bundle for your computer from the
[releases](https://github.com/leinardi/podokes/releases), then install it. The first command adds
Flathub, where the GNOME runtime comes from:

```bash
flatpak remote-add --user --if-not-exists flathub \
  https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./podokes-x86_64.flatpak
flatpak run com.leinardi.Podokes
```

## 🚀 Usage

Choose a place in the sidebar and press **Start Quick Test**. The test writes a temporary file there,
up to 12 GB in all with the usual settings (23 GB on Btrfs), and removes it afterwards. The amount is
shown before the start, and your own files are not touched.

The tests and the history are on the command line too; `help` in place of `run quick` lists the
commands:

```bash
flatpak run com.leinardi.Podokes run quick
```

## 🛠️ Building from source

```bash
make meson-setup
make meson-compile
make meson-run
```

This builds the development version, which has data of its own.
The packages it needs and the Flatpak build are in [CONTRIBUTING.md](CONTRIBUTING.md#prerequisites),
and how the code is laid out is in the [architecture](docs/architecture.md).

## 🏛️ The name

Podokes is said /poˈdɔː.kɛːs/, "poh-DAW-kess". It is the ancient Greek *podōkēs* (ποδώκης),
"swift-footed", which Homer calls Achilles.

## 🤝 Contributing

Bug reports and results from unusual drives go to the
[issue tracker](https://github.com/leinardi/podokes/issues). [CONTRIBUTING.md](CONTRIBUTING.md) covers
the checks, branches and commits, and [SECURITY.md](SECURITY.md) how to report a vulnerability
privately.

## 📝 License

Podokes is free software under the [GNU General Public License, version 3 or later](COPYING.txt). The
reading and writing is done by [fio](https://github.com/axboe/fio), the flexible I/O tester by Jens
Axboe, which comes with Podokes under the GNU General Public License, version 2.
