---
title: Home
template: home.html
hide: [navigation, toc]
home:
  tagline: Measure how fast a drive is, and whether the result can be trusted.
  logo: https://raw.githubusercontent.com/leinardi/podokes/main/data/icons/com.leinardi.Podokes.svg
  actions:
    - { text: Download, link: https://github.com/leinardi/podokes/releases, primary: true }
    - { text: Getting started, link: getting-started/ }
    - { text: GitHub, link: https://github.com/leinardi/podokes }
---

<div class="rdt-showcase" markdown>

![A finished quick test: 3,325 MB/s reading and 3,532 MB/s writing, verified by the drive's own counters](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/quick-test.png)

</div>

<div class="rdt-install" markdown>

```bash
flatpak remote-add --user --if-not-exists flathub \
  https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./podokes-x86_64.flatpak
flatpak run com.leinardi.Podokes
```

</div>

## Features

<div class="grid cards" markdown>

- :lucide-shield-check:{ .lg }

    **Results you can trust**

    Every value is compared with what the drive itself counted. It is called verified only when the
    two agree, and [the page says why not](trust.md) when they do not.

- :lucide-gauge:{ .lg }

    **Three tests, three questions**

    How fast is the drive, which block size reaches full speed, and does a long write slow down?
    [Each test](tests.md) says what it writes before it starts.

- :lucide-search:{ .lg }

    **What held it back**

    A slot that is too slow, a USB 2.0 connection, encryption, a busy processor or another program,
    named beside the result where that is known.

- :lucide-history:{ .lg }

    **History and sharing**

    Every result is kept, to [compare](history.md) before and after a change, or to share as an
    image, as text for a forum, or as JSON and CSV.

</div>

## The name

Podokes is said /poˈdɔː.kɛːs/, "poh-DAW-kess". It is the ancient Greek *podōkēs* (ποδώκης),
"swift-footed", which Homer calls Achilles.

## Screenshots

<div class="grid" markdown>

![A sustained write that fell from 3,390 to 1,550 MB/s after about 101 GB](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/sustained-write.png)

![The speed at 13 block sizes, with the size that reaches full speed marked](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/block-sizes.png)

![Two quick tests compared, before and after a firmware update](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/comparison.png)

![The history, with the results of each drive](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/history.png)

</div>
