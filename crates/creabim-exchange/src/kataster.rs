//! A parcel's data from the cadastre of real estate (ÚGKK SR, ESKN: the
//! public WMS GetFeatureInfo service), ported from PilonDesigner's
//! `kataster.ts`: the parcel's number, its cadastral district, its area,
//! the kind of land and the number of the sheet of ownership. Owners
//! the public service does not give. The point goes from S-JTSK
//! (EPSG:5514, Křovák) over the Bessel ellipsoid and a seven-parameter
//! transformation to WGS84 and on to Web Mercator (EPSG:3857), in which
//! the service is asked.

const DEG: f64 = std::f64::consts::PI / 180.0;
const BESSEL: (f64, f64) = (6377397.155, 1.0 / 299.1528128);
const WGS84: (f64, f64) = (6378137.0, 1.0 / 298.257223563);

/// Křovák inverse (EPSG method 9819, Guidance Note 7-2): E, N of
/// EPSG:5514 (negative) to latitude and longitude on Bessel, degrees.
pub fn krovak_inverse(e_: f64, n_: f64) -> (f64, f64) {
    let (a, f) = BESSEL;
    let e2 = 2.0 * f - f * f;
    let e = e2.sqrt();
    let phi_c = 49.5 * DEG;
    let lam0 = (24.0 + 50.0 / 60.0) * DEG;
    let alpha_c = (30.0 + 17.0 / 60.0 + 17.30311 / 3600.0) * DEG;
    let phi_p = 78.5 * DEG;
    let kp = 0.9999;
    let s_c = phi_c.sin();
    let big_a = a * (1.0 - e2).sqrt() / (1.0 - e2 * s_c * s_c);
    let big_b = (1.0 + e2 * phi_c.cos().powi(4) / (1.0 - e2)).sqrt();
    let g0 = (s_c / big_b).asin();
    let t0 = (std::f64::consts::FRAC_PI_4 + g0 / 2.0).tan()
        * ((1.0 + e * s_c) / (1.0 - e * s_c)).powf(e * big_b / 2.0)
        / (std::f64::consts::FRAC_PI_4 + phi_c / 2.0)
            .tan()
            .powf(big_b);
    let n = phi_p.sin();
    let r0 = kp * big_a / phi_p.tan();
    // the southing and the westing
    let (xp, yp) = (-n_, -e_);
    let r = xp.hypot(yp);
    let th = yp.atan2(xp);
    let d = th / n;
    let t = 2.0
        * (((r0 / r).powf(1.0 / n) * (std::f64::consts::FRAC_PI_4 + phi_p / 2.0).tan()).atan()
            - std::f64::consts::FRAC_PI_4);
    let u = (alpha_c.cos() * t.sin() - alpha_c.sin() * t.cos() * d.cos()).asin();
    let v = (t.cos() * d.sin() / u.cos()).asin();
    let mut phi = u;
    for _ in 0..20 {
        let nx = 2.0
            * ((t0.powf(-1.0 / big_b)
                * (u / 2.0 + std::f64::consts::FRAC_PI_4)
                    .tan()
                    .powf(1.0 / big_b)
                * ((1.0 + e * phi.sin()) / (1.0 - e * phi.sin())).powf(e / 2.0))
            .atan()
                - std::f64::consts::FRAC_PI_4);
        let done = (nx - phi).abs() < 1e-14;
        phi = nx;
        if done {
            break;
        }
    }
    (phi / DEG, (lam0 - v / big_b) / DEG)
}

fn to_ecef(lat: f64, lon: f64, el: (f64, f64)) -> [f64; 3] {
    let e2 = 2.0 * el.1 - el.1 * el.1;
    let s = (lat * DEG).sin();
    let n = el.0 / (1.0 - e2 * s * s).sqrt();
    [
        n * (lat * DEG).cos() * (lon * DEG).cos(),
        n * (lat * DEG).cos() * (lon * DEG).sin(),
        n * (1.0 - e2) * s,
    ]
}

fn from_ecef(p: [f64; 3], el: (f64, f64)) -> (f64, f64) {
    let e2 = 2.0 * el.1 - el.1 * el.1;
    let r = p[0].hypot(p[1]);
    let mut lat = p[2].atan2(r * (1.0 - e2));
    for _ in 0..10 {
        let s = lat.sin();
        let n = el.0 / (1.0 - e2 * s * s).sqrt();
        lat = (p[2] + e2 * n * s).atan2(r);
    }
    (lat / DEG, p[1].atan2(p[0]) / DEG)
}

/// S-JTSK (EPSG:5514) to WGS84 latitude and longitude, degrees: Křovák,
/// Bessel, the position vector transformation of EPSG:5514
/// (+towgs84=485.021,169.465,483.839,7.786342,4.397554,4.102655,0).
pub fn jtsk_to_wgs84(e: f64, n: f64) -> (f64, f64) {
    let (lat, lon) = krovak_inverse(e, n);
    let [x, y, z] = to_ecef(lat, lon, BESSEL);
    let sec = DEG / 3600.0;
    let (rx, ry, rz) = (7.786342 * sec, 4.397554 * sec, 4.102655 * sec);
    from_ecef(
        [
            485.021 + (x - rz * y + ry * z),
            169.465 + (rz * x + y - rx * z),
            483.839 + (-ry * x + rx * y + z),
        ],
        WGS84,
    )
}

pub fn to_web_mercator(lat: f64, lon: f64) -> (f64, f64) {
    let r = 6378137.0;
    (
        r * lon * DEG,
        r * (std::f64::consts::FRAC_PI_4 + lat * DEG / 2.0).tan().ln(),
    )
}

pub const ESKN: &str = "https://kataster.skgeodesy.sk/eskn/services/NR";

/// The register of the cadastre asked: C (the parcels as they are used)
/// or E (the parcels as they are owned).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Register {
    C,
    E,
}

/// The GetFeatureInfo address for a point in S-JTSK.
pub fn eskn_url(e: f64, n: f64, reg: Register) -> String {
    let (lat, lon) = jtsk_to_wgs84(e, n);
    let (x, y) = to_web_mercator(lat, lon);
    let d = 2.0;
    let (svc, layer) = match reg {
        Register::C => ("kn_wms_norm", "5"),
        Register::E => ("uo_wms_norm", "0"),
    };
    format!(
        "{ESKN}/{svc}/MapServer/WmsServer?service=WMS&version=1.3.0&request=GetFeatureInfo&layers={layer}&query_layers={layer}&styles=&crs=EPSG:3857&bbox={:.2},{:.2},{:.2},{:.2}&width=41&height=41&i=20&j=20&info_format=text/xml&feature_count=3",
        x - d,
        y - d,
        x + d,
        y + d
    )
}

/// What the cadastre says of a parcel.
#[derive(Clone, Debug, PartialEq)]
pub struct Parcel {
    pub register: Register,
    pub number: Option<String>,
    pub district_code: Option<String>,
    pub district: Option<String>,
    /// Its area, m².
    pub area: Option<f64>,
    pub land_kind: Option<String>,
    /// The number of its sheet of ownership.
    pub sheet: Option<String>,
}

fn un_xml(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// A GetFeatureInfo answer (text/xml, a FIELDS element with attributes)
/// read as a parcel.
pub fn parse_eskn(xml: &str, reg: Register) -> Option<Parcel> {
    let start = xml.find("<FIELDS")? + "<FIELDS".len();
    let rest = &xml[start..];
    let body = &rest[..rest.find('>')?];
    let mut fields: Vec<(String, String)> = vec![];
    let mut s = body;
    while let Some(eq) = s.find('=') {
        let key = s[..eq].split_whitespace().last().unwrap_or("").to_string();
        let after = s[eq + 1..].trim_start();
        let Some(inner) = after.strip_prefix('"') else {
            break;
        };
        let Some(end) = inner.find('"') else { break };
        let value = un_xml(&inner[..end]);
        if !key.is_empty() && !value.is_empty() && value != "Null" {
            fields.push((key, value));
        }
        s = &inner[end + 1..];
    }
    let pick = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| fields.iter().find(|f| f.0 == *k).map(|f| f.1.clone()))
    };
    let p = Parcel {
        register: reg,
        number: pick(&["ČísloparcelyregistraC", "ČísloparcelyregistraE"]),
        district_code: pick(&["Kódkatastrálnehoúzemia"]),
        district: pick(&["Názovkatastrálnehoúzemia"]),
        area: pick(&["VýmeraSPIvm2"])
            .and_then(|v| v.replace(',', ".").parse::<f64>().ok())
            .filter(|v| v.is_finite()),
        land_kind: pick(&["Názovdruhupozemku"]),
        sheet: pick(&["Číslolistuvlastníctva"]),
    };
    (p.number.is_some() || p.district.is_some()).then_some(p)
}

/// A parcel of a map package's cadastre (Pilon Map Downloader's
/// `situacia.dxf`: boundaries on `KN_parcely_C`, numbers on `KN_cisla_C`),
/// in the drawing's own coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct MapParcel {
    /// Its number as the map writes it ("225/1").
    pub number: String,
    pub register: Register,
    /// Where its number stands: a point inside it, to ask the cadastre at.
    pub at: glam::DVec2,
    /// Its whole boundary, where the map closes it (a parcel cut off by
    /// the map's edge has none).
    pub ring: Option<Vec<glam::DVec2>>,
}

impl MapParcel {
    /// Its area drawn in the map, m² (not the cadastre's official one).
    pub fn drawn_area(&self) -> Option<f64> {
        self.ring.as_deref().map(ring_area)
    }

    /// Whether point `p` (the drawing's coordinates) lies in it.
    pub fn holds(&self, p: glam::DVec2) -> bool {
        self.ring.as_deref().is_some_and(|r| ring_holds(r, p))
    }
}

/// A closed ring's area.
pub fn ring_area(r: &[glam::DVec2]) -> f64 {
    let n = r.len();
    (0..n)
        .map(|i| r[i].perp_dot(r[(i + 1) % n]))
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Whether `p` lies inside closed ring `r` (even–odd).
pub fn ring_holds(r: &[glam::DVec2], p: glam::DVec2) -> bool {
    let mut inside = false;
    let n = r.len();
    for i in 0..n {
        let (a, b) = (r[i], r[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

fn fold(s: &str) -> String {
    s.to_lowercase()
        .replace(['č'], "c")
        .replace(['í'], "i")
        .replace(['á'], "a")
}

/// A layer of the cadastre: `Some((numbers, register))` for one with
/// the parcels' boundaries (false) or their numbers (true).
fn kn_layer(layer: &str) -> Option<(bool, Register)> {
    let n = fold(layer);
    let kn = n.starts_with("kn") || n.contains("parcel") || n.contains("katast");
    if !kn {
        return None;
    }
    let reg = if n.ends_with("_e") || n.ends_with(" e") || n.ends_with("-e") {
        Register::E
    } else {
        Register::C
    };
    let numbers = n.contains("cisl") || n.contains("text") || n.contains("popis");
    Some((numbers, reg))
}

/// Whether `s` reads as a parcel's number: "225", "225/1".
fn is_parcel_number(s: &str) -> bool {
    let mut parts = s.split('/');
    let digits =
        |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let first = parts.next();
    match parts.next() {
        None => digits(first),
        Some(second) => digits(first) && digits(Some(second)) && parts.next().is_none(),
    }
}

/// The parcels a map package's drawing gives: each number of its
/// cadastre with the smallest closed boundary of the same register
/// round it, in the order the map writes them; one number once.
pub fn map_parcels(d: &crate::dxf::DxfImport) -> Vec<MapParcel> {
    let rings: Vec<(Register, &Vec<glam::DVec2>)> = d
        .polys
        .iter()
        .filter(|p| p.closed && p.pts.len() >= 3)
        .filter_map(|p| match kn_layer(&p.layer) {
            Some((false, reg)) => Some((reg, &p.pts)),
            _ => None,
        })
        .collect();
    let mut out: Vec<MapParcel> = vec![];
    for t in &d.texts {
        let Some((true, reg)) = kn_layer(&t.layer) else {
            continue;
        };
        let number = t.text.trim().to_string();
        if !is_parcel_number(&number) || out.iter().any(|p| p.number == number && p.register == reg)
        {
            continue;
        }
        let ring = rings
            .iter()
            .filter(|(r, pts)| *r == reg && ring_holds(pts, t.p))
            .map(|(_, pts)| *pts)
            .min_by(|a, b| ring_area(a).total_cmp(&ring_area(b)))
            .cloned();
        out.push(MapParcel {
            number,
            register: reg,
            at: t.p,
            ring,
        });
    }
    out
}

/// The C-register parcels of the map packages in `model` (its visible
/// DXF references) with a closed boundary: each number and its boundary
/// where the views show it, model metres. A map is read once per file and
/// kept while the file stays as it was, so drawings that ask again stay
/// quick. For [`creabim_geom::parcels::set_provider`].
pub fn model_parcels(model: &creabim_core::Model) -> Vec<(String, Vec<glam::DVec2>)> {
    use creabim_core::reference::RefSource;
    use creabim_core::ElementKind;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    type Key = (String, Option<std::time::SystemTime>, u64, Option<u64>);
    static CACHE: OnceLock<Mutex<HashMap<Key, Arc<Vec<MapParcel>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    let mut out: Vec<(String, Vec<glam::DVec2>)> = vec![];
    for e in model.iter() {
        let ElementKind::Reference(r) = &e.kind else {
            continue;
        };
        let RefSource::Dxf { path, unit } = &r.source else {
            continue;
        };
        if r.hidden {
            continue;
        }
        let file = creabim_core::refpath::resolved(path);
        let meta = std::fs::metadata(&file).ok();
        let key: Key = (
            file.clone(),
            meta.as_ref().and_then(|m| m.modified().ok()),
            meta.as_ref().map_or(0, |m| m.len()),
            unit.map(f64::to_bits),
        );
        let got = cache.lock().ok().and_then(|c| c.get(&key).cloned());
        let parcels = match got {
            Some(p) => p,
            None => {
                let Ok(bytes) = std::fs::read(&file) else {
                    continue;
                };
                let d = crate::dxf::read(&crate::dxf::decode(&bytes), *unit);
                let p = Arc::new(
                    map_parcels(&d)
                        .into_iter()
                        .filter(|p| p.register == Register::C && p.ring.is_some())
                        .collect::<Vec<_>>(),
                );
                if let Ok(mut c) = cache.lock() {
                    c.insert(key, p.clone());
                }
                p
            }
        };
        for p in parcels.iter() {
            if out.iter().any(|(n, _)| *n == p.number) {
                continue;
            }
            if let Some(ring) = &p.ring {
                out.push((p.number.clone(), ring.iter().map(|q| r.place(*q)).collect()));
            }
        }
    }
    out
}

/// Parcels' numbers in the cadastre's order: by the number before the
/// slash, then after it ("9/2" before "225/1" before "225/10").
pub fn parcel_order(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| {
        let mut it = s.split('/').map(|p| p.parse::<u64>().unwrap_or(u64::MAX));
        (it.next().unwrap_or(0), it.next().unwrap_or(0))
    };
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn krovak_inverse_matches_the_epsg_example() {
        // Guidance Note 7-2, method 9819
        let (lat, lon) = krovak_inverse(-568990.997, -1050538.643);
        assert!((lat - (50.0 + 12.0 / 60.0 + 32.442 / 3600.0)).abs() < 1e-6);
        assert!((lon - (16.0 + 50.0 / 60.0 + 59.179 / 3600.0)).abs() < 1e-6);
    }

    #[test]
    fn jtsk_goes_to_wgs84_with_the_datum_shift() {
        let b = krovak_inverse(-576800.0, -1279500.0);
        let w = jtsk_to_wgs84(-576800.0, -1279500.0);
        assert!(w.0 > 48.0 && w.0 < 48.3 && w.1 > 17.0 && w.1 < 17.3);
        let dm = ((w.0 - b.0) * 111_000.0).hypot((w.1 - b.1) * 74_000.0);
        assert!(dm > 50.0 && dm < 200.0, "{dm}");
        let url = eskn_url(-576800.0, -1279500.0, Register::C);
        assert!(
            url.contains("kn_wms_norm/MapServer/WmsServer?")
                && url.contains("crs=EPSG:3857&bbox=1")
        );
    }

    fn kn_map() -> crate::dxf::DxfImport {
        use glam::DVec2 as V;
        let poly = |layer: &str, pts: &[(f64, f64)], closed: bool| crate::dxf::Poly {
            pts: pts.iter().map(|&(x, y)| V::new(x, y)).collect(),
            closed,
            layer: layer.into(),
            dashed: false,
            z: None,
        };
        let text = |layer: &str, s: &str, x: f64, y: f64| crate::dxf::Text {
            p: V::new(x, y),
            text: s.into(),
            h: 0.5,
            angle: 0.0,
            layer: layer.into(),
            align: 1,
            wf: 1.0,
        };
        crate::dxf::DxfImport {
            polys: vec![
                // two plots side by side, a road below cut by the map's edge
                poly(
                    "KN_parcely_C",
                    &[(0.0, 0.0), (20.0, 0.0), (20.0, 30.0), (0.0, 30.0)],
                    true,
                ),
                poly(
                    "KN_parcely_C",
                    &[(20.0, 0.0), (40.0, 0.0), (40.0, 30.0), (20.0, 30.0)],
                    true,
                ),
                poly("KN_parcely_C", &[(-50.0, -1.0), (90.0, -1.0)], false),
                poly("ZBGIS_budovy", &[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0)], true),
            ],
            texts: vec![
                text("KN_cisla_C", "225/1", 10.0, 15.0),
                text("KN_cisla_C", "225/2", 30.0, 15.0),
                text("KN_cisla_C", "486", 10.0, -5.0),
                text("KN_cisla_C", "225/1", 11.0, 16.0),
                text("TEREN_koty", "164.2", 5.0, 5.0),
            ],
            fills: vec![],
            points: vec![],
            faces: vec![],
            has3d: false,
            layers: vec![],
            unit: 1.0,
            bounds: None,
        }
    }

    #[test]
    fn a_map_package_gives_its_parcels_with_their_boundaries() {
        let p = map_parcels(&kn_map());
        let names: Vec<&str> = p.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(names, ["225/1", "225/2", "486"]);
        assert_eq!(p[0].drawn_area(), Some(600.0));
        assert!(p[0].holds(glam::DVec2::new(5.0, 5.0)));
        assert!(!p[1].holds(glam::DVec2::new(5.0, 5.0)));
        // the road runs off the map: its number, no boundary
        assert_eq!(p[2].ring, None);
        assert!(p.iter().all(|p| p.register == Register::C));
    }

    #[test]
    fn parcel_numbers_sort_as_the_cadastre_writes_them() {
        let mut v = vec!["225/10", "225/2", "9/2", "225/1", "226"];
        v.sort_by(|a, b| parcel_order(a, b));
        assert_eq!(v, ["9/2", "225/1", "225/2", "225/10", "226"]);
        assert!(is_parcel_number("225/1") && is_parcel_number("486"));
        assert!(!is_parcel_number("164.2") && !is_parcel_number("1/2/3") && !is_parcel_number(""));
    }

    #[test]
    fn an_answer_reads_as_a_parcel() {
        let xml = r#"<?xml version="1.0"?><FeatureInfoResponse><FIELDS ČísloparcelyregistraC="1234/5" Kódkatastrálnehoúzemia="804959" Názovkatastrálnehoúzemia="Ružinov" VýmeraSPIvm2="635" Názovdruhupozemku="Záhrada" Číslolistuvlastníctva="4521" Poznámka="Null"/></FeatureInfoResponse>"#;
        let p = parse_eskn(xml, Register::C).unwrap();
        assert_eq!(p.number.as_deref(), Some("1234/5"));
        assert_eq!(p.district.as_deref(), Some("Ružinov"));
        assert_eq!(p.area, Some(635.0));
        assert_eq!(p.sheet.as_deref(), Some("4521"));
        assert_eq!(p.land_kind.as_deref(), Some("Záhrada"));
        assert!(parse_eskn("<x/>", Register::C).is_none());
    }
}
