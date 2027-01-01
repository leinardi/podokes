---
title: Home
template: home.html
hide: [navigation, toc]
home:
  tagline: Find out how fast your drive really is, and whether you can trust the number.
  logo: https://raw.githubusercontent.com/leinardi/podokes/main/data/icons/com.leinardi.Podokes.svg
  actions:
    - { text: Install, link: getting-started/#install, primary: true }
    - { text: GitHub, link: https://github.com/leinardi/podokes }
---

<div class="rdt-showcase" markdown>

![A quick test: 3,325 MB/s reading, 3,532 MB/s writing][quick-test]{ .only-light }
![A quick test: 3,325 MB/s reading, 3,532 MB/s writing, dark style][quick-test-dark]{ .only-dark }

</div>

## A number you can trust

A speed can come from your computer's memory instead of the drive. Podokes makes sure that you notice:

1. **It goes around the memory**, so that the drive has to do the work.
2. **It asks the drive's own counters** how much it really read and wrote.
3. **It tells you the answer.** The result says "Verified", or why not.

[What "verified" means, and what it does not](trust.md)

## See what the big number hides

<div class="rdt-gallery" markdown>

![A long write that slows down after about 101 GB][sustained-write]{ .only-light }
![A long write that slows down after about 101 GB, dark style][sustained-write-dark]{ .only-dark }
Long writes: see whether your drive slows down, and after how much.

![The speed at 13 block sizes][block-sizes]{ .only-light }
![The speed at 13 block sizes, dark style][block-sizes-dark]{ .only-dark }
Block sizes: find the smallest one that reaches full speed.

![Two quick tests compared, before and after an update][comparison]{ .only-light }
![Two quick tests compared, before and after an update, dark style][comparison-dark]{ .only-dark }
Before and after: know whether a change made a real difference.

</div>

## Easy on your drive and your files

- **You see the amount before you start.** A quick test writes up to 12 GB, or 23 GB on Btrfs, and
  [each test](tests.md) names its own.
- **Your files stay as they are.** Podokes works in a temporary folder and removes it afterwards.
- **It measures speed, not health.** A fast drive can still be a failing one.

## The name

Podokes is said /poˈdɔː.kɛːs/, "poh-DAW-kess". It is the ancient Greek *podōkēs* (ποδώκης),
"swift-footed", which Homer calls Achilles.

[quick-test]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/quick-test.png
[quick-test-dark]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots-dark/quick-test.png
[sustained-write]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/sustained-write.png
[sustained-write-dark]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots-dark/sustained-write.png
[block-sizes]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/block-sizes.png
[block-sizes-dark]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots-dark/block-sizes.png
[comparison]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/comparison.png
[comparison-dark]: https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots-dark/comparison.png
