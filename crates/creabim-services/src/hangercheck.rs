//! Posúdenie trámových papúč (George 2026-12-19): each hanger's design
//! force against its capacity by ETA-06/0270.
//!
//! R_d = kmod · R_k / γM (3.4 of the ETA: the nails' capacity is timber's,
//! kmod by the load's duration and the service class, γM of connections
//! from the project's tables, STN EN 1995-1-1 + NA tab. 2.3). The forces
//! come from our own calculations: a floor's joist from the load take-down
//! (its end's reaction, the combination with the imposed load and the one
//! of the permanent load alone), a trimmer of the krov from the roof check
//! (its frame's support reaction in every ULS combination, each with its
//! own kmod). Downwards F1 against R1, upwards F2 against R2.

use crate::roofcheck::{self, RoofCheck};
use crate::statics::{self, Assessment, Load, TakeDown};
use creabim_core::fireparams::ParamTable;
use creabim_core::framing;
use creabim_core::hanger::{self, Hanger, HangerSpec};
use creabim_core::{ElementId, ElementKind, Model};

/// One hanger's check.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub member: ElementId,
    pub end: usize,
    /// "D-05 výmena, koniec 1", what it hangs on.
    pub name: String,
    pub header: String,
    /// The product without the maker's name, the nailing, the nails.
    pub product: String,
    pub nailing: String,
    pub nails: String,
    /// The design forces, kN: down (F1) and up (F2) with their kmod.
    pub fd_down: Option<f64>,
    pub fd_up: Option<f64>,
    pub r1k: Option<f64>,
    pub r2k: Option<f64>,
    pub r1d: Option<f64>,
    pub r2d: Option<f64>,
    /// The largest Fd/Rd.
    pub util: Option<f64>,
    /// How it was computed, line by line.
    pub lines: Vec<String>,
    /// What keeps it from being checked (a table, a load).
    pub waits: Vec<String>,
}

impl Row {
    pub fn ok(&self) -> Option<bool> {
        if !self.waits.is_empty() {
            return None;
        }
        self.util.map(|u| u <= 1.0 + 1e-9)
    }
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

fn kmod(tables: &[ParamTable], service: u8, load: &str) -> Option<(f64, String)> {
    let class = tables
        .iter()
        .find(|t| t.id == statics::T_TIMBER_DURATION)?
        .cell(load, "class")
        .trim()
        .to_string();
    if class.is_empty() {
        return None;
    }
    statics::value(
        tables,
        statics::T_TIMBER_KMOD,
        &format!("solid_{service}"),
        &class,
    )
    .map(|k| (k, class))
}

/// The marks of the timber members by their ids.
fn marks(model: &Model) -> std::collections::HashMap<ElementId, String> {
    framing::positions(model, true)
        .into_iter()
        .flat_map(|p| {
            let name = format!("{} {}", p.mark, roofcheck::role_name(p.role));
            p.members.into_iter().map(move |id| (id, name.clone()))
        })
        .collect()
}

fn rho(model: &Model, tables: &[ParamTable], id: ElementId) -> Result<f64, String> {
    let e = model.get(id).ok_or("prvok chýba")?;
    let f = framing::of(e).ok_or("prvok nie je drevený")?;
    statics::value(tables, statics::T_TIMBER, f.grade.trim(), "rho_k")
        .ok_or_else(|| format!("hustota ρk triedy {} (tabuľka stat_timber)", f.grade))
}

/// Every hanger checked.
pub fn check(
    model: &Model,
    ss: &statics::Settings,
    tables: &[ParamTable],
    take: &TakeDown,
    roof: Option<&RoofCheck>,
) -> Vec<Row> {
    let by = Assessment::new(model, tables, ss);
    let names = marks(model);
    let name_of = |id: ElementId| names.get(&id).cloned().unwrap_or_else(|| "prvok".into());
    let gamma = statics::value(tables, statics::T_TIMBER_GAMMA, "connections", "value");
    hanger::hangers(model)
        .into_iter()
        .map(|h| one(model, ss, &by, take, roof, &h, gamma, &name_of))
        .collect()
}

/// The lightest hanger of the catalogue that fits the joist and passes,
/// for each hanger that does not (George 2026-12-20): every product of
/// the joist's width no taller than it, each nailing and nail that fits
/// the members, checked with the same forces; the lightest passing
/// first, then the fewer nails. Only offered, the model is not changed.
pub fn proposals(
    model: &Model,
    ss: &statics::Settings,
    tables: &[ParamTable],
    take: &TakeDown,
    roof: Option<&RoofCheck>,
    rows: &[Row],
) -> Vec<crate::resize::Proposal> {
    use crate::resize::Proposal;
    let by = Assessment::new(model, tables, ss);
    let names = marks(model);
    let name_of = |id: ElementId| names.get(&id).cloned().unwrap_or_else(|| "prvok".into());
    let gamma = statics::value(tables, statics::T_TIMBER_GAMMA, "connections", "value");
    let all = hanger::hangers(model);
    let mut out = vec![];
    for row in rows.iter().filter(|r| r.ok() == Some(false)) {
        let Some(h) = all
            .iter()
            .find(|h| h.member == row.member && h.end == row.end)
        else {
            continue;
        };
        // the candidates: (mass, nails in all, spec)
        let mut cands: Vec<(f64, u32, f64, HangerSpec)> = vec![];
        for (_, p) in hanger::fitting(h.joist_b, h.joist_h) {
            for nailing in hanger::Nailing::ALL {
                let Some(pat) = p.pattern(nailing) else {
                    continue;
                };
                for (key, nail) in hanger::nails() {
                    let spec = HangerSpec {
                        product: p.name.clone(),
                        nailing,
                        nail: key,
                    };
                    if !hanger::nail_fit(&spec, h.header_b.unwrap_or(1.0), h.joist_b).is_empty() {
                        continue;
                    }
                    cands.push((p.mass, pat.nh + pat.nj, nail.l, spec));
                }
            }
        }
        cands.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
        });
        let mut p = Proposal {
            name: row.name.clone(),
            ids: vec![row.member],
            from: format!("{}, {} pribitie, {}", row.product, row.nailing, row.nails),
            to: None,
            util: None,
            note: String::new(),
            after: vec![],
        };
        for (_, _, _, spec) in cands {
            let h2 = Hanger {
                spec: spec.clone(),
                ..h.clone()
            };
            let r = one(model, ss, &by, take, roof, &h2, gamma, &name_of);
            if r.ok() == Some(true) {
                p.to = Some(format!(
                    "{}, {} pribitie, {}",
                    r.product, r.nailing, r.nails
                ));
                p.util = r.util;
                if let Some(mut e) = model.get(row.member).cloned() {
                    if let Some(mut f) = framing::of(&e).cloned() {
                        f.hangers[row.end] = Some(spec);
                        framing::apply(&mut e, f);
                        p.after = vec![e];
                    }
                }
                break;
            }
        }
        if p.to.is_none() {
            p.note = "žiadna papuča z katalógu pre tento prierez nevyhovuje – zväčšite zavesený prvok alebo ho podoprite".into();
        }
        out.push(p);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn one(
    model: &Model,
    ss: &statics::Settings,
    by: &Assessment,
    take: &TakeDown,
    roof: Option<&RoofCheck>,
    h: &Hanger,
    gamma: Option<f64>,
    name_of: &dyn Fn(ElementId) -> String,
) -> Row {
    let mut row = Row {
        member: h.member,
        end: h.end,
        name: format!("{}, koniec {}", name_of(h.member), h.end + 1),
        header: h.header.map(name_of).unwrap_or_else(|| "–".into()),
        product: hanger::generic_name(&h.spec.product),
        nailing: match h.spec.nailing {
            hanger::Nailing::Full => "plné".into(),
            hanger::Nailing::Partial => "čiastočné".into(),
        },
        nails: hanger::nail_name(&h.spec.nail),
        fd_down: None,
        fd_up: None,
        r1k: None,
        r2k: None,
        r1d: None,
        r2d: None,
        util: None,
        lines: vec![],
        waits: vec![],
    };
    // between two members standing now it is an existing one
    let existing = by.all_existing(h.header.into_iter().chain([h.member]));
    let tables = by.pick(existing);
    let Some(header) = h.header else {
        row.waits.push(
            "koniec neprilieha k boku iného dreveného prvku – papuča nemá na čom visieť".into(),
        );
        return row;
    };
    if let Some(hb) = h.header_b {
        for w in hanger::nail_fit(&h.spec, hb, h.joist_b) {
            row.waits.push(w);
        }
    }
    let (rh, rj) = match (rho(model, tables, header), rho(model, tables, h.member)) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => {
            for e in [a.err(), b.err()].into_iter().flatten() {
                row.waits.push(e);
            }
            return row;
        }
    };
    let cap = match hanger::capacity(&h.spec, rh, rj) {
        Ok(c) => c,
        Err(e) => {
            row.waits.push(e);
            return row;
        }
    };
    row.r1k = Some(cap.r1);
    row.r2k = cap.r2;
    row.lines.extend(cap.notes.iter().cloned());
    row.nails = format!(
        "{}: {} ks do hlavného, {} ks do zaveseného prvku",
        hanger::nail_name(&h.spec.nail),
        cap.nh,
        cap.nj
    );
    let Some(gm) = gamma else {
        row.waits
            .push("γM spojov (tabuľka stat_timber_gamma, connections)".into());
        return row;
    };
    // the forces: each with its kmod; (F, kmod, what)
    let mut forces: Vec<(f64, f64, String)> = vec![];
    if let Some(b) = take.beams.iter().find(|b| b.id == h.member) {
        if b.ends_onto[h.end] != Some(header) {
            row.lines.push(format!(
                "pozor: v roznose zaťaženia leží tento koniec na inom prvku ({})",
                b.ends_onto[h.end]
                    .map(name_of)
                    .unwrap_or_else(|| "na ničom".into())
            ));
        }
        let r: Load = b.ends[h.end];
        let cat = ss.default_use.split('_').next().unwrap_or("A").to_string();
        let snow = statics::snow_psi_key(take.altitude);
        let gg = statics::value(tables, statics::T_COMBINATION, "gamma_G_sup", "value");
        match (r.design(tables, &cat, snow), gg) {
            (Some(fd), Some(gg)) => {
                // the shortest load in it decides kmod (EN 1995-1-1, 3.1.3(2))
                let var = if r.q.unwrap_or(0.0) > 1e-9 {
                    Some("Q")
                } else if r.s.unwrap_or(0.0) > 1e-9 {
                    Some("S")
                } else {
                    None
                };
                match kmod(tables, ss.service_class, "G") {
                    Some((k, c)) => forces.push((gg * r.g, k, format!("γG·Gk (stále, {c})"))),
                    None => row.waits.push(
                        "kmod stáleho zaťaženia (tabuľky stat_timber_duration, stat_timber_kmod)"
                            .into(),
                    ),
                }
                if let Some(v) = var {
                    match kmod(tables, ss.service_class, v) {
                        Some((k, c)) => forces.push((
                            fd,
                            k,
                            format!("kombinácia {} ({c})", statics::equation(tables)),
                        )),
                        None => row.waits.push(format!("kmod zaťaženia {v}")),
                    }
                }
                // exceptional snow: γM and the duration of accidental
                // loads (k is taken over the persistent γM below)
                if let Some((a, ra)) = take.accidental().and_then(|(a, t)| {
                    let l = t.beams.iter().find(|b| b.id == h.member)?.ends[h.end];
                    l.s.is_some_and(|s| s > 1e-9).then_some((a, l))
                }) {
                    let gma =
                        statics::value(tables, statics::T_TIMBER_GAMMA, "accidental", "value");
                    match (
                        a.design(&ra),
                        kmod(tables, ss.service_class, "accidental"),
                        gma,
                    ) {
                        (Some(fa), Some((k, c)), Some(gma)) => forces.push((
                            fa,
                            k * gm / gma,
                            format!(
                                "mimoriadna kombinácia so snehom (Cesl = {}, {c}, kmod = {}, γM = {}, prepočítané na γM trvalej situácie)",
                                f2(a.cesl),
                                f2(k),
                                f2(gma)
                            ),
                        )),
                        _ => row
                            .waits
                            .push("kmod a γM mimoriadnej kombinácie".into()),
                    }
                }
                row.lines.push(format!(
                    "reakcia z roznosu zaťaženia: Gk = {} kN, Qk = {} kN, Sk = {} kN → Fd = {} kN",
                    f2(r.g),
                    f2(r.q.unwrap_or(0.0)),
                    f2(r.s.unwrap_or(0.0)),
                    f2(fd)
                ));
            }
            _ => row.waits.push(
                "návrhová reakcia: chýba γ alebo ψ (tabuľky stat_combination, stat_psi)".into(),
            ),
        }
    } else if let Some(rc) = roof {
        // a member of the krov: its frame's support on the header
        let frame = rc.frames.iter().find(|f| {
            f.members.first().is_some_and(|m| m.ids.contains(&h.member))
                && f.supports.iter().any(|s| s.by == Some(header))
        });
        match frame {
            Some(f) => {
                for sp in f.supports.iter().filter(|s| s.by == Some(header)) {
                    for c in f.combos.iter().filter(|c| c.uls) {
                        let Some(k) = c.kmod else {
                            row.waits.push(format!("kmod kombinácie {}", c.name));
                            continue;
                        };
                        let k = if c.accidental {
                            match statics::value(tables, statics::T_TIMBER_GAMMA, "accidental", "value") {
                                Some(gma) => k * gm / gma,
                                None => {
                                    row.waits.push("γM mimoriadnej kombinácie".into());
                                    continue;
                                }
                            }
                        } else {
                            k
                        };
                        let z = c.sol.reactions[sp.node][1];
                        forces.push((z, k, format!("{} – {}", f.name, c.name)));
                    }
                }
            }
            None => row.waits.push(
                "reakciu tohto konca výpočet krovu nedáva (výmena musí ležať medzi krokvami a niesť prerušené krokvy)".into(),
            ),
        }
    } else {
        row.waits
            .push("reakcia: prvok nie je v roznose zaťaženia ani vo výpočte krovu".into());
    }
    // the worst down and up
    let mut util: Option<f64> = None;
    for (f, k, what) in &forces {
        if *f >= 0.0 {
            let rd = k * cap.r1 / gm;
            let u = f / rd;
            if row.fd_down.is_none_or(|d| *f > d) {
                row.fd_down = Some(*f);
            }
            if util.is_none_or(|x| u > x) {
                util = Some(u);
                row.r1d = Some(rd);
                row.lines.push(format!(
                    "F1,d = {} kN ({what}), R1,d = kmod·R1,k/γM = {}·{}/{} = {} kN → {}",
                    f2(*f),
                    f2(*k),
                    f2(cap.r1),
                    f2(gm),
                    f2(rd),
                    f2(u)
                ));
            }
        } else {
            let up = -f;
            if row.fd_up.is_none_or(|d| up > d) {
                row.fd_up = Some(up);
            }
            match cap.r2 {
                Some(r2) => {
                    let rd = k * r2 / gm;
                    let u = up / rd;
                    if util.is_none_or(|x| u > x) {
                        util = Some(u);
                        row.r2d = Some(rd);
                        row.lines.push(format!(
                            "F2,d = {} kN nadvihnutie ({what}), R2,d = {}·{}/{} = {} kN → {}",
                            f2(up),
                            f2(*k),
                            f2(r2),
                            f2(gm),
                            f2(rd),
                            f2(u)
                        ));
                    }
                }
                None => {
                    let w = "nadvihnutie: únosnosť R2 tejto série sa nepočíta (ETA rov. 6) – zvoľte papuču inej série".to_string();
                    if !row.waits.contains(&w) {
                        row.waits.push(w);
                    }
                }
            }
        }
    }
    row.util = util;
    if forces.is_empty() && row.waits.is_empty() {
        row.waits.push("žiadna reakcia".into());
    }
    row
}

/// The model's members that may get a hanger at an end: level timber
/// members whose end butts into another; for a tool placing them.
pub fn ends_to_hang(model: &Model) -> Vec<(ElementId, usize, ElementId)> {
    let mut v = vec![];
    for e in model.iter() {
        if !hanger::can_hang(e) {
            continue;
        }
        if !matches!(e.kind, ElementKind::Beam(_)) {
            continue;
        }
        for end in 0..2 {
            if let Some(h) = hanger::header_of(model, e, end) {
                v.push((e.id, end, h));
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Transaction;

    /// The floor of the take-down test with hangers on the short joists:
    /// each takes its joist's reaction, checked against R1,d.
    #[test]
    fn floor_hangers_take_the_joists_reactions() {
        let (mut m, hid, js) = statics::tests::timber_floor();
        let mut tx = Transaction::new("papuče");
        for j in &js {
            let e = m.get(*j).unwrap();
            assert_eq!(hanger::header_of(&m, e, 0), Some(hid));
            let mut e2 = e.clone();
            if let ElementKind::Beam(b) = &mut e2.kind {
                let f = b.framing.as_mut().unwrap();
                f.hangers[0] = hanger::suggest(b.width, b.depth);
                assert!(f.hangers[0].is_some());
            }
            tx = tx.replace(e.clone(), e2);
        }
        tx.apply(&mut m).unwrap();
        let mut t = statics::template();
        let add = creabim_core::fireparams::parse(concat!(
            "#table roof_loads\n#columns key\tvalue\tunit\ttext\ntimber_c24\t4,1\tkN/m³\t\n",
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nA_floor\t2,0\t2,0\tA\t\n",
            "#table stat_combination\n#columns key\tvalue\ttext\nexpression\t6.10\t\ngamma_G_sup\t1,35\t\ngamma_G_inf\t1,0\t\ngamma_Q\t1,5\t\nxi\t0,85\t\n",
            "#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\ttext\nA\t0,7\t0,5\t0,3\t\nsnow_up_to_1000\t0,5\t0,2\t0\t\n",
            "#table stat_timber\n#columns key\trho_k\nC24\t350\n",
            "#table stat_timber_gamma\n#columns key\tvalue\ttext\nconnections\t1,30\t\n",
            "#table stat_timber_duration\n#columns key\tclass\ttext\nG\tpermanent\t\nQ\tmedium\t\nS\tmedium\t\n",
            "#table stat_timber_kmod\n#columns key\tpermanent\tlong\tmedium\tshort\tinstantaneous\nsolid_1\t0,60\t0,70\t0,80\t0,90\t1,10\n",
        ));
        t.retain(|x| x.id != statics::T_IMPOSED && !add.iter().any(|a| a.id == x.id));
        t.extend(add);
        let ss = statics::Settings::default();
        let td = statics::take_down(&m, &ss, &t);
        let rows = check(&m, &ss, &t, &td, None);
        assert_eq!(rows.len(), 3, "{rows:?}");
        for r in &rows {
            assert!(r.waits.is_empty(), "{r:?}");
            let j = td.beams.iter().find(|b| b.id == r.member).unwrap();
            let fd = 1.35 * j.ends[0].g + 1.5 * j.ends[0].q.unwrap();
            assert!((r.fd_down.unwrap() - fd).abs() < 1e-6, "{r:?}");
            let rd = 0.8 * r.r1k.unwrap() / 1.3;
            assert!(r.util.unwrap() >= fd / rd - 1e-9, "{r:?}");
            assert!(r.ok() == Some(true), "{r:?}");
            assert!(!r.product.contains("BS"), "no maker's type: {}", r.product);
        }
    }

    /// Too small hangers under a heavy floor: each gets the lightest that
    /// passes; taken over, all pass.
    #[test]
    fn a_failing_hanger_gets_the_lightest_that_passes() {
        let (mut m, _hid, js) = statics::tests::timber_floor();
        let mut tx = Transaction::new("papuče");
        for j in &js {
            let e = m.get(*j).unwrap();
            let mut e2 = e.clone();
            if let ElementKind::Beam(b) = &mut e2.kind {
                let p = hanger::fitting(b.width, b.depth).last().unwrap().1;
                let f = b.framing.as_mut().unwrap();
                let mut spec = hanger::suggest(b.width, b.depth).unwrap();
                spec.product = p.name.clone();
                if p.partial.is_some() {
                    spec.nailing = hanger::Nailing::Partial;
                }
                f.hangers[0] = Some(spec);
            }
            tx = tx.replace(e.clone(), e2);
        }
        tx.apply(&mut m).unwrap();
        let mut t = statics::template();
        let add = creabim_core::fireparams::parse(concat!(
            "#table roof_loads\n#columns key\tvalue\tunit\ttext\ntimber_c24\t4,1\tkN/m³\t\n",
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nA_floor\t9,0\t2,0\tA\t\n",
            "#table stat_combination\n#columns key\tvalue\ttext\nexpression\t6.10\t\ngamma_G_sup\t1,35\t\ngamma_G_inf\t1,0\t\ngamma_Q\t1,5\t\nxi\t0,85\t\n",
            "#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\ttext\nA\t0,7\t0,5\t0,3\t\nsnow_up_to_1000\t0,5\t0,2\t0\t\n",
            "#table stat_timber\n#columns key\trho_k\nC24\t350\n",
            "#table stat_timber_gamma\n#columns key\tvalue\ttext\nconnections\t1,30\t\n",
            "#table stat_timber_duration\n#columns key\tclass\ttext\nG\tpermanent\t\nQ\tmedium\t\nS\tmedium\t\n",
            "#table stat_timber_kmod\n#columns key\tpermanent\tlong\tmedium\tshort\tinstantaneous\nsolid_1\t0,60\t0,70\t0,80\t0,90\t1,10\n",
        ));
        t.retain(|x| x.id != statics::T_IMPOSED && !add.iter().any(|a| a.id == x.id));
        t.extend(add);
        let ss = statics::Settings::default();
        let td = statics::take_down(&m, &ss, &t);
        let rows = check(&m, &ss, &t, &td, None);
        assert!(rows.iter().any(|r| r.ok() == Some(false)), "{rows:?}");
        let ps = proposals(&m, &ss, &t, &td, None, &rows);
        assert_eq!(
            ps.len(),
            rows.iter().filter(|r| r.ok() == Some(false)).count()
        );
        let mut tx = Transaction::new("návrh");
        for p in &ps {
            assert!(p.to.is_some(), "{p:?}");
            assert!(!p.to.as_ref().unwrap().contains("BS"), "no maker's type");
            for a in &p.after {
                tx = tx.replace(m.get(a.id).unwrap().clone(), a.clone());
            }
        }
        tx.apply(&mut m).unwrap();
        let td2 = statics::take_down(&m, &ss, &t);
        for r in check(&m, &ss, &t, &td2, None) {
            assert_eq!(r.ok(), Some(true), "{r:?}");
        }
    }
}
