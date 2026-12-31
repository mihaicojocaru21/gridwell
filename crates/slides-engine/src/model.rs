//! What the window sees. Lengths are EMU (12700 to a point), angles 60000ths of a degree, percentages 1000ths.
//! `None` always means "inherited", from the layout, the master or the theme.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// A whole number; the window may send fractions, which are rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct N(pub i64);
impl Serialize for N { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_i64(self.0) } }
impl<'de> Deserialize<'de> for N { fn deserialize<D: Deserializer<'de>>(d: D) -> Result<N, D::Error> { Ok(N(f64::deserialize(d)?.round() as i64)) } }
impl std::fmt::Display for N { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { self.0.fmt(f) } }

fn no<T: Default + PartialEq>(v: &T) -> bool { *v == T::default() }
macro_rules! model { ($($(#[$m:meta])* $n:ident { $($f:ident: $t:ty),* $(,)? })*) => { $(
    $(#[$m])* #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)]
    pub struct $n { $(#[serde(skip_serializing_if = "no")] pub $f: $t),* }
)* } }
type Raw = Option<String>;
type Str = Option<String>;
model! {
    /// `c` is "#rrggbb" or a theme name such as "accent1"; `m` are changes such as lumMod 75000.
    Color { c: String, m: Vec<(String, N)> }
    Stop { p: N, c: Color }
    /// `t`: none, solid, grad, pic, patt, group, ref (a background taken from the theme).
    Fill { t: String, c: Option<Color>, stops: Vec<Stop>, ang: Option<N>, path: Str, media: Str, tile: bool, alpha: Option<N>, patt: Str, bg: Option<Color>, idx: N }
    End { t: String, w: Str, l: Str }
    Line { w: Option<N>, fill: Option<Fill>, dash: Str, head: Option<End>, tail: Option<End> }
    Glow { c: Color, r: N }
    /// `a` is how strong it starts and `end` where it stops, both in 1000ths of a percent.
    Reflect { a: N, end: N, dist: N, blur: N }
    Shadow { c: Color, blur: N, dist: N, dir: N, inner: bool }
    Xf { x: N, y: N, w: N, h: N, rot: N, fh: bool, fv: bool }
    /// `d` is an SVG path in a w by h box.
    GPath { w: N, h: N, d: String, nofill: bool, nostroke: bool }
    Geom { name: String, adj: BTreeMap<String, N>, paths: Vec<GPath> }
    Ph { t: String, idx: Option<N>, sz: Str, orient: Str }
    /// `kind`: url, slide (`to` is a slide id), next, prev, first, last, end, other.
    Link { kind: String, to: String, tip: Str }
    RProps { sz: Option<N>, b: Option<bool>, i: Option<bool>, u: Str, s: Str, fill: Option<Fill>, font: Str, base: Option<N>, spc: Option<N>, cap: Str, hl: Option<Color>, link: Option<Link>, raw: Raw }
    /// Either a percentage of the line or exact 100ths of a point.
    Spc { pct: Option<N>, pts: Option<N> }
    /// `t`: none, char, auto, pic.
    Bullet { t: String, ch: Str, num: Str, start: Option<N>, font: Str, c: Option<Color>, sz: Option<N> }
    PProps { lvl: N, al: Str, ml: Option<N>, ind: Option<N>, ls: Option<Spc>, sb: Option<Spc>, sa: Option<Spc>, bu: Option<Bullet>, rtl: Option<bool>, def: Option<RProps>, raw: Raw }
    /// A line break is the character U+000B. `fld` is a field such as slidenum; `x` is content kept but not understood.
    Run { t: String, p: RProps, fld: Str, x: Raw }
    Para { p: PProps, runs: Vec<Run>, end: Option<RProps> }
    /// `fit`: none, shrink, shape.
    Body { anchor: Str, ctr: Option<bool>, l: Option<N>, t: Option<N>, r: Option<N>, b: Option<N>, wrap: Str, fit: Str, scale: Option<N>, red: Option<N>, vert: Str, cols: Option<N> }
    Text { body: Body, lst: Vec<PProps>, paras: Vec<Para> }
    /// `clear` is the colour made see-through, `duo` the dark and the light colour of a recoloured picture.
    Pic { media: Str, crop: Vec<N>, bright: N, contrast: N, alpha: Option<N>, gray: bool, svg: Str, clear: Option<Color>, duo: Vec<Color> }
    /// Indexes into the theme's formats, with the colour each is given.
    Style { fill: N, fillc: Option<Color>, line: N, linec: Option<Color>, font: Str, fontc: Option<Color> }
    Cell { text: Text, cs: N, rs: N, hm: bool, vm: bool, fill: Option<Fill>, l: Option<Line>, r: Option<Line>, t: Option<Line>, b: Option<Line>, anchor: Str, vert: Str, ml: Option<N>, mr: Option<N>, mt: Option<N>, mb: Option<N>, raw: Raw }
    Row { h: N, cells: Vec<Cell>, raw: Raw }
    Table { cols: Vec<N>, rows: Vec<Row>, style: Str, first: bool, last: bool, band: bool, fcol: bool, lcol: bool, bcol: bool }
    Series { name: String, vals: Vec<Option<f64>>, c: Option<Color>, pts: BTreeMap<String, Color> }
    /// `kind`: column, bar, line, area, pie, doughnut, other. `group`: clustered, stacked, percent.
    Chart { kind: String, group: String, title: Str, legend: Str, labels: bool, grid: bool, xtitle: Str, ytitle: Str, fmt: Str, cats: Vec<String>, series: Vec<Series>, part: Str }
    Media { kind: String, part: Str }
    /// An item of a diagram. Its place in the list and its level say what it belongs to. `asst` is an assistant.
    SNode { id: String, lvl: N, t: String, asst: bool }
    /// A diagram. `layout`, `color` and `style` are PowerPoint's names for them. `own` means that shapes in it were changed by hand.
    Smart { layout: String, color: String, style: String, rev: bool, own: bool, nodes: Vec<SNode> }
    /// One object. `kind`: sp, cxn, pic, table, chart, smart, group, other.
    /// `ch` is the coordinate space of a group's children. `kids` of an `other` are only for display, those of a `smart` are its drawing.
    El { id: N, name: String, alt: Str, kind: String, tb: bool, hidden: bool, ph: Option<Ph>, xf: Option<Xf>, ch: Option<Xf>, geom: Option<Geom>, fill: Option<Fill>, line: Option<Line>, shadow: Option<Shadow>, glow: Option<Glow>, reflect: Option<Reflect>, soft: Option<N>, style: Option<Style>, text: Option<Text>, pic: Option<Pic>, table: Option<Table>, chart: Option<Chart>, smart: Option<Smart>, media: Option<Media>, link: Option<Link>, st: Vec<N>, en: Vec<N>, kids: Vec<El>, raw: Raw }
    /// `path` is where a motion path goes, in parts of the slide.
    /// `on`: click, with, after. Times are milliseconds. `cls`: entr, emph, exit, path, other.
    /// `c` is the colour a colour effect ends in. `amt` is the size a Grow ends at, in percent, or the degrees of a Spin.
    Anim { el: N, para: Option<N>, cls: String, fx: String, dir: Str, on: String, delay: N, dur: N, path: Str, c: Option<Color>, amt: Option<N>, raw: Raw }
    Trans { kind: String, dir: Str, dur: N, noclick: bool, after: Option<N> }
    Leftover { kind: String, target: String, ext: bool }
    /// `el` is the object it was made on. Replies have no place of their own.
    Comment { id: String, author: String, ini: String, text: String, date: String, x: N, y: N, el: Option<N>, done: bool, replies: Vec<Comment>, raw: Raw }
    /// `sec` is the name of a section that starts at this slide.
    Slide { id: String, sid: N, layout: String, hidden: bool, els: Vec<El>, bg: Option<Fill>, nomaster: bool, map: BTreeMap<String, String>, trans: Option<Trans>, anims: Vec<Anim>, notes: Option<Text>, notespart: Str, comments: Vec<Comment>, sec: Str, rels: Vec<Leftover>, raw: Raw }
    Layout { id: String, name: String, t: String, els: Vec<El>, bg: Option<Fill>, nomaster: bool, map: BTreeMap<String, String>, rels: Vec<Leftover>, raw: Raw }
    Theme { id: String, name: String, colors: BTreeMap<String, String>, major: String, minor: String, fills: Vec<Fill>, bgs: Vec<Fill>, lines: Vec<Line> }
    Master { id: String, els: Vec<El>, bg: Option<Fill>, map: BTreeMap<String, String>, layouts: Vec<Layout>, theme: Theme, title: Vec<PProps>, body: Vec<PProps>, other: Vec<PProps>, rels: Vec<Leftover>, raw: Raw }
    TPart { fill: Option<Fill>, c: Option<Color>, b: Option<bool>, lines: BTreeMap<String, Line> }
    /// How the show runs. `kind`: none for a presenter, browse in a window, kiosk on its own. `from` and `to` are slide numbers, `custom` the number of a custom show.
    Setup { kind: Str, noanim: bool, notimes: bool, from: Option<N>, to: Option<N>, custom: Option<N> }
    /// Chosen slides in an order of their own, by slide id.
    Custom { id: N, name: String, slides: Vec<String> }
    Deck { w: N, h: N, first: Option<N>, masters: Vec<Master>, slides: Vec<Slide>, dflt: Vec<PProps>, tstyles: BTreeMap<String, BTreeMap<String, TPart>>, loopshow: bool, setup: Setup, customs: Vec<Custom> }
}
