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

ifndef MK_LOCAL_DEMO_INCLUDED
MK_LOCAL_DEMO_INCLUDED := 1

# Local snippet (NOT part of make-common): the pictures of the demo, from the Devel Flatpak, and
# its check on the Meson build.

# Where the pictures go.
DEMO_CAPTURES ?= _demo/captures

.PHONY: demo-capture
demo-capture: flatpak-install ## Take a picture of every state of the demo that is due (DEMO_CAPTURES=folder)
	scripts/demo-capture.sh $(DEMO_CAPTURES)

.PHONY: demo-check
demo-check: meson-compile ## Check the demo on the real window: controls, room of the texts, keyboard, screen reader; planted faults fail
	scripts/demo-check.sh $(MESON_BUILD_DIR)
	scripts/demo-check.sh --planted $(MESON_BUILD_DIR)

endif  # MK_LOCAL_DEMO_INCLUDED
