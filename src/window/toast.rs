// Copyright 2026 Roberto Leinardi.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! The toasts of the window and of its dialogs.

use adw::prelude::*;

use super::Window;

/// The most characters in a line, so that a toast fits in a window of any width with large text too.
const WIDE_CHARS: i32 = 64;
const NARROW_CHARS: i32 = 26;
/// The same beside a button.
const NARROW_CHARS_WITH_BUTTON: i32 = 18;

/// A toast that says `text`, with `button` if there is one, for `window` or for a dialog, which is never wide. A text
/// without room for one line gets another: libadwaita's own label would drop its end. An overlay makes a toast as high as
/// it is at its natural width, so that is limited here.
pub(super) fn toast(text: &str, button: Option<&str>, window: Option<&Window>) -> adw::Toast {
    let narrow = if button.is_some() {
        NARROW_CHARS_WITH_BUTTON
    } else {
        NARROW_CHARS
    };
    let label = gtk::Label::builder()
        .label(text)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .max_width_chars(narrow)
        .xalign(0.0)
        .css_classes(["heading"])
        .build();
    if let Some(window) = window {
        // The window can get another width while the toast is there.
        window
            .bind_property("narrow", &label, "max-width-chars")
            .transform_to(move |_, is_narrow: bool| {
                Some(if is_narrow { narrow } else { WIDE_CHARS })
            })
            .sync_create()
            .build();
    }
    // The overlay tells a screen reader that a toast appeared, and knows no words but those of its own label. The overlay
    // says these too: a widget that was never shown has no way to a screen reader yet, and to say it by the window ends
    // the application where no accessibility bus runs (GTK 4.22).
    label.connect_map(|label| {
        if let Some(overlay) = label.ancestor(adw::ToastOverlay::static_type()) {
            overlay.announce(&label.text(), gtk::AccessibleAnnouncementPriority::Medium);
        }
    });
    let toast = adw::Toast::builder().custom_title(&label).build();
    toast.set_button_label(button);
    toast
}
