//! Valves and accessories on pipes: in plan a single-line symbol
//! (STN EN ISO 6412-2: a valve is two triangles point to point), in 3D a
//! body on the pipe. Ported from PilonDesigner's `valveSymbol`.

use crate::mesh::TriMesh;
use crate::plan::{Pen, PlanItem};
use creabim_core::mep::{Pipe, Valve};
use creabim_core::{Element, ElementKind, Model};
use glam::{DVec2, DVec3};

/// A symbol's strokes, solid parts, circles and letters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Symbol {
    pub segs: Vec<[DVec2; 2]>,
    pub fills: Vec<Vec<DVec2>>,
    pub circles: Vec<(DVec2, f64)>,
    pub text: Option<&'static str>,
}

/// The symbol of the kind `kind` at `c` on a pipe running along `u` (a
/// unit vector), half as long as `h`, metres.
pub fn symbol(kind: &str, c: DVec2, u: DVec2, h: f64) -> Symbol {
    let n = u.perp();
    let w = h * 0.7;
    let p = |s: f64, t: f64| c + u * s + n * t;
    let mut out = Symbol::default();
    let bow = |o: &mut Symbol| {
        o.segs.extend([
            [p(-h, w), p(-h, -w)],
            [p(-h, -w), p(h, w)],
            [p(h, w), p(h, -w)],
            [p(h, -w), p(-h, w)],
        ])
    };
    let boxed = |o: &mut Symbol, k: f64| {
        let (a, b) = (h * k, w * k);
        o.segs.extend([
            [p(-a, b), p(a, b)],
            [p(a, b), p(a, -b)],
            [p(a, -b), p(-a, -b)],
            [p(-a, -b), p(-a, b)],
        ])
    };
    let cross =
        |o: &mut Symbol, k: f64| o.segs.extend([[p(-k, -k), p(k, k)], [p(-k, k), p(k, -k)]]);
    let diamond = |o: &mut Symbol| {
        o.segs.extend([
            [p(-h, 0.0), p(0.0, w)],
            [p(0.0, w), p(h, 0.0)],
            [p(h, 0.0), p(0.0, -w)],
            [p(0.0, -w), p(-h, 0.0)],
        ])
    };
    match kind {
        "uzaver" => bow(&mut out),
        // solid on the side the water comes from
        "spatna" => {
            bow(&mut out);
            out.fills.push(vec![p(-h, w), p(-h, -w), p(0.0, 0.0)]);
        }
        // a shut-off with a check valve and a drain (KFR, the meter's
        // outlet valve of TP BVS 07/2025 Príloha č. 1): the check valve
        // and the drain's stem with its bar ("s vypouštěním" of the
        // office's sheet znaceni_armatur.pdf)
        "kfr" => {
            bow(&mut out);
            out.fills.push(vec![p(-h, w), p(-h, -w), p(0.0, 0.0)]);
            out.segs.extend([
                [p(0.0, 0.0), p(0.0, -w * 1.5)],
                [p(-h * 0.4, -w * 1.1), p(h * 0.4, -w * 1.1)],
            ]);
        }
        "filter" => {
            diamond(&mut out);
            out.segs.push([p(-h * 0.5, -w * 0.5), p(h * 0.5, w * 0.5)]);
        }
        "redukcny" => {
            bow(&mut out);
            out.segs.extend([
                [p(0.0, 0.0), p(0.0, w * 1.6)],
                [p(-h * 0.5, w * 1.6), p(h * 0.5, w * 1.6)],
                [p(-h * 0.5, w * 1.6), p(0.0, w * 2.3)],
                [p(h * 0.5, w * 1.6), p(0.0, w * 2.3)],
            ]);
        }
        "vyvazovaci" | "termostaticky" | "spiatocka" | "rtd" => {
            bow(&mut out);
            out.segs.extend([
                [p(-h * 1.1, -w * 1.3), p(h * 1.1, w * 1.3)],
                [p(h * 1.1, w * 1.3), p(h * 0.55, w * 1.15)],
                [p(h * 1.1, w * 1.3), p(h * 0.85, w * 0.75)],
            ]);
        }
        "vodomer" | "plynomer" => {
            out.circles.push((c, w * 1.2));
            out.segs
                .extend([[p(-h, 0.0), p(-w * 1.2, 0.0)], [p(w * 1.2, 0.0), p(h, 0.0)]]);
            out.text = Some(if kind == "vodomer" { "V" } else { "P" });
        }
        "rohovy" => {
            bow(&mut out);
            out.segs.extend([
                [p(0.0, 0.0), p(0.0, w * 1.8)],
                [p(0.0, w * 1.8), p(h * 0.6, w * 1.8)],
            ]);
        }
        "hlavica" => {
            out.circles.push((c, w * 1.3));
            cross(&mut out, w * 0.9);
        }
        // an air admittance valve: the vent head's circle with the air's
        // way in, one way, a check valve's solid triangle in it
        "privzdus" => {
            out.circles.push((c, w * 1.3));
            out.fills.push(vec![
                p(-w * 0.6, w * 0.5),
                p(-w * 0.6, -w * 0.5),
                p(w * 0.5, 0.0),
            ]);
        }
        // a condensate trap or drip funnel: "Vpusť" of tzb-info's
        // "Grafické značky armatur" (a funnel, its trap beside)
        "kondenzat" => {
            out.segs.extend([
                [p(-h * 0.6, w * 1.2), p(0.0, 0.0)],
                [p(h * 0.6, w * 1.2), p(0.0, 0.0)],
                [p(0.0, 0.0), p(0.0, -w * 1.2)],
                [p(0.0, -w * 1.2), p(h * 0.15, -w * 0.7)],
                [p(h * 0.15, -w * 0.7), p(h * 0.45, -w * 0.7)],
                [p(h * 0.45, -w * 0.7), p(h * 0.6, -w * 1.2)],
            ]);
        }
        // a downpipe's debris trap: "Sítový odlučovač, ev. filtr" of
        // tzb-info's "Grafické značky armatur" (a box, its screen a dotted
        // diagonal), the trap's basket being one
        "lapac" => {
            boxed(&mut out, 1.0);
            let (a, b) = (p(-h, -w), p(h, w));
            for i in (0..9).step_by(2) {
                let (s, e) = (i as f64 / 9.0, (i + 1) as f64 / 9.0);
                out.segs.push([a + (b - a) * s, a + (b - a) * e]);
            }
        }
        "cistiaci" => {
            boxed(&mut out, 1.0);
            out.text = Some("Č");
        }
        "kohut" => {
            bow(&mut out);
            out.circles.push((c, w * 0.35));
        }
        "hup" => {
            bow(&mut out);
            boxed(&mut out, 1.35);
            out.text = Some("HUP");
        }
        "regulator" => {
            bow(&mut out);
            out.segs.push([p(0.0, 0.0), p(0.0, w * 1.5)]);
            out.circles.push((p(0.0, w * 2.0), w * 0.5));
        }
        // a stem off the pipe to a small vent: "O"
        "odvzdusnenie" => {
            out.segs.push([p(0.0, 0.0), p(0.0, w * 1.4)]);
            out.circles.push((p(0.0, w * 1.9), w * 0.5));
            out.text = Some("O");
        }
        // a stem off the pipe to a drain cock
        "vypustenie" => {
            out.segs.extend([
                [p(0.0, 0.0), p(0.0, -w * 1.4)],
                [p(-h * 0.4, -w * 1.4), p(h * 0.4, -w * 1.4)],
            ]);
            bow(&mut out);
            out.text = Some("V");
        }
        // a sleeve: two lines along the pipe on either side
        "chranicka" => {
            out.segs
                .extend([[p(-h, w), p(h, w)], [p(-h, -w), p(h, -w)]]);
        }
        "ppUtesnenie" => {
            out.segs
                .extend([[p(-h, w), p(h, w)], [p(-h, -w), p(h, -w)]]);
            cross(&mut out, w * 0.7);
        }
        "tap" => {
            bow(&mut out);
            out.text = Some("T");
        }
        "krabica" => {
            bow(&mut out);
            boxed(&mut out, 1.35);
        }
        "spotrebic" => {
            boxed(&mut out, 1.35);
            out.text = Some("G");
        }
        "vpust" => {
            out.circles.push((c, w * 1.1));
            cross(&mut out, w * 0.75);
        }
        "hydrant" => {
            boxed(&mut out, 1.35);
            out.fills.push(vec![
                p(-w * 0.6, -w * 0.6),
                p(w * 0.6, -w * 0.6),
                p(w * 0.6, w * 0.6),
            ]);
            out.text = Some("H");
        }
        "vyvod" => {
            out.circles.push((c, w * 1.1));
            out.fills.push(vec![
                p(-w * 0.5, -w * 0.5),
                p(w * 0.5, -w * 0.5),
                p(w * 0.5, w * 0.5),
                p(-w * 0.5, w * 0.5),
            ]);
        }
        // air: a circle with four arrows, out for supply, in for
        // exhaust (George's sample VZT drawings)
        "vyustP" | "vyustO" => {
            let r = w * 1.3;
            out.circles.push((c, r));
            let supply = kind == "vyustP";
            for d in [DVec2::X, DVec2::Y, -DVec2::X, -DVec2::Y] {
                let (tip, base) = if supply {
                    (d * (r + w * 0.9), d * (r + w * 0.15))
                } else {
                    (d * (r + w * 0.05), d * (r + w * 0.8))
                };
                let side = d.perp() * w * 0.35;
                out.fills.push(vec![
                    p(tip.x, tip.y),
                    p(base.x + side.x, base.y + side.y),
                    p(base.x - side.x, base.y - side.y),
                ]);
            }
        }
        "klapkaReg" => {
            out.segs.extend([
                [p(0.0, -w * 1.3), p(0.0, w * 1.3)],
                [p(-h * 0.7, -w * 0.9), p(h * 0.7, w * 0.9)],
            ]);
            out.circles.push((c, w * 0.25));
        }
        // STN 73 0872:2025 annex A: a square, its diagonal and a dot
        "klapkaPoz" => {
            boxed(&mut out, 1.35);
            out.segs
                .push([p(-h * 1.35, -w * 1.35), p(h * 1.35, w * 1.35)]);
            let r = w * 0.4;
            out.fills.push(
                (0..12)
                    .map(|i| {
                        let a = i as f64 / 12.0 * std::f64::consts::TAU;
                        p(r * a.cos(), r * a.sin())
                    })
                    .collect(),
            );
        }
        "tlmic" => {
            boxed(&mut out, 1.6);
            out.segs.extend([
                [p(-h * 0.8, -w * 1.6), p(-h * 0.8, w * 1.6)],
                [p(h * 0.8, -w * 1.6), p(h * 0.8, w * 1.6)],
            ]);
            out.text = Some("TH");
        }
        // a fan: a circle with the two lines of the blade to the outlet
        // side (STN EN 12792), "V" beside
        "ventilator" => {
            out.circles.push((c, w * 1.4));
            out.segs.extend([
                [p(-w * 1.4, 0.0), p(w * 0.99, w * 0.99)],
                [p(-w * 1.4, 0.0), p(w * 0.99, -w * 0.99)],
            ]);
            out.text = Some("V");
        }
        // an outlet to the outdoors: a hood over the duct's end
        "vyfukVzt" => {
            out.segs.extend([
                [p(-h, w * 1.4), p(h, w * 1.4)],
                [p(-h, -w * 1.4), p(h, -w * 1.4)],
                [p(h, w * 1.4), p(h * 1.4, 0.0)],
                [p(h, -w * 1.4), p(h * 1.4, 0.0)],
            ]);
        }
        "filterVzt" => {
            diamond(&mut out);
            out.segs.push([p(0.0, -w), p(0.0, w)]);
        }
        // a circulating pump: a circle and in it a solid triangle whose
        // tip shows the way the water runs ("Oběhové čerpadlo OČ" of the
        // office's sheet znaceni_armatur.pdf, George 2026-12-04)
        "cerpadlo" => {
            let r = h * 0.85;
            out.circles.push((c, r));
            out.segs
                .extend([[p(-h * 1.4, 0.0), p(-r, 0.0)], [p(r, 0.0), p(h * 1.4, 0.0)]]);
            let s3 = 3f64.sqrt() / 2.0;
            out.fills
                .push(vec![p(r, 0.0), p(-r * 0.5, r * s3), p(-r * 0.5, -r * s3)]);
        }
        // a kind not known here: a plain valve
        _ => bow(&mut out),
    }
    out
}

/// Half the length of a valve's symbol on `pipe`, metres: 1.5 mm on a
/// 1:50 drawing, more on a thick pipe (George 2026-11-30: smaller, in
/// every trade).
pub fn symbol_half(pipe: &Pipe) -> f64 {
    let (w, _) = pipe.section_m();
    (w * 0.8).max(0.075)
}

/// The way `pipe` runs in plan; east for a riser.
pub fn along(pipe: &Pipe) -> DVec2 {
    (pipe.end - pipe.start)
        .truncate()
        .try_normalize()
        .unwrap_or(DVec2::X)
}

/// How a valve is drawn in the plan of its pipe's level.
pub fn valve_plan(model: &Model, e: &Element, v: &Valve) -> Vec<PlanItem> {
    let Some(pipe) = v.host(model) else {
        return vec![];
    };
    valve_plan_sized(model, e, v, symbol_half(pipe), None, true)
}

/// A valve as it is in space, seen from above: its body, a piece of its
/// pipe half as thick again and three diameters long, with the stem's
/// circle in the middle.
pub fn valve_plan_spatial(model: &Model, e: &Element, v: &Valve) -> Vec<PlanItem> {
    let Some(pipe) = v.host(model) else {
        return vec![];
    };
    let c = v.at(pipe).truncate();
    let u = along(pipe);
    let n = u.perp();
    let (w, _) = pipe.section_m();
    let w = w.max(0.015);
    let (half_l, half_w) = (w * 1.5, w * 0.75);
    let corner = |a: f64, b: f64| c + u * a * half_l + n * b * half_w;
    vec![
        PlanItem::Shade {
            id: e.id,
            points: vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ],
            rgb: [1.0, 1.0, 1.0],
        },
        PlanItem::Polygon {
            id: e.id,
            pen: Pen::Symbol,
            points: vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ],
        },
        PlanItem::Arc {
            id: e.id,
            pen: Pen::Symbol,
            center: c,
            radius: half_w * 0.6,
            start: 0.0,
            end: std::f64::consts::TAU,
        },
    ]
}

/// The valve's symbol with half its length `h`, metres: a scheme draws
/// it the same size on paper at every scale. `rgb` is its pipe's colour
/// for its solid parts and letters (its lines take it from the view's
/// looks), none the view's ink; `ground` lays an opaque patch the size
/// of the symbol under it, so the pipe's own line does not run through
/// it (George 2026-12-04: switchable per view).
pub fn valve_plan_sized(
    model: &Model,
    e: &Element,
    v: &Valve,
    h: f64,
    rgb: Option<[f32; 3]>,
    ground: bool,
) -> Vec<PlanItem> {
    let Some(pipe) = v.host(model) else {
        return vec![];
    };
    let c = v.at(pipe).truncate();
    let u = if v.flow_back {
        -along(pipe)
    } else {
        along(pipe)
    };
    // (a 3 mm symbol: as on a 1:50 scheme)
    symbol_items(
        e.id,
        &v.kind,
        c,
        u,
        h,
        rgb,
        ground && pipe.section_m().0 < h * 1.4,
        h / 1.5,
    )
}

/// The items of the symbol of `kind` at `c` along `u`, half as long as
/// `h`: its lines (coloured by the view's looks of `id`), its solid parts
/// and letters in `rgb` (none black, the view's ink), over an opaque
/// patch its size when `ground`.
#[allow(clippy::too_many_arguments)]
pub fn symbol_items(
    id: creabim_core::ElementId,
    kind: &str,
    c: DVec2,
    u: DVec2,
    h: f64,
    rgb: Option<[f32; 3]>,
    ground: bool,
    mm: f64,
) -> Vec<PlanItem> {
    let s = symbol(kind, c, u, h);
    let mut items = vec![];
    // the pipe's own lines don't run through the symbol: a patch just
    // the symbol's size, so the pipes beside it stay seen
    if ground {
        let mut pts: Vec<DVec2> = s.segs.iter().flatten().copied().collect();
        pts.extend(s.fills.iter().flatten().copied());
        for (o, r) in &s.circles {
            pts.extend([*o - DVec2::splat(*r), *o + DVec2::splat(*r)]);
        }
        let n = u.perp();
        let (mut a0, mut a1, mut b0, mut b1) = (-h, h, -h * 0.7, h * 0.7);
        for q in pts {
            let (x, y) = ((q - c).dot(u), (q - c).dot(n));
            a0 = a0.min(x);
            a1 = a1.max(x);
            b0 = b0.min(y);
            b1 = b1.max(y);
        }
        let pad = h * 0.1;
        let corner = |x: f64, y: f64| c + u * x + n * y;
        items.push(PlanItem::Shade {
            id,
            points: vec![
                corner(a0 - pad, b0 - pad),
                corner(a1 + pad, b0 - pad),
                corner(a1 + pad, b1 + pad),
                corner(a0 - pad, b1 + pad),
            ],
            rgb: [1.0, 1.0, 1.0],
        });
    }
    for [a, b] in s.segs {
        items.push(PlanItem::Line {
            id,
            pen: Pen::Symbol,
            a,
            b,
        });
    }
    for (center, radius) in s.circles {
        items.push(PlanItem::Arc {
            id,
            pen: Pen::Symbol,
            center,
            radius,
            start: 0.0,
            end: std::f64::consts::TAU,
        });
    }
    for points in s.fills {
        items.push(PlanItem::Shade {
            id,
            points,
            rgb: rgb.unwrap_or([0.0, 0.0, 0.0]),
        });
    }
    if let Some(text) = s.text {
        // the letters grow with the symbol: 1.8 mm tall to a symbol 5 mm
        // long on paper
        let k = h / mm.max(1e-9) / 2.5;
        items.push(PlanItem::Text {
            id,
            at: c,
            text: text.to_string(),
            size: if text.len() > 2 { 1.2 } else { 1.8 } * k,
            align: crate::paper::Anchor::Middle,
            mm,
            rgb,
            bold: true,
        });
    }
    items
}

/// The valves of a services scheme, each its symbol half as long as `h`
/// in its pipe's colour (its trade's in a coordination drawing), set
/// apart where they would cover each other (George 2026-12-04): one on a
/// pipe in the plan slides along it; one on a riser (seen as a point:
/// all its valves at one place, and the risers side by side in a wall)
/// goes beside it, with a thin line back to it. `mm`: metres a paper
/// millimetre. No symbol lies over a point of `clear` (the fixtures'
/// connections, to stay seen and free to draw pipes to).
pub fn scheme_symbols(
    model: &Model,
    valves: &[&Element],
    h: f64,
    mm: f64,
    coordination: bool,
    ground: bool,
    clear: &[DVec2],
) -> Vec<PlanItem> {
    struct One<'a> {
        e: &'a Element,
        kind: &'a str,
        at: DVec2,
        u: DVec2,
        riser: bool,
        /// The pipe's ends in plan.
        ends: (DVec2, DVec2),
        rgb: [f32; 3],
        ground: bool,
        z: f64,
    }
    let mut all: Vec<One> = valves
        .iter()
        .filter_map(|e| {
            let ElementKind::Valve(v) = &e.kind else {
                return None;
            };
            let pipe = v.host(model)?;
            let ends = (pipe.start.truncate(), pipe.end.truncate());
            let riser = ends.0.distance(ends.1) < 1e-3;
            let u = if v.flow_back {
                -along(pipe)
            } else {
                along(pipe)
            };
            let rgb = if coordination {
                creabim_core::viewmodes::Trade::of_system(pipe.kind()).colour()
            } else {
                crate::mep::color_in(model, v.pipe, pipe)
            };
            Some(One {
                e,
                kind: v.kind.as_str(),
                at: v.at(pipe).truncate(),
                u,
                riser,
                ends,
                rgb,
                ground: ground && pipe.section_m().0 < h * 1.4,
                z: v.at(pipe).z,
            })
        })
        .collect();
    // the ones on pipes seen in plan keep their places first; on a riser
    // the lowest first
    all.sort_by(|a, b| a.riser.cmp(&b.riser).then(a.z.total_cmp(&b.z)));
    let gap = 2.3 * h;
    let mut placed: Vec<DVec2> = vec![];
    let away = 1.2 * h + crate::objects::CONNECTOR_MARK;
    let free = |placed: &[DVec2], c: DVec2| {
        placed.iter().all(|p| p.distance(c) >= gap) && clear.iter().all(|p| p.distance(c) >= away)
    };
    let mut out = vec![];
    for o in &all {
        let step = 2.4 * h;
        let mut c = o.at;
        if !free(&placed, c) {
            let cands: Vec<DVec2> = if o.riser {
                // round the riser, ring by ring
                let dirs = [
                    DVec2::X,
                    -DVec2::X,
                    DVec2::Y,
                    -DVec2::Y,
                    DVec2::new(1.0, 1.0).normalize(),
                    DVec2::new(-1.0, 1.0).normalize(),
                    DVec2::new(1.0, -1.0).normalize(),
                    DVec2::new(-1.0, -1.0).normalize(),
                ];
                (1..=6)
                    .flat_map(|k| dirs.iter().map(move |d| o.at + *d * step * k as f64))
                    .collect()
            } else {
                // along its pipe, as long as it stays on it
                let (a, b) = o.ends;
                let len = a.distance(b);
                (1..=6)
                    .flat_map(|k| [k as f64, -(k as f64)])
                    .map(|k| o.at + o.u * step * k)
                    .filter(|q| {
                        let t = (*q - a).dot(b - a) / (len * len).max(1e-12);
                        t * len > h && (1.0 - t) * len > h
                    })
                    .collect()
            };
            if let Some(q) = cands.into_iter().find(|q| free(&placed, *q)) {
                c = q;
            }
        }
        placed.push(c);
        if o.riser && c.distance(o.at) > 1e-9 {
            // a thin line from the riser to the symbol
            let d = (c - o.at).normalize();
            out.push(PlanItem::Line {
                id: o.e.id,
                pen: Pen::Symbol,
                a: o.at,
                b: c - d * h * 0.75,
            });
        }
        out.extend(symbol_items(
            o.e.id,
            o.kind,
            c,
            o.u,
            h,
            Some(o.rgb),
            o.ground,
            mm,
        ));
    }
    out
}

/// The body of what sits on a duct, as rings along its pipe's axis
/// (centre, radius), m in the world, closed at both ends: the solid the
/// 3D model shows and the outline a section draws (George 2026-12-05:
/// "skús to spraviť reálnejšie krajšie 3D modely", no balls). Sizes from
/// the makers' sheets where the product is known:
/// - Systemair EFF-…-SW plate valve (EFF handbook 2023-08, "Dimensions &
///   Weights"): neck Ø A = DN, 45 mm into the duct, face Ø C (100: 135,
///   125: 160, 150: 191, 160: 195, 200: 238 mm), 15 mm proud of the
///   ceiling (18 mm for DN 200);
/// - S&P TD-350/125 SILENT (Elektrodesign "Návod TD-SILENT" 16.3.2011,
///   p. 2, table "TD-SILENT 250-1000"): A 462 overall, spigots Ø B 123,
///   body Ø D 204; the table gives no body length (C 252 is its width
///   across with the terminal box, F 250 the mounting holes along it):
///   the body drawn as long as F;
/// - Dalap PS 160 roof cap: spigot Ø 159, hood Ø 290, rim 60, 148 tall;
/// - other plate valves: a face 1.35 × the neck (EFF's own ratio), 15 mm
///   thick; a roof cap: a hood twice the duct wide over its end; other
///   accessories: a sleeve 1.5 × the duct, as the scheme draws them.
pub fn air_body(model: &Model, v: &Valve) -> Option<(Vec<(DVec3, f64)>, DVec3)> {
    let pipe = v.host(model)?;
    if !pipe.kind().is_air() {
        return None;
    }
    let z = DVec3::Z * model.level(pipe.level).map_or(0.0, |l| l.elevation);
    let c = v.at(pipe) + z;
    let d = (pipe.end - pipe.start).try_normalize().unwrap_or(DVec3::Z);
    let (w, _) = pipe.section_m();
    let ins = pipe.insulation_mm.max(0.0) / 1000.0;
    let r = w / 2.0;
    let dn = pipe.nominal_mm.max(1.0);
    // from the pipe's end outwards
    let out = if v.t >= 0.5 { d } else { -d };
    const TINY: f64 = 1e-4;
    let rings = match v.kind.as_str() {
        "vyustP" | "vyustO" => {
            let eff = v.product.as_deref().and_then(eff_face);
            let (face, proud) = eff.unwrap_or((dn * 1.35 / 1000.0, 0.015));
            let neck = (dn / 1000.0 / 2.0).min(r);
            vec![
                (c - out * 0.045, TINY),
                (c - out * 0.045, neck),
                (c, neck),
                (c, face / 2.0),
                (c + out * proud * 0.4, face / 2.0),
                (c + out * proud, face / 2.0 * 0.85),
                (c + out * proud, TINY),
            ]
        }
        "ventilator" if v.product.as_deref() == Some("SP-TD350-125-SILENT") => {
            let (a, b, cc, dd) = (0.462, 0.123 / 2.0, 0.250, 0.204 / 2.0);
            vec![
                (c - d * a / 2.0, TINY),
                (c - d * a / 2.0, b),
                (c - d * cc / 2.0, b),
                (c - d * cc / 2.0, dd),
                (c + d * cc / 2.0, dd),
                (c + d * cc / 2.0, b),
                (c + d * a / 2.0, b),
                (c + d * a / 2.0, TINY),
            ]
        }
        // Dalap PS 160 as its maker draws it (sheet George sent
        // 2026-12-05): spigot Ø 159, 30 mm of it in the duct up to the
        // bead, 148 mm from its foot to the top, the hood Ø 290 with a rim
        // 60 mm deep under its cone; the cone's height is not dimensioned:
        // as drawn, 0.87 of the rim's
        "vyfukVzt" if v.product.as_deref() == Some("DALAP-PS-160") => {
            let (spigot, hood, total, rim) = (0.159 / 2.0, 0.290 / 2.0, 0.148, 0.060);
            let cone = rim * 0.87;
            let foot = c - out * 0.030;
            let rim0 = foot + out * (total - cone - rim);
            vec![
                (foot, TINY),
                (foot, spigot),
                (rim0, spigot),
                (rim0, hood),
                (rim0 + out * rim, hood),
                (foot + out * total, TINY),
            ]
        }
        "vyfukVzt" => {
            // a hood over the open end, a gap under it for the air
            let rr = r + ins;
            let gap = (w * 0.5).max(0.04);
            vec![
                (c + out * gap, TINY),
                (c + out * gap, rr * 2.0),
                (c + out * (gap + 0.01), rr * 2.0),
                (c + out * (gap + 0.01 + rr), TINY),
            ]
        }
        _ => {
            let rr = r + ins;
            let l = (w * 1.6).max(0.05);
            vec![
                (c - d * l, TINY),
                (c - d * l, rr * 1.5),
                (c + d * l, rr * 1.5),
                (c + d * l, TINY),
            ]
        }
    };
    Some((rings, d))
}

/// A Systemair EFF plate valve's face: (Ø C, how far proud), m.
fn eff_face(product: &str) -> Option<(f64, f64)> {
    let dn: u32 = product
        .strip_prefix("SA-EFF-")?
        .split('-')
        .next()?
        .parse()
        .ok()?;
    let c = match dn {
        80 => 106.0,
        100 => 135.0,
        125 => 160.0,
        150 => 191.0,
        160 => 195.0,
        200 => 238.0,
        _ => return None,
    };
    Some((c / 1000.0, if dn >= 200 { 0.018 } else { 0.015 }))
}

/// A valve's body in 3D: a thicker piece of its pipe with a ball in the
/// middle, darker than the pipe; on a duct its body as [`air_body`] has
/// it.
pub fn valve_mesh(model: &Model, v: &Valve) -> Option<(TriMesh, [f32; 3])> {
    let pipe = v.host(model)?;
    if let Some((rings, d)) = air_body(model, v) {
        let mut m = TriMesh::default();
        crate::mep::lathe(&mut m, &rings, d);
        let col = crate::mep::color(pipe).map(|x| x * 0.6);
        return Some((m, col));
    }
    let z = DVec3::Z * model.level(pipe.level).map_or(0.0, |l| l.elevation);
    let c = v.at(pipe) + z;
    let d = (pipe.end - pipe.start).try_normalize().unwrap_or(DVec3::Z);
    let (w, _) = pipe.section_m();
    let r = w / 2.0 + pipe.insulation_mm / 1000.0;
    let mut m = TriMesh::default();
    let terminal = v.kind_def().is_some_and(|k| k.terminal);
    if v.kind == "cerpadlo" {
        pump_body(&mut m, v, c, d, r);
        // the maker's red or green motor is not the pipe's colour: a
        // darker shade of it keeps the trade's
    } else if creabim_services::fittings::is_drain(pipe.kind())
        && drain_body(&mut m, model, v, pipe, c, r)
    {
        // a drain accessory as its maker sizes it
    } else if terminal {
        crate::mep::ball(&mut m, c, r * 1.8);
    } else {
        let l = (w * 1.6).max(0.05);
        crate::mep::taper(
            &mut m,
            &[
                (c - d * l, r),
                (c - d * l, r * 1.5),
                (c + d * l, r * 1.5),
                (c + d * l, r),
            ],
        );
        crate::mep::ball(&mut m, c, r * 1.9);
    }
    let col = crate::mep::color(pipe).map(|x| x * 0.6);
    Some((m, col))
}

/// A drain accessory of a maker's range in 3D (George 2026-12-09: "sprav
/// aj 3D modely"), as big as its maker prints it
/// ([`creabim_services::drainacc::DrainProduct`]): an air admittance
/// valve or a trap a round body on its socket out of the pipe's end, an
/// in-wall siphon its box; only the sizes printed, the rest the pipe's
/// own (no size printed: false, the generic body).
fn drain_body(m: &mut TriMesh, model: &Model, v: &Valve, pipe: &Pipe, c: DVec3, r: f64) -> bool {
    use creabim_services::drainacc;
    if !drainacc::KINDS.contains(&v.kind.as_str()) {
        return false;
    }
    let Some(x) = drainacc::chosen(&v.kind, pipe.outer_mm, v.product.as_deref()) else {
        return false;
    };
    // out of the pipe's nearer end, else up
    let z = DVec3::Z * model.level(pipe.level).map_or(0.0, |l| l.elevation);
    let (a, b) = (pipe.start + z, pipe.end + z);
    let o = if c.distance(b) < 0.15 {
        (b - a).try_normalize()
    } else if c.distance(a) < 0.15 {
        (a - b).try_normalize()
    } else {
        None
    }
    .unwrap_or(DVec3::Z);
    let socket = r * 1.15;
    // the maker's outline turned round the pipe's axis
    if !x.profile.is_empty() {
        let ring: Vec<_> = x
            .profile
            .iter()
            .map(|&(z, w)| (c + o * z / 1000.0, (w / 1000.0).max(0.001)))
            .collect();
        crate::mep::taper(m, &ring);
        // above the round part, a box as wide and deep as printed, up to
        // the height printed from the outline's start (an air admittance
        // valve's body on its spigot)
        if let (Some((w, dp, h)), Some(&(z0, _)), Some(&(z1, _))) =
            (x.size_mm, x.profile.first(), x.profile.last())
        {
            let top = z0 + h;
            // an outlet to the side (a drip funnel on a wall pipe): the cup
            // on past the outlet, upright, its foot the printed height
            // under the outlet's axis
            if top > z1 + 1.0 && o.z.abs() < 0.5 {
                let o = DVec3::new(o.x, o.y, 0.0).normalize();
                let side = o.cross(DVec3::Z);
                let below = if x.height_mm > 0.0 {
                    x.height_mm
                } else {
                    h / 2.0
                };
                cuboid(
                    m,
                    c + o * (z1 + w / 2.0) / 1000.0 + DVec3::Z * (h / 2.0 - below) / 1000.0,
                    [o * w / 2000.0, side * dp / 2000.0, DVec3::Z * h / 2000.0],
                );
            } else if top > z1 + 1.0 {
                let along = DVec3::new(o.y, -o.x, 0.0)
                    .try_normalize()
                    .unwrap_or(DVec3::X);
                let side = o.cross(along).normalize_or(DVec3::Y);
                cuboid(
                    m,
                    c + o * (z1 + top) / 2000.0,
                    [
                        along * w / 2000.0,
                        side * dp / 2000.0,
                        o * (top - z1) / 2000.0,
                    ],
                );
            }
        }
        return true;
    }
    match (x.size_mm, x.height_mm) {
        // an in-wall siphon: its box, the plate square to the pipe
        (Some((w, dp, h)), _) if v.kind == "kondenzat" => {
            let along = DVec3::new(o.x, o.y, 0.0)
                .try_normalize()
                .unwrap_or(DVec3::X);
            let side = along.cross(DVec3::Z).normalize();
            cuboid(
                m,
                c + along * dp / 2000.0,
                [
                    side * w / 2000.0,
                    along * dp / 2000.0,
                    DVec3::Z * h / 2000.0,
                ],
            );
        }
        // a downpipe's debris trap (HL660/2, HL catalogue 34 p. 252):
        // its outlet socket down into the pipe, the chamber on it 327 ×
        // 164, 276 high in all; the chamber's depth (136) and the outlet's
        // axis 79 from the chamber's end measured off the catalogue's
        // drawing to its dimension lines; always upright
        (Some((w, dp, h)), _) if v.kind == "lapac" => {
            let (w, dp, h) = (w / 1000.0, dp / 1000.0, h / 1000.0);
            let chamber = h * 136.0 / 276.0;
            let (outlet, inlet) = (0.079, 0.079 + 0.165);
            let along = DVec3::new(o.x, o.y, 0.0)
                .try_normalize()
                .or_else(|| DVec3::new(b.x - a.x, b.y - a.y, 0.0).try_normalize())
                .unwrap_or(DVec3::X);
            let side = along.cross(DVec3::Z).normalize();
            // on the outlet pipe's upper end: its socket there, the
            // chamber over it; under a downpipe: the downpipe into the
            // chamber's inlet, the outlet 165 beside it
            let foot = if o.z < -0.5 {
                c - DVec3::Z * h + along * (outlet - inlet)
            } else {
                c
            };
            let top = h - chamber;
            crate::mep::taper(
                m,
                &[
                    (foot, socket),
                    (foot + DVec3::Z * top, socket),
                    (foot + DVec3::Z * (top + 0.001), 0.001),
                ],
            );
            // the chamber runs on past the outlet to the downpipe's inlet
            let mid = foot + DVec3::Z * (top + chamber / 2.0) + along * (w / 2.0 - outlet);
            cuboid(
                m,
                mid,
                [along * w / 2.0, side * dp / 2.0, DVec3::Z * chamber / 2.0],
            );
        }
        // a valve's round body on its socket, its dome on top
        (Some((w, dp, h)), _) => {
            let (big, h) = (w.min(dp) / 2000.0, h / 1000.0);
            crate::mep::taper(
                m,
                &[
                    (c, socket),
                    (c + o * h * 0.3, socket),
                    (c + o * h * 0.3, big),
                    (c + o * h * 0.85, big),
                    (c + o * h, big * 0.6),
                    (c + o * (h + 0.001), 0.001),
                ],
            );
        }
        // only its height printed: the socket's width all the way
        (None, h) if h > 0.0 => {
            let h = h / 1000.0;
            crate::mep::taper(
                m,
                &[
                    (c, socket),
                    (c + o * h, socket),
                    (c + o * (h + 0.001), 0.001),
                ],
            );
        }
        _ => return false,
    }
    true
}

/// A box round `c` with its half axes `ax`.
fn cuboid(m: &mut TriMesh, c: DVec3, ax: [DVec3; 3]) {
    for i in 0..3 {
        let (u, v, w) = (ax[i], ax[(i + 1) % 3], ax[(i + 2) % 3]);
        for s in [1.0, -1.0] {
            let f = c + u * s;
            let n = u.normalize() * s;
            m.add_quad([f - v - w, f + v - w, f + v + w, f - v + w], n);
        }
    }
}

/// A circulating pump in 3D as its maker draws it: the brass body along
/// the pipe from port to port, the round motor standing off it to the
/// side, as long and as wide as the maker gives (a pump without a
/// product: Grundfos COMFORT 15-14 B PM's).
fn pump_body(m: &mut TriMesh, v: &Valve, c: DVec3, d: DVec3, r: f64) {
    use creabim_services::circpump;
    let pump = v
        .product
        .as_deref()
        .and_then(circpump::by_id)
        .or_else(|| circpump::by_id("GF-COMFORT-15-14-BPM"));
    let (port, (stand, width, _)) = pump.map_or((0.08, (0.119, 0.084, 0.08)), |p| {
        (
            p.port_mm / 1000.0,
            (
                p.motor_mm.0 / 1000.0,
                p.motor_mm.1 / 1000.0,
                p.motor_mm.2 / 1000.0,
            ),
        )
    });
    let half = port / 2.0;
    let body = (width * 0.3).max(r * 1.3);
    crate::mep::taper(
        m,
        &[
            (c - d * (half + 0.005), r),
            (c - d * half, r * 1.25),
            (c - d * half * 0.6, r * 1.25),
            (c - d * half * 0.6, body),
            (c + d * half * 0.6, body),
            (c + d * half * 0.6, r * 1.25),
            (c + d * half, r * 1.25),
            (c + d * (half + 0.005), r),
        ],
    );
    // the motor off to the side, level: across a riser to the east
    let side = d.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
    crate::mep::taper(
        m,
        &[
            (c, width * 0.3),
            (c + side * stand * 0.25, width * 0.3),
            (c + side * stand * 0.25, width / 2.0),
            (c + side * stand, width / 2.0),
            (c + side * (stand + 0.003), width * 0.05),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_pilon_designers() {
        let u = symbol("uzaver", DVec2::ZERO, DVec2::X, 0.1);
        assert_eq!(u.segs.len(), 4);
        assert!(u.fills.is_empty() && u.circles.is_empty() && u.text.is_none());
        assert_eq!(symbol("spatna", DVec2::ZERO, DVec2::X, 0.1).fills.len(), 1);
        assert_eq!(
            symbol("vodomer", DVec2::ZERO, DVec2::Y, 0.1).circles.len(),
            1
        );
        assert_eq!(symbol("hup", DVec2::ZERO, DVec2::X, 0.1).text, Some("HUP"));
        // every kind has a symbol of its own size
        for k in creabim_core::mep::VALVE_KINDS {
            let s = symbol(k.code, DVec2::new(3.0, 2.0), DVec2::Y, 0.1);
            assert!(
                !s.segs.is_empty() || !s.circles.is_empty(),
                "{} has no symbol",
                k.code
            );
            for [a, b] in &s.segs {
                assert!(a.distance(DVec2::new(3.0, 2.0)) < 0.3 && b.distance(*a) > 1e-9);
            }
        }
    }
}
