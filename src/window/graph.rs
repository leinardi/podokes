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
//
// The colours from the style, the layout of texts and the readout are from src/widgets/graph.rs of Cautes at f5f54ab,
// adapted.

//! `PodokesGraph`: a [`Graph`](model::Graph), drawn with its scale, its axis, its legend and the readout under the
//! pointer. It is drawn again when it is given another graph, when the pointer comes to another value, and when its
//! size or its style changes. Everything in it goes from left to right in every language, as on a scale, and to who
//! does not see it, it is one image with a summary.

use adw::{prelude::*, subclass::prelude::*};
use gtk::{gdk, glib, glib::clone, graphene, gsk, pango};

use crate::graph::{
    self as model, Curve, GAP, Label, Look, Marker, Plot, Point, Sample, over_time::Spot,
};

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use super::model;

    /// The width it asks for.
    const WIDTH: i32 = 820;
    const LEAST_WIDTH: i32 = 280;

    #[derive(Debug)]
    pub struct Graph {
        pub(super) model: RefCell<Option<model::Graph>>,
        /// Whether the pointer shows the values below it.
        pub(super) reads_out: Cell<bool>,
        /// Which readout the pointer is at.
        pub(super) pointed: Cell<Option<usize>>,
        /// The hidden children whose colours it draws with.
        pub(super) inks: RefCell<Vec<gtk::Widget>>,
        /// Its handlers on the style manager, which outlives it.
        pub(super) style_handlers: RefCell<Vec<glib::SignalHandlerId>>,
        /// How often it was drawn.
        #[cfg(test)]
        pub(super) drawings: Cell<u32>,
    }

    impl Default for Graph {
        fn default() -> Self {
            Self {
                model: RefCell::default(),
                reads_out: Cell::new(true),
                pointed: Cell::default(),
                inks: RefCell::default(),
                style_handlers: RefCell::default(),
                #[cfg(test)]
                drawings: Cell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Graph {
        const NAME: &'static str = "PodokesGraph";
        type Type = super::Graph;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("graph");
            klass.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for Graph {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_up();
        }

        fn dispose(&self) {
            for ink in self.inks.take() {
                ink.unparent();
            }
            let style = adw::StyleManager::default();
            for handler in self.style_handlers.take() {
                style.disconnect(handler);
            }
        }
    }

    impl WidgetImpl for Graph {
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
            let height = self.obj().height_for(width).ceil() as i32;
            (height, height, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            #[cfg(test)]
            self.drawings.set(self.drawings.get() + 1);
            self.obj().draw_on(snapshot);
        }
    }
}

glib::wrapper! {
    /// The graph.
    pub struct Graph(ObjectSubclass<imp::Graph>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The classes of the hidden children, in the order of [`Inks`].
const INKS: [&str; 7] = [
    "graph-orange",
    "graph-purple",
    "graph-green",
    "graph-accent",
    "graph-readout",
    "graph-readout-background",
    "graph-shade",
];

/// The radius of a filled marker, and half the side of a hollow one.
const MARKER: f32 = 3.5;
const RING: f32 = 8.0;
const LINE: f32 = 2.0;
/// The sample of a line in the legend, and the room after it and after its text.
pub(super) const SAMPLE: (f32, f32) = (30.0, 12.0);
const AFTER_SAMPLE: f32 = 6.0;
const AFTER_ITEM: f32 = 18.0;
/// The room inside the readout, and between its names and its values.
const PADDING: f32 = 8.0;
const BETWEEN: f32 = 16.0;

/// The line of a curve over time, and how opaque what is below it is.
const CURVE: f32 = 1.25;
const BELOW_CURVE: f32 = 0.12;
/// The dashes of the box up to the limit, of the line of a drop, and of the levels.
const BOX: [f32; 2] = [4.0, 4.0];
const FALL: [f32; 2] = [6.0, 4.0];
const LEVEL: [f32; 2] = [1.5, 3.5];

/// How a text is set.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Text {
    Small,
    Bold,
}

/// The colours of one drawing, and how opaque what is behind the values is.
struct Inks {
    text: gdk::RGBA,
    dimmed: gdk::RGBA,
    grid: gdk::RGBA,
    /// What lies over the time after a drop.
    fallen: gdk::RGBA,
    accent: gdk::RGBA,
    /// Those of the second, the third and the fourth of several runs.
    orange: gdk::RGBA,
    purple: gdk::RGBA,
    green: gdk::RGBA,
    readout: gdk::RGBA,
    readout_background: gdk::RGBA,
    shade: gdk::RGBA,
}

impl Inks {
    const fn of(&self, look: Look) -> &gdk::RGBA {
        match look {
            Look::First | Look::Second => &self.accent,
            Look::Dashed => &self.orange,
            Look::Dotted => &self.purple,
            Look::DashDotted => &self.green,
        }
    }
}

/// A text and its size.
struct Set {
    layout: pango::Layout,
    width: f32,
    height: f32,
}

impl Set {
    fn put(&self, snapshot: &gtk::Snapshot, x: f32, y: f32, colour: &gdk::RGBA) {
        snapshot.save();
        snapshot.translate(&graphene::Point::new(x, y));
        snapshot.append_layout(&self.layout, colour);
        snapshot.restore();
    }
}

/// The widest of `texts`.
fn widest(texts: &[Set]) -> f32 {
    texts.iter().map(|text| text.width).fold(0.0, f32::max)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "pixels, and items of a graph: a few thousand at most"
)]
const fn pixels(count: usize) -> f32 {
    count as f32
}

fn faded(colour: &gdk::RGBA, alpha: f32) -> gdk::RGBA {
    colour.with_alpha(colour.alpha() * alpha)
}

fn line(snapshot: &gtk::Snapshot, from: (f32, f32), to: (f32, f32), colour: &gdk::RGBA) {
    let path = gsk::PathBuilder::new();
    path.move_to(from.0, from.1);
    path.line_to(to.0, to.1);
    snapshot.append_stroke(&path.to_path(), &gsk::Stroke::new(1.0), colour);
}

/// A closed or an open line through `points`.
pub(super) fn path(points: impl IntoIterator<Item = (f32, f32)>, is_closed: bool) -> gsk::Path {
    let path = gsk::PathBuilder::new();
    for (index, (x, y)) in points.into_iter().enumerate() {
        if index == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    if is_closed {
        path.close();
    }
    path.to_path()
}

fn circle((x, y): (f32, f32), radius: f32) -> gsk::Path {
    let path = gsk::PathBuilder::new();
    path.add_circle(&graphene::Point::new(x, y), radius);
    path.to_path()
}

fn square((x, y): (f32, f32)) -> graphene::Rect {
    graphene::Rect::new(x - MARKER, y - MARKER, 2.0 * MARKER, 2.0 * MARKER)
}

/// The outline of `marker` around a point. A shape with corners is larger than the circle, so that it looks as large.
fn outline(marker: Marker, (x, y): (f32, f32)) -> gsk::Path {
    let round = |points: &[(f32, f32)]| {
        let corners = points
            .iter()
            .map(|(right, down)| (MARKER.mul_add(*right, x), MARKER.mul_add(*down, y)));
        path(corners, true)
    };
    match marker {
        Marker::FilledCircle => circle((x, y), MARKER),
        Marker::HollowSquare | Marker::FilledSquare => {
            round(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)])
        }
        Marker::HollowTriangle => round(&[(0.0, -1.4), (1.35, 0.95), (-1.35, 0.95)]),
        Marker::FilledDiamond => round(&[(0.0, -1.5), (1.5, 0.0), (0.0, 1.5), (-1.5, 0.0)]),
    }
}

/// The line of `look` through each of `runs`, with its marker at each of `markers`. The line does not go through a
/// hollow marker.
pub(super) fn draw_line(
    snapshot: &gtk::Snapshot,
    look: Look,
    runs: &[Vec<(f32, f32)>],
    markers: &[(f32, f32)],
    colour: &gdk::RGBA,
) {
    let stroke = gsk::Stroke::new(LINE);
    stroke.set_dash(look.dash());
    stroke.set_line_join(gsk::LineJoin::Round);
    let marker = look.marker();
    if marker.is_hollow() {
        snapshot.push_mask(gsk::MaskMode::InvertedAlpha);
        for place in markers {
            let hole = outline(marker, *place);
            snapshot.append_fill(&hole, gsk::FillRule::Winding, &gdk::RGBA::BLACK);
        }
        snapshot.pop();
    }
    for run in runs.iter().filter(|run| run.len() > 1) {
        snapshot.append_stroke(&path(run.iter().copied(), false), &stroke, colour);
    }
    if marker.is_hollow() {
        snapshot.pop();
    }
    for place in markers {
        match marker {
            Marker::HollowSquare => snapshot.append_border(
                &gsk::RoundedRect::from_rect(square(*place), 0.0),
                &[1.5; 4],
                &[*colour; 4],
            ),
            Marker::HollowTriangle => {
                let edge = gsk::Stroke::new(1.5);
                snapshot.append_stroke(&outline(marker, *place), &edge, colour);
            }
            Marker::FilledCircle | Marker::FilledSquare | Marker::FilledDiamond => {
                let shape = outline(marker, *place);
                snapshot.append_fill(&shape, gsk::FillRule::Winding, colour);
            }
        }
    }
}

/// The sample of the line of `look`, from `left` and around `middle`.
pub(super) fn draw_line_sample(
    snapshot: &gtk::Snapshot,
    look: Look,
    left: f32,
    middle: f32,
    colour: &gdk::RGBA,
) {
    let centre = (left + SAMPLE.0 / 2.0, middle);
    // A line goes through a filled marker, and stops before a hollow one, as in the graph.
    let room = if look.marker().is_hollow() {
        2.0 * MARKER
    } else {
        0.0
    };
    let right = left + SAMPLE.0;
    let ends = [left, centre.0 - room, centre.0 + room, right];
    let stroke = gsk::Stroke::new(LINE);
    stroke.set_dash(look.dash());
    for ends in ends.as_chunks::<2>().0 {
        let ends = ends.map(|x| (x, middle));
        snapshot.append_stroke(&path(ends, false), &stroke, colour);
    }
    draw_line(snapshot, look, &[], &[centre], colour);
}

/// The sample of an item of the legend, from `left` and around `middle`.
fn draw_sample(snapshot: &gtk::Snapshot, sample: Sample, left: f32, middle: f32, inks: &Inks) {
    let centre = (left + SAMPLE.0 / 2.0, middle);
    match sample {
        Sample::Line(look) => draw_line_sample(snapshot, look, left, middle, inks.of(look)),
        Sample::Ring => {
            let ring = circle(centre, SAMPLE.1 / 2.0 - 0.5);
            snapshot.append_stroke(&ring, &gsk::Stroke::new(1.5), &inks.text);
        }
        Sample::Band => snapshot.append_color(
            &faded(&inks.accent, Look::First.band()),
            &graphene::Rect::new(left, middle - SAMPLE.1 / 2.0, SAMPLE.0, SAMPLE.1),
        ),
    }
}

/// Where the parts of one drawing are, and its texts.
struct Arrangement {
    plot: Plot,
    /// The height of a line of text.
    line: f32,
    scale: Vec<Set>,
    ticks: Vec<Set>,
    legend: Vec<(Set, usize, f32)>,
    /// The top of the legend, and the height of a line of it.
    legend_top: f32,
    legend_line: f32,
    height: f32,
}

impl Graph {
    /// The colours and what follows the pointer and the style.
    fn set_up(&self) {
        let inks = INKS.map(|class| {
            let ink: gtk::Widget = gtk::Box::builder().css_classes([class]).build().upcast();
            ink.set_parent(self);
            ink.set_child_visible(false);
            ink
        });
        self.imp().inks.replace(inks.into());
        let motion = gtk::EventControllerMotion::new();
        motion.connect_enter(clone!(
            #[weak(rename_to = graph)]
            self,
            move |_, x, y| graph.point_at(Some((x, y)))
        ));
        motion.connect_motion(clone!(
            #[weak(rename_to = graph)]
            self,
            move |_, x, y| graph.point_at(Some((x, y)))
        ));
        motion.connect_leave(clone!(
            #[weak(rename_to = graph)]
            self,
            move |_| graph.point_at(None)
        ));
        self.add_controller(motion);
        let style = adw::StyleManager::default();
        let handlers = ["accent-color", "dark", "high-contrast"].map(|property| {
            style.connect_notify_local(
                Some(property),
                clone!(
                    #[weak(rename_to = graph)]
                    self,
                    move |_, _| graph.queue_draw()
                ),
            )
        });
        self.imp().style_handlers.replace(handlers.into());
    }

    /// Draws `graph`.
    pub(super) fn draw(&self, graph: model::Graph) {
        let imp = self.imp();
        if imp.model.borrow().as_ref() == Some(&graph) {
            return;
        }
        self.update_property(&[gtk::accessible::Property::Label(&graph.summary)]);
        imp.model.replace(Some(graph));
        // The legend can need another line.
        self.queue_resize();
        self.queue_draw();
    }

    /// Whether the pointer shows the values below it. While a test runs it must not make the window draw.
    pub(crate) fn set_reads_out(&self, reads_out: bool) {
        self.imp().reads_out.set(reads_out);
        if !reads_out {
            self.point_at(None);
        }
    }

    /// The pointer is at `x` and `y`, or has left.
    fn point_at(&self, place: Option<(f64, f64)>) {
        let imp = self.imp();
        let pointed = place.filter(|_| imp.reads_out.get()).and_then(|(x, y)| {
            let graph = imp.model.borrow();
            let graph = graph.as_ref()?;
            let along = self.arrange(graph, self.width()).plot.along(x, y)?;
            graph.nearest(along)
        });
        if imp.pointed.replace(pointed) != pointed {
            self.queue_draw();
        }
    }

    fn height_for(&self, width: i32) -> f32 {
        let graph = self.imp().model.borrow();
        graph
            .as_ref()
            .map_or(0.0, |graph| self.arrange(graph, width).height)
    }

    fn set(&self, text: &str, kind: Text) -> Set {
        let layout = self.create_pango_layout(Some(text));
        let attributes = pango::AttrList::new();
        attributes.insert(pango::AttrFontFeatures::new("tnum"));
        match kind {
            Text::Small => attributes.insert(pango::AttrFloat::new_scale(0.8)),
            Text::Bold => {
                attributes.insert(pango::AttrFloat::new_scale(0.9));
                attributes.insert(pango::AttrInt::new_weight(pango::Weight::Bold));
            }
        }
        layout.set_attributes(Some(&attributes));
        let (width, height) = layout.pixel_size();
        let size = |pixel: i32| pixels(usize::try_from(pixel).unwrap_or_default());
        Set {
            layout,
            width: size(width),
            height: size(height),
        }
    }

    /// A text that is not wider than the plot: a long one has more lines.
    fn set_within(&self, text: &str, kind: Text, plot: Plot) -> Set {
        let set = self.set(text, kind);
        let room = plot.right - plot.left;
        if set.width <= room {
            return set;
        }
        #[expect(clippy::cast_possible_truncation, reason = "a width on the screen")]
        set.layout.set_width(room as i32 * pango::SCALE);
        set.layout.set_wrap(pango::WrapMode::WordChar);
        let (width, height) = set.layout.pixel_size();
        let size = |pixel: i32| pixels(usize::try_from(pixel).unwrap_or_default());
        Set {
            width: size(width),
            height: size(height),
            ..set
        }
    }

    /// A small text of one line that is not wider than `room`: the end of a long one is left out.
    fn set_short(&self, text: &str, room: f32) -> Set {
        let set = self.set(text, Text::Small);
        if set.width <= room {
            return set;
        }
        #[expect(clippy::cast_possible_truncation, reason = "a width on the screen")]
        set.layout.set_width(room.max(1.0) as i32 * pango::SCALE);
        set.layout.set_ellipsize(pango::EllipsizeMode::End);
        let (width, _) = set.layout.pixel_size();
        Set {
            width: pixels(usize::try_from(width).unwrap_or_default()),
            ..set
        }
    }

    fn arrange(&self, graph: &model::Graph, width: i32) -> Arrangement {
        let width = pixels(usize::try_from(width).unwrap_or_default());
        let small = |ticks: &[model::Tick]| -> Vec<Set> {
            let texts = ticks.iter().map(|tick| self.set(&tick.label, Text::Small));
            texts.collect()
        };
        let (scale, ticks) = (small(&graph.scale), small(&graph.ticks));
        let line = scale.iter().map(|text| text.height).fold(0.0, f32::max);
        let plot = Plot::of(width, line, widest(&scale));
        let texts: Vec<Set> = graph
            .legend
            .iter()
            .map(|(_, text)| self.set_short(text, width - SAMPLE.0 - AFTER_SAMPLE))
            .collect();
        let widths: Vec<f32> = texts
            .iter()
            .map(|text| SAMPLE.0 + AFTER_SAMPLE + text.width)
            .collect();
        let places = model::wrap(&widths, width, AFTER_ITEM);
        let legend_top = plot.end(line) + 2.0 * GAP;
        let legend_line = line.max(SAMPLE.1) + GAP;
        let lines = places.last().map_or(0, |(line, _)| line + 1);
        Arrangement {
            plot,
            line,
            scale,
            ticks,
            legend: texts
                .into_iter()
                .zip(places)
                .map(|(text, (line, left))| (text, line, left))
                .collect(),
            legend_top,
            legend_line,
            height: pixels(lines).mul_add(legend_line, legend_top),
        }
    }

    fn inks(&self) -> Inks {
        let inks = self.imp().inks.borrow();
        let [
            orange,
            purple,
            green,
            accent,
            readout,
            readout_background,
            shade,
        ] = [0, 1, 2, 3, 4, 5, 6].map(|index: usize| {
            inks.get(index)
                .map_or_else(|| self.color(), WidgetExt::color)
        });
        let text = self.color();
        let is_high_contrast = adw::StyleManager::default().is_high_contrast();
        let (dimmed, grid, fallen) = if is_high_contrast {
            (0.9, 0.5, 0.15)
        } else {
            (0.6, 0.12, 0.06)
        };
        Inks {
            text,
            dimmed: faded(&text, dimmed),
            grid: faded(&text, grid),
            fallen: faded(&text, fallen),
            accent,
            orange,
            purple,
            green,
            readout,
            readout_background,
            shade,
        }
    }

    fn draw_on(&self, snapshot: &gtk::Snapshot) {
        let imp = self.imp();
        let graph = imp.model.borrow();
        let Some(graph) = graph.as_ref() else {
            return;
        };
        let parts = self.arrange(graph, self.width());
        let inks = self.inks();
        self.draw_frame(snapshot, graph, &parts, &inks);
        let plot = parts.plot;
        if let Some(curve) = &graph.curve {
            self.draw_curve(snapshot, curve, plot, &inks);
        }
        let place = |point: &Point, height: f64| (plot.x(point.along), plot.y(height));
        for series in &graph.series {
            for run in series.runs().filter(|run| run.len() > 1) {
                let highest = run.iter().map(|point| place(point, point.highest));
                let lowest = run.iter().rev().map(|point| place(point, point.lowest));
                let band = path(highest.chain(lowest), true);
                let colour = faded(&inks.accent, series.look.band());
                snapshot.append_fill(&band, gsk::FillRule::Winding, &colour);
            }
        }
        for series in &graph.series {
            let runs: Vec<Vec<(f32, f32)>> = series
                .runs()
                .map(|run| run.iter().map(|point| place(point, point.height)).collect())
                .collect();
            let markers = runs.concat();
            draw_line(snapshot, series.look, &runs, &markers, inks.of(series.look));
        }
        let width = pixels(usize::try_from(self.width()).unwrap_or_default());
        for overlay in &graph.overlays {
            let spot = |spot: &Spot| (plot.x(spot.along), plot.y(spot.height));
            let lines = overlay.lines(width);
            let lines: Vec<Vec<(f32, f32)>> = lines
                .iter()
                .map(|line| line.iter().map(spot).collect())
                .collect();
            let markers: Vec<(f32, f32)> = overlay.markers.iter().map(spot).collect();
            draw_line(
                snapshot,
                overlay.look,
                &lines,
                &markers,
                inks.of(overlay.look),
            );
        }
        for ring in &graph.rings {
            let ring = circle(place(ring, ring.height), RING);
            snapshot.append_stroke(&ring, &gsk::Stroke::new(1.5), &inks.text);
        }
        for ((sample, _), (text, line, left)) in graph.legend.iter().zip(&parts.legend) {
            let top = pixels(*line).mul_add(parts.legend_line, parts.legend_top);
            let middle = top + parts.legend_line / 2.0;
            draw_sample(snapshot, *sample, *left, middle, &inks);
            let left = left + SAMPLE.0 + AFTER_SAMPLE;
            text.put(snapshot, left, middle - text.height / 2.0, &inks.dimmed);
        }
        let pointed = imp.pointed.get();
        if let Some(readout) = pointed.and_then(|index| graph.readout(index)) {
            self.draw_readout(snapshot, &readout, plot, &inks);
        }
    }

    /// The speed over time, the box up to the limit, and a drop with its levels.
    fn draw_curve(&self, snapshot: &gtk::Snapshot, curve: &Curve, plot: Plot, inks: &Inks) {
        let area = |from: f64, to: f64| {
            let (left, right) = (plot.x(from), plot.x(to));
            graphene::Rect::new(left, plot.top, right - left, plot.bottom - plot.top)
        };
        if let Some(fall) = &curve.fall {
            snapshot.append_color(&inks.fallen, &area(fall.at, curve.now));
        }
        for run in curve.lines(pixels(usize::try_from(self.width()).unwrap_or_default())) {
            let spots = || {
                run.iter()
                    .map(|spot| (plot.x(spot.along), plot.y(spot.height)))
            };
            let ends = [run.last(), run.first()].into_iter().flatten();
            let below = ends.map(|spot| (plot.x(spot.along), plot.bottom));
            snapshot.append_fill(
                &path(spots().chain(below), true),
                gsk::FillRule::Winding,
                &faded(&inks.accent, BELOW_CURVE),
            );
            let stroke = gsk::Stroke::new(CURVE);
            stroke.set_line_join(gsk::LineJoin::Round);
            snapshot.append_stroke(&path(spots(), false), &stroke, &inks.accent);
        }
        let dashed = |from: (f32, f32), to: (f32, f32), dash: &[f32], width, colour| {
            let stroke = gsk::Stroke::new(width);
            stroke.set_dash(dash);
            snapshot.append_stroke(&path([from, to], false), &stroke, colour);
        };
        let upright = |along: f64, dash: &[f32], width, colour| {
            let x = plot.x(along).round() + 0.5;
            dashed((x, plot.top), (x, plot.bottom), dash, width, colour);
        };
        let level = |from: f64, to: f64, height: f64| {
            let y = plot.y(height);
            dashed((plot.x(from), y), (plot.x(to), y), &LEVEL, 1.5, &inks.text);
        };
        let mut labels = Vec::new();
        if let Some(fall) = &curve.fall {
            level(0.0, fall.at, fall.before.height);
            level(fall.at, curve.now, fall.after.height);

            let fell = self.set_within(&fall.label, Text::Bold, plot);
            let left = model::beside_fall(fall.at, fell.width, &plot);
            labels.push((fell, left, plot.top, &inks.text));
            let before = self.set_within(&fall.before.label, Text::Small, plot);
            let left = if fall.is_early() {
                plot.x(fall.at) + 2.0 * GAP
            } else {
                plot.left + GAP
            };
            let top = plot.y(fall.before.height) - before.height;
            labels.push((before, left, top, &inks.dimmed));
            let after = self.set_within(&fall.after.label, Text::Small, plot);
            let left = plot.x(curve.now) - GAP - after.width;
            let top = plot.y(fall.after.height) - after.height;
            labels.push((after, left, top, &inks.dimmed));
        }
        if let Some(limit) = &curve.limit {
            if curve.now < 1.0 {
                let y = plot.top.round() + 0.5;
                let (from, to) = (plot.x(curve.now), plot.right);
                dashed((from, y), (to, y), &BOX, 1.0, &inks.dimmed);
                upright(curve.now, &BOX, 1.0, &inks.dimmed);
            }
            upright(1.0, &BOX, 1.5, &inks.dimmed);
            let limit = self.set_within(limit, Text::Small, plot);
            let left = plot.right - GAP - limit.width;
            let top = plot.bottom - limit.height;
            labels.push((limit, left, top, &inks.dimmed));
        }
        let wishes: Vec<Label> = labels
            .iter()
            .map(|(text, left, top, _)| Label {
                left: *left,
                top: *top,
                width: text.width,
                height: text.height,
            })
            .collect();
        let places = model::apart(&wishes, &plot);
        if let Some(fall) = &curve.fall {
            let x = plot.x(fall.at).round() + 0.5;
            for (from, to) in model::between(x, &places, &plot) {
                dashed((x, from), (x, to), &FALL, 1.5, &inks.text);
            }
        }
        for ((text, _, _, colour), place) in labels.iter().zip(places) {
            text.put(snapshot, place.left, place.top, colour);
        }
    }

    /// The scale with its lines, and the axis.
    fn draw_frame(
        &self,
        snapshot: &gtk::Snapshot,
        graph: &model::Graph,
        parts: &Arrangement,
        inks: &Inks,
    ) {
        let plot = parts.plot;
        for (index, (tick, text)) in graph.scale.iter().zip(&parts.scale).enumerate() {
            // On whole pixels, where a line is sharp.
            let y = plot.y(tick.at).round() + 0.5;
            let colour = if index == 0 { &inks.dimmed } else { &inks.grid };
            line(snapshot, (plot.left, y), (plot.right, y), colour);
            let left = plot.left - 2.0 * GAP - text.width;
            text.put(snapshot, left, y - text.height / 2.0, &inks.dimmed);
        }
        let unit = self.set(&graph.unit, Text::Small);
        unit.put(snapshot, 0.0, 0.0, &inks.dimmed);

        let width = pixels(usize::try_from(self.width()).unwrap_or_default());
        let top = plot.bottom + GAP;
        let ticks = graph.ticks.iter().zip(&parts.ticks);
        let labels: Vec<(f32, f32)> = ticks
            .map(|(tick, text)| (plot.x(tick.at), text.width))
            .collect();
        for (index, left) in model::place_labels(&labels, width) {
            if let Some(text) = parts.ticks.get(index) {
                text.put(snapshot, left, top, &inks.dimmed);
            }
        }
        let axis = self.set(&graph.axis, Text::Small);
        let left = (plot.right - axis.width).max(0.0);
        axis.put(snapshot, left, top + parts.line + GAP / 2.0, &inks.dimmed);
    }

    /// The values at a point, in a box beside the line through it.
    fn draw_readout(
        &self,
        snapshot: &gtk::Snapshot,
        readout: &model::Readout,
        plot: Plot,
        inks: &Inks,
    ) {
        let x = plot.x(readout.at).round() + 0.5;
        line(snapshot, (x, plot.top), (x, plot.bottom), &inks.dimmed);
        let title = self.set(&readout.title, Text::Bold);
        let texts = |of: fn(&(String, String)) -> &String| -> Vec<Set> {
            let rows = readout.rows.iter();
            rows.map(|row| self.set(of(row), Text::Small)).collect()
        };
        let (names, values) = (texts(|row| &row.0), texts(|row| &row.1));
        let line = names.iter().map(|text| text.height).fold(0.0, f32::max) + GAP / 2.0;
        let rows = widest(&names) + BETWEEN + widest(&values);
        let width = title.width.max(rows) + 2.0 * PADDING;
        let height = pixels(names.len()).mul_add(line, title.height + GAP) + 2.0 * PADDING;
        let (left, top) = (plot.beside(readout.at, width), plot.top);
        let frame = graphene::Rect::new(left, top, width, height);
        let rounded = gsk::RoundedRect::from_rect(frame, 9.0);
        snapshot.append_outset_shadow(&rounded, &inks.shade, 0.0, 1.0, 1.0, 6.0);
        snapshot.push_rounded_clip(&rounded);
        snapshot.append_color(&inks.readout_background, &frame);
        snapshot.pop();
        snapshot.append_border(&rounded, &[1.0; 4], &[inks.grid; 4]);
        let left = left + PADDING;
        title.put(snapshot, left, top + PADDING, &inks.readout);
        for (index, (name, value)) in names.iter().zip(&values).enumerate() {
            let y = pixels(index).mul_add(line, top + PADDING + title.height + GAP);
            name.put(snapshot, left, y, &inks.readout);
            let right = left + width - 2.0 * PADDING;
            value.put(snapshot, right - value.width, y, &inks.readout);
        }
    }
}

#[cfg(test)]
impl Graph {
    /// How often it was drawn.
    pub(crate) fn drawings(&self) -> u32 {
        self.imp().drawings.get()
    }

    /// Whether every item of the legend is within the graph.
    pub(crate) fn has_whole_legend(&self) -> bool {
        let graph = self.imp().model.borrow();
        let parts = self.arrange(graph.as_ref().expect("a graph"), self.width());
        let width = pixels(usize::try_from(self.width()).expect("a width"));
        let mut legend = parts.legend.iter();
        legend.all(|(text, _, left)| left + SAMPLE.0 + AFTER_SAMPLE + text.width <= width)
    }

    /// Moves the pointer to `along` of the plot, between 0 and 1, or away.
    pub(crate) fn move_pointer(&self, along: Option<f64>) {
        let place = along.map(|along| {
            let graph = self.imp().model.borrow();
            let graph = graph.as_ref().expect("a graph");
            let plot = self.arrange(graph, self.width()).plot;
            (f64::from(plot.x(along)), f64::from(plot.y(0.5)))
        });
        self.point_at(place);
    }
}
