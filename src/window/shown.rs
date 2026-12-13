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

//! What the window shows, read from its widgets and not from the state that they were given: the capture and
//! the check of the demo compare it with what should be there.

use adw::{prelude::*, subclass::prelude::*};

use super::{Window, result_card::ResultCard};

/// The texts on the screen.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// Those of the content, with the title in its header bar, or of "Looking for Drives".
    pub(crate) content: Vec<String>,
    /// Those of the sidebar: none while it is not shown.
    pub(crate) sidebar: Vec<String>,
    /// Those of the dialog that is open.
    pub(crate) dialog: Vec<String>,
    /// Those of the toasts.
    pub(crate) toasts: Vec<String>,
    /// The title of the row that is drawn as the selected one, if one is.
    pub(crate) highlighted: Vec<String>,
    /// The tooltip of the selected place, which names its drive, also while the sidebar is not shown.
    pub(crate) selected: Option<String>,
}

/// The children of `widget`.
fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> + use<> {
    std::iter::successors(widget.first_child(), WidgetExt::next_sibling)
}

/// The texts of the labels, cards and text views below `widget` that are on the screen.
fn texts(widget: &gtk::Widget) -> Vec<String> {
    if !widget.is_mapped() {
        return Vec::new();
    }
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        return vec![label.text().into()];
    }
    if let Some(card) = widget.downcast_ref::<ResultCard>() {
        return card.texts();
    }
    if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
        let buffer = view.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
        return vec![text.into()];
    }
    children(widget).flat_map(|child| texts(&child)).collect()
}

/// The titles of the rows below `widget` that are on the screen and drawn as selected.
fn highlighted(widget: &gtk::Widget) -> Vec<String> {
    if !widget.is_mapped() {
        return Vec::new();
    }
    if widget.is::<gtk::ListBoxRow>() && widget.state_flags().contains(gtk::StateFlags::SELECTED) {
        return texts(widget).into_iter().take(1).collect();
    }
    children(widget)
        .flat_map(|child| highlighted(&child))
        .collect()
}

impl Window {
    pub(crate) fn shown(&self) -> Shown {
        let imp = self.imp();
        let mut content = texts(imp.loading.upcast_ref());
        content.append(&mut texts(imp.content_page.upcast_ref()));
        Shown {
            content,
            sidebar: texts(imp.sidebar.upcast_ref()),
            dialog: self
                .visible_dialog()
                .map_or_else(Vec::new, |dialog| texts(dialog.upcast_ref())),
            toasts: children(imp.toasts.upcast_ref())
                .filter(|child| child != imp.pages.upcast_ref::<gtk::Widget>())
                .flat_map(|child| texts(&child))
                .collect(),
            highlighted: highlighted(imp.sidebar.upcast_ref()),
            selected: imp
                .sidebar
                .selected_item()
                .and_then(|item| item.tooltip())
                .map(Into::into),
        }
    }

    /// Lets the spinner of "Looking for Drives" stand still, so that every picture of it is the same.
    pub(crate) fn hold_spinner(&self) {
        self.imp()
            .loading
            .set_paintable(Some(&adw::SpinnerPaintable::new(None::<&gtk::Widget>)));
    }
}
