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

ifndef MK_LOCAL_COMPARE_MACHINE_INCLUDED
MK_LOCAL_COMPARE_MACHINE_INCLUDED := 1

# Local snippet (NOT part of make-common): the readers of the machine crate, on this computer and inside
# the bundle flatpak.mk builds.

MACHINE_CAPTURE ?= target/x86_64-unknown-linux-musl/release/examples/capture
# The places both sides must have, a file outside the repository; see scripts/compare-machine.sh.
REQUIRED_PLACES ?=

.PHONY: compare-machine
compare-machine: machine-capture flatpak-bundle ## Compare what the readers say on this computer and in the Flatpak (REQUIRED_PLACES=file.json)
	scripts/compare-machine.sh $(MACHINE_CAPTURE) $(FLATPAK_BUNDLE) $(REQUIRED_PLACES)

endif  # MK_LOCAL_COMPARE_MACHINE_INCLUDED
