<h1 align="center">
  <img alt="Podokes icon" width="96" src="data/icons/com.leinardi.Podokes.svg">
  <br>Podokes
</h1>

<p align="center"><strong>Measure how fast a drive is, and whether the result can be trusted.</strong></p>

<p align="center">
  <a href="https://github.com/leinardi/podokes/actions/workflows/ci.yaml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/leinardi/podokes/ci.yaml?branch=main&style=flat-square"></a>
  <a href="COPYING.txt"><img alt="License" src="https://img.shields.io/github/license/leinardi/podokes?style=flat-square"></a>
</p>

<p align="center">
  <a href="#-installation">Install</a> ·
  <a href="#-usage">Usage</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

<p align="center">
  <img alt="A finished quick test: reading and writing speeds, verified by the drive's own counters"
    src="data/screenshots/quick-test.png" width="800">
</p>

Podokes (/poˈdɔː.kɛːs/, "poh-DAW-kess") is a GNOME application that measures how fast a drive reads
and writes. A speed can come from the computer's memory instead of the drive, so Podokes compares each
result with what the drive itself counted, and calls it verified only when the two agree.

Where the drive behind a folder is not known, as with a network share or a ZFS pool, the result says
that it is not verified. Verified means that the data came from the drive or went to it. It does not
mean that the drive is healthy, or that every program will reach this speed.

## ✨ Features

- **Quick Test:** large files and small pieces, read and written, repeated to show how much the
  values vary.
- **Block Sizes:** the speed at 13 block sizes, and the smallest that reaches full speed.
- **Sustained Write:** one long write, to see whether the drive slows down, and after how much.
- **What held it back:** a slow port, encryption, a busy processor or another program, where that is
  known.
- **History:** notes, baselines, and comparisons that say "faster" only when the difference is larger
  than the variation of the drive.
- **Sharing:** a result as an image, as text for a forum, or as JSON and CSV.

<p align="center">
  <img alt="A sustained write that fell from 3,390 to 1,550 MB/s after about 101 GB"
    src="data/screenshots/sustained-write.png" width="800">
</p>

## 📦 Installation

Podokes is a Flatpak for x86-64 and aarch64. Download the bundle for your computer from the
[releases](https://github.com/leinardi/podokes/releases), then install it. The first command adds
Flathub, where the GNOME runtime comes from:

```bash
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./podokes-x86_64.flatpak
flatpak run com.leinardi.Podokes
```

A bundle does not update itself: install a newer one the same way.

## 🚀 Usage

Choose a place in the sidebar and press **Start Quick Test**. The test writes a temporary file there
and removes it afterwards; Podokes says how much it may write before it starts. It never needs root,
and your own files are not touched.

The tests and the history are on the command line too:

```bash
flatpak run com.leinardi.Podokes places
flatpak run com.leinardi.Podokes run quick
flatpak run com.leinardi.Podokes history
```

`flatpak run com.leinardi.Podokes help` lists every command, and `help run` the options of one.

## 🛠️ Building from source

```bash
make meson-setup
make meson-compile
make meson-run
```

This builds the development version, which installs beside the stable one. The packages it needs and
the Flatpak build are in [CONTRIBUTING.md](CONTRIBUTING.md#prerequisites), and how the code is laid
out is in the [architecture](docs/architecture.md).

## 🤝 Contributing

Bug reports and results from unusual drives go to the
[issue tracker](https://github.com/leinardi/podokes/issues). [CONTRIBUTING.md](CONTRIBUTING.md) covers
the checks, branches and commits, and [SECURITY.md](SECURITY.md) how to report a vulnerability
privately.

## 📝 License

Podokes is free software under the [GNU General Public License, version 3 or later](COPYING.txt). The
reading and writing is done by [fio](https://github.com/axboe/fio), the flexible I/O tester by Jens
Axboe, which comes with Podokes under the GNU General Public License, version 2.
