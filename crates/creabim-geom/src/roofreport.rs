//! The protocol of the timber roof check (posúdenie krovu, George
//! 2026-12-06) as a PDF in the form of his sample (Statika-Falusi
//! 04/2019, FIN EC): the loads, the static scheme of
//! each frame with its material list and sections, the load cases and
//! combinations, the diagrams of N, V and M, the reactions and the check
//! of each member by STN EN 1995-1-1, every value with its source. What
//! the check still waits for from the norms is said where it is.

use crate::annotation::TextLook;
use crate::paper::{text_width, Anchor, Canvas, PdfWriter, Stroke};
use creabim_core::fireparams::ParamTable;
use creabim_services::frame2d::{self, Station};
use creabim_services::roofcheck::{self, Check, Frame, RoofCheck, Settings, NC, W0};
use glam::DVec2;

pub(crate) const PAGE: DVec2 = DVec2::new(210.0, 297.0);
pub(crate) const LEFT: f64 = 20.0;
pub(crate) const RIGHT: f64 = 190.0;
pub(crate) const TOP: f64 = 280.0;
pub(crate) const BOTTOM: f64 = 18.0;

pub(crate) fn num(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}").replace('.', ",");
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == ',') {
        s[1..].to_string()
    } else {
        s
    }
}

pub(crate) fn opt(v: Option<f64>, places: usize) -> String {
    v.map_or("—".into(), |v| num(v, places))
}

/// Something drawn on a page, kept until the pages are written.
enum Op {
    Text {
        at: DVec2,
        size: f64,
        text: String,
        anchor: Anchor,
        angle: f64,
        bold: bool,
    },
    Line {
        pts: Vec<DVec2>,
        width: f64,
        gray: f64,
        dash: Option<[f64; 2]>,
    },
}

/// The pages, filled from the top down.
pub(crate) struct Doc {
    pages: Vec<Vec<Op>>,
    pub(crate) y: f64,
    head: String,
    /// The face the text is set in (the drawings' own: the built-in
    /// Helvetica has no č, ľ, ť).
    setup: crate::font::TextSetup,
}

impl Doc {
    pub(crate) fn new(head: String, setup: crate::font::TextSetup) -> Self {
        let mut d = Doc {
            pages: vec![],
            y: TOP,
            head,
            setup,
        };
        d.page();
        d
    }

    pub(crate) fn page(&mut self) {
        self.pages.push(vec![]);
        self.y = TOP;
        let head = self.head.clone();
        self.put(DVec2::new(LEFT, TOP), 3.2, &head, Anchor::Start, true);
        self.line(
            vec![DVec2::new(LEFT, TOP - 3.0), DVec2::new(RIGHT, TOP - 3.0)],
            0.25,
        );
        self.y = TOP - 10.0;
    }

    fn ops(&mut self) -> &mut Vec<Op> {
        self.pages.last_mut().expect("a page")
    }

    pub(crate) fn put(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor, bold: bool) {
        self.put_angle(at, size, text, anchor, 0.0, bold);
    }

    pub(crate) fn put_angle(
        &mut self,
        at: DVec2,
        size: f64,
        text: &str,
        anchor: Anchor,
        angle: f64,
        bold: bool,
    ) {
        self.ops().push(Op::Text {
            at,
            size,
            text: text.to_string(),
            anchor,
            angle,
            bold,
        });
    }

    pub(crate) fn line(&mut self, pts: Vec<DVec2>, width: f64) {
        self.ops().push(Op::Line {
            pts,
            width,
            gray: 0.0,
            dash: None,
        });
    }

    pub(crate) fn line_with(
        &mut self,
        pts: Vec<DVec2>,
        width: f64,
        gray: f64,
        dash: Option<[f64; 2]>,
    ) {
        self.ops().push(Op::Line {
            pts,
            width,
            gray,
            dash,
        });
    }

    /// Room for `h` mm on this page, else a new one.
    pub(crate) fn need(&mut self, h: f64) {
        if self.y - h < BOTTOM + 6.0 {
            self.page();
        }
    }

    pub(crate) fn heading(&mut self, text: &str) {
        self.need(22.0);
        self.y -= 3.0;
        self.put(DVec2::new(LEFT, self.y), 4.2, text, Anchor::Start, true);
        self.y -= 7.0;
    }

    pub(crate) fn subheading(&mut self, text: &str) {
        self.need(16.0);
        self.y -= 1.5;
        self.put(DVec2::new(LEFT, self.y), 3.2, text, Anchor::Start, true);
        self.y -= 5.5;
    }

    /// Text wrapped to the page's width.
    pub(crate) fn para(&mut self, text: &str, size: f64) {
        let width = RIGHT - LEFT;
        let mut line = String::new();
        for word in text.split_whitespace() {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&next, size) > width && !line.is_empty() {
                self.need(size * 1.6);
                self.put(DVec2::new(LEFT, self.y), size, &line, Anchor::Start, false);
                self.y -= size * 1.6;
                line = word.to_string();
            } else {
                line = next;
            }
        }
        if !line.is_empty() {
            self.need(size * 1.6);
            self.put(DVec2::new(LEFT, self.y), size, &line, Anchor::Start, false);
            self.y -= size * 1.6;
        }
    }

    /// Two columns: a label and a value.
    pub(crate) fn pair(&mut self, label: &str, value: &str) {
        self.need(5.0);
        self.put(DVec2::new(LEFT, self.y), 2.6, label, Anchor::Start, false);
        self.put(
            DVec2::new(LEFT + 62.0, self.y),
            2.6,
            value,
            Anchor::Start,
            false,
        );
        self.y -= 4.2;
    }

    /// A table with a bold head row, ruled; numbers to the right.
    pub(crate) fn table(&mut self, cols: &[(&str, f64, bool)], rows: &[Vec<String>]) {
        let size = 2.5;
        let row_h = 4.6;
        let total: f64 = cols.iter().map(|c| c.1).sum();
        self.y -= 1.5;
        let draw_head = |d: &mut Doc| {
            let top = d.y + row_h * 0.65;
            d.line(
                vec![DVec2::new(LEFT, top), DVec2::new(LEFT + total, top)],
                0.25,
            );
            let mut x = LEFT;
            for (t, w, right) in cols {
                let (at, anchor) = if *right {
                    (x + w - 1.2, Anchor::End)
                } else {
                    (x + 1.2, Anchor::Start)
                };
                d.put(DVec2::new(at, d.y), size, t, anchor, true);
                x += w;
            }
            let low = d.y - row_h * 0.35;
            d.line(
                vec![DVec2::new(LEFT, low), DVec2::new(LEFT + total, low)],
                0.18,
            );
            d.y -= row_h;
        };
        self.need(row_h * 2.5);
        draw_head(self);
        for r in rows {
            if self.y - row_h < BOTTOM + 6.0 {
                self.page();
                draw_head(self);
            }
            let mut x = LEFT;
            for ((_, w, right), text) in cols.iter().zip(r) {
                let (at, anchor) = if *right {
                    (x + w - 1.2, Anchor::End)
                } else {
                    (x + 1.2, Anchor::Start)
                };
                self.put(DVec2::new(at, self.y), size, text, anchor, false);
                x += w;
            }
            self.y -= row_h;
        }
        let low = self.y + row_h * 0.65;
        self.line(
            vec![DVec2::new(LEFT, low), DVec2::new(LEFT + total, low)],
            0.25,
        );
        self.y -= 2.0;
    }

    pub(crate) fn write(self) -> Vec<u8> {
        let mut pdf = PdfWriter::with_setup(self.setup);
        let n = self.pages.len();
        for (i, ops) in self.pages.into_iter().enumerate() {
            let mut p = pdf.page(PAGE);
            for op in ops {
                match op {
                    Op::Text {
                        at,
                        size,
                        text,
                        anchor,
                        angle,
                        bold,
                    } => {
                        let look = TextLook {
                            size,
                            bold,
                            ..TextLook::default()
                        };
                        p.styled_text(at, &text, anchor, angle, &look);
                    }
                    Op::Line {
                        pts,
                        width,
                        gray,
                        dash,
                    } => p.line(&pts, Stroke { width, gray, dash }),
                }
            }
            p.text(
                DVec2::new(RIGHT, BOTTOM - 4.0),
                2.6,
                &format!("{} / {n}", i + 1),
                Anchor::End,
            );
        }
        pdf.finish()
    }
}

/// The frame's finite members as lines in a box, with what maps them.
struct Fit {
    lo: DVec2,
    k: f64,
    min: DVec2,
}

impl Fit {
    fn new(f: &frame2d::Frame, lo: DVec2, size: DVec2) -> Fit {
        let (mut min, mut max) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
        for n in &f.nodes {
            let p = DVec2::new(n.x, n.z);
            min = min.min(p);
            max = max.max(p);
        }
        let span = (max - min).max(DVec2::splat(0.5));
        let k = (size.x / span.x).min(size.y / span.y);
        let used = span * k;
        Fit {
            lo: lo + (size - used) / 2.0,
            k,
            min,
        }
    }
    fn at(&self, x: f64, z: f64) -> DVec2 {
        self.lo + (DVec2::new(x, z) - self.min) * self.k
    }
}

fn ends(f: &frame2d::Frame, i: usize) -> (DVec2, DVec2) {
    let m = &f.members[i];
    let (a, b) = (&f.nodes[m.a], &f.nodes[m.b]);
    (DVec2::new(a.x, a.z), DVec2::new(b.x, b.z))
}

fn member_len(f: &frame2d::Frame, i: usize) -> f64 {
    let (a, b) = ends(f, i);
    (b - a).length()
}

/// The static scheme: members, hinges, supports, sections.
fn scheme(d: &mut Doc, fr: &Frame, h: f64) {
    d.need(h + 4.0);
    let lo = DVec2::new(LEFT + 5.0, d.y - h);
    let fit = Fit::new(&fr.fe, lo, DVec2::new(RIGHT - LEFT - 10.0, h - 6.0));
    for (i, m) in fr.fe.members.iter().enumerate() {
        let (a, b) = ends(&fr.fe, i);
        let (pa, pb) = (fit.at(a.x, a.y), fit.at(b.x, b.y));
        d.line(vec![pa, pb], 0.35);
        let dir = (pb - pa).normalize_or_zero();
        for (end, p, s) in [(0, pa, 1.0), (1, pb, -1.0)] {
            if m.hinge[end] {
                let c = p + dir * s * 1.3;
                let pts: Vec<DVec2> = (0..=16)
                    .map(|k| c + DVec2::from_angle(k as f64 / 16.0 * std::f64::consts::TAU) * 0.9)
                    .collect();
                d.line(pts, 0.2);
            }
        }
    }
    // each drawn member's section, once, at its longest piece
    for (mi, m) in fr.members.iter().enumerate() {
        let Some(&i) = fr
            .owner
            .iter()
            .enumerate()
            .filter(|(_, o)| **o == mi)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
            .iter()
            .max_by(|a, b| member_len(&fr.fe, **a).total_cmp(&member_len(&fr.fe, **b)))
        else {
            continue;
        };
        let (a, b) = ends(&fr.fe, i);
        let (pa, pb) = (fit.at(a.x, a.y), fit.at(b.x, b.y));
        let mut dir = (pb - pa).normalize_or_zero();
        if dir.x < -1e-6 || (dir.x.abs() < 1e-6 && dir.y < 0.0) {
            dir = -dir;
        }
        let mid = (pa + pb) / 2.0 + dir.perp() * 1.8;
        d.put_angle(
            mid,
            2.0,
            &format!("{} {}", m.mark, m.sect.name),
            Anchor::Middle,
            dir.y.atan2(dir.x),
            false,
        );
    }
    for s in &fr.supports {
        let n = &fr.fe.nodes[s.node];
        let p = fit.at(n.x, n.z);
        d.line(
            vec![p, p - DVec2::new(1.8, 3.0), p + DVec2::new(1.8, -3.0), p],
            0.25,
        );
        if s.holds_x {
            d.line(
                vec![p - DVec2::new(2.6, 3.0), p + DVec2::new(2.6, -3.0)],
                0.25,
            );
            for k in 0..4 {
                let x = -2.4 + k as f64 * 1.5;
                d.line(
                    vec![p + DVec2::new(x, -3.0), p + DVec2::new(x - 1.0, -4.2)],
                    0.15,
                );
            }
        } else {
            d.line(
                vec![p - DVec2::new(2.6, 4.0), p + DVec2::new(2.6, -4.0)],
                0.25,
            );
        }
    }
    d.y -= h + 2.0;
}

/// A diagram of one internal force (0 N, 1 V, 2 M) over the frame,
/// hatched like the sample's, with the end and extreme values.
fn diagram(d: &mut Doc, fr: &Frame, sol: &frame2d::Solution, what: usize, title: &str, h: f64) {
    d.need(h + 10.0);
    let lo = DVec2::new(LEFT + 8.0, d.y - h);
    let fit = Fit::new(
        &fr.fe,
        lo + DVec2::new(0.0, 6.0),
        DVec2::new(RIGHT - LEFT - 16.0, h - 12.0),
    );
    let val = |s: &Station| match what {
        0 => s.n,
        1 => s.v,
        _ => s.m,
    };
    let peak = sol
        .stations
        .iter()
        .flatten()
        .map(|s| val(s).abs())
        .fold(0.0, f64::max);
    let scale = if peak > 1e-9 { 9.0 / peak } else { 0.0 };
    for (i, st) in sol.stations.iter().enumerate() {
        let (a, b) = ends(&fr.fe, i);
        let (pa, pb) = (fit.at(a.x, a.y), fit.at(b.x, b.y));
        d.line(vec![pa, pb], 0.3);
        let len = member_len(&fr.fe, i).max(1e-9);
        let dir = (pb - pa).normalize_or_zero();
        // M with sagging + whichever way the member was drawn (V keeps
        // its sign: s and M both turn round)
        let flip = if what == 2 && (dir.x < -1e-9 || (dir.x.abs() <= 1e-9 && dir.y < 0.0)) {
            -1.0
        } else {
            1.0
        };
        let short = (pb - pa).length() < 9.0;
        // the moment on the side in tension (sagging below), N and V up
        let side = if what == 2 { -dir.perp() } else { dir.perp() };
        let pts: Vec<(DVec2, DVec2)> = st
            .iter()
            .map(|s| {
                let p = pa + (pb - pa) * (s.s / len);
                (p, p + side * val(s) * scale)
            })
            .collect();
        let mut outline: Vec<DVec2> = vec![pa];
        outline.extend(pts.iter().map(|x| x.1));
        outline.push(pb);
        d.line(outline, 0.25);
        for (p, q) in pts.iter().step_by(2) {
            d.line_with(vec![*p, *q], 0.1, 0.35, None);
        }
        // values at the ends and at the extreme inside
        let mut marks: Vec<usize> = vec![0, st.len() - 1];
        if let Some((k, _)) = st
            .iter()
            .enumerate()
            .max_by(|a, b| val(a.1).abs().total_cmp(&val(b.1).abs()))
        {
            if k != 0 && k != st.len() - 1 {
                let (x0, xk) = (val(&st[0]).abs(), val(&st[k]).abs());
                let xn = val(&st[st.len() - 1]).abs();
                if xk > x0.max(xn) + 0.05 {
                    marks.push(k);
                }
            }
        }
        for k in marks {
            let v = val(&st[k]);
            if (v.abs() < 0.05 && k != 0) || (short && v.abs() < peak * 0.6) {
                continue;
            }
            let (_, q) = pts[k];
            let off = if v * if what == 2 { -1.0 } else { 1.0 } >= 0.0 {
                dir.perp()
            } else {
                -dir.perp()
            };
            d.put(q + off * 1.8, 1.9, &num(v * flip, 1), Anchor::Middle, false);
        }
    }
    d.put(
        DVec2::new((LEFT + RIGHT) / 2.0, lo.y + 1.0),
        2.6,
        title,
        Anchor::Middle,
        true,
    );
    d.y -= h + 3.0;
}

/// The frame's deformed shape in a combination: the frame thin and
/// grey, over it the moved axes enlarged so the largest move is 8 mm on
/// the paper, the largest move written where it is.
fn deformed(d: &mut Doc, fr: &Frame, c: &roofcheck::Combo, h: f64) {
    d.need(h + 10.0);
    let lo = DVec2::new(LEFT + 8.0, d.y - h);
    let fit = Fit::new(
        &fr.fe,
        lo + DVec2::new(0.0, 6.0),
        DVec2::new(RIGHT - LEFT - 16.0, h - 12.0),
    );
    let sol = &c.sol;
    let peak = sol
        .stations
        .iter()
        .flatten()
        .map(|s| s.ux.hypot(s.uz))
        .fold(0.0, f64::max);
    // metres of the move to metres of the frame
    let scale = if peak > 1e-12 {
        8.0 / fit.k / peak
    } else {
        0.0
    };
    let mut worst: Option<(f64, DVec2)> = None;
    for (i, st) in sol.stations.iter().enumerate() {
        let (a, b) = ends(&fr.fe, i);
        d.line_with(
            vec![fit.at(a.x, a.y), fit.at(b.x, b.y)],
            0.2,
            0.6,
            Some([1.2, 0.8]),
        );
        let len = member_len(&fr.fe, i).max(1e-9);
        let pts: Vec<DVec2> = st
            .iter()
            .map(|s| {
                let p = a + (b - a) * (s.s / len);
                let q = fit.at(p.x + s.ux * scale, p.y + s.uz * scale);
                let u = s.ux.hypot(s.uz);
                if worst.is_none_or(|w| u > w.0) {
                    worst = Some((u, q));
                }
                q
            })
            .collect();
        d.line(pts, 0.35);
    }
    if let Some((u, q)) = worst.filter(|w| w.0 > 1e-6) {
        d.put(
            q + DVec2::new(1.5, 1.5),
            1.9,
            &format!("{} mm", num(u * 1000.0, 1)),
            Anchor::Start,
            false,
        );
    }
    d.put(
        DVec2::new((LEFT + RIGHT) / 2.0, lo.y + 1.0),
        2.6,
        &format!(
            "Deformovaný tvar – {} (max {} mm, zväčšené {}×)",
            c.name,
            num(peak * 1000.0, 1),
            num(scale, 0)
        ),
        Anchor::Middle,
        true,
    );
    d.y -= h + 3.0;
}

/// The serviceability combination that moves the frame most.
fn most_moved(fr: &Frame) -> Option<&roofcheck::Combo> {
    let peak = |c: &roofcheck::Combo| {
        c.sol
            .stations
            .iter()
            .flatten()
            .map(|s| s.ux.hypot(s.uz))
            .fold(0.0, f64::max)
    };
    fr.combos
        .iter()
        .filter(|c| !c.uls)
        .max_by(|a, b| peak(a).total_cmp(&peak(b)))
}

/// The combination most members' checks come out of.
fn governing<'a>(fr: &'a Frame, checks: &[Check]) -> Option<&'a roofcheck::Combo> {
    let mut best: Option<(&roofcheck::Combo, usize)> = None;
    for c in fr.combos.iter().filter(|c| c.uls) {
        let n = checks
            .iter()
            .filter(|k| k.frame == fr.name && k.combo == c.name)
            .count();
        if best.is_none_or(|b| n > b.1) {
            best = Some((c, n));
        }
    }
    best.map(|b| b.0)
}

fn material(d: &mut Doc, fr: &Frame, rho: Option<f64>) {
    // by role and section, as the sample groups them
    let mut rows: Vec<(String, String, String, f64, f64, f64)> = vec![];
    for (mi, m) in fr.members.iter().enumerate() {
        let len: f64 = fr
            .owner
            .iter()
            .enumerate()
            .filter(|(_, o)| **o == mi)
            .map(|(i, _)| member_len(&fr.fe, i))
            .sum();
        let name = format!("{} {}", roofcheck::role_name(m.role), m.sect.name);
        let perimeter = m.sect.pieces as f64 * 2.0 * (m.sect.b + m.sect.h);
        match rows.iter_mut().find(|r| r.0 == name && r.1 == m.grade) {
            Some(r) => r.4 += len,
            None => rows.push((
                name,
                m.grade.clone(),
                m.mark.clone(),
                m.sect.area,
                len,
                perimeter,
            )),
        }
        if let Some(r) = rows
            .iter_mut()
            .find(|r| r.0 == format!("{} {}", roofcheck::role_name(m.role), m.sect.name))
        {
            r.5 = perimeter;
        }
    }
    let mut total_kg = 0.0;
    let mut total_paint = 0.0;
    let mut out = vec![];
    for (i, (name, grade, mark, area, len, perimeter)) in rows.iter().enumerate() {
        let kgm = rho.map(|r| r * area);
        if let Some(k) = kgm {
            total_kg += k * len;
        }
        total_paint += perimeter * len;
        out.push(vec![
            (i + 1).to_string(),
            mark.clone(),
            name.clone(),
            grade.clone(),
            opt(kgm, 2),
            num(*len, 2),
            opt(kgm.map(|k| k * len), 2),
        ]);
    }
    d.subheading("Výpis materiálu");
    d.table(
        &[
            ("č.", 8.0, false),
            ("Ozn.", 14.0, false),
            ("Prvok", 58.0, false),
            ("Trieda", 16.0, false),
            ("kg/m", 22.0, true),
            ("dĺžka m", 22.0, true),
            ("hmotnosť kg", 30.0, true),
        ],
        &out,
    );
    d.pair(
        "Celková hmotnosť väzby:",
        &if rho.is_some() {
            format!("{} kg", num(total_kg, 2))
        } else {
            "— (hustota dreva nie je v tabuľkách)".into()
        },
    );
    d.pair("Náterová plocha:", &format!("{} m²", num(total_paint, 2)));
}

fn sections(d: &mut Doc, fr: &Frame) {
    let mut seen: Vec<String> = vec![];
    let mut rows = vec![];
    for m in &fr.members {
        if seen.contains(&m.sect.name) {
            continue;
        }
        seen.push(m.sect.name.clone());
        let s = &m.sect;
        rows.push(vec![
            s.name.clone(),
            num(s.area * 1e6, 0),
            num(s.iy * 1e12 / 1e6, 2),
            num(s.iz * 1e12 / 1e6, 2),
            num(s.wy * 1e9 / 1e3, 1),
            num(s.wz * 1e9 / 1e3, 1),
            num(s.i_y() * 1e3, 2),
            num(s.i_z() * 1e3, 2),
        ]);
    }
    d.subheading("Prierezy");
    d.table(
        &[
            ("Prierez", 26.0, false),
            ("A mm²", 18.0, true),
            ("Iy ·10⁶ mm⁴", 22.0, true),
            ("Iz ·10⁶ mm⁴", 22.0, true),
            ("Wy ·10³ mm³", 22.0, true),
            ("Wz ·10³ mm³", 22.0, true),
            ("iy mm", 19.0, true),
            ("iz mm", 19.0, true),
        ],
        &rows,
    );
}

fn loads(d: &mut Doc, t: &roofcheck::LoadTable) {
    if t.rows.is_empty() {
        return;
    }
    d.subheading(&t.title);
    let mut rows = vec![];
    let mut sum_d = Some(0.0);
    for r in &t.rows {
        let gd = r.gamma.map(|g| g * r.gk);
        sum_d = match (sum_d, gd) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        };
        rows.push(vec![
            r.name.clone(),
            r.thick.map_or(String::new(), |v| num(v * 1000.0, 0)),
            r.unit.map_or(String::new(), |v| num(v, 2)),
            num(r.gk, 3),
            opt(r.gamma, 2),
            opt(gd, 3),
        ]);
    }
    rows.push(vec![
        "Spolu".into(),
        String::new(),
        String::new(),
        num(t.g, 3),
        String::new(),
        opt(sum_d, 3),
    ]);
    d.table(
        &[
            ("Vrstva", 70.0, false),
            ("hr. mm", 16.0, true),
            ("γ kN/m³", 18.0, true),
            ("gk kN/m²", 22.0, true),
            ("γG", 14.0, true),
            ("gd kN/m²", 22.0, true),
        ],
        &rows,
    );
}

fn check_block(d: &mut Doc, c: &Check) {
    let what = match c.role.as_str() {
        "krokva" => "krokvy",
        "kleštiny" => "kleštín",
        "stĺpik" => "stĺpika",
        "vzpera" => "vzpery",
        "pásik" => "pásika",
        "stredová väznica" => "stredovej väznice",
        "vrcholová väznica" => "vrcholovej väznice",
        "väzný trám" => "väzného trámu",
        _ => "prvku",
    };
    d.need(60.0);
    d.subheading(&format!(
        "Posúdenie {what} {} {} podľa STN EN 1995-1-1 – {}",
        c.mark, c.sect, c.frame
    ));
    d.pair("Trieda dreva:", &c.grade);
    d.pair("Systémová dĺžka prúta:", &format!("{} m", num(c.length, 3)));
    d.pair(
        "Rozhodujúci rez / kombinácia:",
        &format!("{} m od začiatku; {}", num(c.at, 3), c.combo),
    );
    d.pair(
        "kmod / γM:",
        &format!("{} / {}", opt(c.kmod, 2), opt(c.gamma_m, 2)),
    );
    let ten = c.n >= 0.0;
    d.table(
        &[
            ("", 42.0, false),
            (if ten { "N (ťah)" } else { "N (tlak)" }, 30.0, true),
            ("Vz", 30.0, true),
            ("My", 30.0, true),
        ],
        &[
            vec![
                "Návrhová sila".into(),
                format!("{} kN", num(c.n, 1)),
                format!("{} kN", num(c.v, 1)),
                format!("{} kNm", num(c.m, 2)),
            ],
            vec![
                "Návrhové napätie".into(),
                format!("{} MPa", num(c.sigma_n, 2)),
                format!("{} MPa", num(c.tau, 2)),
                format!("{} MPa", num(c.sigma_m, 2)),
            ],
            vec![
                "Návrhová pevnosť".into(),
                c.f_n.map_or("—".into(), |v| format!("{} MPa", num(v, 2))),
                c.f_v.map_or("—".into(), |v| format!("{} MPa", num(v, 2))),
                c.f_m.map_or("—".into(), |v| format!("{} MPa", num(v, 2))),
            ],
        ],
    );
    let rows: Vec<Vec<String>> = c
        .lines
        .iter()
        .map(|l| {
            vec![
                l.0.clone(),
                l.1.map_or("čaká".into(), |v| num(v, 2)),
                l.2.clone(),
                l.3.clone(),
            ]
        })
        .collect();
    d.table(
        &[
            ("Posudok", 62.0, false),
            ("jedn. posudok", 22.0, true),
            ("čl. / vzorec", 26.0, false),
            ("poznámka", 60.0, false),
        ],
        &rows,
    );
    match c.util {
        Some(u) => {
            d.need(6.0);
            let verdict = if u <= 1.0 + 1e-9 {
                "prierez vyhovuje"
            } else {
                "prierez NEVYHOVUJE"
            };
            d.put(
                DVec2::new(LEFT, d.y),
                2.9,
                &format!(
                    "Maximálny jednotkový posudok = {}  –  {verdict}.",
                    num(u, 2)
                ),
                Anchor::Start,
                true,
            );
            d.y -= 5.0;
        }
        None => d.para("Posudok čaká na hodnoty z noriem (pozri nižšie).", 2.7),
    }
    // the sources stand in chapter 1
    for w in &c.waits {
        let short = w.split(" (").next().unwrap_or(w);
        d.para(&format!("Čaká na: {short}"), 2.5);
    }
    d.y -= 2.0;
}

/// The protocol. `project` heads every page; `tables` give the timber's
/// density for the material list. Set in the drawings' face.
pub fn pdf(rc: &RoofCheck, s: &Settings, tables: &[ParamTable], project: &str) -> Vec<u8> {
    pdf_with(rc, s, tables, project, crate::font::setup())
}

/// [`pdf`] in a face of choice.
pub fn pdf_with(
    rc: &RoofCheck,
    s: &Settings,
    tables: &[ParamTable],
    project: &str,
    setup: crate::font::TextSetup,
) -> Vec<u8> {
    let head = if project.trim().is_empty() {
        "Statický výpočet – posúdenie krovu".to_string()
    } else {
        format!("Statický výpočet – posúdenie krovu  ·  {}", project.trim())
    };
    let mut d = Doc::new(head, setup);
    d.heading("1. Podklady a predpoklady");
    d.para(
        "Krov je posúdený ako rovinné rámy (väzby) metódou deformačnou: osi prútov z modelu, \
         spoje kleštín, stĺpikov a vzpier kĺbové, krokvy spojité cez podpery a kleštiny, vo \
         vrchole kĺb. Prvky sú posúdené podľa STN EN 1995-1-1 v tvare programu FIN EC.",
        2.7,
    );
    for n in &rc.notes {
        d.para(&format!("• {n}"), 2.6);
    }
    d.subheading("Zdroje hodnôt");
    for src in &rc.sources {
        d.para(&format!("• {src}"), 2.5);
    }
    d.subheading("Nastavenie posúdenia");
    d.pair(
        "Podpera na pomúrnici:",
        if s.slide {
            "jedna posuvná, druhá pevná"
        } else {
            "obe pevné"
        },
    );
    d.pair(
        "Vrcholová väznica:",
        if s.ridge_support {
            "podpiera krokvy"
        } else {
            "len stužujúca (nie podpera)"
        },
    );
    d.pair(
        "Vzperná dĺžka krokvy v rovine:",
        if s.rafter_whole {
            "celá krokva (ako vzor)"
        } else {
            "medzi uzlami väzby"
        },
    );

    d.heading("2. Zaťaženie");
    loads(&mut d, &rc.roof);
    if let Some(sv) = rc.roof.s {
        d.pair(
            "Sneh na streche s:",
            &format!("{} kN/m² pôdorysu", num(sv, 3)),
        );
    }
    if let Some(h) = rc.roof.h {
        d.pair(
            "Úžitkové zaťaženie strechy kat. H qk:",
            &format!("{} kN/m² pôdorysu", num(h, 3)),
        );
    }
    if let Some(q) = rc.roof.h_point {
        d.pair(
            "Bodové zaťaženie strechy kat. H Qk:",
            &format!("{} kN, samostatne (nie s qk, snehom ani vetrom)", num(q, 2)),
        );
    }
    if !rc.roof.s_note.is_empty() {
        d.para(&rc.roof.s_note, 2.5);
    }
    loads(&mut d, &rc.ceiling);

    for (chapter, fr) in (3..).zip(rc.frames.iter().filter(|f| f.alike > 0 || f.cross)) {
        d.page();
        let title = if fr.alike > 1 {
            let alike = if fr.alike <= 4 {
                format!("{} rovnaké väzby", fr.alike)
            } else {
                format!("{} rovnakých väzieb", fr.alike)
            };
            format!("{chapter}. Výpočet – {} (zastupuje {alike})", fr.name)
        } else {
            format!("{chapter}. Výpočet – {}", fr.name)
        };
        d.heading(&title);
        if fr.cross {
            d.pair(
                "Zaťažovacia šírka:",
                &format!("{} m; sklon {}°", num(fr.width, 3), num(fr.pitch, 1)),
            );
        } else {
            d.para(
                "Väznica so stĺpikmi a pásikmi v jej rovine, zaťažená reakciami krokiev z väzieb \
                 (charakteristické hodnoty po zaťažovacích stavoch) a vlastnou tiažou.",
                2.6,
            );
        }
        d.subheading("Statická schéma");
        scheme(&mut d, fr, 62.0);
        material(&mut d, fr, roofcheck::density(tables));
        sections(&mut d, fr);
        d.subheading("Zaťažovacie stavy");
        for i in 0..NC {
            let loaded = fr
                .cases
                .get(i)
                .is_some_and(|c| !c.lines.is_empty() || !c.nodes.is_empty());
            // a wind case alike another is not combined: not listed
            let used = i < W0 || fr.combos.iter().any(|c| c.factors[i] != 0.0);
            if loaded && used {
                d.pair(
                    &format!("ZS {}", roofcheck::case_mark(i)),
                    &roofcheck::case_name(fr, i),
                );
            }
        }
        d.subheading("Kombinácie");
        d.para(
            "G1 vlastná tiaž, G2 stále, S sneh, Sľ sneh vľavo odľahčený, Sp sneh vpravo odľahčený, \
             H úžitkové zaťaženie strechy kategórie H (nikdy so snehom ani vetrom), Qk bodové zaťaženie strechy kategórie H \
             (samostatne, v zátvorke prút a miesto; uvedené len miesta, ktoré sú pre niektorý prút najhoršie), W1… vietor (smer a oblasti v zozname zaťažovacích stavov).",
            2.4,
        );
        let rows: Vec<Vec<String>> = fr
            .combos
            .iter()
            .enumerate()
            .map(|(i, c)| {
                vec![
                    (i + 1).to_string(),
                    if c.uls {
                        "únosnosť"
                    } else {
                        "použiteľnosť"
                    }
                    .into(),
                    c.name.clone(),
                    if c.uls {
                        format!("{} ({})", opt(c.kmod, 2), c.kmod_class)
                    } else {
                        String::new()
                    },
                ]
            })
            .collect();
        d.table(
            &[
                ("č.", 8.0, false),
                ("Medzný stav", 26.0, false),
                ("Kombinácia", 96.0, false),
                ("kmod", 40.0, false),
            ],
            &rows,
        );
        for n in &fr.notes {
            d.para(n, 2.5);
        }
        if let Some(g) = governing(fr, &rc.checks) {
            d.page();
            d.subheading(&format!("Vnútorné sily – kombinácia {}", g.name));
            diagram(&mut d, fr, &g.sol, 0, "N [kN]", 70.0);
            diagram(&mut d, fr, &g.sol, 1, "Vz [kN]", 70.0);
            diagram(&mut d, fr, &g.sol, 2, "My [kNm]", 70.0);
        }
        if let Some(c) = most_moved(fr) {
            d.need(90.0);
            d.subheading("Deformovaný tvar – charakteristická kombinácia (použiteľnosť)");
            deformed(&mut d, fr, c, 70.0);
        }
        d.subheading("Reakcie");
        let mut rows = vec![];
        for r in rc.reactions.iter().filter(|r| r.frame == fr.name) {
            let mut row = vec![r.what.clone()];
            row.extend(r.rz.iter().take(3).map(|v| num(*v, 2)));
            row.push(num(r.rz[roofcheck::H], 2));
            row.push(opt(r.rz_d, 2));
            row.push(opt(r.rz_min, 2));
            row.push(opt(r.rz_a, 2));
            row.push(opt(r.rx_d, 2));
            row.push(opt(r.per_m, 2));
            rows.push(row);
        }
        d.table(
            &[
                ("Podpera", 44.0, false),
                ("Rz G1", 12.0, true),
                ("Rz G2", 12.0, true),
                ("Rz S", 12.0, true),
                ("Rz H", 12.0, true),
                ("Rz,d kN", 16.0, true),
                ("Rz,d min", 16.0, true),
                ("Rz,A kN", 16.0, true),
                ("Rx,d kN", 16.0, true),
                ("Rz,d kN/m", 20.0, true),
            ],
            &rows,
        );
        d.para(
            "Rz charakteristické po zaťažovacích stavoch (G1 vlastná tiaž, G2 stále, S sneh, H úžitkové \
             zaťaženie strechy), \
             Rz,d a Rx,d najnepriaznivejšie z kombinácií únosnosti, Rz,d min najmenšia, Rz,A najväčšia \
             z mimoriadnych kombinácií (mimoriadny sneh), kladné \
             nahor; záporná = podpera sa dvíha, kotviť.",
            2.4,
        );
        d.heading(&format!("Posúdenie prvkov – {}", fr.name));
        // a member alike another (the other rafter of the pair) once
        let mut shown: Vec<&Check> = vec![];
        for c in rc.checks.iter().filter(|c| c.frame == fr.name) {
            let twin = shown.iter().any(|o| {
                o.mark == c.mark
                    && o.sect == c.sect
                    && match (o.util, c.util) {
                        (Some(a), Some(b)) => (a - b).abs() < 1e-6,
                        (None, None) => true,
                        _ => false,
                    }
            });
            if !twin {
                check_block(&mut d, c);
                shown.push(c);
            }
        }
    }
    if !rc.left_out.is_empty() {
        d.heading("Prvky mimo väzieb");
        for l in &rc.left_out {
            d.para(&format!("• {l}"), 2.6);
        }
    }
    if !rc.waits.is_empty() {
        d.heading("Čaká na hodnoty z noriem");
        for w in &rc.waits {
            d.para(&format!("• {w}"), 2.6);
        }
    }
    d.write()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_roof_writes_a_protocol() {
        let m = roofcheck::sample_roof(3, 0.9);
        let s = Settings {
            roof_g: Some(0.70),
            snow: Some(1.05),
            ceiling: 0.40,
            ..Default::default()
        };
        // the private norm values when a path is given, else none
        let tables = std::env::var("CREABIM_ROOF_TSV")
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| creabim_core::fireparams::parse(&t))
            .unwrap_or_default();
        let rc = roofcheck::check(&m, &Default::default(), &s, &tables);
        let face = crate::font::DrawingFont::parse(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
        let setup = crate::font::TextSetup {
            font: face.map(std::sync::Arc::new),
            stretch: 1.0,
        };
        let bytes = pdf_with(&rc, &s, &tables, "Vzor", setup);
        assert!(bytes.starts_with(b"%PDF"));
        if let Ok(path) = std::env::var("CREABIM_ROOF_PDF") {
            std::fs::write(path, &bytes).unwrap();
        }
    }
}
