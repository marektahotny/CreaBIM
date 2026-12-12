//! A Zoznam dokumentácie as the office's sample: the identification,
//! then one table of every part with its documents, numbered through
//! (P.č.), with their numbers and scales. The parts' headings fill the
//! row: A, B, C, D (the building S01 and its professions D.1…), E.
//! Each profession with drawings starts with its technical report
//! (number 000 of the part), as the sample lists them.

use super::docx::{Block, Doc, Look, TableRow};
use super::Ctx;
use creabim_core::{ElementKind, ViewKind};

/// The scales of a sheet's drawings, "---" with none to scale.
fn scale_of(cx: &Ctx, sheet: creabim_core::ElementId) -> String {
    let mut scales: Vec<i64> = vec![];
    for e in cx.model.iter() {
        let ElementKind::Viewport(vp) = &e.kind else {
            continue;
        };
        if vp.sheet != sheet {
            continue;
        }
        let Some(ElementKind::View(v)) = cx.model.get(vp.view).map(|e| &e.kind) else {
            continue;
        };
        if matches!(v.kind, ViewKind::Schedule { .. }) {
            continue;
        }
        let s = v.scale.round() as i64;
        if s > 0 && !scales.contains(&s) {
            scales.push(s);
        }
    }
    if scales.is_empty() {
        return "---".into();
    }
    scales.sort();
    scales
        .iter()
        .map(|s| format!("1:{s}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The sheets of the model, title pages left out: (number, name, id).
fn sheets(cx: &Ctx) -> Vec<(String, String, creabim_core::ElementId)> {
    let mut v: Vec<_> = cx
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Sheet(s) if crate::coverpage::cover_of(s).is_none() => {
                Some((s.number.clone(), e.name.clone(), e.id))
            }
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// The rows of the list: headings and documents.
pub fn rows(cx: &Ctx) -> Vec<TableRow> {
    let all = sheets(cx);
    let mut rows = vec![];
    let mut k = 0;
    let head = |name: &str, mark: &str| TableRow {
        cells: vec![String::new(), name.into(), mark.into(), String::new()],
        group: true,
    };
    let mut doc = |rows: &mut Vec<TableRow>, name: &str, number: &str, scale: &str| {
        k += 1;
        rows.push(TableRow {
            cells: vec![k.to_string(), name.into(), number.into(), scale.into()],
            group: false,
        });
    };
    rows.push(head("A. Zoznam dokumentácie", "A"));
    rows.push(head("B. Súhrnná správa", "B"));
    rows.push(head("C. Situačné výkresy", "C"));
    for (number, name, id) in all.iter().filter(|s| s.0.starts_with("C00_")) {
        doc(&mut rows, name, number, &scale_of(cx, *id));
    }
    let parts: Vec<_> = crate::coverpage::PARTS
        .iter()
        .filter(|p| p.0 != "C00_")
        .filter(|p| all.iter().any(|s| s.0.contains(p.0)))
        .collect();
    if !parts.is_empty() {
        rows.push(head("D. Dokumentácia stavebných objektov", "D"));
        rows.push(head(&cx.name(), "S01"));
        let keys: Vec<&str> = parts.iter().map(|p| p.0).collect();
        let marks = crate::coverpage::marks(&keys);
        for (key, _, name) in parts {
            let mark = marks
                .iter()
                .find(|m| m.0 == *key)
                .map(|m| m.1.clone())
                .unwrap_or_default();
            rows.push(head(&format!("{mark} {name}"), &mark));
            let code = key.trim_matches('_');
            doc(
                &mut rows,
                "Technická správa",
                &format!("S01_{code}_000_TXT"),
                "---",
            );
            for (number, name, id) in all.iter().filter(|s| s.0.contains(key)) {
                doc(&mut rows, name, number, &scale_of(cx, *id));
            }
        }
    }
    rows.push(head("E. Prílohy", "E"));
    // the annexes the project has, E.1, E.2… in the portal's order
    for (code, name, mark) in creabim_core::project::annex_marks(&cx.info) {
        rows.push(head(&format!("{mark} {name}"), &mark));
        if code == "PBS" {
            doc(
                &mut rows,
                "Technická správa",
                crate::firereport::NUMBER,
                "---",
            );
            for (number, name, id) in all
                .iter()
                .filter(|s| s.0.starts_with("E00_") && s.0 != crate::firereport::NUMBER)
            {
                doc(&mut rows, name, number, &scale_of(cx, *id));
            }
        }
    }
    // sheets of no part, at the end of E
    for (number, name, id) in all
        .iter()
        .filter(|s| crate::docset::part_of(&s.0).is_none())
    {
        doc(&mut rows, name, number, &scale_of(cx, *id));
    }
    rows
}

pub fn doc(cx: &Ctx) -> Doc {
    let blocks = vec![
        cx.office(),
        Block::Title("A. Zoznam dokumentácie".into()),
        Block::Subtitle("Zoznam dokumentácie".into()),
        Block::Heading("Identifikačné údaje".into()),
        Block::KeyValues(cx.identification()),
        // the sample's empty lines after the identification
        Block::Gap,
        Block::Gap,
        Block::Gap,
        Block::Heading("Zoznam dokumentácie".into()),
        Block::Table {
            widths: vec![700, 4500, 1900, 1900],
            header: vec![
                "P.č.".into(),
                "Názov".into(),
                "Číslo výkresu".into(),
                "Mierka".into(),
            ],
            rows: rows(cx),
        },
        Block::Gap,
        Block::Gap,
        Block::Gap,
        Block::Gap,
        Block::Gap,
        Block::Signature {
            place_date: String::new(),
            name: cx.signer(None),
        },
    ];
    Doc {
        look: Look::Modern,
        header: cx.modern_header(),
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_numbers_the_documents_under_their_parts() {
        let mut m = creabim_core::starter::starter_house();
        let (tx, _) = crate::docset::drawing_set(&m).unwrap();
        tx.apply(&mut m).unwrap();
        let cx = Ctx::new(&m);
        let r = rows(&cx);
        assert_eq!(r[0].cells[1], "A. Zoznam dokumentácie");
        let asr = r
            .iter()
            .position(|r| r.group && r.cells[2] == "D.1")
            .expect("D.1");
        assert_eq!(r[asr + 1].cells[2], "S01_ASR_000_TXT");
        assert!(r[asr + 2].cells[2].starts_with("S01_ASR_001"));
        // numbered through, headings left out
        let nums: Vec<usize> = r
            .iter()
            .filter(|r| !r.group)
            .map(|r| r.cells[0].parse().unwrap())
            .collect();
        assert!(nums.windows(2).all(|w| w[1] == w[0] + 1));
        assert!(r.iter().any(|r| r.cells[2] == "E.1"));
    }
}
