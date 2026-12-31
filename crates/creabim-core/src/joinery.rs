//! What a door or window is made of beyond its hole in the wall
//! (PilonDesigner's `windowframe.ts` and `doors.ts`): how it is divided
//! into fields by mullions and transoms, each field a leaf opening its
//! own way, and for a door its leaf's nominal size, its frame and its
//! fire rating (STN 92 0201, STN EN 13501-2).
//!
//! A division is seen from OUTSIDE: `x` from the left, `y` up from the
//! bottom, hinges on a leaf's left or right as seen from there.

use crate::{LeafOp, Opening, OpeningKind};
use serde::{Deserialize, Serialize};

/// One field of a division: how it opens and what fills it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sash {
    pub op: LeafOp,
    /// A solid panel instead of glass.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub panel: bool,
    /// Glass set into a door leaf or a solid panel (George 2026-11-22:
    /// every door, its narrower leaf too, fully glazed or a pane of a
    /// size given from each edge).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glazing: Option<Glazing>,
    /// What the field's glass is (George 2026-12-16): none given, clear
    /// glass as the door or window is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glass: Option<Glass>,
}

impl Sash {
    /// Whether the field holds any glass: a pane in a leaf or a panel,
    /// or a field of glass itself.
    pub fn has_glass(&self) -> bool {
        if self.op.is_door() || self.panel {
            self.glazing.is_some()
        } else {
            true
        }
    }
}

/// What a glass looks like (the kinds door makers offer: Sapeli,
/// katalóg 2025 s. 112–115; Sepos, katalóg 2026 s. 96–97; Erkado 2024).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassKind {
    /// Clear float glass (číre).
    #[default]
    Clear,
    /// Satin, matt (satináto, mliečne).
    Satin,
    /// Sandblasted (pieskované).
    Sandblasted,
    /// Patterned glass "činčila".
    Chinchilla,
    /// Patterned glass "kôra".
    Bark,
    /// Tinted through (planibel bronz, šedé).
    Tinted,
    /// Fire-resistant glass of a fire door, of the door's class (PORTA
    /// investičný katalóg 2026 s. 83: "priehľadné protipožiarne sklo").
    FireResistant,
}

impl GlassKind {
    pub const ALL: [GlassKind; 7] = [
        GlassKind::Clear,
        GlassKind::Satin,
        GlassKind::Sandblasted,
        GlassKind::Chinchilla,
        GlassKind::Bark,
        GlassKind::Tinted,
        GlassKind::FireResistant,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GlassKind::Clear => "Clear glass",
            GlassKind::Satin => "Satin (matt) glass",
            GlassKind::Sandblasted => "Sandblasted glass",
            GlassKind::Chinchilla => "Patterned glass chinchilla",
            GlassKind::Bark => "Patterned glass bark",
            GlassKind::Tinted => "Tinted glass",
            GlassKind::FireResistant => "Fire-resistant glass",
        }
    }

    pub fn code(self) -> char {
        match self {
            GlassKind::Clear => 'C',
            GlassKind::Satin => 'M',
            GlassKind::Sandblasted => 'P',
            GlassKind::Chinchilla => 'N',
            GlassKind::Bark => 'K',
            GlassKind::Tinted => 'T',
            GlassKind::FireResistant => 'F',
        }
    }

    pub fn of_code(c: char) -> Option<GlassKind> {
        GlassKind::ALL.into_iter().find(|k| k.code() == c)
    }

    /// One sees through it.
    pub fn clear(self) -> bool {
        matches!(
            self,
            GlassKind::Clear | GlassKind::Tinted | GlassKind::FireResistant
        )
    }
}

/// How many panes a glazing unit has: an inner door's single glass, an
/// outer door's insulating double or triple glazing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassBuild {
    #[default]
    Single,
    Double,
    Triple,
}

impl GlassBuild {
    pub const ALL: [GlassBuild; 3] = [GlassBuild::Single, GlassBuild::Double, GlassBuild::Triple];

    pub fn label(self) -> &'static str {
        match self {
            GlassBuild::Single => "Single glass",
            GlassBuild::Double => "Insulating double glazing",
            GlassBuild::Triple => "Insulating triple glazing",
        }
    }

    pub fn insulating(self) -> bool {
        self != GlassBuild::Single
    }
}

/// Safety glass as makers offer it in doors: tempered (ESG) as
/// standard, laminated (VSG) at a surcharge (Erkado 2024: "štandardne
/// mliečne alebo číre tvrdené sklo 4 mm", "lepené sklo VSG").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassSafety {
    #[default]
    None,
    Tempered,
    Laminated,
}

impl GlassSafety {
    pub const ALL: [GlassSafety; 3] = [
        GlassSafety::None,
        GlassSafety::Tempered,
        GlassSafety::Laminated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GlassSafety::None => "Ordinary",
            GlassSafety::Tempered => "Tempered (ESG)",
            GlassSafety::Laminated => "Laminated safety (VSG)",
        }
    }
}

/// The glass of a field (George 2026-12-16): its look, how many panes
/// and, for insulating glazing of an outer door, its Ug as the maker
/// gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Glass {
    #[serde(default)]
    pub kind: GlassKind,
    #[serde(default)]
    pub build: GlassBuild,
    #[serde(default, skip_serializing_if = "is_no_safety")]
    pub safety: GlassSafety,
    /// Heat transfer coefficient of the glazing Ug (STN EN 673), in
    /// hundredths of W/(m²K): typed from the maker's sheet, never
    /// assumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ug_centi: Option<u16>,
}

fn is_no_safety(s: &GlassSafety) -> bool {
    *s == GlassSafety::None
}

impl Glass {
    /// Ug, W/(m²K), where it is typed and the glazing insulates.
    pub fn ug(&self) -> Option<f64> {
        self.ug_centi
            .filter(|_| self.build.insulating())
            .map(|u| u as f64 / 100.0)
    }

    pub fn set_ug(&mut self, ug: Option<f64>) {
        self.ug_centi = ug
            .filter(|u| u.is_finite() && *u > 0.0)
            .map(|u| (u * 100.0).round().clamp(1.0, 1000.0) as u16);
    }

    /// As a glass an inner door may have: single glass, no Ug.
    pub fn single(mut self) -> Glass {
        self.build = GlassBuild::Single;
        self.ug_centi = None;
        self
    }

    /// As [`FrameNode::code`] writes it after the leaf: `!M1`, `!C3E@0.50`
    /// (look, panes, E tempered or V laminated, Ug).
    pub fn code(&self) -> String {
        let mut s = format!(
            "!{}{}",
            self.kind.code(),
            match self.build {
                GlassBuild::Single => 1,
                GlassBuild::Double => 2,
                GlassBuild::Triple => 3,
            }
        );
        match self.safety {
            GlassSafety::None => {}
            GlassSafety::Tempered => s.push('E'),
            GlassSafety::Laminated => s.push('V'),
        }
        if let Some(u) = self.ug_centi {
            s.push_str(&format!("@{:.2}", u as f64 / 100.0));
        }
        s
    }

    fn parse(s: &str) -> Result<Glass, String> {
        let bad = || format!("`!{s}` is not a glass: as !M1, !C3E@0.50");
        let (head, ug) = match s.split_once('@') {
            Some((h, u)) => (h, Some(u.trim().parse::<f64>().map_err(|_| bad())?)),
            None => (s, None),
        };
        let mut c = head.trim().chars();
        let kind = c.next().and_then(GlassKind::of_code).ok_or_else(bad)?;
        let build = match c.next() {
            Some('1') => GlassBuild::Single,
            Some('2') => GlassBuild::Double,
            Some('3') => GlassBuild::Triple,
            _ => return Err(bad()),
        };
        let safety = match c.next() {
            None => GlassSafety::None,
            Some('E') => GlassSafety::Tempered,
            Some('V') => GlassSafety::Laminated,
            _ => return Err(bad()),
        };
        if c.next().is_some() {
            return Err(bad());
        }
        let mut g = Glass {
            kind,
            build,
            safety,
            ug_centi: None,
        };
        g.set_ug(ug);
        Ok(g)
    }

    /// In words, as a door list writes it: "satin (matt) glass, single
    /// glass, tempered (ESG)", an outer door's "Ug = 0,50 W/(m²K)".
    pub fn words(&self, tr: &dyn Fn(&str) -> String) -> String {
        // only the first letter made small: "(VSG)" stays as written
        let low = |t: String| {
            let mut c = t.chars();
            c.next()
                .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        };
        let mut s = format!(
            "{}, {}",
            low(tr(self.kind.label())),
            low(tr(self.build.label()))
        );
        if self.safety != GlassSafety::None {
            s.push_str(&format!(", {}", low(tr(self.safety.label()))));
        }
        if let Some(u) = self.ug() {
            s.push_str(&format!(
                ", Ug = {} W/(m²K)",
                format!("{u:.2}").replace('.', ",")
            ));
        }
        s
    }
}

/// A pane set into a door leaf or a panel: how far its edges stand in
/// from the leaf's, in mm, left and right as the division is drawn
/// (seen from outside). All naught: glazed whole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Glazing {
    pub left: u16,
    pub right: u16,
    pub top: u16,
    pub bottom: u16,
    /// Panes one above the other in the glazed part (one: a single
    /// pane), split by rails `gap` high.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub rows: u8,
    /// Panes side by side (vertical strips), split by stiles `gap` wide.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub cols: u8,
    /// The width of the leaf's rails or stiles between panes, mm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gap: u16,
    /// Laid out as vertical strips (one strip, or `cols` side by side).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strips: bool,
}

fn one() -> u8 {
    1
}

fn is_one(v: &u8) -> bool {
    *v == 1
}

fn is_zero(v: &u16) -> bool {
    *v == 0
}

/// The layouts of glass in a door leaf (George 2026-12-16: about four
/// types, each sized as one wants), after the door makers' ranges:
/// glass over the whole leaf (Sapeli, Sepos celosklo), one pane, as in
/// Sepos ZÁKLADNÍ "SKLO 1/3, 2/3, 3/4, 4/5" or PORTA CPL, panes one
/// above the other, and a vertical strip or strips (Sepos VERTIKA 1 / 2
/// SKLO, Erkado FREZJA 1 a strip 140 mm wide).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlazingLayout {
    Full,
    Pane,
    Stacked,
    Strips,
}

impl GlazingLayout {
    pub const ALL: [GlazingLayout; 4] = [
        GlazingLayout::Full,
        GlazingLayout::Pane,
        GlazingLayout::Stacked,
        GlazingLayout::Strips,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GlazingLayout::Full => "Glazed whole",
            GlazingLayout::Pane => "One pane",
            GlazingLayout::Stacked => "Panes one above the other",
            GlazingLayout::Strips => "Vertical strips",
        }
    }
}

impl Glazing {
    /// Glass over the whole leaf.
    pub const FULL: Glazing = Glazing {
        left: 0,
        right: 0,
        top: 0,
        bottom: 0,
        rows: 1,
        cols: 1,
        gap: 0,
        strips: false,
    };

    /// A pane standing 150 mm in from every edge: where a pane of a size
    /// of one's own starts.
    pub const INSET: Glazing = Glazing {
        left: 150,
        right: 150,
        top: 150,
        bottom: 150,
        rows: 1,
        cols: 1,
        gap: 0,
        strips: false,
    };

    pub fn is_full(&self) -> bool {
        *self == Glazing::FULL
    }

    /// Which of the [`GlazingLayout`]s it is.
    pub fn layout(&self) -> GlazingLayout {
        if self.is_full() {
            GlazingLayout::Full
        } else if self.strips || self.cols > 1 {
            GlazingLayout::Strips
        } else if self.rows > 1 {
            GlazingLayout::Stacked
        } else {
            GlazingLayout::Pane
        }
    }

    /// The glazing of `layout` in a leaf `w` × `h` (m): where each type
    /// starts before it is sized. Its pane sizes come from the makers'
    /// designations: 2/3 of the leaf's height glazed (Sepos, Masonite
    /// "2/3 sklo"), a strip 140 mm wide (Erkado FREZJA 1); the stiles and
    /// rails round it start at the 150 mm of [`Glazing::INSET`].
    pub fn starting(layout: GlazingLayout, w: f64, h: f64) -> Glazing {
        let mm = |m: f64| (m * 1000.0).round().clamp(0.0, 60000.0) as u16;
        let side = Glazing::INSET.left;
        match layout {
            GlazingLayout::Full => Glazing::FULL,
            GlazingLayout::Pane => Glazing::fraction(2, 3, w, h),
            GlazingLayout::Stacked => Glazing {
                rows: 3,
                gap: 100,
                ..Glazing::fraction(2, 3, w, h)
            },
            GlazingLayout::Strips => {
                // a strip 140 mm wide in the leaf's middle
                let free = mm(w).saturating_sub(140);
                Glazing {
                    left: free / 2,
                    right: free - free / 2,
                    top: side,
                    bottom: side,
                    rows: 1,
                    cols: 1,
                    gap: 0,
                    strips: true,
                }
            }
        }
    }

    /// One pane over `num`/`den` of a leaf `w` × `h` (m) high, as the
    /// makers name their glazed leaves ("SKLO 1/3, 2/3, 3/4, 4/5"):
    /// the glazed part reckoned from the top rail down.
    pub fn fraction(num: u32, den: u32, w: f64, h: f64) -> Glazing {
        let mm = |m: f64| (m * 1000.0).round().clamp(0.0, 60000.0) as u16;
        let side = Glazing::INSET.left;
        let top = Glazing::INSET.top;
        let glazed = h * num as f64 / den.max(1) as f64 - top as f64 / 1000.0;
        let bottom = mm(h - top as f64 / 1000.0 - glazed.max(0.05));
        let _ = w;
        Glazing {
            left: side,
            right: side,
            top,
            bottom,
            rows: 1,
            cols: 1,
            gap: 0,
            strips: false,
        }
    }

    /// The rails or stiles between panes, m.
    fn gap_m(&self) -> f64 {
        self.gap as f64 / 1000.0
    }

    /// The panes in a field `x0`..`x1` × `y0`..`y1` (m, x left to right,
    /// y up): the glazed part split into `rows` × `cols` by rails and
    /// stiles `gap` wide; none when the insets leave no glass.
    pub fn panes(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<[f64; 4]> {
        let Some(p) = self.pane(x0, x1, y0, y1) else {
            return vec![];
        };
        let (rows, cols) = (self.rows.max(1) as usize, self.cols.max(1) as usize);
        let g = self.gap_m();
        let pw = (p[1] - p[0] - g * (cols - 1) as f64) / cols as f64;
        let ph = (p[3] - p[2] - g * (rows - 1) as f64) / rows as f64;
        if pw < 0.01 || ph < 0.01 {
            return vec![p];
        }
        let mut out = vec![];
        for r in 0..rows {
            // top to bottom
            let top = p[3] - r as f64 * (ph + g);
            for c in 0..cols {
                let left = p[0] + c as f64 * (pw + g);
                out.push([left, left + pw, top - ph, top]);
            }
        }
        out
    }

    /// The pane in a field `x0`..`x1` × `y0`..`y1` (m, x left to right,
    /// y up), none when the insets leave no glass.
    pub fn pane(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Option<[f64; 4]> {
        let mm = |v: u16| v as f64 / 1000.0;
        let p = [
            x0 + mm(self.left),
            x1 - mm(self.right),
            y0 + mm(self.bottom),
            y1 - mm(self.top),
        ];
        (p[1] - p[0] > 0.01 && p[3] - p[2] > 0.01).then_some(p)
    }

    /// As [`FrameNode::code`] writes it after the leaf: `~l.r.t.b`, with
    /// `.rows.cols.gap` after it for more panes than one or a strip.
    pub fn code(&self) -> String {
        let mut s = format!("~{}.{}.{}.{}", self.left, self.right, self.top, self.bottom);
        if self.rows != 1 || self.cols != 1 || self.gap != 0 || self.strips {
            s.push_str(&format!(".{}.{}.{}", self.rows, self.cols, self.gap));
            if self.strips {
                s.push_str(".s");
            }
        }
        s
    }

    fn parse(s: &str) -> Result<Glazing, String> {
        let (s, strips) = match s.strip_suffix(".s") {
            Some(x) => (x, true),
            None => (s, false),
        };
        let v: Vec<u16> = s
            .split('.')
            .map(|t| t.trim().parse::<u16>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("`~{s}` is not a pane: ~left.right.top.bottom in mm"))?;
        match v.as_slice() {
            [left, right, top, bottom] => Ok(Glazing {
                left: *left,
                right: *right,
                top: *top,
                bottom: *bottom,
                ..Glazing::FULL
            }),
            [left, right, top, bottom, rows, cols, gap] => Ok(Glazing {
                left: *left,
                right: *right,
                top: *top,
                bottom: *bottom,
                rows: (*rows).clamp(1, 12) as u8,
                cols: (*cols).clamp(1, 12) as u8,
                gap: *gap,
                strips,
            }),
            _ => Err(format!(
                "`~{s}` is not a pane: ~left.right.top.bottom in mm"
            )),
        }
    }
}

/// A division: a field, or fields side by side (split by mullions,
/// left to right) or one above the other (split by transoms, top to
/// bottom), each with its share of the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameNode {
    Leaf(Sash),
    Split {
        /// Side by side; else one above the other.
        across: bool,
        sizes: Vec<f64>,
        parts: Vec<FrameNode>,
    },
}

impl Default for FrameNode {
    fn default() -> Self {
        FrameNode::Leaf(Sash::default())
    }
}

/// A field as laid out, m, in the opening seen from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub path: Vec<usize>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub sash: Sash,
}

/// A mullion or transom as laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// The smallest share a split leaves a field.
const MIN_SHARE: f64 = 0.1;

impl FrameNode {
    pub fn leaf(op: LeafOp) -> FrameNode {
        FrameNode::Leaf(Sash {
            op,
            panel: false,
            glazing: None,
            glass: None,
        })
    }

    /// The fields and bars of an opening `w` × `h` whose frame is `fw`
    /// wide and whose mullions and transoms are `mw` wide. A door's
    /// frame has no bottom member (`threshold` false).
    pub fn layout(
        &self,
        w: f64,
        h: f64,
        fw: f64,
        mw: f64,
        threshold: bool,
    ) -> (Vec<Field>, Vec<Bar>) {
        self.layout_bars(w, h, fw, mw, mw, threshold)
    }

    /// The fields and bars of a window (`door` false) or a door of `w`
    /// × `h` in a frame `fw` wide. A door's leaves meet with no mullion
    /// between them, one closing against the other, and a turning leaf
    /// in it is a door leaf; a transom over it is as wide as its frame.
    pub fn layout_of(&self, door: bool, w: f64, h: f64, fw: f64) -> (Vec<Field>, Vec<Bar>) {
        if !door {
            return self.layout(w, h, fw, fw, true);
        }
        let (mut fields, bars) = self.layout_bars(w, h, fw, 0.0, fw, false);
        for f in &mut fields {
            f.sash.op = f.sash.op.in_door();
        }
        (fields, bars)
    }

    /// Every turning leaf of a door made a door leaf, as
    /// [`FrameNode::layout_of`] reads it.
    pub fn as_door(&self) -> FrameNode {
        match self {
            FrameNode::Leaf(s) => FrameNode::Leaf(Sash {
                op: s.op.in_door(),
                ..*s
            }),
            FrameNode::Split {
                across,
                sizes,
                parts,
            } => FrameNode::Split {
                across: *across,
                sizes: sizes.clone(),
                parts: parts.iter().map(|p| p.as_door()).collect(),
            },
        }
    }

    /// [`FrameNode::layout`] with mullions `ma` and transoms `mt` wide;
    /// a mullion of no width is no bar, the fields meeting.
    fn layout_bars(
        &self,
        w: f64,
        h: f64,
        fw: f64,
        ma: f64,
        mt: f64,
        threshold: bool,
    ) -> (Vec<Field>, Vec<Bar>) {
        let (mut fields, mut bars) = (vec![], vec![]);
        fn walk(
            n: &FrameNode,
            path: Vec<usize>,
            r: [f64; 4],
            mw: (f64, f64),
            fields: &mut Vec<Field>,
            bars: &mut Vec<Bar>,
        ) {
            let [x0, y0, x1, y1] = r;
            match n {
                FrameNode::Leaf(s) => fields.push(Field {
                    path,
                    x0,
                    y0,
                    x1,
                    y1,
                    sash: *s,
                }),
                FrameNode::Split {
                    across,
                    sizes,
                    parts,
                } => {
                    let n = parts.len().max(1);
                    let along = if *across { x1 - x0 } else { y1 - y0 };
                    let bw = if *across { mw.0 } else { mw.1 };
                    let free = (along - bw * (n - 1) as f64).max(0.0);
                    let size = |i: usize| sizes.get(i).copied().unwrap_or(1.0).max(0.0);
                    let sum: f64 = (0..n).map(size).sum();
                    let sum = if sum > 1e-9 { sum } else { 1.0 };
                    // mullions left to right, transoms top to bottom
                    let mut c = if *across { x0 } else { y1 };
                    for (i, p) in parts.iter().enumerate() {
                        let len = free * size(i) / sum;
                        let mut pp = path.clone();
                        pp.push(i);
                        if *across {
                            walk(p, pp, [c, y0, c + len, y1], mw, fields, bars);
                            c += len;
                            if i + 1 < n && bw > 0.0 {
                                bars.push(Bar {
                                    x0: c,
                                    y0,
                                    x1: c + bw,
                                    y1,
                                });
                                c += bw;
                            }
                        } else {
                            walk(p, pp, [x0, c - len, x1, c], mw, fields, bars);
                            c -= len;
                            if i + 1 < n && bw > 0.0 {
                                bars.push(Bar {
                                    x0,
                                    y0: c - bw,
                                    x1,
                                    y1: c,
                                });
                                c -= bw;
                            }
                        }
                    }
                }
            }
        }
        let y0 = if threshold { fw } else { 0.0 };
        walk(
            self,
            vec![],
            [fw, y0, w - fw, h - fw],
            (ma, mt),
            &mut fields,
            &mut bars,
        );
        (fields, bars)
    }

    pub fn at(&self, path: &[usize]) -> Option<&FrameNode> {
        match (path.split_first(), self) {
            (None, _) => Some(self),
            (Some((i, rest)), FrameNode::Split { parts, .. }) => parts.get(*i)?.at(rest),
            _ => None,
        }
    }

    pub fn at_mut(&mut self, path: &[usize]) -> Option<&mut FrameNode> {
        match (path.split_first(), self) {
            (None, n) => Some(n),
            (Some((i, rest)), FrameNode::Split { parts, .. }) => parts.get_mut(*i)?.at_mut(rest),
            _ => None,
        }
    }

    /// Split the field at `path` by a mullion (`across`) or a transom at
    /// `t` of the way from its left or top. Into a parent split the same
    /// way the new field goes beside it, with no nesting.
    pub fn split(&mut self, path: &[usize], across: bool, t: f64) {
        let t = t.clamp(MIN_SHARE, 1.0 - MIN_SHARE);
        let Some(FrameNode::Leaf(s)) = self.at(path).cloned() else {
            return;
        };
        if let Some((i, parent)) = path.split_last() {
            if let Some(FrameNode::Split {
                across: a,
                sizes,
                parts,
            }) = self.at_mut(parent)
            {
                if *a == across && *i < parts.len() && *i < sizes.len() {
                    let size = sizes[*i];
                    parts.insert(*i, FrameNode::Leaf(s));
                    sizes[*i] = size * t;
                    sizes.insert(*i + 1, size * (1.0 - t));
                    return;
                }
            }
        }
        if let Some(n) = self.at_mut(path) {
            *n = FrameNode::Split {
                across,
                sizes: vec![t, 1.0 - t],
                parts: vec![FrameNode::Leaf(s), FrameNode::Leaf(s)],
            };
        }
    }

    /// Take the field at `path` out: its room goes to its neighbour, and
    /// a split left with one part becomes that part.
    pub fn remove(&mut self, path: &[usize]) {
        let Some((i, parent)) = path.split_last() else {
            return;
        };
        let Some(FrameNode::Split { sizes, parts, .. }) = self.at_mut(parent) else {
            return;
        };
        if *i >= parts.len() || parts.len() < 2 {
            return;
        }
        sizes.resize(parts.len(), 1.0);
        let j = if *i > 0 { *i - 1 } else { 1 };
        sizes[j] += sizes[*i];
        parts.remove(*i);
        sizes.remove(*i);
        if parts.len() == 1 {
            let only = parts.remove(0);
            if let Some(n) = self.at_mut(parent) {
                *n = only;
            }
        }
    }

    /// Give the field at `path` the share `f` (0 to 1) of its parent's
    /// room; the others keep their proportions.
    pub fn set_share(&mut self, path: &[usize], f: f64) {
        let Some((i, parent)) = path.split_last() else {
            return;
        };
        let Some(FrameNode::Split { sizes, parts, .. }) = self.at_mut(parent) else {
            return;
        };
        let n = parts.len();
        if *i >= n || n < 2 {
            return;
        }
        sizes.resize(n, 1.0);
        let f = f.clamp(0.05, 1.0 - 0.05 * (n - 1) as f64);
        let sum: f64 = sizes.iter().sum();
        let rest = sum - sizes[*i];
        if sum <= 1e-9 || rest <= 1e-9 {
            return;
        }
        let k = (1.0 - f) / rest;
        for (j, s) in sizes.iter_mut().enumerate() {
            *s = if j == *i { f } else { *s * k };
        }
    }

    /// Every field's leaf, left to right and top to bottom as written.
    pub fn leaves(&self) -> Vec<Sash> {
        match self {
            FrameNode::Leaf(s) => vec![*s],
            FrameNode::Split { parts, .. } => parts.iter().flat_map(|p| p.leaves()).collect(),
        }
    }

    /// As text: a field is its leaf's code (`OS-L`, with `*` after it
    /// for a solid panel), a split `v(1:OS-L,1:FIX)` side by side or
    /// `h(0.3:S,0.7:OS-L)` one above the other, each part after its
    /// share.
    pub fn code(&self) -> String {
        match self {
            FrameNode::Leaf(s) => format!(
                "{}{}{}{}",
                s.op.code(),
                if s.panel { "*" } else { "" },
                s.glazing.map(|g| g.code()).unwrap_or_default(),
                s.glass.map(|g| g.code()).unwrap_or_default()
            ),
            FrameNode::Split {
                across,
                sizes,
                parts,
            } => {
                let inner: Vec<String> = parts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let s = sizes.get(i).copied().unwrap_or(1.0);
                        format!("{}:{}", (s * 1000.0).round() / 1000.0, p.code())
                    })
                    .collect();
                format!("{}({})", if *across { "v" } else { "h" }, inner.join(","))
            }
        }
    }

    /// Read [`FrameNode::code`] back.
    pub fn parse(s: &str) -> Result<FrameNode, String> {
        let s = s.trim();
        let split = |across: bool| -> Result<FrameNode, String> {
            let inner = s[1..]
                .strip_prefix('(')
                .and_then(|x| x.strip_suffix(')'))
                .ok_or_else(|| format!("`{s}` needs its parts in brackets"))?;
            // commas at depth 0
            let (mut depth, mut from, mut items) = (0, 0, vec![]);
            for (i, c) in inner.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    ',' if depth == 0 => {
                        items.push(&inner[from..i]);
                        from = i + 1;
                    }
                    _ => {}
                }
            }
            items.push(&inner[from..]);
            let (mut sizes, mut parts) = (vec![], vec![]);
            for it in items {
                let (size, node) = it
                    .split_once(':')
                    .ok_or_else(|| format!("`{it}` needs a share, as in `1:FIX`"))?;
                let size: f64 = size
                    .trim()
                    .parse()
                    .map_err(|_| format!("`{size}` is not a number"))?;
                if !(size.is_finite() && size > 0.0) {
                    return Err(format!("a share must be more than nothing, got {size}"));
                }
                sizes.push(size);
                parts.push(FrameNode::parse(node)?);
            }
            if parts.len() < 2 {
                return Err(format!("`{s}` needs at least two parts"));
            }
            Ok(FrameNode::Split {
                across,
                sizes,
                parts,
            })
        };
        if s.starts_with("v(") {
            return split(true);
        }
        if s.starts_with("h(") {
            return split(false);
        }
        let (s, glass) = match s.split_once('!') {
            Some((a, g)) => (a, Some(Glass::parse(g)?)),
            None => (s, None),
        };
        let (s, glazing) = match s.split_once('~') {
            Some((a, g)) => (a, Some(Glazing::parse(g)?)),
            None => (s, None),
        };
        let (code, panel) = match s.strip_suffix('*') {
            Some(c) => (c, true),
            None => (s, false),
        };
        let op = LeafOp::of_code(code).ok_or_else(|| {
            format!(
                "`{code}` is not a leaf: one of {}",
                LeafOp::ALL.map(|o| o.code()).join(", ")
            )
        })?;
        Ok(FrameNode::Leaf(Sash {
            op,
            panel,
            glazing,
            glass,
        }))
    }

    /// Sound: every split has two parts or more, as many shares as
    /// parts, each more than nothing.
    pub fn validate(&self) -> Result<(), String> {
        match self {
            FrameNode::Leaf(_) => Ok(()),
            FrameNode::Split { sizes, parts, .. } => {
                if parts.len() < 2 || sizes.len() != parts.len() {
                    return Err(
                        "a division's split needs two parts or more, each with its share".into(),
                    );
                }
                if sizes.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
                    return Err("a division's shares must be more than nothing".into());
                }
                parts.iter().try_for_each(|p| p.validate())
            }
        }
    }
}

/// The lines of a field's opening symbol, seen from outside: a turning
/// leaf's triangle has its point at the hinges, a tilting one's points up,
/// away from the hinges at the bottom (George 2026-11-23); an arrow shows
/// the way a sliding leaf goes.
pub fn sash_symbol(f: &Field, inset: f64) -> Vec<[f64; 4]> {
    let (x0, x1, y0, y1) = (f.x0 + inset, f.x1 - inset, f.y0 + inset, f.y1 - inset);
    let (xm, ym) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut l = vec![];
    let op = f.sash.op;
    if let Some(left) = op.hinged_left() {
        let (hx, ox) = if left { (x0, x1) } else { (x1, x0) };
        l.push([ox, y0, hx, ym]);
        l.push([ox, y1, hx, ym]);
    }
    // tilting, hinged at the bottom: the point up (George 2026-11-23);
    // swinging out, hinged at the top: the point down
    if op.tilts() {
        l.push([x0, y0, xm, y1]);
        l.push([x1, y0, xm, y1]);
    }
    if op == LeafOp::TopHung {
        l.push([x0, y1, xm, y0]);
        l.push([x1, y1, xm, y0]);
    }
    if let Some(left) = op.slides_left() {
        let d = if left { -1.0 } else { 1.0 };
        let (a, b) = (xm - d * (x1 - x0) * 0.25, xm + d * (x1 - x0) * 0.25);
        l.push([a, ym, b, ym]);
        l.push([b, ym, b - d * 0.06, ym + 0.04]);
        l.push([b, ym, b - d * 0.06, ym - 0.04]);
    }
    l
}

/// A window's or door's division: the one set, else its panes as fixed
/// fields (a door: one leaf hung as the door is).
pub fn division_of(o: &Opening) -> FrameNode {
    if let Some(d) = &o.division {
        return d.clone();
    }
    if o.kind == OpeningKind::Door {
        return FrameNode::leaf(LeafOp::DoorLeft);
    }
    let cols = |n: u32, of: &dyn Fn() -> FrameNode| {
        if n <= 1 {
            of()
        } else {
            FrameNode::Split {
                across: true,
                sizes: vec![1.0; n as usize],
                parts: (0..n).map(|_| of()).collect(),
            }
        }
    };
    let up = o.frame.panes_up.clamp(1, 12);
    let column = || {
        if up <= 1 {
            FrameNode::leaf(LeafOp::Fixed)
        } else {
            FrameNode::Split {
                across: false,
                sizes: vec![1.0; up as usize],
                parts: (0..up).map(|_| FrameNode::leaf(LeafOp::Fixed)).collect(),
            }
        }
    };
    cols(o.frame.panes_across.clamp(1, 12), &column)
}

/// How a window opens, field by field, as schedules write it:
/// "OS-L + FIX".
pub fn operation(o: &Opening) -> String {
    if let Some(s) = o.sliding() {
        return if s.double { "P + P" } else { "P" }.into();
    }
    division_of(o)
        .leaves()
        .iter()
        .map(|s| s.op.code())
        .collect::<Vec<_>>()
        .join(" + ")
}

/// What makes a window or door the kind it is: all of it but where it
/// stands and which way it is turned. Those with the same key are alike:
/// one row of a window or door list, and one mark where the project's
/// rules say so.
pub fn kind_key(o: &Opening) -> String {
    let mut plain = o.clone();
    plain.host = crate::ElementId::NIL;
    plain.offset = 0.0;
    plain.flip_hand = false;
    plain.flip_facing = false;
    plain.setback = None;
    format!("{plain:?}")
}

/// What a window or door list says of a window or door in words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JoineryTexts {
    /// How it is made: "Plastové okenné profily, šesťkomorový systém".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub execution: String,
    /// Its finish: "Drevené dvere, textúra dub".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub finish: String,
    /// A note: "Zasklenie izolačným trojsklom".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl JoineryTexts {
    pub fn is_empty(&self) -> bool {
        self.execution.is_empty() && self.finish.is_empty() && self.note.is_empty()
    }
}

/// A door's frame: it sets the structural opening its leaf needs, how
/// it is drawn and what the schedule says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorFrame {
    /// A pressed steel frame built into the masonry.
    #[default]
    Steel,
    /// An aluminium frame.
    Aluminium,
    /// A solid timber frame.
    Timber,
    /// A timber lining round the whole reveal, with architraves on both
    /// faces, fitted into the finished opening.
    Lining,
    /// A plastic (PVC-U) frame, as plastic entrance doors have; its
    /// colour is the door's material (RAL).
    Plastic,
}

impl DoorFrame {
    pub const ALL: [DoorFrame; 5] = [
        DoorFrame::Steel,
        DoorFrame::Aluminium,
        DoorFrame::Plastic,
        DoorFrame::Timber,
        DoorFrame::Lining,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DoorFrame::Steel => "Steel frame",
            DoorFrame::Aluminium => "Aluminium frame",
            DoorFrame::Timber => "Timber frame",
            DoorFrame::Lining => "Timber lining with architraves",
            DoorFrame::Plastic => "Plastic frame",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            DoorFrame::Steel => "steel",
            DoorFrame::Aluminium => "aluminium",
            DoorFrame::Timber => "timber",
            DoorFrame::Lining => "lining",
            DoorFrame::Plastic => "plastic",
        }
    }

    pub fn of_code(s: &str) -> Option<DoorFrame> {
        DoorFrame::ALL.into_iter().find(|f| f.code() == s)
    }

    /// What the structural opening is wider (both jambs together) and
    /// higher than the leaf's nominal size, m: a steel frame 800 → 950 ×
    /// 2050, a lining in the finished opening 800 → 900 × 2020, solid
    /// timber and aluminium frames 80 to 100 mm a side.
    pub fn allowance(self) -> (f64, f64) {
        match self {
            DoorFrame::Steel => (0.15, 0.08),
            DoorFrame::Lining => (0.10, 0.05),
            DoorFrame::Timber => (0.20, 0.10),
            DoorFrame::Aluminium => (0.16, 0.08),
            // a plastic entrance door by REHAU SYNEGO (80 mm system):
            // frame and sash seen 174 mm at each jamb and at the head,
            // 136 mm over the 20 mm threshold (makers' data sheets as
            // resold, mjlogi.lv and plastikinesdurys.lt, 2026-11); no
            // fitting joint is stated, so none is added
            DoorFrame::Plastic => (2.0 * 0.174, 0.174 + 0.136),
        }
    }

    /// The structural opening for a leaf `w` × `h`.
    pub fn opening_for(self, w: f64, h: f64) -> (f64, f64) {
        let (aw, ah) = self.allowance();
        (mm(w + aw), mm(h + ah))
    }

    /// The colour it is drawn in where the door has no material.
    pub fn color(self) -> [f32; 3] {
        match self {
            DoorFrame::Steel => [0.36, 0.39, 0.45],
            DoorFrame::Aluminium => [0.73, 0.76, 0.80],
            DoorFrame::Timber => [0.60, 0.44, 0.28],
            DoorFrame::Lining => [0.78, 0.65, 0.48],
            DoorFrame::Plastic => [0.94, 0.94, 0.92],
        }
    }
}

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// What a door's leaf is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorMaterial {
    #[default]
    Timber,
    Steel,
    Aluminium,
    /// Plastic (PVC-U), its colour the door's material (RAL).
    Plastic,
}

impl DoorMaterial {
    pub const ALL: [DoorMaterial; 4] = [
        DoorMaterial::Timber,
        DoorMaterial::Steel,
        DoorMaterial::Aluminium,
        DoorMaterial::Plastic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DoorMaterial::Timber => "Timber",
            DoorMaterial::Steel => "Steel",
            DoorMaterial::Aluminium => "Aluminium",
            DoorMaterial::Plastic => "Plastic",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            DoorMaterial::Timber => "timber",
            DoorMaterial::Steel => "steel",
            DoorMaterial::Aluminium => "aluminium",
            DoorMaterial::Plastic => "plastic",
        }
    }

    pub fn of_code(s: &str) -> Option<DoorMaterial> {
        DoorMaterial::ALL.into_iter().find(|f| f.code() == s)
    }

    pub fn color(self) -> [f32; 3] {
        match self {
            DoorMaterial::Timber => [0.62, 0.45, 0.30],
            DoorMaterial::Steel => [0.50, 0.53, 0.58],
            DoorMaterial::Aluminium => [0.70, 0.73, 0.77],
            DoorMaterial::Plastic => [0.94, 0.94, 0.92],
        }
    }
}

/// The usual fire resistance classes of doors (STN EN 13501-2, STN 92
/// 0201).
pub const FIRE_RATINGS: [&str; 11] = [
    "EW 15/D3", "EW 30/D3", "EI 30/D3", "EW 30/D1", "EI 30/D1", "EW 45/D1", "EI 45/D1", "EI 60/D3",
    "EW 60/D1", "EI 60/D1", "EI 90/D1",
];

/// A fire door's rating.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FireDoor {
    /// One of [`FIRE_RATINGS`], or as written.
    pub rating: String,
    /// With a closer (C).
    #[serde(default = "yes")]
    pub self_closing: bool,
    /// Smoke tight (S200).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub smoke_tight: bool,
}

fn yes() -> bool {
    true
}

impl Default for FireDoor {
    fn default() -> Self {
        FireDoor {
            rating: "EW 30/D3".into(),
            self_closing: true,
            smoke_tight: false,
        }
    }
}

impl FireDoor {
    /// As drawings write it: "EW 30/D3-C S200".
    pub fn label(&self) -> String {
        format!(
            "{}{}{}",
            self.rating,
            if self.self_closing { "-C" } else { "" },
            if self.smoke_tight { " S200" } else { "" }
        )
    }
}

/// The usual nominal widths of door leaves, m, and their height.
pub const NOMINAL_WIDTHS: [f64; 6] = [0.6, 0.7, 0.8, 0.9, 1.0, 1.1];
pub const NOMINAL_HEIGHT: f64 = 1.97;

/// A door as joinery: the leaf's nominal size (what its mark and the
/// schedule give: 800 × 1970), its frame and what the leaf is. The
/// opening in the wall is larger by the frame's allowance (900 × 2020
/// for a lining).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DoorSpec {
    pub frame: DoorFrame,
    pub leaf: DoorMaterial,
    /// The leaf's nominal width and height, without the frame.
    pub nom_width: f64,
    pub nom_height: f64,
    /// A fire door's rating.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<FireDoor>,
    /// The frame's width at each jamb as typed in (Šírka rámu), m; the
    /// structural opening is the leaf and both jambs. None: the frame's
    /// own allowance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jamb: Option<f64>,
    /// A door that slides, along the wall or into a pocket in it, instead
    /// of turning: its nominal size is then its clear passage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slide: Option<crate::sliding::SlidingDoor>,
}

impl DoorSpec {
    /// The door an opening `w` × `h` holds with a frame `frame`: its
    /// leaf is what the frame leaves.
    pub fn fitting(frame: DoorFrame, w: f64, h: f64) -> DoorSpec {
        let (aw, ah) = frame.allowance();
        DoorSpec {
            frame,
            leaf: DoorMaterial::Timber,
            nom_width: mm((w - aw).max(0.3)),
            nom_height: mm((h - ah).max(1.0)),
            fire: None,
            jamb: None,
            slide: None,
        }
    }

    /// Its pocket, if it slides into one.
    pub fn pocket(&self) -> Option<&crate::sliding::SlidingDoor> {
        (self.slide.as_ref()).filter(|s| s.kind == crate::sliding::SlideKind::Pocket)
    }

    /// The structural opening it needs: a frame width typed in sets its
    /// jambs, the head stays the frame's.
    pub fn opening(&self) -> (f64, f64) {
        // a pocket's case sets it
        if let Some(s) = self.pocket() {
            let (w, h) = s.opening(self.nom_width, self.nom_height);
            return (mm(w), mm(h));
        }
        let (w, h) = self.frame.opening_for(self.nom_width, self.nom_height);
        match self.jamb {
            Some(j) if j.is_finite() && j > 0.0 => (mm(self.nom_width + 2.0 * j), h),
            _ => (w, h),
        }
    }

    /// The frame's width at each jamb and its head's height in an
    /// opening `w` × `h`.
    pub fn members(&self, w: f64, h: f64) -> (f64, f64) {
        (
            ((w - self.nom_width) / 2.0).clamp(0.01, (w / 3.0).max(0.01)),
            (h - self.nom_height).clamp(0.01, (h / 3.0).max(0.01)),
        )
    }

    /// The leaf's thickness: a fire door's is thicker.
    pub fn leaf_thickness(&self) -> f64 {
        if self.fire.is_some() {
            0.055
        } else {
            0.04
        }
    }

    /// The leaf as plans write it at the door: "800/1970", a fire
    /// door's rating after it.
    pub fn mark(&self) -> String {
        let n = |v: f64| format!("{:.0}", v * 1000.0);
        let mut s = format!("{}/{}", n(self.nom_width), n(self.nom_height));
        if let Some(f) = &self.fire {
            s.push(' ');
            s.push_str(&f.label());
        }
        s
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.nom_width.is_finite() && self.nom_width > 0.0)
            || !(self.nom_height.is_finite() && self.nom_height > 0.0)
        {
            return Err("a door leaf's nominal size must be more than nothing".into());
        }
        Ok(())
    }
}

/// The leaves of door `o` as its division lays them out: each door
/// leaf's width and their height, m. A door of one leaf in its frame is
/// its nominal leaf; a divided one (two leaves, side or top lights) its
/// door leaves' fields (George 2026-12-16).
pub fn leaf_sizes(o: &Opening, d: &DoorSpec) -> (Vec<f64>, f64) {
    let node = division_of(o);
    if d.slide.is_some() || matches!(node, FrameNode::Leaf(_)) {
        return (vec![d.nom_width], d.nom_height);
    }
    let fw = d.members(o.width, o.height).0;
    let (fields, _) = node.layout_of(true, o.width, o.height, fw);
    let leaves: Vec<&Field> = fields.iter().filter(|f| f.sash.op.is_door()).collect();
    match leaves.first() {
        Some(f) => (
            leaves.iter().map(|l| mm(l.x1 - l.x0)).collect(),
            mm(f.y1 - f.y0),
        ),
        None => (vec![d.nom_width], d.nom_height),
    }
}

/// [`leaf_sizes`] as lists write them: "800 × 1970", two leaves
/// "800 + 600 × 1970", each length by `num`.
pub fn leaf_size_text(o: &Opening, d: &DoorSpec, num: &dyn Fn(f64) -> String) -> String {
    if let Some(s) = o.sliding() {
        // a sliding leaf is wider than the passage it covers
        let (w, h) = s.leaf(d.nom_width, d.nom_height);
        let count = if s.double { "2× " } else { "" };
        return format!("{count}{} × {}", num(w), num(h));
    }
    let (ws, h) = leaf_sizes(o, d);
    format!(
        "{} × {}",
        ws.iter().map(|w| num(*w)).collect::<Vec<_>>().join(" + "),
        num(h)
    )
}

/// Give `o` the door `spec` and the structural opening it needs, its
/// middle staying where it is along the wall.
pub fn apply_door(o: &mut Opening, spec: DoorSpec) {
    let (w, h) = spec.opening();
    o.offset = (o.offset + (o.width - w) / 2.0).max(0.0);
    o.width = w;
    o.height = h;
    // the frame's own width kept with it, as IFC and the lists read it
    o.frame.width = spec.members(w, h).0;
    o.door = Some(spec);
}

/// Give door `o` a frame `jamb` wide at each jamb (Šírka rámu): its leaf
/// stays, the structural opening follows. A window or a door without a
/// leaf size takes it as its frame's width.
pub fn set_frame_width(o: &mut Opening, jamb: f64) {
    match (&o.door, o.kind) {
        (Some(d), OpeningKind::Door) => {
            let mut d = d.clone();
            d.jamb = Some(mm(jamb.max(0.01)));
            apply_door(o, d);
        }
        _ => o.frame.width = jamb,
    }
}

/// Where a door's side lights are, seen from outside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SideLights {
    #[default]
    None,
    Left,
    Right,
    Both,
}

impl SideLights {
    pub const ALL: [SideLights; 4] = [
        SideLights::None,
        SideLights::Left,
        SideLights::Right,
        SideLights::Both,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SideLights::None => "No side light",
            SideLights::Left => "Side light on the left",
            SideLights::Right => "Side light on the right",
            SideLights::Both => "Side lights on both sides",
        }
    }

    fn left(self) -> bool {
        matches!(self, SideLights::Left | SideLights::Both)
    }

    fn right(self) -> bool {
        matches!(self, SideLights::Right | SideLights::Both)
    }
}

/// A door put together in the door editor (George 2026-12-16): one or
/// two leaves, side lights on one side or both, a top light over all,
/// the glazing of its leaves and the glass of all of it. Sizes in m.
#[derive(Clone, Debug, PartialEq)]
pub struct DoorLayout {
    /// Each leaf's width, left to right as seen from outside (one or
    /// two leaves).
    pub leaves: Vec<f64>,
    pub leaf_height: f64,
    /// A single leaf hinged on its left (seen from outside).
    pub hinge_left: bool,
    pub side: SideLights,
    pub side_width: f64,
    pub top: bool,
    pub top_height: f64,
    /// The solid frame round each light's glass, m: a light is no bare
    /// glass but a panel with a pane in it (George 2026-12-16: "aspoň
    /// cca 100 mm z každej strany musí byť pevný rám").
    pub light_frame: f64,
    /// The top light framed like the side lights; it need not be
    /// (George 2026-12-16: "horný nemusí mať, ale môže mať").
    pub top_frame: bool,
    /// How the leaves are glazed: none, or one of the layouts.
    pub glazing: Option<GlazingLayout>,
    /// What share of a leaf's height one pane or the stacked panes
    /// glaze, as makers name it: (2, 3) for "2/3 sklo".
    pub share: (u32, u32),
    /// The glass of the leaves' panes and of the lights.
    pub glass: Glass,
}

impl Default for DoorLayout {
    fn default() -> Self {
        DoorLayout {
            leaves: vec![0.8],
            leaf_height: NOMINAL_HEIGHT,
            hinge_left: true,
            side: SideLights::None,
            side_width: 0.4,
            top: false,
            top_height: 0.4,
            light_frame: LIGHT_FRAME,
            top_frame: false,
            glazing: None,
            share: (2, 3),
            glass: Glass::default(),
        }
    }
}

impl DoorLayout {
    /// The glazing of a leaf `w` × `h` laid out as `g`: one pane or the
    /// stacked panes over [`DoorLayout::share`] of its height.
    pub fn leaf_glazing(&self, g: GlazingLayout, w: f64, h: f64) -> Glazing {
        let (num, den) = self.share;
        match g {
            GlazingLayout::Pane => Glazing::fraction(num, den, w, h),
            GlazingLayout::Stacked => Glazing {
                rows: 3,
                gap: 100,
                ..Glazing::fraction(num, den, w, h)
            },
            _ => Glazing::starting(g, w, h),
        }
    }

    /// Divided into fields (lights or two leaves), not a door's single
    /// leaf in its frame.
    pub fn divided(&self) -> bool {
        self.leaves.len() > 1 || self.side != SideLights::None || self.top
    }

    /// Its division and the whole opening (w, h) in a frame `fw` wide at
    /// the jambs, where an undivided door's opening is its leaf and the
    /// frame's `allowance`. The leaves' fields come out as wide and high
    /// as typed, the lights' as typed.
    pub fn build(&self, fw: f64, allowance: (f64, f64)) -> (FrameNode, f64, f64) {
        let n = self.leaves.len().clamp(1, 2);
        let leaves: Vec<f64> = self.leaves.iter().take(n).map(|w| w.max(0.2)).collect();
        let lh = self.leaf_height.max(1.0);
        let leaf = |i: usize| {
            let op = if n == 1 {
                if self.hinge_left {
                    LeafOp::DoorLeft
                } else {
                    LeafOp::DoorRight
                }
            } else if i == 0 {
                LeafOp::DoorLeft
            } else {
                LeafOp::DoorRight
            };
            FrameNode::Leaf(Sash {
                op,
                panel: false,
                glazing: self.glazing.map(|g| self.leaf_glazing(g, leaves[i], lh)),
                glass: self.glazing.map(|_| self.glass),
            })
        };
        let frame = (mm(self.light_frame.max(LIGHT_FRAME)) * 1000.0).round() as u16;
        let light = |framed: bool| {
            FrameNode::Leaf(Sash {
                op: LeafOp::Fixed,
                panel: framed,
                glazing: framed.then_some(Glazing {
                    left: frame,
                    right: frame,
                    top: frame,
                    bottom: frame,
                    ..Glazing::FULL
                }),
                glass: Some(self.glass),
            })
        };
        if !self.divided() {
            let (aw, ah) = allowance;
            return (leaf(0), mm(leaves[0] + aw), mm(lh + ah));
        }
        let least = 2.0 * self.light_frame.max(LIGHT_FRAME) + 0.1;
        let sw = self.side_width.max(least);
        let mut sizes = vec![];
        let mut parts = vec![];
        if self.side.left() {
            sizes.push(sw);
            parts.push(light(true));
        }
        for (i, w) in leaves.iter().enumerate() {
            sizes.push(*w);
            parts.push(leaf(i));
        }
        if self.side.right() {
            sizes.push(sw);
            parts.push(light(true));
        }
        let row_w: f64 = sizes.iter().sum();
        let row = if parts.len() == 1 {
            parts.remove(0)
        } else {
            FrameNode::Split {
                across: true,
                sizes: sizes.iter().map(|v| mm(*v)).collect(),
                parts,
            }
        };
        let w = mm(row_w + 2.0 * fw);
        if !self.top {
            return (row, w, mm(lh + fw));
        }
        let th = if self.top_frame {
            self.top_height.max(least)
        } else {
            self.top_height.max(0.1)
        };
        let node = FrameNode::Split {
            across: false,
            sizes: vec![mm(th), mm(lh)],
            parts: vec![light(self.top_frame), row],
        };
        // the head, the light, the transom and the leaves
        (node, w, mm(fw + th + fw + lh))
    }

    /// The layout a door's division `node` in an opening `w` × `h` with
    /// a frame `fw` (an undivided door's leaf: the opening less
    /// `allowance`) reads as, where it is one the editor puts together.
    pub fn read(node: &FrameNode, w: f64, h: f64, fw: f64, allowance: (f64, f64)) -> DoorLayout {
        let mut l = DoorLayout::default();
        let (fields, _) = node.layout_of(true, w, h, fw);
        let doors: Vec<&Field> = fields.iter().filter(|f| f.sash.op.is_door()).collect();
        let sash = doors.first().map(|f| f.sash);
        if let Some(s) = sash {
            l.glazing = s.glazing.map(|g| g.layout());
            l.hinge_left = s.op.hinged_left().unwrap_or(true);
            if let Some(g) = s.glass {
                l.glass = g;
            }
        }
        if fields.len() == 1 {
            l.leaves = vec![mm((w - allowance.0).max(0.3))];
            l.leaf_height = mm((h - allowance.1).max(1.0));
            return l;
        }
        if doors.is_empty() {
            return l;
        }
        let x0 = doors.iter().map(|f| f.x0).fold(f64::MAX, f64::min);
        let x1 = doors.iter().map(|f| f.x1).fold(f64::MIN, f64::max);
        let y1 = doors.iter().map(|f| f.y1).fold(f64::MIN, f64::max);
        l.leaves = doors.iter().take(2).map(|f| mm(f.x1 - f.x0)).collect();
        l.leaf_height = mm(doors[0].y1 - doors[0].y0);
        let lights: Vec<&Field> = fields.iter().filter(|f| !f.sash.op.is_door()).collect();
        let left = lights.iter().find(|f| f.x1 <= x0 + 1e-6 && f.y0 < y1);
        let right = lights.iter().find(|f| f.x0 >= x1 - 1e-6 && f.y0 < y1);
        let top = lights.iter().find(|f| f.y0 >= y1 - 1e-6);
        l.side = match (left.is_some(), right.is_some()) {
            (true, true) => SideLights::Both,
            (true, false) => SideLights::Left,
            (false, true) => SideLights::Right,
            _ => SideLights::None,
        };
        if let Some(g) = left.or(right).or(top).and_then(|f| f.sash.glazing) {
            l.light_frame = mm(g.left as f64 / 1000.0).max(LIGHT_FRAME);
        }
        if let Some(f) = left.or(right) {
            l.side_width = mm(f.x1 - f.x0);
            if sash.and_then(|s| s.glass).is_none() {
                if let Some(g) = f.sash.glass {
                    l.glass = g;
                }
            }
        }
        if let Some(f) = top {
            l.top = true;
            l.top_frame = f.sash.panel && f.sash.glazing.is_some();
            l.top_height = mm(f.y1 - f.y0);
        }
        l
    }
}

/// The least solid frame round a side or top light's glass, m (George
/// 2026-12-16: at least about 100 mm on every side).
pub const LIGHT_FRAME: f64 = 0.1;

/// The usual leaf heights, m: 1970 and the taller 2097 (Sepos, katalóg
/// 2026 s. 4: "standardní výška 197 cm", "209,7 cm").
pub const NOMINAL_HEIGHTS: [f64; 2] = [1.97, 2.097];

/// Double-leaf doors of the usual widths with two equal leaves (Sepos,
/// katalóg 2026 s. 4: "Dvoukřídlé dveře mohou mít šířky 125, 145, 160,
/// 165, 180, 185 cm"; of them 160 and 180 split evenly into the single
/// leaves' 80 and 90), m.
pub const DOUBLE_LEAVES: [[f64; 2]; 2] = [[0.8, 0.8], [0.9, 0.9]];

/// A ready variant of a door for the door editor (George 2026-12-16):
/// what it is made of, its layout and, for a fire door, its rating.
/// Generic: what the project prescribes, no maker (George).
#[derive(Clone, Debug, PartialEq)]
pub struct DoorPreset {
    pub name: &'static str,
    /// Inner door, outer (entrance) door or fire door.
    pub group: &'static str,
    pub layout: DoorLayout,
    pub leaf: DoorMaterial,
    pub frame: DoorFrame,
    pub fire: Option<&'static str>,
}

/// The ready door variants: inner doors after the makers' ranges
/// (solid, one pane 1/3, 2/3, 3/4, glazed whole, three panes, a strip;
/// double leaf 2 × 800), outer doors with insulating triple glazing,
/// side and top lights, fire doors of timber and of steel, solid or
/// with fire-resistant glass (PORTA investičný katalóg 2026 s. 82–85:
/// EI 30 / EI 60, Sa, S200, widths 60–100 cm, "priehľadné protipožiarne
/// sklo"; closer required).
pub fn door_presets() -> Vec<DoorPreset> {
    use GlazingLayout as G;
    let satin = Glass {
        kind: GlassKind::Satin,
        build: GlassBuild::Single,
        safety: GlassSafety::Tempered,
        ug_centi: None,
    };
    let triple = Glass {
        kind: GlassKind::Clear,
        build: GlassBuild::Triple,
        safety: GlassSafety::Laminated,
        ug_centi: None,
    };
    let fire_glass = Glass {
        kind: GlassKind::FireResistant,
        build: GlassBuild::Single,
        safety: GlassSafety::None,
        ug_centi: None,
    };
    let inner = |name: &'static str, glazing: Option<G>, leaves: Vec<f64>| DoorPreset {
        name,
        group: "Inner doors",
        layout: DoorLayout {
            leaves,
            glazing,
            glass: satin,
            ..DoorLayout::default()
        },
        leaf: DoorMaterial::Timber,
        frame: DoorFrame::Lining,
        fire: None,
    };
    let outer = |name: &'static str, glazing: Option<G>, side: SideLights, top: bool| DoorPreset {
        name,
        group: "Entrance doors",
        layout: DoorLayout {
            leaves: vec![1.0],
            glazing,
            side,
            top,
            glass: triple,
            ..DoorLayout::default()
        },
        leaf: DoorMaterial::Plastic,
        frame: DoorFrame::Plastic,
        fire: None,
    };
    let fire = |name: &'static str,
                glazing: Option<G>,
                leaf: DoorMaterial,
                frame: DoorFrame,
                rating: &'static str| DoorPreset {
        name,
        group: "Fire doors",
        layout: DoorLayout {
            leaves: vec![0.8],
            glazing,
            glass: fire_glass,
            ..DoorLayout::default()
        },
        leaf,
        frame,
        fire: Some(rating),
    };
    let share = |mut p: DoorPreset, num: u32, den: u32| {
        p.layout.share = (num, den);
        p
    };
    vec![
        inner("Inner, solid", None, vec![0.8]),
        share(inner("Inner, one pane 1/3", Some(G::Pane), vec![0.8]), 1, 3),
        inner("Inner, one pane 2/3", Some(G::Pane), vec![0.8]),
        share(inner("Inner, one pane 3/4", Some(G::Pane), vec![0.8]), 3, 4),
        inner("Inner, glazed whole", Some(G::Full), vec![0.8]),
        inner(
            "Inner, three panes one above the other",
            Some(G::Stacked),
            vec![0.8],
        ),
        inner("Inner, vertical strip", Some(G::Strips), vec![0.8]),
        inner("Inner, double leaf, solid", None, DOUBLE_LEAVES[0].to_vec()),
        inner(
            "Inner, double leaf, one pane 2/3",
            Some(G::Pane),
            DOUBLE_LEAVES[0].to_vec(),
        ),
        outer("Entrance, solid", None, SideLights::None, false),
        outer(
            "Entrance, vertical strip",
            Some(G::Strips),
            SideLights::None,
            false,
        ),
        outer(
            "Entrance, side light on one side",
            None,
            SideLights::Right,
            false,
        ),
        outer(
            "Entrance, side lights on both sides",
            None,
            SideLights::Both,
            false,
        ),
        outer("Entrance, top light", None, SideLights::None, true),
        outer(
            "Entrance, side light and top light",
            Some(G::Strips),
            SideLights::Right,
            true,
        ),
        DoorPreset {
            layout: DoorLayout {
                leaves: DOUBLE_LEAVES[1].to_vec(),
                ..outer("", None, SideLights::None, false).layout
            },
            ..outer("Entrance, double leaf", None, SideLights::None, false)
        },
        fire(
            "Fire door, timber, solid",
            None,
            DoorMaterial::Timber,
            DoorFrame::Steel,
            "EI 30/D3",
        ),
        fire(
            "Fire door, timber, fire-resistant glass",
            Some(G::Pane),
            DoorMaterial::Timber,
            DoorFrame::Steel,
            "EW 30/D3",
        ),
        fire(
            "Fire door, steel, solid",
            None,
            DoorMaterial::Steel,
            DoorFrame::Steel,
            "EI 30/D1",
        ),
        fire(
            "Fire door, steel, fire-resistant glass",
            Some(G::Pane),
            DoorMaterial::Steel,
            DoorFrame::Steel,
            "EI 30/D1",
        ),
    ]
}

/// An outer window sill of sheet metal, as the list of sheet-metal work
/// counts it: every window standing above the floor has one, as long as
/// the window is wide and as deep as from the frame's outer face to the
/// wall's outer face with 40 mm of drip; sills alike share a number,
/// counted in the model's order (`K/1`, `K/2`...).
#[derive(Clone, Debug, PartialEq)]
pub struct OuterSill {
    pub number: usize,
    /// Along the window and across the wall, m.
    pub length: f64,
    pub depth: f64,
    pub windows: Vec<crate::ElementId>,
}

/// The letter the sheet-metal items are marked with (klampiarske
/// výrobky).
pub const SILL_LETTER: &str = "K";
/// How far a sill reaches over the wall's face, m.
const SILL_DRIP: f64 = 0.04;

/// The outer sills of the model's windows.
pub fn outer_sills(model: &crate::Model) -> Vec<OuterSill> {
    sills(model, true)
}

/// The inner sills (window boards) of the model's windows: as deep as from
/// the frame's inner face to the wall's inner face with 20 mm over it, to
/// whole centimetres up, and 20 mm into each jamb longer than the window
/// is wide; alike ones share a number.
pub fn inner_sills(model: &crate::Model) -> Vec<OuterSill> {
    sills(model, false)
}

/// How far an inner sill reaches over the wall's face, and into each jamb, m.
const INNER_SILL_OVER: f64 = 0.02;

fn sills(model: &crate::Model, outer: bool) -> Vec<OuterSill> {
    let mut out: Vec<OuterSill> = vec![];
    for e in model.iter() {
        let crate::ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let off = if outer {
            o.no_outer_sill
        } else {
            o.no_inner_sill
        };
        if o.kind != OpeningKind::Window || o.sill < 0.1 || off {
            continue;
        }
        let Some(crate::ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.curtain.is_some() {
            continue;
        }
        let asm = model
            .get(o.host)
            .and_then(|h| crate::assembly_of(model, h))
            .map(|x| x.1);
        let frame = o.frame.fitted(o.width, o.height, w.thickness);
        let (a0, a1) = o.frame_span(w, asm, frame.depth);
        // the exterior is the wall's right unless it is flipped
        let t = w.thickness / 2.0;
        let (outside, inside) = if w.flip {
            (t - a1, a0 + t)
        } else {
            (a0 + t, t - a1)
        };
        let mm = |x: f64| (x * 1000.0).round() / 1000.0;
        let (reveal, over, ears) = if outer {
            (outside, SILL_DRIP, 0.0)
        } else {
            (inside, INNER_SILL_OVER, 2.0 * INNER_SILL_OVER)
        };
        // to whole centimetres, up
        let depth = ((reveal.max(0.0) + over) * 100.0 - 1e-6).ceil() / 100.0;
        let length = mm(o.width + ears);
        match out
            .iter_mut()
            .find(|s| (s.length - length).abs() < 5e-4 && (s.depth - depth).abs() < 5e-4)
        {
            Some(s) => s.windows.push(e.id),
            None => out.push(OuterSill {
                number: out.len() + 1,
                length,
                depth,
                windows: vec![e.id],
            }),
        }
    }
    out
}

/// Do the wall's finish layers turn into this opening's reveal up to its
/// frame? A window's do, and a door's set in a frame; a door with a
/// lining round the reveal covers it instead.
pub fn wraps_reveal(o: &Opening) -> bool {
    match o.kind {
        OpeningKind::Window => true,
        OpeningKind::Door => o
            .door
            .as_ref()
            .is_some_and(|d| d.frame != DoorFrame::Lining),
        _ => false,
    }
}

/// Insulation turned into reveals, for the bill: strips of one material,
/// `thickness` thick and `width` wide (down the reveal to the frame), `length` metres of them in all round `openings` openings.
#[derive(Clone, Debug, PartialEq)]
pub struct RevealStrip {
    pub material: Option<crate::ElementId>,
    pub thickness: f64,
    pub width: f64,
    pub length: f64,
    pub openings: usize,
}

impl RevealStrip {
    pub fn area(&self) -> f64 {
        self.length * self.width
    }
}

/// The insulation strips in the reveals of the model's windows (`doors`
/// off) or doors: both jambs and the head, and a window's sill.
pub fn reveal_strips(model: &crate::Model, doors: bool) -> Vec<RevealStrip> {
    let mut out: Vec<RevealStrip> = vec![];
    for e in model.iter() {
        let crate::ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if !wraps_reveal(o) || (o.kind == OpeningKind::Door) != doors {
            continue;
        }
        let Some(host) = model.get(o.host) else {
            continue;
        };
        let (crate::ElementKind::Wall(w), Some((_, asm))) =
            (&host.kind, crate::assembly_of(model, host))
        else {
            continue;
        };
        let frame = o.frame.fitted(o.width, o.height, w.thickness);
        let span = o.frame_span(w, Some(asm), frame.depth);
        let lap = o.reveal.unwrap_or(crate::assembly::REVEAL_INSULATION);
        let bands = crate::assembly::wall_bands(asm, w);
        // all round it, a door's and a sunk window's bottom left out
        let bottom = if o.kind == OpeningKind::Window && o.sill > 1e-6 {
            0.0
        } else {
            o.width
        };
        let round = o.perimeter() - bottom;
        for l in crate::assembly::reveal_wraps(asm, w, span, lap) {
            let Some(band) = bands.get(l.index) else {
                continue;
            };
            // down the reveal from the wall's face side of it to the frame
            let width = l.frame.max(l.d_in) - l.d;
            if band.function != crate::assembly::LayerFunction::Insulation || width < 1e-6 {
                continue;
            }
            let same = |s: &RevealStrip| {
                s.material == band.material
                    && (s.thickness - l.width).abs() < 5e-4
                    && (s.width - width).abs() < 5e-4
            };
            match out.iter_mut().find(|s| same(s)) {
                Some(s) => {
                    s.length += round;
                    s.openings += 1;
                }
                None => out.push(RevealStrip {
                    material: band.material,
                    thickness: l.width,
                    width,
                    length: round,
                    openings: 1,
                }),
            }
        }
    }
    out
}

/// A door's clear passage, width and height: what its frame leaves.
pub fn clear_passage(o: &Opening) -> Option<(f64, f64)> {
    if o.kind != OpeningKind::Door {
        return None;
    }
    // a garage door is known by its opening
    if o.is_garage() {
        return Some((o.width, o.height));
    }
    // a sliding door is known by its clear passage
    if let (Some(d), true) = (&o.door, o.sliding().is_some()) {
        return Some((d.nom_width, d.nom_height));
    }
    // a divided door: only the leaves that open, side by side with the
    // stile they meet at; a fixed part is no passage
    if let Some(node) = &o.division {
        let (fields, _) = node.layout_of(true, o.width, o.height, frame_width(o));
        let leaves: Vec<&Field> = fields.iter().filter(|f| f.sash.op.is_door()).collect();
        if !leaves.is_empty() {
            let x0 = leaves.iter().map(|f| f.x0).fold(f64::MAX, f64::min);
            let x1 = leaves.iter().map(|f| f.x1).fold(f64::MIN, f64::max);
            let h = leaves.iter().map(|f| f.y1 - f.y0).fold(0.0, f64::max);
            return Some((mm(x1 - x0), mm(h)));
        }
    }
    let d = match &o.door {
        Some(d) => d.clone(),
        None => DoorSpec::fitting(DoorFrame::Lining, o.width, o.height),
    };
    Some((d.nom_width, d.nom_height))
}

/// How wide the frame of a window or door is at its jambs: a door's
/// own frame where it is given as joinery.
pub fn frame_width(o: &Opening) -> f64 {
    match (&o.door, o.kind) {
        (Some(d), OpeningKind::Door) => d.members(o.width, o.height).0,
        _ => o.frame.fitted(o.width, o.height, 1.0).width,
    }
}

/// The outer sill of window `id`, if it has one.
pub fn outer_sill_of(model: &crate::Model, id: crate::ElementId) -> Option<OuterSill> {
    outer_sills(model)
        .into_iter()
        .find(|s| s.windows.contains(&id))
}

/// What a window or door does for heat, light and sound, as its maker's
/// data sheet gives it; each value can be left out or typed over.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Performance {
    /// The product it is (a maker's system and glazing), or as written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub product: String,
    /// Heat transfer coefficient of the whole window or door, Uw, W/(m²K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uw: Option<f64>,
    /// Solar factor of the glazing, g, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g: Option<f64>,
    /// Light transmittance of the glazing, τv, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tv: Option<f64>,
    /// Weighted sound reduction index, Rw, dB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rw: Option<f64>,
}

impl Performance {
    pub fn validate(&self) -> Result<(), String> {
        let check = |v: Option<f64>, lo: f64, hi: f64, what: &str| match v {
            Some(x) if !(lo..=hi).contains(&x) => Err(format!("{what} {x} is out of {lo}..{hi}")),
            _ => Ok(()),
        };
        check(self.uw, 0.05, 10.0, "Uw")?;
        check(self.g, 0.0, 1.0, "g")?;
        check(self.tv, 0.0, 1.0, "τv")?;
        check(self.rw, 0.0, 80.0, "Rw")
    }
}

/// A maker's window or door with its data sheet's values
/// (`data/sk-joinery-performance.json`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Preset {
    pub name: String,
    /// For doors (balcony, sliding); else for windows.
    pub door: bool,
    pub uw: Option<f64>,
    pub g: Option<f64>,
    pub tv: Option<f64>,
    pub rw: Option<f64>,
    /// Where each value comes from.
    pub source: String,
}

impl Preset {
    pub fn performance(&self) -> Performance {
        Performance {
            product: self.name.clone(),
            uw: self.uw,
            g: self.g,
            tv: self.tv,
            rw: self.rw,
        }
    }
}

/// The highest heat transfer coefficients the project's windows and
/// outside doors may have, W/(m²K), and where they come from.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Requirement {
    pub window: f64,
    pub door: f64,
    pub source: String,
}

#[derive(Deserialize)]
struct PerformanceFile {
    presets: Vec<Preset>,
    requirement: Requirement,
}

fn performance_file() -> &'static PerformanceFile {
    static P: std::sync::OnceLock<PerformanceFile> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        serde_json::from_str(include_str!("../data/sk-joinery-performance.json"))
            .expect("sk-joinery-performance.json")
    })
}

/// The makers' windows and doors the app knows.
pub fn presets() -> &'static [Preset] {
    &performance_file().presets
}

/// What Uw a window (`door` false) or an outside door may have at most.
pub fn requirement() -> &'static Requirement {
    &performance_file().requirement
}

/// Where `p` asks more of the requirement than it meets: the limit its
/// Uw is over.
pub fn over_requirement(p: &Performance, door: bool) -> Option<f64> {
    let r = requirement();
    let limit = if door { r.door } else { r.window };
    p.uw.filter(|u| *u > limit + 1e-9).map(|_| limit)
}

/// The maker's values of the product named `name` in [`presets`].
pub fn preset(name: &str) -> Option<Performance> {
    presets()
        .iter()
        .find(|p| p.name == name)
        .map(Preset::performance)
}

/// What a new window gets: the first window of [`presets`].
pub fn default_window_performance() -> Option<Performance> {
    presets().iter().find(|p| !p.door).map(Preset::performance)
}

/// For a project from before windows and doors had their makers' values:
/// each window, and each door in an outer wall (`outer`, by wall), that
/// has none gets the first window's or entrance door's of [`presets`];
/// so do their types (a door type when a door of it is in an outer wall),
/// so a typed one keeps matching its type. One given as none on purpose
/// (an empty [`Performance`]) is left so. Returns (before, after) pairs.
pub fn fill_missing_performance(
    model: &crate::Model,
    outer: &std::collections::HashSet<crate::ElementId>,
) -> Vec<(crate::Element, crate::Element)> {
    use crate::{ElementKind, TypeParams};
    let window = default_window_performance();
    let entrance = presets()
        .iter()
        .find(|p| p.door && p.name.contains("vchodové"))
        .map(Preset::performance);
    // what each opening should get, if anything
    let wanted = |o: &Opening| match o.kind {
        OpeningKind::Window => window.clone(),
        OpeningKind::Door if outer.contains(&o.host) => entrance.clone(),
        _ => None,
    };
    let mut out = vec![];
    let mut types: std::collections::HashMap<crate::ElementId, Option<Performance>> =
        Default::default();
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let Some(p) = wanted(o) else { continue };
        if let Some(t) = &e.of_type {
            types.entry(t.id).or_insert(Some(p.clone()));
        }
        if o.performance.is_none() {
            let mut after = e.clone();
            if let ElementKind::Opening(a) = &mut after.kind {
                // a typed one takes its type's, when that has one
                let from_type = e.of_type.as_ref().and_then(|t| {
                    model.get(t.id).and_then(|te| match &te.kind {
                        ElementKind::ElementType(et) => match &et.params {
                            TypeParams::Door(x) | TypeParams::Window(x) => x.performance.clone(),
                            _ => None,
                        },
                        _ => None,
                    })
                });
                a.performance = Some(from_type.unwrap_or(p));
            }
            out.push((e.clone(), after));
        }
    }
    for (id, p) in types {
        let Some(te) = model.get(id) else { continue };
        let mut after = te.clone();
        if let ElementKind::ElementType(at) = &mut after.kind {
            if let TypeParams::Door(x) | TypeParams::Window(x) = &mut at.params {
                if x.performance.is_some() {
                    continue;
                }
                x.performance = p;
            }
        }
        if after.kind != te.kind {
            out.push((te.clone(), after));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glazing_and_glass_read_back_from_their_code() {
        for code in [
            "D-L~150.150.150.708!M1E",
            "D-P~150.150.150.708.3.1.100!C3V@0.50",
            "D-L~430.430.150.150.1.1.0.s!F1",
            "FIX!C3@0.60",
            "D-L~0.0.0.0",
        ] {
            let n = FrameNode::parse(code).unwrap();
            assert_eq!(n.code(), code, "{code}");
        }
        assert!(FrameNode::parse("D-L!X1").is_err());
    }

    #[test]
    fn stacked_panes_share_the_glazed_part_with_rails_between() {
        let g = Glazing {
            rows: 3,
            gap: 100,
            ..Glazing::INSET
        };
        let ps = g.panes(0.0, 0.8, 0.0, 1.97);
        assert_eq!(ps.len(), 3);
        // 1 670 high less two rails of 100, three panes alike
        for p in &ps {
            assert!((p[3] - p[2] - (1.67 - 0.2) / 3.0).abs() < 1e-9);
            assert!((p[1] - p[0] - 0.5).abs() < 1e-9);
        }
        assert!((ps[0][2] - ps[1][3] - 0.1).abs() < 1e-9);
        assert_eq!(g.layout(), GlazingLayout::Stacked);
    }

    #[test]
    fn makers_two_thirds_glass_glazes_two_thirds_of_the_leaf() {
        let g = Glazing::fraction(2, 3, 0.8, 1.97);
        let p = g.pane(0.0, 0.8, 0.0, 1.97).unwrap();
        // from the leaf's top down to two thirds of its height
        assert!((1.97 - p[2] - 1.97 * 2.0 / 3.0).abs() < 1e-3);
        let s = Glazing::starting(GlazingLayout::Strips, 0.8, 1.97);
        let p = s.pane(0.0, 0.8, 0.0, 1.97).unwrap();
        assert!((p[1] - p[0] - 0.14).abs() < 1e-9);
        assert_eq!(s.layout(), GlazingLayout::Strips);
    }

    #[test]
    fn a_door_with_lights_and_two_leaves_lays_out_as_typed_and_reads_back() {
        let l = DoorLayout {
            leaves: vec![0.8, 0.6],
            leaf_height: 1.97,
            side: SideLights::Both,
            side_width: 0.4,
            top: true,
            top_height: 0.5,
            glazing: Some(GlazingLayout::Pane),
            glass: Glass {
                kind: GlassKind::Clear,
                build: GlassBuild::Triple,
                safety: GlassSafety::Laminated,
                ug_centi: Some(50),
            },
            ..DoorLayout::default()
        };
        let fw = 0.08;
        let (node, w, h) = l.build(fw, (0.16, 0.08));
        assert!((w - (0.4 + 0.8 + 0.6 + 0.4 + 2.0 * fw)).abs() < 1e-9);
        assert!((h - (fw + 0.5 + fw + 1.97)).abs() < 1e-9);
        let (fields, _) = node.layout_of(true, w, h, fw);
        let doors: Vec<_> = fields.iter().filter(|f| f.sash.op.is_door()).collect();
        assert_eq!(doors.len(), 2);
        assert!((doors[0].x1 - doors[0].x0 - 0.8).abs() < 1e-9);
        assert!((doors[1].x1 - doors[1].x0 - 0.6).abs() < 1e-9);
        assert!((doors[0].y1 - doors[0].y0 - 1.97).abs() < 1e-9);
        let back = DoorLayout::read(&node, w, h, fw, (0.16, 0.08));
        assert_eq!(back.leaves, vec![0.8, 0.6]);
        assert_eq!(back.side, SideLights::Both);
        assert!(back.top && (back.top_height - 0.5).abs() < 1e-9);
        assert!((back.side_width - 0.4).abs() < 1e-9);
        assert_eq!(back.glazing, Some(GlazingLayout::Pane));
        assert_eq!(back.glass.ug(), Some(0.5));
        // every light is a solid frame at least 100 mm round its glass
        // (George 2026-12-16), never bare glass
        let lights: Vec<_> = fields.iter().filter(|f| !f.sash.op.is_door()).collect();
        assert_eq!(lights.len(), 3);
        // the top light bare glass unless framed (George: "nemusí mať")
        let top_light = lights.iter().find(|f| f.y0 > 1.97).unwrap();
        assert!(!top_light.sash.panel && top_light.sash.glazing.is_none());
        assert!(!back.top_frame);
        let l = DoorLayout {
            top_frame: true,
            ..l
        };
        let (node, w, h) = l.build(fw, (0.16, 0.08));
        let (fields, _) = node.layout_of(true, w, h, fw);
        let lights: Vec<_> = fields.iter().filter(|f| !f.sash.op.is_door()).collect();
        let back = DoorLayout::read(&node, w, h, fw, (0.16, 0.08));
        assert!(back.top_frame);
        for f in &lights {
            assert!(f.sash.panel && f.sash.has_glass());
            let g = f.sash.glazing.unwrap();
            assert_eq!((g.left, g.right, g.top, g.bottom), (100, 100, 100, 100));
            let p = g.pane(f.x0, f.x1, f.y0, f.y1).unwrap();
            assert!((p[0] - f.x0 - 0.1).abs() < 1e-9 && (f.y1 - p[3] - 0.1).abs() < 1e-9);
        }
        assert!((back.light_frame - 0.1).abs() < 1e-9);
        let wide = DoorLayout {
            light_frame: 0.15,
            ..l.clone()
        };
        let (node2, w2, h2) = wide.build(fw, (0.16, 0.08));
        assert!(
            (DoorLayout::read(&node2, w2, h2, fw, (0.16, 0.08)).light_frame - 0.15).abs() < 1e-9
        );
        // one leaf, nothing else: the leaf in its frame's allowance
        let (node, w, h) = DoorLayout::default().build(fw, (0.1, 0.05));
        assert!(matches!(node, FrameNode::Leaf(_)));
        assert!((w - 0.9).abs() < 1e-9 && (h - 2.02).abs() < 1e-9);
    }

    #[test]
    fn every_ready_door_builds_and_fire_doors_have_fire_glass_and_a_rating() {
        for p in door_presets() {
            let (node, w, h) = p.layout.build(0.05, p.frame.allowance());
            node.validate().unwrap();
            assert!(w > 0.5 && h > 1.9, "{}", p.name);
            if let Some(r) = p.fire {
                assert!(FIRE_RATINGS.contains(&r), "{r}");
                if p.layout.glazing.is_some() {
                    assert_eq!(p.layout.glass.kind, GlassKind::FireResistant);
                }
            }
        }
    }

    #[test]
    fn an_inner_glass_is_single_and_ug_only_counts_insulating() {
        let mut g = Glass {
            build: GlassBuild::Triple,
            ..Glass::default()
        };
        g.set_ug(Some(0.6));
        assert_eq!(g.ug(), Some(0.6));
        let s = g.single();
        assert_eq!(s.build, GlassBuild::Single);
        assert_eq!(s.ug(), None);
        let words = g.words(&|w| w.to_string());
        assert!(words.contains("Ug = 0,60 W/(m²K)"), "{words}");
    }

    /// A window's outer sill is counted for the sheet-metal list
    /// until it is switched off.
    #[test]
    fn a_window_without_its_outer_sill_has_none_in_the_list() {
        let mut m = crate::sample::sample_house();
        let before: usize = outer_sills(&m).iter().map(|s| s.windows.len()).sum();
        assert!(before > 0);
        let e = m
            .iter()
            .find(|e| outer_sill_of(&m, e.id).is_some())
            .cloned()
            .unwrap();
        let mut off = e.clone();
        if let crate::ElementKind::Opening(o) = &mut off.kind {
            o.no_outer_sill = true;
        }
        crate::Transaction::new("t")
            .replace(e.clone(), off)
            .apply(&mut m)
            .unwrap();
        assert!(outer_sill_of(&m, e.id).is_none());
        let after: usize = outer_sills(&m).iter().map(|s| s.windows.len()).sum();
        assert_eq!(after, before - 1);
    }

    #[test]
    fn a_leaf_of_800_needs_900_by_2020_with_a_lining() {
        assert_eq!(DoorFrame::Lining.opening_for(0.8, 1.97), (0.9, 2.02));
        assert_eq!(DoorFrame::Steel.opening_for(0.8, 1.97), (0.95, 2.05));
        let d = DoorSpec::fitting(DoorFrame::Lining, 0.9, 2.02);
        assert_eq!((d.nom_width, d.nom_height), (0.8, 1.97));
        assert_eq!(d.mark(), "800/1970");
        let (jamb, head) = d.members(0.9, 2.02);
        assert!((jamb - 0.05).abs() < 1e-9 && (head - 0.05).abs() < 1e-9);
        let fire = DoorSpec {
            fire: Some(FireDoor {
                smoke_tight: true,
                ..FireDoor::default()
            }),
            ..d
        };
        assert_eq!(fire.mark(), "800/1970 EW 30/D3-C S200");
        assert!(fire.leaf_thickness() > 0.05);
    }

    /// George 2026-12-08: a steel frame's width typed 50 mm on a 600 leaf
    /// is drawn 50 mm at each jamb and the opening becomes 700 wide; another
    /// frame takes its own allowance again.
    #[test]
    fn a_typed_frame_width_sets_the_jambs_and_the_opening() {
        let m = crate::sample::sample_house();
        let mut o = m
            .iter()
            .find_map(|e| match &e.kind {
                crate::ElementKind::Opening(o) if o.kind == OpeningKind::Door => Some(o.clone()),
                _ => None,
            })
            .unwrap();
        o.offset = 1.0;
        let d = DoorSpec {
            nom_width: 0.6,
            nom_height: 1.97,
            ..DoorSpec::fitting(DoorFrame::Steel, 0.75, 2.05)
        };
        apply_door(&mut o, d);
        assert_eq!((o.width, o.height), (0.75, 2.05));
        assert!((frame_width(&o) - 0.075).abs() < 1e-9);
        let mid = o.offset + o.width / 2.0;
        set_frame_width(&mut o, 0.05);
        assert_eq!((o.width, o.height), (0.7, 2.05));
        assert!((frame_width(&o) - 0.05).abs() < 1e-9);
        assert!((o.frame.width - 0.05).abs() < 1e-9);
        assert!((o.offset + o.width / 2.0 - mid).abs() < 1e-9);
        // a wider leaf keeps the typed frame
        let mut d = o.door.clone().unwrap();
        d.nom_width = 0.8;
        apply_door(&mut o, d);
        assert_eq!(o.width, 0.9);
        // an old file without the field reads as the frame's allowance
        let old: DoorSpec = serde_json::from_str(
            r#"{"frame":"steel","leaf":"timber","nom_width":0.6,"nom_height":1.97}"#,
        )
        .unwrap();
        assert_eq!(old.jamb, None);
        assert_eq!(old.opening(), (0.75, 2.05));
    }

    #[test]
    fn a_division_lays_out_splits_and_reads_back() {
        let mut n = FrameNode::leaf(LeafOp::TiltTurnLeft);
        n.split(&[], true, 0.5);
        *n.at_mut(&[1]).unwrap() = FrameNode::leaf(LeafOp::Fixed);
        // a fanlight over the first field
        n.split(&[0], false, 0.3);
        assert_eq!(n.code(), "v(0.5:h(0.3:OS-L,0.7:OS-L),0.5:FIX)");
        assert_eq!(FrameNode::parse(&n.code()).unwrap(), n);
        // a glazed door leaf beside a narrower panel glazed whole
        let d = FrameNode::parse("v(0.7:D-L~150.150.200.400,0.3:FIX*~0.0.0.0)").unwrap();
        assert_eq!(d.code(), "v(0.7:D-L~150.150.200.400,0.3:FIX*~0.0.0.0)");
        let FrameNode::Split { parts, .. } = &d else {
            panic!()
        };
        let FrameNode::Leaf(s) = parts[0] else {
            panic!()
        };
        assert_eq!(s.glazing.unwrap().bottom, 400);
        assert_eq!(
            s.glazing.unwrap().pane(0.0, 1.0, 0.0, 2.0),
            Some([0.15, 0.85, 0.4, 1.8])
        );
        assert!(FrameNode::parse("D-L~1.2.3").is_err());
        let (fields, bars) = n.layout(1.5, 1.5, 0.06, 0.06, true);
        assert_eq!((fields.len(), bars.len()), (3, 2));
        // the fanlight is the top one, 30 % of the height inside
        let top = &fields[0];
        assert_eq!(top.path, vec![0, 0]);
        assert!((top.y1 - 1.44).abs() < 1e-9);
        assert!((top.y1 - top.y0 - (1.38 - 0.06) * 0.3).abs() < 1e-9);
        // the fixed field on the right
        assert!((fields[2].x1 - 1.44).abs() < 1e-9);
        // splitting beside a split the same way doesn't nest
        n.split(&[1], true, 0.5);
        assert_eq!(n.code(), "v(0.5:h(0.3:OS-L,0.7:OS-L),0.25:FIX,0.25:FIX)");
        n.set_share(&[0], 0.4);
        let FrameNode::Split { sizes, .. } = &n else {
            panic!()
        };
        assert!((sizes[0] - 0.4).abs() < 1e-9 && (sizes[1] - 0.3).abs() < 1e-9);
        n.remove(&[2]);
        n.remove(&[1]);
        assert_eq!(n.code(), "h(0.3:OS-L,0.7:OS-L)");
        assert!(FrameNode::parse("v(1:XX,1:FIX)").is_err());
        assert!(FrameNode::parse("v(1:FIX)").is_err());
        assert!(n.validate().is_ok());
        // a door's frame has no bottom member
        let (f, _) = FrameNode::leaf(LeafOp::DoorLeft).layout(0.9, 2.02, 0.05, 0.05, false);
        assert_eq!(f[0].y0, 0.0);
    }

    #[test]
    fn a_turning_symbol_points_to_its_hinges_a_tilting_one_up() {
        let (f, _) = FrameNode::leaf(LeafOp::TiltTurnLeft).layout(1.0, 1.0, 0.0, 0.0, true);
        let s = sash_symbol(&f[0], 0.0);
        assert_eq!(s.len(), 4);
        // hinged on the left: both lines of the side triangle end there
        assert!(s[..2].iter().all(|l| l[2] == 0.0 && l[3] == 0.5));
        // tilting, hinged at the bottom: the point is at the top's
        // middle (George 2026-11-23)
        assert!(s[2..].iter().all(|l| l[2] == 0.5 && l[3] == 1.0));
        let (f, _) = FrameNode::leaf(LeafOp::Fixed).layout(1.0, 1.0, 0.0, 0.0, true);
        assert!(sash_symbol(&f[0], 0.0).is_empty());
    }
}
