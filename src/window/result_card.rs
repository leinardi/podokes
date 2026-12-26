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

//! `PodokesResultCard`: the card of a result (ui.md, "Result card"), which draws the same on the screen as into the
//! picture that is saved or copied. It is always laid out for 800 × 450 and has colours of its own, whatever the size
//! and the style of the window. Its text does not grow with that of the desktop. To who does not see it, it is one
//! image with everything that is written on it.

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use gtk::{gdk, gio, glib, graphene, gsk, pango};

use crate::{
    config,
    graph::small::{Small, WIDTH as GRAPH_WIDTH},
    share::{
        Evidence,
        card::{Body, Card, Cell},
    },
};

/// The size of the picture.
const SIZE: (f32, f32) = (800.0, 450.0);
/// The room at the sides, above and below.
const SIDE: f32 = 36.0;
const ABOVE: f32 = 28.0;
const BELOW: f32 = 22.0;
/// The size of the application's icon, and of the sign of trust.
const ICON: f32 = 36.0;
const SIGN: f32 = 16.0;
/// Between what is beside each other.
const BETWEEN: f32 = 14.0;
/// The width of a column of values.
const VALUES: f32 = 160.0;
/// The most height of a graph, the room for its scale at its left, and that for its labels.
const GRAPH_HEIGHT: f32 = 170.0;
const SCALE_WIDTH: f32 = 44.0;
const LABELS: f32 = 22.0;
/// The radius of the corners on the screen.
const CORNER: f32 = 12.0;

/// The style of the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ImageStyle {
    #[default]
    Light,
    Dark,
}

/// The colours of a style. Those of a text have a contrast of 4.5:1 or more to the background.
struct Colours {
    background: gdk::RGBA,
    text: gdk::RGBA,
    dimmed: gdk::RGBA,
    line: gdk::RGBA,
    accent: gdk::RGBA,
    success: gdk::RGBA,
    error: gdk::RGBA,
}

impl Colours {
    fn of(style: ImageStyle) -> Self {
        let [background, text, dimmed, line, accent, success, error] = match style {
            ImageStyle::Light => [
                0x00fa_fafb,
                0x0032_3237,
                0x006a_6a70,
                0x00d9_d9dc,
                0x0004_61be,
                0x0000_7c3d,
                0x00c3_0000,
            ],
            ImageStyle::Dark => [
                0x0022_2226,
                0x00ff_ffff,
                0x00a9_a9ae,
                0x003d_3d42,
                0x0081_d0ff,
                0x0078_e9ab,
                0x00ff_938c,
            ],
        }
        .map(|colour: u32| {
            let [_, red, green, blue] = colour.to_be_bytes().map(|part| f32::from(part) / 255.0);
            gdk::RGBA::new(red, green, blue, 1.0)
        });
        Self {
            background,
            text,
            dimmed,
            line,
            accent,
            success,
            error,
        }
    }

    const fn of_ink(&self, ink: Ink) -> &gdk::RGBA {
        match ink {
            Ink::Text => &self.text,
            Ink::Dimmed => &self.dimmed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Text,
    Dimmed,
}

/// How a text is set. The size is in pixels of the picture.
#[derive(Clone, Copy)]
struct Font {
    size: i32,
    weight: pango::Weight,
    ink: Ink,
    is_code: bool,
    is_struck: bool,
}

impl Font {
    const fn new(size: i32, weight: pango::Weight) -> Self {
        Self {
            size,
            weight,
            ink: Ink::Text,
            is_code: false,
            is_struck: false,
        }
    }

    const fn dimmed(size: i32) -> Self {
        Self {
            ink: Ink::Dimmed,
            ..Self::new(size, pango::Weight::Normal)
        }
    }
}

/// A text at its place. Its corner is that of what is written, not of the layout.
#[derive(Clone)]
struct Set {
    layout: pango::Layout,
    ink: Ink,
    area: graphene::Rect,
}

impl Set {
    fn width(&self) -> f32 {
        self.area.width()
    }

    fn height(&self) -> f32 {
        self.area.height()
    }

    /// The text with its left upper corner at `x` and `y`.
    fn at(mut self, x: f32, y: f32) -> Self {
        self.area = graphene::Rect::new(x, y, self.width(), self.height());
        self
    }

    fn put(&self, snapshot: &gtk::Snapshot, colours: &Colours) {
        let (_, written) = self.layout.pixel_extents();
        snapshot.save();
        snapshot.translate(&graphene::Point::new(
            self.area.x() - pixels(written.x()),
            self.area.y() - pixels(written.y()),
        ));
        snapshot.append_layout(&self.layout, colours.of_ink(self.ink));
        snapshot.restore();
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "pixels of a picture of a fixed size: a thousand at most"
)]
const fn pixels(count: i32) -> f32 {
    count as f32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a share of a width of a few hundred pixels"
)]
fn along(from: f32, length: f32, part: f64) -> f32 {
    length.mul_add(part as f32, from)
}

/// Sets texts for the picture.
struct Setter {
    context: pango::Context,
}

impl Setter {
    /// `text` in `lines` lines at most, in a width of `room`. What does not fit is left out at its end.
    fn set(&self, text: &str, font: Font, room: f32, lines: i32) -> Set {
        let layout = pango::Layout::new(&self.context);
        layout.set_text(text);
        let mut description = pango::FontDescription::new();
        description.set_family(if font.is_code {
            "Adwaita Mono, monospace"
        } else {
            "Adwaita Sans, sans-serif"
        });
        description.set_weight(font.weight);
        description.set_absolute_size(f64::from(font.size * pango::SCALE));
        layout.set_font_description(Some(&description));
        let attributes = pango::AttrList::new();
        attributes.insert(pango::AttrFontFeatures::new("tnum"));
        if font.is_struck {
            attributes.insert(pango::AttrInt::new_strikethrough(true));
        }
        layout.set_attributes(Some(&attributes));
        #[expect(clippy::cast_possible_truncation, reason = "a width in the picture")]
        layout.set_width(room.max(1.0) as i32 * pango::SCALE);
        layout.set_ellipsize(pango::EllipsizeMode::End);
        if lines > 1 {
            layout.set_wrap(pango::WrapMode::WordChar);
            layout.set_height(-lines);
        } else {
            layout.set_single_paragraph_mode(true);
        }
        let (_, written) = layout.pixel_extents();
        Set {
            layout,
            ink: font.ink,
            area: graphene::Rect::new(0.0, 0.0, pixels(written.width()), pixels(written.height())),
        }
    }
}

/// Where everything of a card is.
struct Arrangement {
    icon: graphene::Rect,
    sign: graphene::Rect,
    texts: Vec<Set>,
    /// The heights of the lines across the card.
    lines: Vec<f32>,
    /// The graph, whose texts are among the others.
    plot: Option<graphene::Rect>,
}

/// The middle of the card: its texts, the lines across it, and the graph with its texts.
type Middle = (Vec<Set>, Vec<f32>, Option<(graphene::Rect, Vec<Set>)>);

impl Arrangement {
    /// The arrangement of `card`, from right to left if it `is_mirrored`.
    fn of(card: &Card, setter: &Setter, is_mirrored: bool) -> Self {
        let right = SIZE.0 - SIDE;
        let room = right - SIDE;
        let heavy = |size| Font::new(size, pango::Weight::Heavy);
        let small = Font::dimmed(13);

        // The head.
        let beside_icon = SIDE + ICON + BETWEEN;
        let name = setter.set(&gettext("Podokes"), heavy(17), room / 2.0, 1);
        let with = setter.set(&card.measured_with, small, room / 2.0, 1);
        let room_at_end = right - beside_icon - with.width().max(name.width()) - 2.0 * BETWEEN;
        let bold = Font::new(15, pango::Weight::Bold);
        let kind = setter.set(&card.kind, bold, room_at_end, 1);
        let day = setter.set(&card.day, small, room_at_end, 1);
        let second = ABOVE + name.height().max(kind.height());
        let head_ends = second + with.height().max(day.height());
        let icon = graphene::Rect::new(
            SIDE,
            f32::midpoint(ABOVE, head_ends) - ICON / 2.0,
            ICON,
            ICON,
        );

        // The drive.
        let drive_top = head_ends + BETWEEN;
        let drive = setter.set(&card.drive, heavy(22), room, 1);
        let place = setter.set(&card.place, small, room, 1);
        let place_top = drive_top + drive.height();
        let body_top = place_top + place.height() + BETWEEN;

        // The foot, from below.
        let version = setter.set(&card.version, small, room / 3.0, 1);
        let beside_sign = SIDE + SIGN + BETWEEN / 2.0;
        let room_for_trust = right - beside_sign - version.width() - 2.0 * BETWEEN;
        let evidence = setter.set(&card.evidence, small, room_for_trust, 1);
        let foot = SIZE.1 - BELOW - evidence.height().max(version.height());
        let rule = foot - BETWEEN / 2.0 - 3.0;
        let sign = graphene::Rect::new(SIDE, foot + (evidence.height() - SIGN) / 2.0, SIGN, SIGN);

        let mut texts = vec![
            name.at(beside_icon, ABOVE),
            with.at(beside_icon, second),
            at_end(kind, right, ABOVE),
            at_end(day, right, second),
            drive.at(SIDE, drive_top),
            place.at(SIDE, place_top),
            evidence.at(beside_sign, foot),
            at_end(version, right, foot),
        ];
        let (of_body, mut lines, plot): Middle = match &card.body {
            Body::Table { head, rows } => {
                let rows: Vec<[Vec<Set>; 3]> =
                    rows.iter().map(|row| of_row(row, setter, room)).collect();
                table(head_of(head, setter, room), rows, body_top, rule)
            }
            Body::Curve {
                sentence,
                graph,
                lines,
                caption,
            } => {
                let sentence = setter.set(sentence, heavy(20), room, 2);
                let caption = setter.set(caption, small, room, 2);
                let caption_top = rule - BETWEEN / 2.0 - caption.height();
                let graph_top = body_top + sentence.height() + BETWEEN / 2.0;
                let height = (caption_top - BETWEEN / 2.0 - graph_top).min(GRAPH_HEIGHT);
                let whole = graphene::Rect::new(SIDE, graph_top, GRAPH_WIDTH, height);
                let sets = vec![sentence.at(SIDE, body_top), caption.at(SIDE, caption_top)];
                let drawn = graph
                    .as_ref()
                    .map(|graph| graph_texts(graph, lines.as_deref(), setter, whole));
                (sets, Vec::new(), drawn)
            }
        };
        texts.extend(of_body);
        lines.push(rule);
        let mut arrangement = Self {
            icon,
            sign,
            texts,
            lines,
            plot: None,
        };
        if is_mirrored {
            arrangement.mirror();
        }
        // Everything in a graph goes from left to right in every language.
        if let Some((plot, labels)) = plot {
            arrangement.plot = Some(plot);
            arrangement.texts.extend(labels);
        }
        arrangement
    }

    fn mirror(&mut self) {
        let mirrored = |area: &graphene::Rect| {
            let x = SIZE.0 - area.x() - area.width();
            graphene::Rect::new(x, area.y(), area.width(), area.height())
        };
        self.icon = mirrored(&self.icon);
        self.sign = mirrored(&self.sign);
        for text in &mut self.texts {
            text.area = mirrored(&text.area);
        }
    }
}

/// `text` ending at `right`.
fn at_end(text: Set, right: f32, y: f32) -> Set {
    let x = right - text.width();
    text.at(x, y)
}

/// The room for the names of the workloads, beside two columns of values.
fn names(room: f32) -> f32 {
    room - 2.0 * (VALUES + BETWEEN)
}

fn head_of(head: &[String; 3], setter: &Setter, room: f32) -> [Set; 3] {
    let widths = [names(room), VALUES, VALUES];
    let mut widths = widths.into_iter();
    head.each_ref().map(|text| {
        let room = widths.next().unwrap_or(VALUES);
        setter.set(text, Font::dimmed(12), room, 1)
    })
}

/// The texts of a cell below each other: the name of the workload and its code, or a value and what is below it.
fn of_row(row: &crate::share::card::Row, setter: &Setter, room: f32) -> [Vec<Set>; 3] {
    let code = Font {
        is_code: true,
        ..Font::dimmed(11)
    };
    let value = |cell: &Cell| {
        let font = Font {
            ink: if cell.is_struck {
                Ink::Dimmed
            } else {
                Ink::Text
            },
            is_struck: cell.is_struck,
            ..Font::new(19, pango::Weight::Bold)
        };
        let mut sets = vec![setter.set(&cell.speed, font, VALUES, 1)];
        if !cell.below.is_empty() {
            sets.push(setter.set(&cell.below, Font::dimmed(11), VALUES, 2));
        }
        sets
    };
    [
        vec![
            setter.set(
                &row.name,
                Font::new(14, pango::Weight::Normal),
                names(room),
                1,
            ),
            setter.set(&row.code, code, names(room), 1),
        ],
        value(&row.reading),
        value(&row.writing),
    ]
}

/// The table between `top` and `bottom`, with a line above each row.
fn table(head: [Set; 3], rows: Vec<[Vec<Set>; 3]>, top: f32, bottom: f32) -> Middle {
    let right = SIZE.0 - SIDE;
    let ends = [None, Some(right - VALUES - BETWEEN), Some(right)];
    let put = |text: Set, end: Option<f32>, y: f32| match end {
        Some(end) => at_end(text, end, y),
        None => text.at(SIDE, y),
    };
    let head_height = head.iter().map(Set::height).fold(0.0, f32::max);
    let cell = |sets: &Vec<Set>| sets.iter().map(Set::height).sum::<f32>();
    let heights: Vec<f32> = rows
        .iter()
        .map(|row| row.iter().map(cell).fold(0.0, f32::max))
        .collect();
    // What is left is shared by the rows, above and below each.
    let left = bottom - top - head_height - heights.iter().sum::<f32>();
    let count = heights.iter().map(|_| 1.0).sum::<f32>().max(1.0);
    let gap = (left / (2.0 * count + 1.0)).clamp(1.0, 12.0);
    let mut texts: Vec<Set> = head
        .into_iter()
        .zip(ends)
        .map(|(text, end)| put(text, end, top))
        .collect();
    let mut lines = Vec::new();
    let mut y = top + head_height + gap;
    for (row, height) in rows.into_iter().zip(heights) {
        lines.push(y);
        y += gap;
        for (sets, end) in row.into_iter().zip(ends) {
            let mut at = y;
            for set in sets {
                let next = at + set.height();
                texts.push(put(set, end, at));
                at = next;
            }
        }
        y += height + gap;
    }
    (texts, lines, None)
}

/// Where the values of `graph` are in `whole`, and its texts: the scale at the left, the axis below, and what the lines
/// are above.
fn graph_texts(
    graph: &Small,
    lines: Option<&str>,
    setter: &Setter,
    whole: graphene::Rect,
) -> (graphene::Rect, Vec<Set>) {
    let font = Font::dimmed(12);
    let (left, right) = (whole.x() + SCALE_WIDTH, whole.x() + whole.width());
    let set = |text: &str| setter.set(text, font, whole.width(), 1);
    let line = set("0").height();
    let plot = graphene::Rect::new(
        left,
        whole.y() + line + 4.0,
        right - left,
        whole.height() - line - 4.0 - LABELS,
    );
    let mut texts: Vec<Set> = lines
        .map(|text| at_end(set(text), right, whole.y()))
        .into_iter()
        .collect();
    texts.extend(graph.scale.iter().map(|tick| {
        let y = height(plot, tick.at) - line / 2.0;
        at_end(set(&tick.label), left - 6.0, y)
    }));
    texts.extend(graph.ticks.iter().map(|tick| {
        let text = set(&tick.label);
        let centred = along(left, plot.width(), tick.at) - text.width() / 2.0;
        // One that would run over the edge ends there.
        let x = centred.clamp(left - 2.0, right - text.width());
        text.at(x, plot.y() + plot.height() + LABELS - line)
    }));
    (plot, texts)
}

/// Where the part `at` of the scale of `plot` is.
fn height(plot: graphene::Rect, at: f64) -> f32 {
    along(plot.y() + plot.height(), -plot.height(), at)
}

fn stroke(width: f32, dash: &[f32]) -> gsk::Stroke {
    let stroke = gsk::Stroke::new(width);
    stroke.set_dash(dash);
    stroke.set_line_join(gsk::LineJoin::Round);
    stroke
}

fn draw_graph(snapshot: &gtk::Snapshot, graph: &Small, plot: graphene::Rect, colours: &Colours) {
    for tick in &graph.scale {
        let y = height(plot, tick.at).round();
        let line = graphene::Rect::new(plot.x(), y, plot.width(), 1.0);
        snapshot.append_color(&colours.line, &line);
    }
    let bottom = plot.y() + plot.height();
    if let Some(fall) = graph.fall {
        let x = along(plot.x(), plot.width(), fall);
        let path = gsk::PathBuilder::new();
        path.move_to(x, plot.y());
        path.line_to(x, bottom);
        snapshot.append_stroke(&path.to_path(), &stroke(1.5, &[5.0, 4.0]), &colours.dimmed);
    }
    for line in &graph.lines {
        let dash: &[f32] = if line.is_dashed { &[7.0, 5.0] } else { &[] };
        for piece in &line.pieces {
            let points: Vec<(f32, f32)> = piece
                .iter()
                .map(|spot| {
                    let x = along(plot.x(), plot.width(), spot.along);
                    (x, height(plot, spot.height))
                })
                .collect();
            let (Some(first), Some(last)) = (points.first(), points.last()) else {
                continue;
            };
            if graph.is_filled {
                let around = [(first.0, bottom)]
                    .into_iter()
                    .chain(points.iter().copied());
                let area = super::graph::path(around.chain([(last.0, bottom)]), true);
                let below = colours.accent.with_alpha(0.15);
                snapshot.append_fill(&area, gsk::FillRule::Winding, &below);
            }
            let path = super::graph::path(points.iter().copied(), false);
            snapshot.append_stroke(&path, &stroke(2.0, dash), &colours.accent);
        }
    }
}

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::glib;

    use super::{Card, ImageStyle, SIZE};

    /// The width it asks for.
    const WIDTH: i32 = 572;
    const LEAST_WIDTH: i32 = 240;

    #[derive(Debug, Default)]
    pub struct ResultCard {
        pub(super) card: RefCell<Option<Card>>,
        pub(super) style: Cell<ImageStyle>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResultCard {
        const NAME: &'static str = "PodokesResultCard";
        type Type = super::ResultCard;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("result-card");
            klass.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for ResultCard {}

    impl WidgetImpl for ResultCard {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        #[expect(
            clippy::cast_possible_truncation,
            reason = "a height of a few hundred pixels"
        )]
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                return (LEAST_WIDTH, WIDTH, -1, -1);
            }
            let width = if for_size < 0 { WIDTH } else { for_size };
            let height = (super::pixels(width) * SIZE.1 / SIZE.0).round() as i32;
            (height, height, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.obj().draw_preview(snapshot);
        }
    }
}

glib::wrapper! {
    /// The card.
    pub struct ResultCard(ObjectSubclass<imp::ResultCard>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The `texts` as sentences, for who hears them. Some end with a full stop already.
fn in_sentences(texts: &[String]) -> String {
    let texts: Vec<&str> = texts
        .iter()
        .map(|text| text.trim_end_matches('.'))
        .collect();
    format!("{}.", texts.join(". "))
}

impl ResultCard {
    /// Shows `card` in `style`.
    pub(super) fn show(&self, card: Card, style: ImageStyle) {
        let imp = self.imp();
        self.update_property(&[gtk::accessible::Property::Label(&in_sentences(
            &card.texts(),
        ))]);
        imp.card.replace(Some(card));
        imp.style.set(style);
        self.queue_draw();
    }

    /// What is written on it.
    pub(super) fn texts(&self) -> Vec<String> {
        self.imp()
            .card
            .borrow()
            .as_ref()
            .map_or_default(Card::texts)
    }

    fn setter(&self) -> Setter {
        let context = self.create_pango_context();
        // The distances are those of the picture at every size of the preview.
        context.set_round_glyph_positions(false);
        Setter { context }
    }

    /// The card at its size, whatever the scale of the display.
    fn draw(&self, snapshot: &gtk::Snapshot) {
        let card = self.imp().card.borrow();
        let Some(card) = card.as_ref() else {
            return;
        };
        let colours = Colours::of(self.imp().style.get());
        let is_mirrored = self.direction() == gtk::TextDirection::Rtl;
        let arrangement = Arrangement::of(card, &self.setter(), is_mirrored);
        let whole = graphene::Rect::new(0.0, 0.0, SIZE.0, SIZE.1);
        snapshot.append_color(&colours.background, &whole);
        for y in &arrangement.lines {
            let line = graphene::Rect::new(SIDE, y.round(), SIZE.0 - 2.0 * SIDE, 1.0);
            snapshot.append_color(&colours.line, &line);
        }
        let place = |area: &graphene::Rect, draw: &dyn Fn(f64, f64)| {
            snapshot.save();
            snapshot.translate(&graphene::Point::new(area.x(), area.y()));
            draw(f64::from(area.width()), f64::from(area.height()));
            snapshot.restore();
        };
        let icon = format!("resource://{}/icon.svg", config::RESOURCE_BASE_PATH);
        let icon = gtk::IconPaintable::for_file(&gio::File::for_uri(&icon), 36, 2);
        place(&arrangement.icon, &|width, height| {
            icon.snapshot(snapshot, width, height);
        });
        let sign = gtk::IconTheme::for_display(&self.display()).lookup_icon(
            card.trust.glyph().icon(),
            &[],
            16,
            2,
            gtk::TextDirection::Ltr,
            gtk::IconLookupFlags::empty(),
        );
        let ink = match card.trust {
            Evidence::Verified => colours.success,
            Evidence::FromMemory => colours.error,
            Evidence::NoDrive | Evidence::NoCounters | Evidence::NotChecked => colours.dimmed,
        };
        place(&arrangement.sign, &|width, height| {
            sign.snapshot_symbolic(snapshot, width, height, &[ink; 4]);
        });
        if let (
            Some(plot),
            Body::Curve {
                graph: Some(graph), ..
            },
        ) = (arrangement.plot, &card.body)
        {
            draw_graph(snapshot, graph, plot, &colours);
        }
        for text in &arrangement.texts {
            text.put(snapshot, &colours);
        }
    }

    /// The card in the size of the widget, with round corners.
    fn draw_preview(&self, snapshot: &gtk::Snapshot) {
        let (width, height) = (pixels(self.width()), pixels(self.height()));
        let area = graphene::Rect::new(0.0, 0.0, width, height);
        let frame = gsk::RoundedRect::from_rect(area, CORNER);
        snapshot.push_rounded_clip(&frame);
        snapshot.save();
        snapshot.scale(width / SIZE.0, height / SIZE.1);
        self.draw(snapshot);
        snapshot.restore();
        snapshot.pop();
        let line = Colours::of(self.imp().style.get()).line;
        snapshot.append_border(&frame, &[1.0; 4], &[line; 4]);
    }

    /// The picture. None when there is nothing to draw it with.
    pub(super) fn picture(&self) -> Option<gdk::Texture> {
        let snapshot = gtk::Snapshot::new();
        self.draw(&snapshot);
        let renderer = self.native()?.renderer()?;
        let whole = graphene::Rect::new(0.0, 0.0, SIZE.0, SIZE.1);
        Some(renderer.render_texture(snapshot.to_node()?, Some(&whole)))
    }

    /// What of `card` touches something else, or is outside of the room for it.
    #[cfg(test)]
    pub(crate) fn touching(&self, card: &Card, is_mirrored: bool) -> Vec<String> {
        let arrangement = Arrangement::of(card, &self.setter(), is_mirrored);
        let mut areas: Vec<(String, graphene::Rect)> = arrangement
            .texts
            .iter()
            .map(|set| (set.layout.text().into(), set.area))
            .collect();
        areas.push(("the icon".to_owned(), arrangement.icon));
        areas.push(("the sign".to_owned(), arrangement.sign));
        let inside =
            graphene::Rect::new(SIDE - 0.5, 12.0, SIZE.0 - 2.0 * SIDE + 1.0, SIZE.1 - 24.0);
        let mut found = Vec::new();
        for (index, (name, area)) in areas.iter().enumerate() {
            if !inside.contains_rect(area) {
                found.push(format!("{name:?} is outside"));
            }
            for (other, beside) in &areas[index + 1..] {
                if area
                    .intersection(beside)
                    .is_some_and(|both| both.width() > 0.5 && both.height() > 0.5)
                {
                    found.push(format!("{name:?} touches {other:?}"));
                }
            }
            let crosses = |line: &&f32| area.y() < **line && **line < area.y() + area.height();
            if arrangement.lines.iter().any(|line| crosses(&line)) {
                found.push(format!("{name:?} is on a line"));
            }
        }
        found
    }

    /// Whether something of `card` is left out at its end.
    #[cfg(test)]
    pub(crate) fn is_cut(&self, card: &Card) -> bool {
        let arrangement = Arrangement::of(card, &self.setter(), false);
        arrangement
            .texts
            .iter()
            .any(|set| set.layout.is_ellipsized())
    }
}

#[cfg(test)]
mod tests {
    use super::in_sentences;

    #[test]
    fn a_sentence_has_one_full_stop() {
        let texts = ["Podokes", "The speed fell to 7.5 MB/s.", "Speed over time"];
        assert_eq!(
            in_sentences(&texts.map(str::to_owned)),
            "Podokes. The speed fell to 7.5 MB/s. Speed over time."
        );
    }
}
