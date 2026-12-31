//! The code of a fire zone (označenie požiarneho úseku), the way George
//! asked for it (2026-12-04): the marking used with ČSN 01 3495 as
//! tzb-info.cz describes it ("Požární úseky", kap. 6.3): `N01.14-IV`
//!
//! - `N` above ground or `P` under it, the storey in two digits, a dot;
//! - the zone's number on that storey in two digits, from 01;
//! - for a zone over several storeys a slash and its last storey:
//!   `P01.04/N03-III`;
//! - its fire safety grade (stupeň protipožiarnej bezpečnosti) in Roman
//!   figures after a dash;
//! - before a dash a shaft `Š-` or a protected escape route `A-`, `B-`,
//!   `C-`: `B-P02.02/N07-II`.
//!
//! The decree 251/2025 Z. z. (príl. 1 and 2, časť II písm. b) bod 1)
//! asks the drawings for the zone's marking with its grade; it gives no
//! form. The Slovak legend George keeps writes `N 1.01` and his family
//! house drawings `N 1.01–I.SPB`, so one-digit storeys, spaces, a dash of
//! any width and the grade followed by "SPB" are read too.

/// A storey as a zone code counts it: `N01` is the first above-ground
/// fire storey, `P01` the one under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Storey {
    pub under: bool,
    pub n: u32,
}

impl Storey {
    /// Its order from the bottom: P02 < P01 < N01 < N02.
    pub fn rank(self) -> i64 {
        if self.under {
            -(self.n as i64)
        } else {
            self.n as i64 - 1
        }
    }

    /// The storey of a rank: 0 is N01, -1 P01.
    pub fn of_rank(rank: i64) -> Storey {
        if rank < 0 {
            Storey {
                under: true,
                n: (-rank) as u32,
            }
        } else {
            Storey {
                under: false,
                n: rank as u32 + 1,
            }
        }
    }
}

impl std::fmt::Display for Storey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{:02}", if self.under { 'P' } else { 'N' }, self.n)
    }
}

/// A zone code taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneCode {
    /// `Š` a shaft, `A`, `B`, `C` a protected escape route's type.
    pub prefix: Option<char>,
    pub storey: Storey,
    pub number: u32,
    /// The last storey of a zone over several.
    pub top: Option<Storey>,
    /// Its fire safety grade, 1 to 7.
    pub grade: Option<u32>,
}

impl ZoneCode {
    /// The zone's place without its grade: `B-P02.02/N07`. Two zones
    /// with one place are one number given twice.
    pub fn place(&self) -> String {
        let mut s = String::new();
        if let Some(p) = self.prefix {
            s.push(p);
            s.push('-');
        }
        s.push_str(&format!("{}.{:02}", self.storey, self.number));
        if let Some(t) = self.top {
            s.push_str(&format!("/{t}"));
        }
        s
    }

    /// The storeys it runs over, lowest and highest.
    pub fn span(&self) -> (Storey, Storey) {
        (self.storey, self.top.unwrap_or(self.storey))
    }
}

impl std::fmt::Display for ZoneCode {
    /// The code written out: `N01.14-IV`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.place())?;
        if let Some(g) = self.grade {
            write!(f, "-{}", roman(g))?;
        }
        Ok(())
    }
}

/// The grades in Roman figures, I to VII.
const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

/// A grade in Roman figures; out of 1 to 7 in Arabic ones.
pub fn roman(g: u32) -> String {
    match g {
        1..=7 => ROMAN[g as usize - 1].to_string(),
        _ => g.to_string(),
    }
}

fn grade_of(s: &str) -> Option<u32> {
    ROMAN.iter().position(|r| *r == s).map(|i| i as u32 + 1)
}

/// Reads a zone code; none where it is not one.
pub fn parse(code: &str) -> Option<ZoneCode> {
    // spaces out, dashes of any width one
    let s: String = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '–' | '—' | '‐' | '−' => '-',
            c => c.to_uppercase().next().unwrap_or(c),
        })
        .collect();
    let mut rest = s.as_str();
    let mut prefix = None;
    let mut chars = rest.chars();
    if let (Some(c), Some('-')) = (chars.next(), chars.next()) {
        if !matches!(c, 'Š' | 'A' | 'B' | 'C') {
            return None;
        }
        prefix = Some(c);
        rest = &rest[c.len_utf8() + 1..];
    }
    let (storey, r) = read_storey(rest)?;
    let r = r.strip_prefix('.')?;
    let digits = r.chars().take_while(|c| c.is_ascii_digit()).count();
    if !(1..=3).contains(&digits) {
        return None;
    }
    let number: u32 = r[..digits].parse().ok()?;
    if number == 0 {
        return None;
    }
    let mut r = &r[digits..];
    let mut top = None;
    if let Some(t) = r.strip_prefix('/') {
        let (t, after) = read_storey(t)?;
        if t.rank() <= storey.rank() {
            return None;
        }
        top = Some(t);
        r = after;
    }
    let r = r.strip_prefix('-').unwrap_or(r);
    // George's drawings write the grade "I.SPB"
    let r = r
        .strip_suffix("SPB")
        .map_or(r, |g| g.strip_suffix('.').unwrap_or(g));
    let grade = if r.is_empty() {
        None
    } else {
        Some(grade_of(r)?)
    };
    Some(ZoneCode {
        prefix,
        storey,
        number,
        top,
        grade,
    })
}

/// `N01` or `P1` at the start of `s`, and what follows it.
fn read_storey(s: &str) -> Option<(Storey, &str)> {
    let under = match s.chars().next()? {
        'N' => false,
        'P' => true,
        _ => return None,
    };
    let r = &s[1..];
    let digits = r.chars().take_while(|c| c.is_ascii_digit()).count();
    if !(1..=2).contains(&digits) {
        return None;
    }
    let n: u32 = r[..digits].parse().ok()?;
    if n == 0 {
        return None;
    }
    Some((Storey { under, n }, &r[digits..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_articles_examples() {
        let c = parse("N01.14-IV").unwrap();
        assert_eq!(
            (c.storey.to_string(), c.number, c.grade),
            ("N01".into(), 14, Some(4))
        );
        assert_eq!(c.to_string(), "N01.14-IV");
        let c = parse("P01.04/N03-III").unwrap();
        assert_eq!(c.span().0.to_string(), "P01");
        assert_eq!(c.span().1.to_string(), "N03");
        assert_eq!(c.to_string(), "P01.04/N03-III");
        let c = parse("B-P02.02/N07-II").unwrap();
        assert_eq!(c.prefix, Some('B'));
        assert_eq!(c.place(), "B-P02.02/N07");
        assert_eq!(c.to_string(), "B-P02.02/N07-II");
        assert_eq!(parse("Š-N01.03/N04-II").unwrap().prefix, Some('Š'));
    }

    #[test]
    fn reads_the_slovak_legends_form_and_no_grade() {
        // George's legend: "N 1.01"
        let c = parse("N 1.01").unwrap();
        assert_eq!((c.to_string(), c.grade), ("N01.01".into(), None));
        assert_eq!(parse("n1.02 – iii").unwrap().to_string(), "N01.02-III");
        assert_eq!(parse("N1.01 II").unwrap().grade, Some(2));
        // and his drawings: "N 1.01–I.SPB"
        assert_eq!(parse("N 1.01–I.SPB").unwrap().to_string(), "N01.01-I");
    }

    #[test]
    fn refuses_what_is_no_code() {
        for s in [
            "",
            "Z1",
            "N1",
            "N1.",
            "N0.01",
            "N1.00",
            "X-N1.01",
            "N1.01-VIII",
            "N02.01/N01",
            "N1.01-2",
        ] {
            assert!(parse(s).is_none(), "{s}");
        }
    }

    #[test]
    fn ranks_storeys_from_the_bottom() {
        for r in -3..4 {
            assert_eq!(Storey::of_rank(r).rank(), r);
        }
        assert_eq!(Storey::of_rank(0).to_string(), "N01");
        assert_eq!(Storey::of_rank(-1).to_string(), "P01");
    }
}
