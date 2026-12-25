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

ifndef MK_LOCAL_SCREENSHOTS_INCLUDED
MK_LOCAL_SCREENSHOTS_INCLUDED := 1

# Local snippet (NOT part of make-common): the screenshots of the store listing, taken by the
# installed Devel Flatpak on a private headless weston (scripts/demo-capture.sh --store): STORE in
# src/demo/capture/manifest.rs, light, in English and without the stripes of the Devel build. Needs
# weston and dbus-run-session, next to what the Flatpak builds need.

SCREENSHOTS_DIR ?= data/screenshots

.PHONY: screenshots
screenshots: flatpak-install ## Take the screenshots of the store listing into data/screenshots (needs weston)
	scripts/demo-capture.sh --store $(SCREENSHOTS_DIR)

endif  # MK_LOCAL_SCREENSHOTS_INCLUDED
