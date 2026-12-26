#!/usr/bin/env bash
#
# Copyright 2026 Roberto Leinardi.
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <https://www.gnu.org/licenses/>.
#
# Looks for private values in everything that a push would make public: every object that a ref reaches, so files
# that were deleted since, their paths, the messages and identities of commits and tags, and the names of refs.
#
# Usage: scripts/scan-private.sh LIST [REPOSITORY]
#   LIST        a file outside the repository, with a kind, whitespace and a value on each line; # starts a comment
#   REPOSITORY  the repository to look in, bare or not (default: the one of this script)
#
# The kinds are serial, wwn, uuid, mac, machine-id and name, and the list needs at least one value of each. A value
# is found in either case, without its separators, and with the bytes of each pair swapped, as ATA stores them; a
# name only as a whole word. Without the list it looks for e-mail addresses, addresses of private networks, home
# folders, keys and tokens. What may be there is in .scan-private.conf, beside its reason.
#
# It prints counts, kinds, lines of the list and objects, never a value.
#
# Exit status: 0 nothing found, 1 something found, 2 the scan could not be made as it has to be.

set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
	sed -n '/^# Usage/,/^$/p' "$0" >&2
	exit 2
fi
home=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

python3 -I - "$home" "$1" "${2:-$home}" <<'EOF'
import collections
import fnmatch
import os
import pathlib
import re
import subprocess
import sys

KINDS = ("serial", "wwn", "uuid", "mac", "machine-id", "name")
SEPARATORS = re.compile(r"[^0-9a-z]")
# Below this a value is found by chance; a name is a whole word, and may be short.
SHORTEST = 6
RULES = ".scan-private.conf"
PATTERNS = {
    # The domains that RFC 2606 keeps for examples are nobody's.
    "e-mail": rb"[\w.+-]+@(?!(?:[\w-]+\.)*(?:example\.(?:com|net|org)|example|invalid|test|localhost)(?!\.?[\w-]))"
    rb"(?:[0-9a-z][\w-]*\.)+[a-z]{2,}\b",
    "private-address": rb"(?<![\w.])(?:10\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])|192\.168)\.\d{1,3}\.\d{1,3}(?!\.?\w)",
    "home": rb"/(?:home|users)/[\w.-]*\w",
    "secret": rb"-----begin (?:[a-z0-9]+ )*private key(?: block)?-----|\b(?:gh[oprsu]_[0-9a-z]{30,}|github_pat_\w{30,}"
    rb"|glpat-[\w-]{20,}|sk-ant-[\w-]{20,}|xox[abprs]-[\w-]{10,}|akia[0-9a-z]{16}|aiza[\w-]{35}"
    rb"|eyj[\w-]{10,}\.eyj[\w-]{10,}\.[\w-]{10,})",
}


def stop(message):
    print(f"scan-private: {message}", file=sys.stderr)
    sys.exit(2)


def fail(kind, _, trace):
    """An error of the script itself is no finding. Its text could have a value in it."""
    while trace.tb_next:
        trace = trace.tb_next
    print(f"scan-private: {kind.__name__} on line {trace.tb_lineno} of the script in Python", file=sys.stderr)
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(2)


sys.excepthook = fail


def swapped(text):
    return "".join(text[at + 1] + text[at] for at in range(0, len(text), 2)).strip()


def forms(kind, value):
    """What a value looks like where it is found, in lower case."""
    value = value.lower()
    if kind == "name":
        return {value}
    bare = re.sub(r"^(?:0x|naa\.|eui\.|nvme\.)", "", value)
    joined = SEPARATORS.sub("", bare)
    found = {value, bare, joined}
    if kind == "mac":
        pairs = re.findall("..", joined)
        found |= {":".join(pairs), "-".join(pairs)}
    # ATA pads a text of odd length with a space, before it or after it.
    for text in (bare, joined):
        found |= {swapped(text)} if len(text) % 2 == 0 else {swapped(" " + text), swapped(text + " ")}
    return {form for form in found if len(form) >= SHORTEST}


def read_list(path, roots):
    path = pathlib.Path(path).resolve()
    if any(path.is_relative_to(root) for root in roots):
        stop("the list is inside a repository; keep it outside")
    try:
        lines = path.read_text().splitlines()
    except (OSError, UnicodeDecodeError):
        stop("the list cannot be read")
    values = []
    for number, line in enumerate(lines, start=1):
        # A comment is a line of its own, or follows a value and whitespace.
        fields = re.sub(r"(?:^|\s)#.*", "", line).split(maxsplit=1)
        if not fields:
            continue
        kind, value = fields[0], fields[1].strip() if len(fields) > 1 else ""
        if kind not in KINDS:
            stop(f"line {number} of the list has no kind that is known")
        if len(value) < (2 if kind == "name" else SHORTEST) or (kind != "name" and not forms(kind, value)):
            stop(f"line {number} of the list has a value too short to look for")
        values.append((number, kind, value))
    counts = collections.Counter(kind for _, kind, _ in values)
    print("The list has " + ", ".join(f"{counts[kind]} {kind}" for kind in KINDS))
    missing = [kind for kind in KINDS if not counts[kind]]
    if missing:
        stop("the list has no value of the kind " + ", ".join(missing))
    return values


def read_accepted(path):
    accepted = {}
    if not path.exists():
        return accepted
    for number, line in enumerate(path.read_text().splitlines(), start=1):
        if not line.strip() or line.startswith("#"):
            continue
        rule, _, reason = line.partition(" -- ")
        fields = rule.split()
        if fields[:1] == ["known"] and len(fields) == 3 and fields[1] in PATTERNS:
            fields.append("anywhere")
        elif fields[:1] != ["accept"] or len(fields) != 4:
            stop(f"{path.name}:{number}: neither 'known PATTERN VALUE' nor 'accept KIND VALUE PLACE'")
        if not reason.strip():
            stop(f"{path.name}:{number}: no reason after ' -- '")
        accepted[(fields[1], fields[2].lower(), fields[3])] = number
    return accepted


home, list_path, repository = sys.argv[1:]
# Without what a hook of git exports, which would name another repository.
environment = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
environment["GIT_NO_REPLACE_OBJECTS"] = "1"


def git(*arguments, given=None):
    ended = subprocess.run(["git", "-C", repository, *arguments], input=given, capture_output=True, env=environment)
    if ended.returncode:
        stop(f"git {arguments[0]} failed")
    return ended.stdout


if git("rev-parse", "--is-shallow-repository").strip() != b"false":
    stop("the repository is a shallow clone, which does not have its whole history")
top = pathlib.Path(os.fsdecode(git("rev-parse", "--absolute-git-dir").strip())).resolve()
values = read_list(list_path, [pathlib.Path(home).resolve(), top.parent if top.name == ".git" else top])
accepted = read_accepted(pathlib.Path(home) / RULES)
used = set()

names = git("for-each-ref", "--format=%(refname)").splitlines()
objects = list(dict.fromkeys(line.split(b" ")[0] for line in git("rev-list", "--all", "--objects").splitlines()))
if not objects:
    stop("no ref reaches anything")

content = {}
batch = git("cat-file", "--batch", given=b"\n".join(objects) + b"\n")
at = 0
while at < len(batch):
    end = batch.index(b"\n", at)
    name, form, size = batch[at:end].split(b" ")
    content[name] = (form, batch[end + 1 : end + 1 + int(size)])
    at = end + 2 + int(size)


def entries(tree):
    at = 0
    while at < len(tree):
        space, end = tree.index(b" ", at), tree.index(b"\0", at)
        yield tree[at:space], tree[space + 1 : end], tree[end + 1 : end + 21].hex().encode()
        at = end + 21


# Every path that an object has in any commit: one that is accepted at one path is not at another.
paths = collections.defaultdict(set)
seen = set()
left = [(data[5:45], b"") for form, data in content.values() if form == b"commit"]
# A tree that no commit has, but a tag, with those below it.
trees = {name for name, (form, _) in content.items() if form == b"tree"}
inside = {entry for name in trees for _, _, entry in entries(content[name][1])}
left += [(name, b"") for name in trees - inside]
while left:
    tree, above = left.pop()
    if (tree, above) in seen:
        continue
    seen.add((tree, above))
    for mode, name, entry in entries(content[tree][1]):
        path = above + name
        if mode == b"40000":
            left.append((entry, path + b"/"))
        paths[entry].add(path)

wanted = []
for number, kind, value in values:
    for form in forms(kind, value):
        text = form.encode()
        word = re.compile(rb"(?<![0-9a-z])" + re.escape(text) + rb"(?![0-9a-z])") if kind == "name" else None
        wanted.append((number, kind, value.lower(), text, word))
patterns = {kind: re.compile(pattern) for kind, pattern in PATTERNS.items()}


def hits(data):
    """(line of the list or None, kind, value, offset) of the first time each value is in the data."""
    data = data.lower()
    found = {}
    for number, kind, value, text, word in wanted:
        if text not in data:
            continue
        match = word.search(data) if word else None
        if word and not match:
            continue
        found.setdefault((number, kind, value), match.start() if match else data.index(text))
    for kind, pattern in patterns.items():
        for match in pattern.finditer(data):
            found.setdefault((None, kind, match[0].decode("utf-8", "replace")), match.start())
    return [(*key, offset) for key, offset in found.items()]


def is_accepted(kind, value, places):
    # The file with the rules has the values of all of them, which is no use of any.
    if any(rule[:2] == (kind, value) for rule in accepted):
        elsewhere = [place for place in places if place != RULES]
        if places and not elsewhere:
            return True
        places = elsewhere
    # Each place has to be accepted.
    if (kind, value, "anywhere") in accepted:
        used.add((kind, value, "anywhere"))
        return True
    for place in places:
        fitting = [rule for rule in accepted if rule[:2] == (kind, value) and fnmatch.fnmatchcase(place, rule[2])]
        if not fitting:
            return False
        used.update(fitting)
    return bool(places)


found = collections.Counter()


def look(data, where, places, lines=True):
    for number, kind, value, offset in hits(data):
        if is_accepted(kind, value, places):
            found["accepted"] += 1
            continue
        found[kind] += 1
        source = f" (line {number} of the list)" if number else ""
        line = f", line {data.count(b'\n', 0, offset) + 1}" if lines else ""
        print(f"FOUND {kind}{source} in {where}{line}")


for name in names:
    text = os.fsdecode(name)
    look(name, "the name of the ref of " + git("rev-parse", text).decode()[:12], [f"ref:{text}"], lines=False)
every_path = {path: entry for entry, those in paths.items() for path in those}
for path, entry in sorted(every_path.items()):
    look(path, f"the path of {entry.decode()[:12]}", [os.fsdecode(path)], lines=False)
closed = 0
for name, (form, data) in content.items():
    short = name.decode()[:12]
    if form == b"blob":
        places = [os.fsdecode(path) for path in sorted(paths[name])]
        shown = next((os.fsdecode(path) for path in sorted(paths[name]) if not hits(path)), "a path not shown")
        look(data, f"blob {short} ({ascii(shown)[1:-1]})", places)
        closed += data.startswith((b"\x1f\x8b", b"\x28\xb5\x2f\xfd", b"\xfd7zXZ", b"PK\x03\x04", b"BZh", b"\x89PNG"))
    elif form != b"tree":
        look(data, f"{form.decode()} {short}", [f"{form.decode()}:{name.decode()}"])

forms_seen = collections.Counter(form.decode() for form, _ in content.values())
print(
    f"Looked in {forms_seen['commit']} commits, {forms_seen['tag']} tags, {forms_seen['blob']} blobs, "
    f"{len(every_path)} paths and {len(names)} refs"
)
if closed:
    print(f"Not looked into: {closed} pictures and compressed files")
if unused := sorted(number for rule, number in accepted.items() if rule not in used):
    print(f"Rules of {RULES} that nothing needed, on line " + ", ".join(map(str, unused)))
print(f"Accepted: {found.pop('accepted', 0)}")
if found:
    print("Found: " + ", ".join(f"{count} {kind}" for kind, count in sorted(found.items())))
    sys.exit(1)
print("Found nothing")
EOF
