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

ifndef MK_LOCAL_SMOKE_TEST_INCLUDED
MK_LOCAL_SMOKE_TEST_INCLUDED := 1

# Local snippet (NOT part of make-common): the launch test of the bundle flatpak.mk builds.

.PHONY: smoke-test
smoke-test: flatpak-bundle ## Launch the Devel bundle on a headless weston, quit it, and run its fio
	scripts/smoke-test.sh $(FLATPAK_BUNDLE)

endif  # MK_LOCAL_SMOKE_TEST_INCLUDED
