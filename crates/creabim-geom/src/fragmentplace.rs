//! Where the building stands, as ISOVER Fragment's "Vonkajšie okrajové
//! podmienky" pick it: Kraj › Okres › Obec, and the outside temperature
//! and humidity Fragment then shows.
//!
//! Fragment's lists (data/fragment-obce.tsv) were read from its own form
//! on 2026-12-06: each obec carries Fragment's value "id/teplotná
//! oblasť/nadmorská výška". The temperature and humidity below are what
//! Fragment shows for an obec, checked on it for every temperature that
//! occurs in the list.

use std::sync::OnceLock;

/// Fragment's regions (kraje), in the order of its list.
pub const KRAJE: [&str; 10] = ["BC", "BL", "KI", "NI", "PV", "TA", "TC", "ZI", "EX", "EN"];

/// One obec of Fragment's lists, with its place in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Obec {
    pub kraj: &'static str,
    pub kraj_index: usize,
    pub okres: &'static str,
    pub okres_name: &'static str,
    pub okres_index: usize,
    pub name: &'static str,
    /// Fragment's value: "id/oblasť/výška".
    pub value: &'static str,
    pub index: usize,
    /// Temperature region 0–5.
    pub region: i64,
    /// Altitude, m above sea level.
    pub altitude: f64,
}

impl Obec {
    /// Fragment's outside design temperature, °C: the region's base
    /// temperature and its change per 100 m above 100 m, rounded down
    /// (as Fragment shows it: Dlhá 180 m −11, Badín 380 m −14).
    pub fn temperature(&self) -> f64 {
        let (base, step) = match self.region {
            1 => (-10.0, -1.0),
            2 => (-12.0, -0.5),
            3 => (-13.0, -0.3),
            4 => (-14.0, -0.2),
            5 => (-15.0, -0.2),
            _ => (-9.5, -0.6),
        };
        (base + step * (self.altitude - 100.0) / 100.0 + 1e-9).floor()
    }

    /// Fragment's outside relative humidity, %, for its temperature
    /// (read from Fragment for −11 … −17 °C, all the list holds).
    pub fn humidity(&self) -> Option<f64> {
        Some(match self.temperature() as i64 {
            -11 => 83.41,
            -12 => 83.71,
            -13 => 84.01,
            -14 => 84.3,
            -15 => 84.59,
            -16 => 84.86,
            -17 => 85.13,
            _ => return None,
        })
    }

    /// Fragment's "Výpočtové oblasti" list holds 1 … 5, then 0.
    pub fn region_index(&self) -> usize {
        if self.region == 0 {
            5
        } else {
            self.region as usize - 1
        }
    }
}

/// Every obec of Fragment's lists.
pub fn all() -> &'static [Obec] {
    static ALL: OnceLock<Vec<Obec>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<Obec> = vec![];
        let mut okres_index = 0;
        let mut index = 0;
        for line in include_str!("../data/fragment-obce.tsv").lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&'static str> = line.split('\t').collect();
            if f.len() < 5 {
                continue;
            }
            let mut parts = f[4].split('/');
            let (_, region, altitude) = (parts.next(), parts.next(), parts.next());
            let (Some(Ok(region)), Some(Ok(altitude))) = (
                region.map(str::parse::<i64>),
                altitude.map(str::parse::<f64>),
            ) else {
                continue;
            };
            let Some(kraj_index) = KRAJE.iter().position(|k| *k == f[0]) else {
                continue;
            };
            if let Some(last) = out.last() {
                if last.kraj != f[0] {
                    okres_index = 0;
                    index = 0;
                } else if last.okres != f[1] {
                    okres_index += 1;
                    index = 0;
                } else {
                    index += 1;
                }
            }
            out.push(Obec {
                kraj: f[0],
                kraj_index,
                okres: f[1],
                okres_name: f[2],
                okres_index,
                name: f[3],
                value: f[4],
                index,
                region,
                altitude,
            });
        }
        out
    })
}

/// Lower case letters and digits only, so "Svätý A nton" and "Sebedín-
/// Bečov" (Fragment's spelling) meet "Svätý Anton" and "Sebedín-Bečov".
fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// [`key`] without accents, for a name Fragment spells without them
/// ("Dlhe Klčovo").
fn plain(s: &str) -> String {
    key(s)
        .chars()
        .map(|c| match c {
            'á' | 'ä' => 'a',
            'č' => 'c',
            'ď' => 'd',
            'é' | 'ě' => 'e',
            'í' => 'i',
            'ľ' | 'ĺ' => 'l',
            'ň' => 'n',
            'ó' | 'ô' => 'o',
            'ŕ' | 'ř' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' | 'ů' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            c => c,
        })
        .collect()
}

/// The name without Fragment's "(okres)" that tells same-named obce
/// apart.
fn base(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

/// A place name as the project writes it: no "k. ú." in front, no
/// postal code or house number ("č.d. 143, 919 01 Dlhá" → "Dlhá").
fn town(s: &str) -> String {
    let last = s.rsplit(',').next().unwrap_or(s).trim();
    let mut t = last.to_string();
    for p in ["katastrálne územie", "k. ú.", "k.ú.", "k. ú", "k.ú", "obec"] {
        if t.to_lowercase().starts_with(p) {
            t = t[p.len()..].trim().to_string();
        }
    }
    t.split_whitespace()
        .filter(|w| !w.chars().any(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The obec of Fragment's lists that `names` (the project's cadastre,
/// address, …, first is best) name, told apart by an okres that `hints`
/// mention when several obce share the name. None when nothing matches
/// or the name stays ambiguous.
pub fn find(names: &[&str], hints: &[&str]) -> Option<&'static Obec> {
    let hints: Vec<String> = hints.iter().map(|h| key(h)).collect();
    for name in names {
        let t = town(name);
        if t.is_empty() {
            continue;
        }
        for norm in [key as fn(&str) -> String, plain] {
            let want = norm(&t);
            let full: Vec<&Obec> = all().iter().filter(|o| norm(o.name) == want).collect();
            if full.len() == 1 {
                return Some(full[0]);
            }
            let same: Vec<&Obec> = all()
                .iter()
                .filter(|o| norm(base(o.name)) == want)
                .collect();
            if same.len() == 1 {
                return Some(same[0]);
            }
            if same.len() > 1 {
                let told: Vec<&&Obec> = same
                    .iter()
                    .filter(|o| {
                        let k = key(o.okres_name);
                        hints.iter().any(|h| h.contains(&k))
                    })
                    .collect();
                if told.len() == 1 {
                    return Some(told[0]);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_read_whole() {
        assert_eq!(all().len(), 2866);
        // Fragment's own sample (Žarnovica okres, index 10 in BC; obec
        // index 14)
        let o = all().iter().find(|o| o.value == "2587/3/560").unwrap();
        assert_eq!(
            (o.kraj, o.kraj_index, o.okres, o.okres_index, o.index),
            ("BC", 0, "ZC", 10, 14)
        );
        assert_eq!(o.temperature(), -15.0);
    }

    #[test]
    fn dlha_from_project_info() {
        let o = find(&["Dlhá", "č.d. 143, 919 01 Dlhá"], &["Trnava"]).unwrap();
        assert_eq!(
            (o.kraj, o.okres, o.name, o.value),
            ("TA", "TT", "Dlhá", "379/1/180")
        );
        assert_eq!((o.kraj_index, o.okres_index, o.index), (5, 6, 10));
        assert_eq!(o.temperature(), -11.0);
        assert_eq!(o.humidity(), Some(83.41));
        assert_eq!(o.region_index(), 0);
        assert_eq!(find(&["k. ú. Dlhá"], &[]).unwrap().value, "379/1/180");
    }

    #[test]
    fn values_shown_by_fragment() {
        // (value, θe, φe) as Fragment shows them (read 2026-12-06)
        for (v, t, h) in [
            ("2500/1/650", -16.0, 84.86),
            ("913/2/100", -12.0, 83.71),
            ("1132/2/800", -16.0, 84.86),
            ("2351/3/1350", -17.0, 85.13),
            ("384/3/120", -14.0, 84.3),
            ("2643/4/350", -15.0, 84.59),
            ("1533/4/840", -16.0, 84.86),
            ("370/2/280", -13.0, 84.01),
            ("171/1/140", -11.0, 83.41),
            ("28/3/380", -14.0, 84.3),
        ] {
            let o = all().iter().find(|o| o.value == v).unwrap();
            assert_eq!((o.temperature(), o.humidity()), (t, Some(h)), "{v}");
        }
    }

    #[test]
    fn same_names_need_okres() {
        let n = all().iter().filter(|o| base(o.name) == "Bystrá").count();
        assert!(n > 1);
        assert!(find(&["Bystrá"], &[]).is_none());
        assert_eq!(find(&["Bystrá"], &["okres Brezno"]).unwrap().okres, "BR");
        assert!(find(&["Neexistujúca obec"], &[]).is_none());
        assert_eq!(find(&["Dlhé Klčovo"], &[]).unwrap().okres, "VT");
    }
}
