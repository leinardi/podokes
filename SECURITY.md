# Security policy

## Supported versions

Only the latest release receives fixes. Until there is one, that is `main`.

## Reporting a vulnerability

Report it privately through GitHub's [private vulnerability
reporting](https://github.com/leinardi/podokes/security/advisories/new), not in a public issue or
pull request. Include the version of Podokes, how it was installed, what the issue exposes or
weakens, and how to reproduce it.

Podokes is maintained in spare time, so reports are handled on a best-effort basis. You will get an
answer in the advisory, and the fix is credited there unless you prefer otherwise.

## Scope

In scope: anything Podokes itself does wrong, such as a mount point name, a run record or an output
of fio that makes the application crash, write or delete outside its own test directory, or publish
private data in a shared result or a support report; or a Flatpak permission wider than the
application needs.

Out of scope: vulnerabilities in the GNOME runtime, and in fio itself, unless Podokes uses it in a
way that exposes them.

## Security model

- Podokes never asks for root and installs no helper. It writes to a drive only through files, in a
  directory of its own that it removes, and never to a raw device.
- As a Flatpak it has these permissions, and no others: the display sockets, the folders where drives
  are mounted (`/media`, `/run/media` and `/mnt`), and, read-only, what udev knows of the computer's
  devices (`/run/udev`) and what the kernel tells of Btrfs filesystems (`/sys/fs/btrfs`). It has no
  network access. Another folder is reached through the folder portal, and files are saved through
  the file chooser portal.
- What it reads from `/sys`, udev, the mount table, fio and its own records is checked before use,
  with a limit on its size. Names of drives and mount points are shown as text, never as markup.
- Shared results leave out serial numbers, the names of the computer and the user, and folder paths.
  Two of their texts were written by others and can hold anything: the drive's model, as the drive
  reports it, which is left out when a private name is found in it, and the note, which is in a
  shared result only when you ask for it.
  A recording of a computer for the tests, made with the `capture` example, leaves out the same and
  the identifiers of drives and filesystems, and what its mount table says of installed programs, and
  is refused if a check finds one of the values it knows.
  A support report is scanned for every private value before it is written, and refused if one is
  found.
