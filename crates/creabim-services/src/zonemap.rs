//! The snow and wind zones of Slovakia by the site (George 2026-12-07):
//! the maps of STN EN 1991-1-3/NA (sk 1–5, sAd 1–4) and STN EN
//! 1991-1-4/NA (vb,0 24/26/30/33 m/s) as polygons in WGS84, read from
//! the private file [`FILE`] next to the norm tables (the maps are the
//! norm's, so the file is not in the repository).
//!
//! The file holds `{"sk": FeatureCollection, "sAd": …, "vb0": …}`; each
//! feature has `zone` (1…) and `value` in its properties and a
//! MultiPolygon in degrees (lon, lat).

use serde_json::Value;

/// The file of the zone maps in the folder of the norm tables.
pub const FILE: &str = "zony-sneh-vietor.json";

/// Closer than this to the border of another zone the zone is to be
/// checked in the norm's map, km (the maps are fitted to about 0,3 km).
pub const NEAR_KM: f64 = 1.0;

/// The maps in the file, by key.
pub const MAPS: [&str; 3] = ["sk", "sAd", "vb0"];

#[derive(Clone, Debug, PartialEq)]
struct Poly {
    rings: Vec<Vec<[f64; 2]>>,
    bbox: [f64; 4],
}

#[derive(Clone, Debug, PartialEq)]
struct Zone {
    zone: u32,
    value: String,
    polys: Vec<Poly>,
}

/// The zone maps of the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZoneMaps {
    maps: Vec<(String, Vec<Zone>)>,
}

/// A map's zone at a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// 1… as in the map's legend.
    pub zone: u32,
    /// The legend's value: the zone again, 24/26/30/33 m/s for vb,0, or
    /// "N/A" where sAd is not considered.
    pub value: String,
    /// How far the nearest other zone is, km.
    pub edge_km: f64,
}

impl Hit {
    /// The point is so close to another zone that the map is to be read.
    pub fn near(&self) -> bool {
        self.edge_km < NEAR_KM
    }
}

impl ZoneMaps {
    /// Reads the file's text. Err says what is wrong.
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut maps = vec![];
        for key in MAPS {
            let Some(fc) = v.get(key) else { continue };
            let mut zones = vec![];
            for f in fc["features"].as_array().into_iter().flatten() {
                let p = &f["properties"];
                let zone = p["zone"].as_u64().unwrap_or(0) as u32;
                let value = match &p["value"] {
                    Value::String(s) => s.clone(),
                    Value::Null => zone.to_string(),
                    x => x.to_string(),
                };
                let mut polys = vec![];
                for poly in f["geometry"]["coordinates"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    let rings: Vec<Vec<[f64; 2]>> = poly
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|r| {
                            r.as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
                                .collect()
                        })
                        .filter(|r: &Vec<[f64; 2]>| r.len() >= 3)
                        .collect();
                    let Some(outer) = rings.first() else { continue };
                    let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                    for p in outer {
                        bbox = [
                            bbox[0].min(p[0]),
                            bbox[1].min(p[1]),
                            bbox[2].max(p[0]),
                            bbox[3].max(p[1]),
                        ];
                    }
                    polys.push(Poly { rings, bbox });
                }
                if zone > 0 && !polys.is_empty() {
                    zones.push(Zone { zone, value, polys });
                }
            }
            if !zones.is_empty() {
                maps.push((key.to_string(), zones));
            }
        }
        if maps.is_empty() {
            return Err("v súbore nie je žiadna mapa oblastí (sk, sAd, vb0)".into());
        }
        Ok(Self { maps })
    }

    /// The zone of map `key` at latitude `lat`, longitude `lon`
    /// (degrees, WGS84); none outside Slovakia or without the map.
    pub fn at(&self, key: &str, lat: f64, lon: f64) -> Option<Hit> {
        let zones = &self.maps.iter().find(|m| m.0 == key)?.1;
        let mut hit = zones
            .iter()
            .position(|z| z.polys.iter().any(|p| inside(p, lon, lat)));
        if hit.is_none() {
            // the narrow gaps between the zones, or just at the border
            let (i, d) = zones
                .iter()
                .enumerate()
                .map(|(i, z)| (i, edge_km(&z.polys, lat, lon)))
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            hit = (d < 0.5).then_some(i);
        }
        let i = hit?;
        let edge = zones
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, z)| edge_km(&z.polys, lat, lon))
            .fold(f64::INFINITY, f64::min);
        Some(Hit {
            zone: zones[i].zone,
            value: zones[i].value.clone(),
            edge_km: edge,
        })
    }
}

fn in_ring(r: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut c = false;
    let mut j = r.len() - 1;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[j]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

fn inside(p: &Poly, x: f64, y: f64) -> bool {
    x >= p.bbox[0]
        && x <= p.bbox[2]
        && y >= p.bbox[1]
        && y <= p.bbox[3]
        && in_ring(&p.rings[0], x, y)
        && !p.rings[1..].iter().any(|h| in_ring(h, x, y))
}

/// The distance from the point to the polygons' edges, km (locally flat).
fn edge_km(polys: &[Poly], lat: f64, lon: f64) -> f64 {
    let kx = 111.32 * lat.to_radians().cos();
    let ky = 110.57;
    let mut best = f64::INFINITY;
    for p in polys {
        let m = 0.05;
        if lon < p.bbox[0] - m || lon > p.bbox[2] + m || lat < p.bbox[1] - m || lat > p.bbox[3] + m
        {
            continue;
        }
        for r in &p.rings {
            for w in r.windows(2) {
                let (ax, ay) = ((w[0][0] - lon) * kx, (w[0][1] - lat) * ky);
                let (bx, by) = ((w[1][0] - lon) * kx, (w[1][1] - lat) * ky);
                let (dx, dy) = (bx - ax, by - ay);
                let l = dx * dx + dy * dy;
                let t = if l > 0.0 {
                    (-(ax * dx + ay * dy) / l).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                best = best.min((ax + t * dx).hypot(ay + t * dy));
            }
        }
    }
    best
}

/// The wind zone (CSS 01/2026 III-5.3 (2), keys of the statics' wind
/// zones 1–4) for the map's zone and the site's altitude: zone 3 is
/// 700–1300 m n. m., zone 4 above 1300 m; the larger of the map's and
/// the altitude's.
pub fn wind_zone(map_zone: u32, altitude: f64) -> u32 {
    let by_altitude = if altitude > 1300.0 {
        4
    } else if altitude >= 700.0 {
        3
    } else {
        1
    };
    map_zone.max(by_altitude)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f64, y0: f64, s: f64) -> String {
        format!(
            "[[[{x0},{y0}],[{x1},{y0}],[{x1},{y1}],[{x0},{y1}],[{x0},{y0}]]]",
            x1 = x0 + s,
            y1 = y0 + s
        )
    }

    fn maps() -> ZoneMaps {
        // two zones side by side at 48–49° N: zone 1 west of 18°, 2 east
        let fc = |v1: &str, v2: &str| {
            format!(
                r#"{{"type":"FeatureCollection","features":[
                {{"type":"Feature","properties":{{"zone":1,"value":{v1}}},"geometry":{{"type":"MultiPolygon","coordinates":[{}]}}}},
                {{"type":"Feature","properties":{{"zone":2,"value":{v2}}},"geometry":{{"type":"MultiPolygon","coordinates":[{}]}}}}]}}"#,
                square(17.0, 48.0, 1.0),
                square(18.0, 48.0, 1.0)
            )
        };
        ZoneMaps::parse(&format!(
            r#"{{"sk":{},"vb0":{}}}"#,
            fc("1", "2"),
            fc("24", "26")
        ))
        .unwrap()
    }

    #[test]
    fn a_point_takes_the_zone_it_lies_in() {
        let m = maps();
        let h = m.at("sk", 48.5, 17.5).unwrap();
        assert_eq!(h.zone, 1);
        assert!(!h.near(), "{} km", h.edge_km);
        assert_eq!(m.at("vb0", 48.5, 18.5).unwrap().value, "26");
        assert!(m.at("sk", 50.0, 17.5).is_none(), "outside the map");
        assert!(m.at("sAd", 48.5, 17.5).is_none(), "no such map");
    }

    #[test]
    fn near_another_zone_the_map_is_to_be_read() {
        // 18° E is the border; 0,005° of longitude ≈ 0,37 km at 48,5° N
        let h = maps().at("sk", 48.5, 17.995).unwrap();
        assert_eq!(h.zone, 1);
        assert!(h.near() && h.edge_km < 0.5, "{} km", h.edge_km);
    }

    #[test]
    fn the_wind_zone_rises_with_the_altitude() {
        assert_eq!(wind_zone(1, 185.0), 1);
        assert_eq!(wind_zone(2, 699.0), 2);
        assert_eq!(wind_zone(2, 700.0), 3);
        assert_eq!(wind_zone(1, 1301.0), 4);
        assert_eq!(wind_zone(3, 400.0), 3, "the map's zone stays");
    }
}
