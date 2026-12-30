//! The summary report: part B of the documentation of a construction
//! (decree 60/2025 Z. z., annex 17), set out in the decree's nine
//! chapters and filled with what the project knows: who and where from
//! the project information, storeys, areas, heights and rooms from the
//! model, the walls' and floors' build-ups from their types. What the
//! model cannot know stands as `[doplniť]` for the designer to write.
//! The decree is Slovak, so is the report.

use creabim_core::{levels, room, ElementKind, Model, OpeningKind, ScheduleCategory};

/// The mark of what the designer still has to write.
pub const FILL: &str = "[doplniť]";

/// One chapter: its heading and its paragraphs. A paragraph starting
/// with `## ` is a heading under it.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub heading: String,
    pub paragraphs: Vec<String>,
}

/// The figures the report takes from the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figures {
    /// Storeys above and below ground (below: more than half of its outer
    /// walls' area under the original ground, STN 73 4301:2021, 5.1.9).
    pub above: usize,
    pub below: usize,
    /// What the walls of the first storey above ground enclose, the
    /// walls with it, m² (measured on a fine grid: within a per cent);
    /// without walls the envelope of its columns ([`crate::openprint`]).
    pub built_up: f64,
    /// All rooms' floor areas, m², and each storey's.
    pub floor_area: f64,
    pub by_storey: Vec<(String, f64, usize)>,
    /// The highest wall top over the project's zero, m.
    pub height: f64,
    pub windows: usize,
    pub doors: usize,
    /// The enclosed volume by STN 73 4055, m³: Op = Oz + Os + Ov + Ot
    /// and the partial volumes ([`crate::cubature`]).
    pub volume: f64,
    /// Its parts.
    pub cubature: Cubature,
    /// The buildings that stand on the plot already, m² (less what the
    /// building itself covers of them).
    pub existing: f64,
    /// Hard landscape of the plot, m² ([`crate::plotshare`]).
    pub paved: f64,
    /// How much of it lies under a building on columns or an existing
    /// one, so counted in `built_up` or `existing` already, m².
    pub paved_under: f64,
    /// What of the built-up area are roofed parts on columns beside the
    /// walls, m².
    pub porches: f64,
    /// Hard landscape drawn outside the plot, counted in none of its
    /// figures, m², and the parcels it lies on.
    pub paved_elsewhere: f64,
    pub paved_on: Vec<String>,
    /// The plot's area from the project information, m².
    pub plot: Option<f64>,
    /// The ground at the building against the project's zero, m: its
    /// lowest and highest height at the corners of the ground storey.
    pub ground: Option<(f64, f64)>,
}

impl Figures {
    /// The ground built on or paved, each square metre once, m².
    pub fn covered(&self) -> f64 {
        self.built_total() + (self.paved - self.paved_under).max(0.0)
    }

    /// The building and the existing ones on its plot, m².
    pub fn built_total(&self) -> f64 {
        self.built_up + self.existing
    }

    /// Built-up area over the plot's (index zastavanosti).
    pub fn coverage(&self) -> Option<f64> {
        self.plot
            .filter(|p| *p > 0.0)
            .map(|p| self.built_total() / p)
    }

    /// What of the plot stays green: not built on, not paved.
    pub fn green(&self) -> Option<f64> {
        self.plot
            .filter(|p| *p > 0.0)
            .map(|p| (p - self.covered()).max(0.0) / p)
    }
}

/// The ground at the building against the project's zero: the lowest
/// and highest height of the terrain at the ends of the ground storey's
/// walls (of its columns where it has no walls). None without a terrain
/// under them.
pub fn ground_at_building(model: &Model) -> Option<(f64, f64)> {
    use creabim_core::site::{surface_height, SiteForm};
    let walls: Vec<&creabim_core::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) => Some(w),
            _ => None,
        })
        .collect();
    let ground = levels::sorted(model)
        .into_iter()
        .filter(|(id, ..)| walls.iter().any(|w| w.level == *id))
        .find(|(id, ..)| !levels::underground(model, *id))
        .map(|l| l.0);
    let at: Vec<glam::DVec2> = match ground {
        Some(ground) => walls
            .iter()
            .filter(|w| w.level == ground)
            .flat_map(|w| [w.start, w.end])
            .collect(),
        None => open_print(model)?.corners(),
    };
    let mut range: Option<(f64, f64)> = None;
    for e in model.iter() {
        let ElementKind::Site(s) = &e.kind else {
            continue;
        };
        let SiteForm::Terrain {
            boundary,
            top,
            points,
            ..
        } = &s.form
        else {
            continue;
        };
        let base = model.level(s.level).map_or(0.0, |l| l.elevation);
        for &p in &at {
            if !creabim_core::polygon::contains(boundary, p) {
                continue;
            }
            let z = base + surface_height(*top, points, p);
            range = Some(range.map_or((z, z), |(lo, hi)| (lo.min(z), hi.max(z))));
        }
    }
    range
}

pub use crate::cubature::{cubature, Cubature};

pub fn figures(model: &Model) -> Figures {
    let mut f = Figures::default();
    let walls: Vec<&creabim_core::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) => Some(w),
            _ => None,
        })
        .collect();
    // the storeys are the levels with rooms: a level of foundations
    // with only its plinth walls is no storey below ground (RD Baláž,
    // 2026-12-05); a model without rooms counts the levels with walls
    let with_rooms: Vec<creabim_core::ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) => Some(r.level),
            _ => None,
        })
        .collect();
    let storeys: Vec<_> = levels::sorted(model)
        .into_iter()
        .filter(|(id, ..)| {
            if with_rooms.is_empty() {
                walls.iter().any(|w| w.level == *id)
            } else {
                with_rooms.contains(id)
            }
        })
        .collect();
    for (id, name, l) in &storeys {
        if levels::underground(model, *id) {
            f.below += 1;
        } else {
            f.above += 1;
        }
        let (mut area, mut n) = (0.0, 0);
        for e in model.iter() {
            let ElementKind::Room(r) = &e.kind else {
                continue;
            };
            if r.level != *id {
                continue;
            }
            if let Some(s) = room::shape(model, e.id) {
                area += room::bare_area(model, r, &s);
                n += 1;
            }
        }
        f.floor_area += area;
        f.by_storey.push((creabim_core::words::tr(name), area, n));
        let here: Vec<&creabim_core::Wall> =
            walls.iter().filter(|w| w.level == *id).copied().collect();
        for w in &here {
            f.height = f.height.max(l.elevation + w.base_offset + w.height);
        }
    }
    let print = crate::groundprint::GroundPrint::of(model);
    f.built_up = print.as_ref().map_or(0.0, |p| p.area());
    f.porches = print.as_ref().map_or(0.0, |p| p.porches());
    f.cubature = cubature(model);
    f.volume = f.cubature.total();
    let standing = crate::existing::on_plot(model);
    let plot = crate::plotshare::Plot::of(model);
    f.existing = existing_area(&standing, print.as_ref(), &plot);
    let outlines: Vec<Vec<glam::DVec2>> = standing.into_iter().map(|b| b.0).collect();
    for e in model.iter() {
        if let ElementKind::Site(s) = &e.kind {
            if let creabim_core::site::SiteForm::Area {
                boundary,
                holes,
                on_plot,
                ..
            } = &s.form
            {
                let share = plot.share(boundary, holes, *on_plot);
                f.paved += share.counted;
                f.paved_elsewhere += share.elsewhere;
                for n in share.on {
                    if !f.paved_on.contains(&n) {
                        f.paved_on.push(n);
                    }
                }
                let mut under = plot.counted_in(boundary, holes, *on_plot, &outlines);
                if let Some(o) = &print {
                    let mut with: Vec<&[glam::DVec2]> = vec![boundary];
                    with.extend(holes.iter().map(|h| h.as_slice()));
                    under += o.area_in(&with, |f| f[0] && !f[1..].iter().any(|x| *x));
                }
                f.paved_under += under.min(share.counted);
            }
        }
    }
    f.plot = model.project_info().and_then(|p| p.1.plot_area);
    f.ground = ground_at_building(model);
    for e in model.iter() {
        if let ElementKind::Opening(o) = &e.kind {
            match o.kind {
                OpeningKind::Window => f.windows += 1,
                OpeningKind::Door => f.doors += 1,
                _ => {}
            }
        }
    }
    f
}

/// What the existing buildings cover of the plot, m²: each square metre
/// once, none the building itself stands on (its own `built_up`), and
/// none on another parcel (George 2026-12-30: the investor's old house
/// next to the plot of the new one counted in the new one's index).
fn existing_area(
    standing: &[(Vec<glam::DVec2>, Vec<Vec<glam::DVec2>>)],
    print: Option<&crate::groundprint::GroundPrint>,
    plot: &crate::plotshare::Plot,
) -> f64 {
    if standing.is_empty() {
        return 0.0;
    }
    // every outline with its courtyards after it
    let mut polys: Vec<&[glam::DVec2]> = vec![];
    let mut spans = vec![];
    for (b, holes) in standing {
        let at = polys.len();
        polys.push(b);
        polys.extend(holes.iter().map(|h| h.as_slice()));
        spans.push((at, polys.len()));
    }
    let in_any = |f: &dyn Fn(usize) -> bool| {
        spans
            .iter()
            .any(|&(at, end)| f(at) && !(at + 1..end).any(f))
    };
    let (parcels, inside) = plot.limits();
    let n = polys.len();
    let mut with: Vec<&[glam::DVec2]> = polys.clone();
    with.extend(parcels);
    let counts = |f: &[bool]| in_any(&|k| f[k]) && f[n..].iter().any(|x| *x) == inside;
    let all = crate::openprint::area_where(&with, counts);
    let shared = print.map_or(0.0, |p| p.area_in(&with, counts));
    (all - shared).max(0.0)
}

/// What a storey's walls enclose, themselves with it, as cells of a
/// grid on the plan: its outline at the outer faces of its walls.
pub struct Footprint {
    lo: glam::DVec2,
    cell: f64,
    nx: usize,
    ny: usize,
    inside: Vec<bool>,
    /// The cells of the walls themselves, their ends squared; none for
    /// what columns cover.
    wall: Vec<bool>,
}

impl Footprint {
    pub fn area(&self) -> f64 {
        self.inside.iter().filter(|c| **c).count() as f64 * self.cell * self.cell
    }

    /// The middle of every cell inside, with the cell's area.
    pub fn cells(&self) -> impl Iterator<Item = glam::DVec2> + '_ {
        self.inside
            .iter()
            .enumerate()
            .filter(|c| *c.1)
            .map(|(k, _)| {
                self.lo
                    + glam::DVec2::new((k % self.nx) as f64 + 0.5, (k / self.nx) as f64 + 0.5)
                        * self.cell
            })
    }

    /// The number of every cell inside, with its middle.
    pub(crate) fn indexed(&self) -> impl Iterator<Item = (usize, glam::DVec2)> + '_ {
        (0..self.inside.len()).filter(|k| self.inside[*k]).map(|k| {
            let at = glam::DVec2::new((k % self.nx) as f64 + 0.5, (k / self.nx) as f64 + 0.5);
            (k, self.lo + at * self.cell)
        })
    }

    /// Its grid: the low corner, the cell and how many along x and y.
    pub(crate) fn grid(&self) -> (glam::DVec2, f64, usize, usize) {
        (self.lo, self.cell, self.nx, self.ny)
    }

    /// The low and high corner of its grid.
    pub(crate) fn bounds(&self) -> (glam::DVec2, glam::DVec2) {
        let size = glam::DVec2::new(self.nx as f64, self.ny as f64) * self.cell;
        (self.lo, self.lo + size)
    }

    /// Does `p` lie on it?
    pub(crate) fn contains(&self, p: glam::DVec2) -> bool {
        let q = (p - self.lo) / self.cell;
        if q.x < 0.0 || q.y < 0.0 {
            return false;
        }
        let (i, j) = (q.x as usize, q.y as usize);
        i < self.nx && j < self.ny && self.inside[j * self.nx + i]
    }

    /// What an open building's columns cover.
    pub(crate) fn of_open(open: &crate::openprint::OpenPrint) -> Option<Footprint> {
        let corners = open.corners();
        let first = *corners.first()?;
        let (lo, hi) = corners
            .iter()
            .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let size = hi - lo;
        let cell = (size.max_element() / 1500.0).max(0.01);
        let nx = (size.x / cell).ceil() as usize + 1;
        let ny = (size.y / cell).ceil() as usize + 1;
        let mut fp = Footprint {
            lo,
            cell,
            nx,
            ny,
            inside: vec![true; nx * ny],
            wall: vec![],
        };
        let inside = fp.indexed().map(|(_, p)| open.covers(p)).collect();
        fp.inside = inside;
        Some(fp)
    }

    /// Without the bits of the walls' squared ends that stick out past
    /// `walls`, their true outlines, into the open.
    pub(crate) fn trimmed(mut self, walls: &[Vec<glam::DVec2>]) -> Footprint {
        let boxes: Vec<(glam::DVec2, glam::DVec2, &Vec<glam::DVec2>)> = walls
            .iter()
            .filter(|w| !w.is_empty())
            .map(|w| {
                let (lo, hi) = w
                    .iter()
                    .fold((w[0], w[0]), |(l, h), p| (l.min(*p), h.max(*p)));
                (lo, hi, w)
            })
            .collect();
        let extra: Vec<bool> = (0..self.wall.len())
            .map(|k| {
                self.wall[k] && {
                    let at =
                        glam::DVec2::new((k % self.nx) as f64 + 0.5, (k / self.nx) as f64 + 0.5);
                    let p = self.lo + at * self.cell;
                    !boxes.iter().any(|(lo, hi, w)| {
                        p.cmpge(*lo).all()
                            && p.cmple(*hi).all()
                            && creabim_core::polygon::contains(w, p)
                    })
                }
            })
            .collect();
        let near = |k: usize| {
            let (i, j) = (k % self.nx, k / self.nx);
            [
                (i > 0).then(|| k - 1),
                (i + 1 < self.nx).then_some(k + 1),
                (j > 0).then(|| k - self.nx),
                (j + 1 < self.ny).then_some(k + self.nx),
            ]
        };
        let mut stack: Vec<usize> = (0..extra.len())
            .filter(|k| {
                extra[*k]
                    && near(*k)
                        .into_iter()
                        .flatten()
                        .any(|n| !self.inside[n] && !self.wall[n])
            })
            .collect();
        for k in &stack {
            self.inside[*k] = false;
        }
        while let Some(k) = stack.pop() {
            for n in near(k).into_iter().flatten() {
                if extra[n] && self.inside[n] {
                    self.inside[n] = false;
                    stack.push(n);
                }
            }
        }
        self
    }

    pub fn cell_area(&self) -> f64 {
        self.cell * self.cell
    }

    pub(crate) fn of(walls: &[&creabim_core::Wall]) -> Option<Footprint> {
        let first = walls.first()?;
        let (lo, hi) = walls
            .iter()
            .flat_map(|w| [w.start, w.end])
            .fold((first.start, first.start), |(lo, hi), p| {
                (lo.min(p), hi.max(p))
            });
        let thick = walls.iter().map(|w| w.thickness).fold(0.0, f64::max);
        let (lo, hi) = (lo - thick - 0.2, hi + thick + 0.2);
        let size = hi - lo;
        let cell = (size.max_element() / 3000.0).max(0.01);
        let (nx, ny) = (
            (size.x / cell).ceil() as usize + 1,
            (size.y / cell).ceil() as usize + 1,
        );
        // 0 open, 1 wall, 2 reached from outside
        let mut grid = vec![0u8; nx * ny];
        for w in walls {
            let half = w.thickness / 2.0;
            let (a, b) = (w.start, w.end);
            let d = b - a;
            let len2 = d.length_squared().max(1e-12);
            let (wlo, whi) = (a.min(b) - half, a.max(b) + half);
            let ix = |x: f64| (((x - lo.x) / cell).floor().max(0.0) as usize).min(nx - 1);
            let iy = |y: f64| (((y - lo.y) / cell).floor().max(0.0) as usize).min(ny - 1);
            for j in iy(wlo.y)..=iy(whi.y) {
                for i in ix(wlo.x)..=ix(whi.x) {
                    let p = lo + glam::DVec2::new(i as f64 + 0.5, j as f64 + 0.5) * cell;
                    let t = ((p - a).dot(d) / len2).clamp(0.0, 1.0);
                    // square ends: half a thickness along too
                    let q = p - (a + d * t);
                    let along = q.dot(d) / len2.sqrt();
                    let across = (q - d / len2.sqrt() * along).length();
                    if across <= half && along.abs() <= half {
                        grid[j * nx + i] = 1;
                    }
                }
            }
        }
        let mut stack = vec![0usize];
        grid[0] = 2;
        while let Some(k) = stack.pop() {
            let (i, j) = (k % nx, k / nx);
            let mut go = |i: usize, j: usize| {
                let k = j * nx + i;
                if grid[k] == 0 {
                    grid[k] = 2;
                    stack.push(k);
                }
            };
            if i > 0 {
                go(i - 1, j);
            }
            if i + 1 < nx {
                go(i + 1, j);
            }
            if j > 0 {
                go(i, j - 1);
            }
            if j + 1 < ny {
                go(i, j + 1);
            }
        }
        Some(Footprint {
            lo,
            cell,
            nx,
            ny,
            inside: grid.iter().map(|c| *c != 2).collect(),
            wall: grid.iter().map(|c| *c == 1).collect(),
        })
    }
}

/// The partial enclosed volumes as the reports name them.
fn extra_words(what: crate::cubature::Extra) -> &'static str {
    use crate::cubature::Extra;
    match what {
        Extra::Balconies => "balkóny a pavlače",
        Extra::Canopies => "presahy strechy nad 1 m",
        Extra::Porches => "verandy a otvorené prístavky",
        Extra::Terraces => "terasy",
        Extra::Steps => "predložené schody",
        Extra::Ramps => "rampy",
    }
}

fn m2(v: f64) -> String {
    format!("{v:.2} m²").replace('.', ",")
}

/// The build-ups of the model's layered walls, floors and roofs: each
/// type in use once, "name: layers".
pub fn build_ups(model: &Model) -> Vec<String> {
    let mut seen = vec![];
    let mut out = vec![];
    for e in model.iter() {
        if !matches!(
            e.kind,
            ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_)
        ) {
            continue;
        }
        let Some((t, a)) = creabim_core::assembly_of(model, e) else {
            continue;
        };
        if seen.contains(&t.id) {
            continue;
        }
        seen.push(t.id);
        out.push(format!("{}: {}", t.name, a.summary(model)));
    }
    out
}

/// The report of `model`, chapter by chapter.
pub fn report(model: &Model) -> Vec<Chapter> {
    let info = model
        .project_info()
        .map(|p| p.1.clone())
        .unwrap_or_default();
    let f = figures(model);
    let or_fill = |s: &str| {
        if s.trim().is_empty() {
            FILL.to_string()
        } else {
            s.trim().to_string()
        }
    };
    let line = |label: &str, value: &str| format!("{label}: {}", or_fill(value));
    let name = if info.name.trim().is_empty() {
        &info.building_name
    } else {
        &info.name
    };
    let chapter = |heading: &str, paragraphs: Vec<String>| Chapter {
        heading: heading.to_string(),
        paragraphs,
    };
    let mut out = vec![];

    out.push(chapter(
        "1. Identifikačné údaje",
        vec![
            "## 1.1 Stavba".into(),
            line("ID stavby", ""),
            line("Názov stavby", name),
            line("Miesto stavby", &info.address),
            line("Katastrálne územie", &info.cadastre),
            line("Parcelné čísla stavebných pozemkov", &info.parcels),
            line("List vlastníctva", ""),
            line("Identifikačný kód a typ stavby", ""),
            format!("Charakter stavby: nová stavba / zmena dokončenej stavby {FILL}"),
            format!("Trvalosť stavby: trvalá {FILL}"),
            line("Stupeň dokumentácie", &info.status),
            line("Dátum", &info.issue_date),
            "## 1.2 Stavebník".into(),
            line("Stavebník", &info.client),
            line("Vzťah k pozemkom a k existujúcim stavbám", ""),
            "## 1.3 Projektant".into(),
            line("Generálny projektant", &info.architect),
            line("Zodpovedný projektant", &info.designer),
            line("Vypracoval", &info.drawn_by),
            line("Projektanti jednotlivých častí", ""),
        ],
    ));

    let mut storeys = vec![];
    if f.above > 0 {
        storeys.push(format!("{} nadzemné", f.above));
    }
    if f.below > 0 {
        storeys.push(format!("{} podzemné", f.below));
    }
    out.push(chapter(
        "2. Údaje o stavbe a jej prevádzke",
        vec![
            line("Účel stavby", &info.building_use),
            line("Počet podlaží", &storeys.join(", ")),
            format!("Počet bytov a ich veľkosť: {FILL}"),
            format!("Prevádzka stavby a jej zariadenia: {FILL}"),
        ],
    ));

    out.push(chapter(
        "3. Súlad s územným plánom a s rozhodnutím o stavebnom zámere",
        vec![
            format!("Územnoplánovacia dokumentácia a súlad s jej záväznou časťou: {FILL}"),
            format!(
                "Rozhodnutie o stavebnom zámere (číslo, dátum vydania a právoplatnosti): {FILL}"
            ),
            format!("Splnenie podmienok rozhodnutia a odchýlky od stavebného zámeru: {FILL}"),
        ],
    ));

    out.push(chapter(
        "4. Východiskové podklady a prieskumy",
        vec![
            format!("Geodetické zameranie územia: {FILL}"),
            "Katastrálna mapa a údaje katastra nehnuteľností.".into(),
            format!("Ďalšie podklady a prieskumy (inžinierskogeologický, radónový, vyjadrenia správcov sietí): {FILL}"),
        ],
    ));

    out.push(chapter(
        "5. Členenie stavby",
        vec![
            format!("S01 {}", or_fill(name)),
            format!("Ďalšie stavebné objekty a prevádzkové súbory (prípojky, spevnené plochy, oplotenie): {FILL}"),
            format!("Zmeny oproti stavebnému zámeru a ich odôvodnenie: {FILL}"),
        ],
    ));

    let mut capacity = vec![
        format!(
            "Zastavaná plocha ({} z modelu): {}",
            if open_print(model).is_some() {
                "obrys po vonkajšom líci stĺpov"
            } else if f.porches > 0.005 {
                "obrys stien 1. NP a prestrešených častí po vonkajšom líci stĺpov"
            } else {
                "obrys stien 1. NP"
            },
            m2(f.built_up)
        ),
        if f.existing > 0.0 {
            format!(
                "Jestvujúce stavby na pozemku: {}, zastavaná plocha spolu: {}",
                m2(f.existing),
                m2(f.built_total())
            )
        } else {
            String::new()
        },
        match f.plot {
            Some(p) => format!("Plocha pozemku (z katastra): {}", m2(p)),
            None => format!("Plocha pozemku (z katastra): {FILL}"),
        },
        if f.paved_under > 0.005 {
            format!(
                "Spevnené plochy: {} (z toho pod stavbou {})",
                m2(f.paved),
                m2(f.paved_under)
            )
        } else {
            format!("Spevnené plochy: {}", m2(f.paved))
        },
        match (f.coverage(), f.green()) {
            (Some(c), Some(g)) => format!(
                "Index zastavanosti: {}, koeficient zelene: {}",
                format!("{c:.2}").replace('.', ","),
                format!("{g:.2}").replace('.', ",")
            ),
            _ => format!("Index zastavanosti a koeficient zelene: {FILL} (chýba plocha pozemku)"),
        },
        format!("Podlahová plocha miestností spolu: {}", m2(f.floor_area)),
    ];
    capacity.retain(|l| !l.is_empty());
    for (name, area, rooms) in &f.by_storey {
        capacity.push(format!("{name}: {}, miestností: {rooms}", m2(*area)));
    }
    capacity.extend([
        format!(
            "Výška stavby nad ±0,000 (najvyššia koruna steny): {} m",
            format!("{:.2}", f.height).replace('.', ",")
        ),
        format!(
            "±0,000 = {} m n. m.",
            format!("{:.2}", info.elevation).replace('.', ",")
        ),
        match f.ground {
            Some((lo, hi)) => {
                let s = |v: f64| format!("{v:+.2}").replace('.', ",").replace('-', "−");
                if (hi - lo).abs() < 0.005 {
                    format!(
                        "Osadenie stavby: terén pri objekte {} m voči ±0,000 ({} m n. m.)",
                        s(lo),
                        format!("{:.2}", info.elevation + lo).replace('.', ",")
                    )
                } else {
                    format!(
                        "Osadenie stavby: terén pri objekte {} až {} m voči ±0,000 ({} až {} m n. m.)",
                        s(lo),
                        s(hi),
                        format!("{:.2}", info.elevation + lo).replace('.', ","),
                        format!("{:.2}", info.elevation + hi).replace('.', ",")
                    )
                }
            }
            None => format!("Osadenie stavby voči terénu: {FILL} (v modeli nie je terén pod stavbou)"),
        },
        match crate::firezones::fire_height(model) {
            Some(h) => format!(
                "Požiarna výška stavby: {} m (nadzemné požiarne podlažia: {}, podzemné: {}{})",
                format!("{:.2}", h.height).replace('.', ","),
                h.above,
                h.below,
                if h.ground.is_some() {
                    ""
                } else {
                    "; bez terénu v modeli, terén uvažovaný na ±0,000"
                }
            ),
            None => format!("Požiarna výška stavby: {FILL}"),
        },
        {
            let rooms = crate::occupancy::rooms(model);
            match crate::occupancy::table(model) {
                Some(t) if !rooms.is_empty() => {
                    let (zones, total) = crate::occupancy::by_zone(&rooms);
                    let open = rooms.iter().filter(|r| r.persons.is_none()).count();
                    format!(
                        "Obsadenie stavby osobami: {total} osôb v {} požiarnych úsekoch podľa {} ({}{}{})",
                        zones.len(),
                        t.norm,
                        t.edition,
                        if t.changed.is_empty() {
                            ""
                        } else {
                            "; hodnoty tabuľky boli ručne zmenené"
                        },
                        if open == 0 {
                            String::new()
                        } else {
                            format!("; {open} miestností bez určeného počtu")
                        }
                    )
                }
                _ => format!("Obsadenie stavby osobami: {FILL}"),
            }
        },
        {
            let m3 = |v: f64| format!("{v:.1} m³").replace('.', ",");
            let c = &f.cubature;
            format!(
                "Obostavaný priestor podľa STN 73 4055: Op = Oz + Os + Ov + Ot = {} + {} + {} + {} = {} (základy, spodná časť, vrchná časť, zastrešenie)",
                m3(c.foundations),
                m3(c.lower),
                m3(c.upper),
                m3(c.roofing),
                m3(c.basic())
            ) + &if c.extras.is_empty() {
                String::new()
            } else {
                let parts: Vec<String> = c
                    .extras
                    .iter()
                    .map(|(what, v)| format!("{} {}", extra_words(*what), m3(*v)))
                    .collect();
                format!(
                    "; dopĺňajúce časti: {}; obostavaný priestor spolu {}",
                    parts.join(", "),
                    m3(c.total())
                )
            }
        },
        format!(
            "Potreba tepla a energií, pitnej a úžitkovej vody, množstvo odpadových vôd: {FILL}"
        ),
    ]);
    out.push(chapter("6. Kapacitné údaje a bilancie", capacity));

    let mut body = vec![
        format!("Urbanistické a architektonické riešenie stavby a jej okolia: {FILL}"),
        "## Stavebné riešenie".into(),
    ];
    let ups = build_ups(model);
    if ups.is_empty() {
        body.push(format!("Skladby stien, podláh a strechy: {FILL}"));
    } else {
        body.push("Skladby konštrukcií podľa modelu:".into());
        body.extend(ups);
    }
    body.push(format!(
        "Výplne otvorov: okná {} ks, dvere {} ks, podrobne vo výpisoch okien a dverí.",
        f.windows, f.doors
    ));
    body.extend([
        "## Technické vybavenie a napojenie na siete".into(),
        format!("Vodovod, kanalizácia, vykurovanie, vetranie, plyn, elektroinštalácia a ich prípojky: {FILL}"),
        "## Ďalšie údaje".into(),
        format!("Parkovanie a dopravné napojenie: {FILL}"),
        format!("Bezbariérové užívanie: {FILL}"),
        format!("Úpravy terénu a zelene, nakladanie so zrážkovými vodami: {FILL}"),
        format!("Postup výstavby a bezpečnosť a ochrana zdravia pri práci: {FILL}"),
    ]);
    out.push(chapter("7. Popis stavby", body));

    out.push(chapter(
        "8. Vplyv stavby na životné prostredie a chránené záujmy",
        vec![
            format!("Chránené územia a ochranné pásma: {FILL}"),
            format!("Nakladanie s odpadmi počas výstavby a užívania stavby: {FILL}"),
        ],
    ));

    out.push(chapter(
        "9. Predpokladané náklady stavby",
        vec![
            format!("Celkové náklady stavby: {FILL}"),
            format!("Spôsob financovania (pri verejných zdrojoch): {FILL}"),
        ],
    ));
    out
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The report as the files of a Word document (.docx), each with its
/// name in the zip: headings in Word's own heading styles, so the text
/// is edited and its contents listed as in any other.
pub fn docx_files(title: &str, chapters: &[Chapter]) -> Vec<(String, Vec<u8>)> {
    let para = |style: &str, text: &str| {
        let style = if style.is_empty() {
            String::new()
        } else {
            format!("<w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>")
        };
        format!(
            "<w:p>{style}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            xml(text)
        )
    };
    let mut body = para("Title", title);
    for c in chapters {
        body += &para("Heading1", &c.heading);
        for p in &c.paragraphs {
            body += &match p.strip_prefix("## ") {
                Some(h) => para("Heading2", h),
                None => para("", p),
            };
        }
    }
    let ns = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    let document = format!(
        "{head}<w:document {ns}><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
         <w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" w:left=\"1417\" \
         w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let style = |id: &str, name: &str, size: u32, bold: bool, before: u32| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>\
             <w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/>\
             <w:pPr><w:keepNext/><w:spacing w:before=\"{before}\" w:after=\"120\"/></w:pPr>\
             <w:rPr>{}<w:sz w:val=\"{size}\"/></w:rPr></w:style>",
            if bold { "<w:b/>" } else { "" }
        )
    };
    let styles = format!(
        "{head}<w:styles {ns}><w:docDefaults><w:rPrDefault><w:rPr>\
         <w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:cs=\"Arial\"/><w:sz w:val=\"22\"/>\
         <w:lang w:val=\"sk-SK\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>\
         <w:spacing w:after=\"100\"/></w:pPr></w:pPrDefault></w:docDefaults>\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">\
         <w:name w:val=\"Normal\"/><w:qFormat/></w:style>{}{}{}</w:styles>",
        style("Title", "Title", 36, true, 0),
        style("Heading1", "heading 1", 28, true, 360),
        style("Heading2", "heading 2", 24, true, 200),
    );
    let types = format!(
        "{head}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
         <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
         </Types>"
    );
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rels = format!(
        "{head}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
    );
    let doc_rels = format!(
        "{head}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"{rel}/styles\" Target=\"styles.xml\"/></Relationships>"
    );
    vec![
        ("[Content_Types].xml".into(), types.into_bytes()),
        ("_rels/.rels".into(), rels.into_bytes()),
        ("word/document.xml".into(), document.into_bytes()),
        ("word/styles.xml".into(), styles.into_bytes()),
        ("word/_rels/document.xml.rels".into(), doc_rels.into_bytes()),
    ]
}

/// The report as a Word document (.docx), ready to write to a file.
pub fn docx(title: &str, chapters: &[Chapter]) -> Vec<u8> {
    crate::raster::zip(&docx_files(title, chapters))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_has_the_decrees_nine_chapters_filled_from_the_model() {
        let m = creabim_core::sample::sample_house();
        let r = report(&m);
        assert_eq!(r.len(), 9);
        assert!(r[0].heading.starts_with("1. "));
        let f = figures(&m);
        assert!(f.above >= 1 && f.height > 2.0, "{f:?}");
        assert!(f.windows + f.doors > 0);
        // a 6 x 4 m box of 0.3 m walls on their centre lines: 6.3 x 4.3 m
        let p = glam::DVec2::new;
        let level = creabim_core::Element::new(
            "1. NP",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let c = [p(0.0, 0.0), p(6.0, 0.0), p(6.0, 4.0), p(0.0, 4.0)];
        let walls = (0..4).map(|i| {
            let w = creabim_core::Wall::new(l, c[i], c[(i + 1) % 4], 0.3, 3.0);
            creabim_core::Element::new("Wall", ElementKind::Wall(w))
        });
        let m = Model::from_elements(std::iter::once(level).chain(walls)).unwrap();
        let area = figures(&m).built_up;
        assert!((area - 6.3 * 4.3).abs() < 1e-6, "{area}");
        // what the model cannot know is left to fill
        assert!(r[8].paragraphs.iter().all(|p| p.contains(FILL)));
        let files = docx_files("B Súhrnná správa", &r);
        let doc = files.iter().find(|f| f.0 == "word/document.xml").unwrap();
        let text = String::from_utf8(doc.1.clone()).unwrap();
        assert!(text.contains("Heading1") && text.contains("Identifikačné údaje"));
        assert!(!text.contains("## "));
    }
}

/// The rooms' living and usable areas as the room legends count them, m².
pub fn living_and_usable(model: &Model) -> (f64, f64) {
    let under = crate::roomlegend::Undersides::of(model);
    let (mut living, mut usable) = (0.0, 0.0);
    for e in model.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        let a = crate::roomlegend::counted_area(model, &under, r);
        if !room::is_open_air(&e.name, r) {
            usable += a;
        }
        if room::counts_as_living(&e.name, r, a) {
            living += a;
        }
    }
    (living, usable)
}

/// The usable area of all rooms, m².
pub fn usable_area(model: &Model) -> f64 {
    living_and_usable(model).1
}

/// The building's figures as a table: built-up area, living and usable
/// area, the parts of the enclosed volume by STN 73 4055 and Op under
/// them.
pub fn figures_schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    use creabim_core::words::tr;
    let c = cubature(model);
    let built = figures_built_up(model);
    let (living, usable) = living_and_usable(model);
    let num = crate::sitetables::num;
    let m3 = |v: f64| format!("{} m³", num(v, 2));
    let m2 = |v: f64| format!("{} m²", num(v, 2));
    let row = |what: &str, value: String| Row {
        id: creabim_core::ElementId::NIL,
        group: false,
        cells: vec![tr(what), value],
    };
    let mut rows = vec![
        row("Built-up area", m2(built)),
        row("Living area", m2(living)),
        row("Usable area", m2(usable)),
        row("Enclosed volume of the foundations Oz", m3(c.foundations)),
        row("Enclosed volume of the lower part Os", m3(c.lower)),
        row("Enclosed volume of the upper part Ov", m3(c.upper)),
        row("Enclosed volume of the roofing Ot", m3(c.roofing)),
    ];
    let mut totals = vec![tr("Enclosed volume Op = Oz + Os + Ov + Ot"), m3(c.basic())];
    if !c.extras.is_empty() {
        rows.push(row(
            "Basic enclosed volume Op = Oz + Os + Ov + Ot",
            m3(c.basic()),
        ));
        rows.extend(c.extras.iter().map(|(what, v)| row(what.label(), m3(*v))));
        totals = vec![tr("Enclosed volume with the partial ones"), m3(c.total())];
    }
    Schedule {
        category: ScheduleCategory::EnclosedVolume,
        columns: vec![
            Column {
                title: "Figure",
                field: None,
                width: 70.0,
                numeric: false,
                align: None,
            },
            Column {
                title: "Value",
                field: None,
                width: 30.0,
                numeric: true,
                align: None,
            },
        ],
        listed: rows.len(),
        rows,
        totals,
        above_totals: vec![],
    }
}

/// The first storey above ground (1. NP) that has walls.
pub(crate) fn first_walled(model: &Model) -> Option<creabim_core::ElementId> {
    levels::sorted(model)
        .into_iter()
        .map(|l| l.0)
        .filter(|id| {
            model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Wall(w) if w.level == *id))
        })
        .find(|id| room::storey_number(model, *id) >= 1)
}

/// What a building without walls above ground covers by its columns: a
/// steel shelter, an open hall. None for a building with walls.
pub fn open_print(model: &Model) -> Option<crate::openprint::OpenPrint> {
    if first_walled(model).is_some() {
        return None;
    }
    crate::openprint::of_columns(model)
}

/// The outer size of the first storey above ground, m: the width and
/// depth of what its walls enclose, at their outer faces, along the
/// plan's axes; without walls the outer size of its columns.
pub fn ground_extent(model: &Model) -> Option<(f64, f64)> {
    if let Some(open) = open_print(model) {
        return open.extent();
    }
    let walls: Vec<&creabim_core::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) => Some(w),
            _ => None,
        })
        .collect();
    let first = first_walled(model)?;
    let here: Vec<&creabim_core::Wall> =
        walls.iter().filter(|w| w.level == first).copied().collect();
    let fp = Footprint::of(&here)?;
    let half = fp.cell / 2.0;
    let (lo, hi) = fp.cells().fold(
        (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(p), hi.max(p)),
    );
    (hi.x >= lo.x).then_some((hi.x - lo.x + 2.0 * half, hi.y - lo.y + 2.0 * half))
}

/// The built-up area: what the walls of the first storey above ground
/// (1. NP) enclose, the walls with it, and its roofed parts on columns,
/// or, without walls, the envelope of its columns, m².
fn figures_built_up(model: &Model) -> f64 {
    crate::groundprint::GroundPrint::of(model).map_or(0.0, |p| p.area())
}

#[cfg(test)]
mod cubature_tests {
    use super::*;

    /// Op is the four parts of STN 73 4055 summed. A house without a
    /// cellar has no lower part, its foundations end at the waterproofing
    /// and its roof stands on the top walls.
    #[test]
    fn the_enclosed_volume_is_its_four_parts() {
        let m = creabim_core::starter::starter_house();
        let c = cubature(&m);
        assert!(
            c.foundations > 1.0 && c.lower == 0.0 && c.upper > 100.0 && c.roofing > 10.0,
            "{c:?}"
        );
        assert!((c.basic() - (c.foundations + c.lower + c.upper + c.roofing)).abs() < 1e-9);
        // its terrace under the posts is a partial volume beside them
        assert!(!c.extras.is_empty() && c.total() > c.basic());
        let t = figures_schedule(&m);
        assert_eq!(t.rows.len(), 7 + 1 + c.extras.len());
        assert!(t.totals[1].starts_with(&format!("{:.2}", c.total())));
        // a house without footings or roof: only its storeys
        let s = creabim_core::sample::sample_house();
        let c = cubature(&s);
        assert_eq!((c.foundations, c.lower, c.roofing), (0.0, 0.0, 0.0));
        assert!(c.upper > 0.0);
    }
}
