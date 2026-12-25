# Releases

What Podokes shows of itself in a store and in a release, and how that is made. The metainfo is
`data/com.leinardi.Podokes.metainfo.xml.in.in`.

## The store listing

[Flathub's quality
guidelines](https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines/quality-guidelines)
are followed whether or not a submission comes. `meta/tests/metainfo.rs` checks the rules that can be
counted and `appstreamcli` does not know, `meta/tests/screenshots.rs` the pictures. The answers, as
of 2026-12-25:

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
| Screenshots: 3 to 6, the best first, captions | five, the quick test first; each has one sentence without a full stop |
| Screenshots: English, tagged | taken in English, the language of the untagged ones |
| Screenshots: only the window, its shadow and corners, on Linux, default settings, at most 1000 × 700 | taken so by `make screenshots`, [below](#screenshots) |
| Screenshots: good content, up to date | the made-up computers of the demo, with results; taken again when what they show changes |
| Release notes: for every release, short, no boilerplate | written by `make release-bump`, those of the first release in `build-aux/release-notes/first.txt` |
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

They are committed with the change that alters what they show, after a look at them. The addresses
in the metainfo are those of `main`, not of a tag, because a release is checked before its tag
exists.

## Release notes

`make release-bump` writes the entry of a new version. The notes of the first release are
`build-aux/release-notes/first.txt`, one line for each thing that a new user can do; those of the
later ones are the subjects of the `feat` and `fix` commits since the last tag.

## The linter

`make flatpak-lint-manifest` checks both manifests, and `make flatpak-lint-repo` the repository that
`make flatpak-build` exported. While the repository is private the linter cannot fetch the
screenshots, and it reports them as missing and not mirrored: that is left for the dry run of the
first release. Before that release it also reports that there is no `<release>`.
