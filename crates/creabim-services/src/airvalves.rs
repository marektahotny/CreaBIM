//! Plate valves of the room terminals: their pressure loss against flow
//! at each setting, and the setting that throttles a given loss.
//!
//! Source: the maker's design calculator (design.systemair.com, SK,
//! read 2026-12-16; supply valves 360° blow): for each setting the loss
//! at two or more flows. Between them the loss is read on the log-log
//! line through the two nearest points, beyond them on the line of the
//! end pair; a setting with a single point follows the square law, as
//! the maker's points of the other settings do. Between two settings the
//! logarithm of the loss is interpolated along the setting.
//!
//! The setting is the valve's opening in mm as the maker states it: the
//! gap between plate and ring on a supply valve (5–20 mm, 20 fully open),
//! the cone's turn from its mid position on an extract valve (−15 to
//! +10 mm, +10 fully open). Prices € without VAT, the maker's SK list.

/// One valve and its curves.
#[derive(Clone, Debug, PartialEq)]
pub struct AirValve {
    pub id: &'static str,
    /// What it is, without its maker (the outputs serve public
    /// procurement too, George 2026-12-16).
    pub name: &'static str,
    /// The reference product its curves and price are of.
    pub reference: &'static str,
    /// The maker's article number.
    pub code: &'static str,
    pub dn: f64,
    /// A supply valve (else extract).
    pub supply: bool,
    /// € without VAT.
    pub price: f64,
    /// The flows the maker's calculator covers, m³/h.
    pub range: (f64, f64),
    /// Per setting (mm, rising: the last fully open) the loss in Pa
    /// against flow in m³/h, flow rising.
    pub curves: &'static [(f64, &'static [(f64, f64)])],
}

const SOURCE: &str = "Systemair DESIGN (design.systemair.com, SK), 16. 12. 2026";

pub const VALVES: &[AirValve] = &[
    AirValve {
        id: "SA-TFF-080-SW",
        name: "Tanierový ventil prívodný Ø80, nastaviteľný",
        reference: "Systemair TFF-080-SW",
        code: "161779",
        dn: 80.0,
        supply: true,
        price: 7.60,
        range: (20.0, 70.0),
        curves: &[
            (5.0, &[(30.0, 18.0), (50.0, 51.0), (70.0, 100.0)]),
            (10.0, &[(50.0, 46.0), (70.0, 90.0)]),
            (15.0, &[(50.0, 41.0), (70.0, 80.0)]),
            (20.0, &[(50.0, 35.0), (70.0, 69.0)]),
        ],
    },
    AirValve {
        id: "SA-TFF-100-SW",
        name: "Tanierový ventil prívodný Ø100, nastaviteľný",
        reference: "Systemair TFF-100-SW",
        code: "161929",
        dn: 100.0,
        supply: true,
        price: 9.50,
        range: (20.0, 120.0),
        curves: &[
            (5.0, &[(20.0, 3.0), (50.0, 16.0), (120.0, 94.0)]),
            (10.0, &[(120.0, 84.0)]),
            (15.0, &[(120.0, 76.0)]),
            (20.0, &[(120.0, 68.0)]),
        ],
    },
    AirValve {
        id: "SA-TFF-125-SW",
        name: "Tanierový ventil prívodný Ø125, nastaviteľný",
        reference: "Systemair TFF-125-SW",
        code: "161930",
        dn: 125.0,
        supply: true,
        price: 12.50,
        range: (30.0, 200.0),
        curves: &[
            (5.0, &[(80.0, 23.0), (200.0, 145.0)]),
            (10.0, &[(80.0, 15.0), (200.0, 94.0)]),
            (15.0, &[(80.0, 11.0), (200.0, 66.0)]),
            (20.0, &[(80.0, 8.0), (200.0, 47.0)]),
        ],
    },
    AirValve {
        id: "SA-TFF-150-SW",
        name: "Tanierový ventil prívodný Ø150, nastaviteľný",
        reference: "Systemair TFF-150-SW",
        code: "189623",
        dn: 150.0,
        supply: true,
        price: 16.20,
        range: (30.0, 250.0),
        curves: &[
            (5.0, &[(100.0, 25.0), (250.0, 156.0)]),
            (10.0, &[(100.0, 17.0), (250.0, 106.0)]),
            (15.0, &[(100.0, 13.0), (250.0, 76.0)]),
            (20.0, &[(100.0, 10.0), (250.0, 58.0)]),
        ],
    },
    AirValve {
        id: "SA-TFF-160-SW",
        name: "Tanierový ventil prívodný Ø160, nastaviteľný",
        reference: "Systemair TFF-160-SW",
        code: "161931",
        dn: 160.0,
        supply: true,
        price: 16.60,
        range: (30.0, 250.0),
        curves: &[
            (5.0, &[(100.0, 21.0), (250.0, 130.0)]),
            (10.0, &[(100.0, 14.0), (250.0, 90.0)]),
            (15.0, &[(100.0, 10.0), (250.0, 65.0)]),
            (20.0, &[(100.0, 8.0), (250.0, 50.0)]),
        ],
    },
    AirValve {
        id: "SA-TFF-200-SW",
        name: "Tanierový ventil prívodný Ø200, nastaviteľný",
        reference: "Systemair TFF-200-SW",
        code: "161932",
        dn: 200.0,
        supply: true,
        price: 21.50,
        range: (30.0, 400.0),
        curves: &[
            (5.0, &[(150.0, 36.0), (300.0, 145.0), (400.0, 257.0)]),
            (10.0, &[(150.0, 21.0), (300.0, 84.0)]),
            (15.0, &[(150.0, 12.0), (300.0, 48.0)]),
            (20.0, &[(150.0, 7.0), (300.0, 27.0), (400.0, 49.0)]),
        ],
    },
    AirValve {
        id: "SA-EFF-080-SW",
        name: "Tanierový ventil odvodný Ø80, nastaviteľný",
        reference: "Systemair EFF-080-SW",
        code: "161774",
        dn: 80.0,
        supply: false,
        price: 5.50,
        range: (4.0, 60.0),
        curves: &[
            (-15.0, &[(40.0, 550.0), (60.0, 1239.0)]),
            (-10.0, &[(40.0, 346.0), (60.0, 779.0)]),
            (-5.0, &[(40.0, 207.0), (60.0, 467.0)]),
            (0.0, &[(40.0, 120.0), (60.0, 270.0)]),
            (5.0, &[(40.0, 69.0), (60.0, 156.0)]),
            (10.0, &[(40.0, 41.0), (60.0, 92.0)]),
        ],
    },
    AirValve {
        id: "SA-EFF-100-SW",
        name: "Tanierový ventil odvodný Ø100, nastaviteľný",
        reference: "Systemair EFF-100-SW",
        code: "161775",
        dn: 100.0,
        supply: false,
        price: 7.10,
        range: (16.0, 140.0),
        curves: &[
            (
                -15.0,
                &[
                    (16.0, 12.0),
                    (30.0, 38.0),
                    (60.0, 137.0),
                    (100.0, 353.0),
                    (140.0, 661.0),
                ],
            ),
            (
                -10.0,
                &[(30.0, 27.0), (60.0, 99.0), (100.0, 258.0), (140.0, 485.0)],
            ),
            (
                -5.0,
                &[(30.0, 18.0), (60.0, 68.0), (100.0, 179.0), (140.0, 339.0)],
            ),
            (
                0.0,
                &[(30.0, 12.0), (60.0, 44.0), (100.0, 117.0), (140.0, 224.0)],
            ),
            (
                5.0,
                &[(30.0, 7.0), (60.0, 27.0), (100.0, 74.0), (140.0, 142.0)],
            ),
            (
                10.0,
                &[(30.0, 4.0), (60.0, 17.0), (100.0, 47.0), (140.0, 90.0)],
            ),
        ],
    },
    AirValve {
        id: "SA-EFF-125-SW",
        name: "Tanierový ventil odvodný Ø125, nastaviteľný",
        reference: "Systemair EFF-125-SW",
        code: "161776",
        dn: 125.0,
        supply: false,
        price: 9.50,
        range: (18.0, 200.0),
        curves: &[
            (-15.0, &[(18.0, 11.0), (80.0, 177.0), (200.0, 956.0)]),
            (-10.0, &[(18.0, 8.0), (80.0, 137.0), (200.0, 759.0)]),
            (-5.0, &[(18.0, 6.0), (80.0, 99.0), (200.0, 560.0)]),
            (0.0, &[(18.0, 4.0), (80.0, 64.0), (200.0, 372.0)]),
            (5.0, &[(18.0, 2.0), (80.0, 36.0), (200.0, 212.0)]),
            (10.0, &[(18.0, 1.0), (80.0, 17.0), (200.0, 105.0)]),
        ],
    },
    AirValve {
        id: "SA-EFF-160-SW",
        name: "Tanierový ventil odvodný Ø160, nastaviteľný",
        reference: "Systemair EFF-160-SW",
        code: "161777",
        dn: 160.0,
        supply: false,
        price: 12.60,
        range: (25.0, 300.0),
        curves: &[
            (-15.0, &[(25.0, 12.0), (100.0, 162.0), (300.0, 1275.0)]),
            (-10.0, &[(25.0, 8.0), (100.0, 108.0), (300.0, 869.0)]),
            (-5.0, &[(25.0, 5.0), (100.0, 68.0), (300.0, 559.0)]),
            (0.0, &[(25.0, 3.0), (100.0, 41.0), (300.0, 343.0)]),
            (5.0, &[(25.0, 2.0), (100.0, 23.0), (300.0, 202.0)]),
            (10.0, &[(25.0, 1.0), (100.0, 11.0), (300.0, 98.0)]),
        ],
    },
    AirValve {
        id: "SA-EFF-200-SW",
        name: "Tanierový ventil odvodný Ø200, nastaviteľný",
        reference: "Systemair EFF-200-SW",
        code: "161778",
        dn: 200.0,
        supply: false,
        price: 16.90,
        range: (40.0, 350.0),
        curves: &[
            (-15.0, &[(40.0, 14.0), (150.0, 182.0), (350.0, 919.0)]),
            (-10.0, &[(40.0, 10.0), (150.0, 124.0), (350.0, 640.0)]),
            (-5.0, &[(40.0, 6.0), (150.0, 82.0), (350.0, 430.0)]),
            (0.0, &[(40.0, 4.0), (150.0, 53.0), (350.0, 283.0)]),
            (5.0, &[(40.0, 2.0), (150.0, 34.0), (350.0, 182.0)]),
            (10.0, &[(40.0, 1.0), (150.0, 17.0), (350.0, 94.0)]),
        ],
    },
];

/// Where the curves come from.
pub fn source() -> &'static str {
    SOURCE
}

/// The valve of this id.
pub fn get(id: &str) -> Option<&'static AirValve> {
    VALVES.iter().find(|v| v.id == id)
}

/// The valve of a terminal: supply or extract, by its neck (mm).
pub fn of_neck(supply: bool, dn: f64) -> Option<&'static AirValve> {
    VALVES
        .iter()
        .find(|v| v.supply == supply && (v.dn - dn).abs() < 0.5)
}

/// The valve of a terminal: its product when it is one of these (another
/// product has no curve here); without a product a radial hose system's
/// terminal takes the valve of its side and neck.
pub fn of_terminal(
    model: &creabim_core::Model,
    v: &creabim_core::mep::Valve,
) -> Option<&'static AirValve> {
    match v.product.as_deref() {
        Some(id) => get(id),
        None => of_neck(
            v.kind == "vyustP",
            crate::recuperation::terminal_neck(model, v)?,
        ),
    }
}

/// ln Δp at `q` on one setting's points.
fn ln_dp(pts: &[(f64, f64)], q: f64) -> f64 {
    let q = q.max(1e-6);
    if let [(q0, p0)] = pts {
        return p0.ln() + 2.0 * (q / q0).ln();
    }
    // the pair q falls in, else the end pair nearest it
    let i = pts
        .windows(2)
        .position(|w| q <= w[1].0)
        .unwrap_or(pts.len() - 2);
    let ((q0, p0), (q1, p1)) = (pts[i], pts[i + 1]);
    let n = (p1 / p0).ln() / (q1 / q0).ln();
    p0.ln() + n * (q / q0).ln()
}

impl AirValve {
    /// Its fully open setting, mm.
    pub fn open(&self) -> f64 {
        self.curves.last().map_or(0.0, |c| c.0)
    }

    /// Its most closed setting, mm.
    pub fn closed(&self) -> f64 {
        self.curves.first().map_or(0.0, |c| c.0)
    }

    /// The loss at `q` m³/h with the valve set to `s` mm, Pa.
    pub fn dp(&self, q: f64, s: f64) -> f64 {
        let c = self.curves;
        let s = s.clamp(self.closed(), self.open());
        let i = c
            .windows(2)
            .position(|w| s <= w[1].0)
            .unwrap_or(c.len().saturating_sub(2));
        if c.len() < 2 {
            return ln_dp(c[0].1, q).exp();
        }
        let (a, b) = (&c[i], &c[i + 1]);
        let k = (s - a.0) / (b.0 - a.0);
        (ln_dp(a.1, q) * (1.0 - k) + ln_dp(b.1, q) * k).exp()
    }

    /// The loss at `q` fully open, Pa.
    pub fn dp_open(&self, q: f64) -> f64 {
        self.dp(q, self.open())
    }

    /// The setting (mm, to 0,1) that makes it lose `want` Pa at `q`:
    /// fully open when even that loses more; none when even the most
    /// closed setting loses less.
    pub fn setting(&self, q: f64, want: f64) -> Option<f64> {
        if want <= self.dp_open(q) {
            return Some(self.open());
        }
        if want > self.dp(q, self.closed()) * 1.0001 {
            return None;
        }
        // the loss falls as it opens
        let (mut lo, mut hi) = (self.closed(), self.open());
        for _ in 0..60 {
            let m = 0.5 * (lo + hi);
            if self.dp(q, m) > want {
                lo = m;
            } else {
                hi = m;
            }
        }
        Some((0.5 * (lo + hi) * 10.0).round() / 10.0)
    }

    /// Within the flows the maker's calculator covers.
    pub fn in_range(&self, q: f64) -> bool {
        q >= self.range.0 - 1e-6 && q <= self.range.1 + 1e-6
    }
}

/// An iris damper set in a terminal's duct, for what its valve alone
/// cannot throttle: per flow (m³/h, rising) its setting in % (100 open,
/// 0 the most it takes) against the loss it makes (Pa, rising), as the
/// maker's calculator gives them (the last pair of each flow: the most
/// it takes there).
#[derive(Clone, Debug, PartialEq)]
pub struct Damper {
    pub id: &'static str,
    pub name: &'static str,
    pub reference: &'static str,
    pub code: &'static str,
    pub dn: f64,
    pub price: f64,
    pub rows: &'static [(f64, &'static [(f64, f64)])],
}

pub const DAMPERS: &[Damper] = &[
    Damper {
        id: "SA-SPI-080",
        name: "Irisová regulačná klapka Ø80",
        reference: "Systemair SPI-080 C",
        code: "7621",
        dn: 80.0,
        price: 47.00,
        rows: &[
            (
                25.0,
                &[
                    (0.2, 100.0),
                    (0.5, 97.0),
                    (1.0, 89.0),
                    (2.0, 79.0),
                    (3.0, 72.0),
                    (5.0, 60.0),
                    (8.0, 46.0),
                    (12.0, 31.0),
                    (20.0, 5.0),
                    (22.0, 0.0),
                ],
            ),
            (
                30.0,
                &[
                    (0.5, 100.0),
                    (1.0, 93.0),
                    (2.0, 85.0),
                    (3.0, 79.0),
                    (5.0, 69.0),
                    (8.0, 57.0),
                    (12.0, 44.0),
                    (20.0, 23.0),
                    (30.0, 0.0),
                ],
            ),
            (
                35.0,
                &[
                    (1.0, 100.0),
                    (2.0, 89.0),
                    (3.0, 83.0),
                    (5.0, 75.0),
                    (8.0, 65.0),
                    (12.0, 54.0),
                    (20.0, 35.0),
                    (30.0, 16.0),
                    (39.0, 0.0),
                ],
            ),
            (
                40.0,
                &[
                    (1.0, 100.0),
                    (2.0, 92.0),
                    (3.0, 87.0),
                    (5.0, 79.0),
                    (8.0, 70.0),
                    (12.0, 61.0),
                    (20.0, 45.0),
                    (30.0, 28.0),
                    (45.0, 6.0),
                    (49.0, 0.0),
                ],
            ),
            (
                50.0,
                &[
                    (1.0, 100.0),
                    (2.0, 97.0),
                    (3.0, 93.0),
                    (5.0, 86.0),
                    (8.0, 79.0),
                    (12.0, 71.0),
                    (20.0, 58.0),
                    (30.0, 45.0),
                    (45.0, 28.0),
                    (70.0, 3.0),
                    (73.0, 0.0),
                ],
            ),
            (
                60.0,
                &[
                    (2.0, 100.0),
                    (3.0, 96.0),
                    (5.0, 91.0),
                    (8.0, 85.0),
                    (12.0, 78.0),
                    (20.0, 67.0),
                    (30.0, 57.0),
                    (45.0, 43.0),
                    (70.0, 23.0),
                    (100.0, 1.0),
                    (101.0, 0.0),
                ],
            ),
            (
                80.0,
                &[
                    (4.0, 100.0),
                    (5.0, 97.0),
                    (8.0, 92.0),
                    (12.0, 87.0),
                    (20.0, 79.0),
                    (30.0, 71.0),
                    (45.0, 61.0),
                    (70.0, 47.0),
                    (100.0, 31.0),
                    (140.0, 13.0),
                    (167.0, 0.0),
                ],
            ),
        ],
    },
    Damper {
        id: "SA-SPI-100",
        name: "Irisová regulačná klapka Ø100",
        reference: "Systemair SPI-100 C",
        code: "6750",
        dn: 100.0,
        price: 53.00,
        rows: &[
            (
                35.0,
                &[
                    (0.5, 94.0),
                    (2.0, 76.0),
                    (3.0, 67.0),
                    (5.0, 54.0),
                    (8.0, 38.0),
                    (12.0, 20.0),
                    (17.0, 0.0),
                ],
            ),
            (
                50.0,
                &[
                    (1.0, 94.0),
                    (2.0, 87.0),
                    (3.0, 81.0),
                    (5.0, 71.0),
                    (8.0, 60.0),
                    (12.0, 48.0),
                    (20.0, 27.0),
                    (30.0, 4.0),
                    (32.0, 0.0),
                ],
            ),
            (
                70.0,
                &[
                    (1.0, 100.0),
                    (2.0, 94.0),
                    (3.0, 90.0),
                    (5.0, 83.0),
                    (8.0, 75.0),
                    (12.0, 66.0),
                    (20.0, 52.0),
                    (30.0, 37.0),
                    (45.0, 16.0),
                    (58.0, 0.0),
                ],
            ),
            (
                100.0,
                &[
                    (2.0, 100.0),
                    (3.0, 97.0),
                    (5.0, 92.0),
                    (8.0, 86.0),
                    (12.0, 80.0),
                    (20.0, 70.0),
                    (30.0, 60.0),
                    (45.0, 47.0),
                    (70.0, 28.0),
                    (100.0, 6.0),
                    (108.0, 0.0),
                ],
            ),
        ],
    },
];

/// The damper for a terminal's flow: the smallest whose chart holds it
/// (Ø80 from 25 m³/h, Ø100 past Ø80's 80 m³/h).
pub fn damper_for(q: f64) -> Option<&'static Damper> {
    DAMPERS.iter().find(|d| d.holds(q))
}

/// The setting (%) on one flow's points for a loss `dp`: open below the
/// first, none past the last.
fn row_pct(pts: &[(f64, f64)], dp: f64) -> Option<f64> {
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    if dp <= first.0 {
        return Some(first.1);
    }
    if dp > last.0 + 1e-9 {
        return None;
    }
    let i = pts.windows(2).position(|w| dp <= w[1].0)?;
    let ((d0, p0), (d1, p1)) = (pts[i], pts[i + 1]);
    let k = (dp / d0).ln() / (d1 / d0).ln();
    Some(p0 + (p1 - p0) * k)
}

impl Damper {
    /// Its chart holds this flow.
    pub fn holds(&self, q: f64) -> bool {
        let (lo, hi) = (self.rows[0].0, self.rows[self.rows.len() - 1].0);
        q >= lo - 1e-9 && q <= hi + 1e-9
    }

    /// The two flows of its chart `q` lies between, and how far.
    fn span(&self, q: f64) -> (usize, usize, f64) {
        let r = self.rows;
        let q = q.clamp(r[0].0, r[r.len() - 1].0);
        let i = r
            .windows(2)
            .position(|w| q <= w[1].0)
            .unwrap_or(r.len().saturating_sub(2));
        if r.len() < 2 {
            return (0, 0, 0.0);
        }
        (i, i + 1, (q - r[i].0) / (r[i + 1].0 - r[i].0))
    }

    /// The most it takes at `q`, closed, Pa.
    pub fn most(&self, q: f64) -> f64 {
        let (a, b, k) = self.span(q);
        let end = |i: usize| self.rows[i].1[self.rows[i].1.len() - 1].0;
        (end(a).ln() * (1.0 - k) + end(b).ln() * k).exp()
    }

    /// Its setting (%, to 1) that takes `dp` Pa at `q`; Err with the Pa
    /// it still lacks closed.
    pub fn setting(&self, q: f64, dp: f64) -> Result<f64, f64> {
        let most = self.most(q);
        if dp > most + 1e-9 {
            return Err(dp - most);
        }
        let (a, b, k) = self.span(q);
        // past a flow's own most: closed there
        let pa = row_pct(self.rows[a].1, dp).unwrap_or(0.0);
        let pb = row_pct(self.rows[b].1, dp).unwrap_or(0.0);
        Ok((pa * (1.0 - k) + pb * k).round())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curves_give_the_makers_points_back() {
        for v in VALVES {
            for (s, pts) in v.curves {
                for (q, p) in pts.iter() {
                    assert!(
                        (v.dp(*q, *s) - p).abs() < 1e-6 * p.max(1.0),
                        "{} {s} {q}",
                        v.id
                    );
                }
            }
            // the settings rise, the open one loses least
            assert!(v.curves.windows(2).all(|w| w[0].0 < w[1].0));
            let q = 0.5 * (v.range.0 + v.range.1);
            assert!(v.dp_open(q) < v.dp(q, v.closed()), "{}", v.id);
        }
    }

    #[test]
    fn a_single_point_setting_follows_the_square_law() {
        let v = get("SA-TFF-100-SW").unwrap();
        // 60 m³/h at 20 mm: 68 × (60/120)² = 17 Pa
        assert!((v.dp_open(60.0) - 17.0).abs() < 1e-9);
        // between the 10 and 15 mm settings at 120 m³/h
        let mid = v.dp(120.0, 12.5);
        assert!((mid - (84.0f64 * 76.0).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn the_setting_throttles_what_is_asked() {
        let v = get("SA-EFF-100-SW").unwrap();
        // 60 m³/h: fully open 17 Pa, at 0 mm 44 Pa
        assert_eq!(v.setting(60.0, 10.0), Some(10.0));
        assert_eq!(v.setting(60.0, 44.0), Some(0.0));
        let s = v.setting(60.0, 30.0).unwrap();
        assert!(s > 0.0 && s < 5.0);
        assert!((v.dp(60.0, s) - 30.0).abs() < 0.5);
        // more than the most closed loses: cannot
        assert_eq!(v.setting(60.0, 200.0), None);
        let t = get("SA-TFF-125-SW").unwrap();
        assert_eq!(t.setting(80.0, 15.0), Some(10.0));
    }

    #[test]
    fn a_terminal_finds_its_valve_by_side_and_neck() {
        assert_eq!(of_neck(true, 100.0).unwrap().id, "SA-TFF-100-SW");
        assert_eq!(of_neck(false, 125.0).unwrap().id, "SA-EFF-125-SW");
        assert!(of_neck(true, 90.0).is_none());
    }
    #[test]
    fn a_damper_takes_what_the_valve_cannot() {
        let d = damper_for(25.0).unwrap();
        assert_eq!(d.dn, 80.0);
        assert_eq!(d.setting(25.0, 12.0), Ok(31.0));
        assert_eq!(d.setting(30.0, 12.0), Ok(44.0));
        // between two flows of the chart
        assert_eq!(d.setting(27.5, 12.0), Ok(38.0));
        // more than closed takes: what it lacks
        let short = d.setting(25.0, 30.0).unwrap_err();
        assert!((short - 8.0).abs() < 1e-9);
        assert!(damper_for(20.0).is_none());
        assert_eq!(damper_for(90.0).unwrap().dn, 100.0);
        assert!(damper_for(120.0).is_none());
    }
}
