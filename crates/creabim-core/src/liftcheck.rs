//! A lift's car against STN EN 81-20, 5.4.2 to 5.4.7: the largest floor
//! for its load, its persons, the pit its apron needs, the railing on its
//! roof and its glass. The norm's values come from the designer's tables
//! ([`crate::fireparams`]); home and vacuum lifts are not its subject.

use crate::fireparams::{find, number, ParamTable};
use crate::lift::{Lift, LiftDrive, LiftSide, CAR_WALL};
use crate::Model;
use glam::DVec2;

/// Rated load kg and the largest floor m² (table 6); the row "+100" adds
/// to the last for each further 100 kg.
pub const CAR_AREA: &str = "lift_car_area";
/// The same for hydraulic goods lifts with people (table 7).
pub const CAR_AREA_GOODS: &str = "lift_car_area_goods";
/// Persons and the smallest floor m² (table 8); "+1" for each further one.
pub const PERSONS: &str = "lift_persons";
/// The laminated glass of the car's walls by the inscribed circle, m
/// (table 9): circle, toughened, laminated.
pub const CAR_GLASS: &str = "lift_car_glass";
/// Single values by key: person_mass, apron, roof_gap, handrail_from,
/// handrail_to.
pub const PARAMS: &str = "lift_params";

pub const TABLES: [&str; 5] = [CAR_AREA, CAR_AREA_GOODS, PERSONS, CAR_GLASS, PARAMS];

/// A table of growing pairs, and what each further step adds.
#[derive(Clone, Debug, Default)]
struct Curve {
    rows: Vec<(f64, f64)>,
    /// Each `step.0` more of the first gives `step.1` more of the second.
    step: Option<(f64, f64)>,
}

impl Curve {
    fn read(t: &ParamTable) -> Option<Curve> {
        let mut c = Curve::default();
        for r in &t.rows {
            let [a, b, ..] = r.as_slice() else { continue };
            let Some(b) = number(b) else { continue };
            match a.strip_prefix('+') {
                Some(a) => c.step = Some((number(a).filter(|v| *v > 0.0)?, b)),
                None => c.rows.push((number(a)?, b)),
            }
        }
        c.rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        (!c.rows.is_empty()).then_some(c)
    }

    /// The second for `x` of the first, between the rows in proportion;
    /// none under the first row, or over the last with no step.
    fn at(&self, x: f64) -> Option<f64> {
        let (first, last) = (self.rows.first()?, self.rows.last()?);
        if x < first.0 - 1e-9 {
            return None;
        }
        if x > last.0 {
            let (a, b) = self.step?;
            return Some(last.1 + (x - last.0) / a * b);
        }
        let i = self.rows.partition_point(|r| r.0 < x - 1e-9);
        let hi = self.rows.get(i).unwrap_or(last);
        let lo = self.rows[i.saturating_sub(1)];
        if hi.0 - lo.0 < 1e-9 {
            return Some(hi.1);
        }
        Some(lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0))
    }

    /// The least of the first that allows `y` of the second: whole steps
    /// over the last row.
    fn needed(&self, y: f64) -> Option<f64> {
        let last = self.rows.last()?;
        if y > last.1 + 1e-9 {
            let (a, b) = self.step.filter(|s| s.1 > 0.0)?;
            return Some(last.0 + ((y - last.1) / b - 1e-9).ceil() * a);
        }
        let i = self.rows.partition_point(|r| r.1 < y - 1e-9);
        let hi = self.rows[i];
        if i == 0 {
            return Some(hi.0);
        }
        let lo = self.rows[i - 1];
        Some(lo.0 + (hi.0 - lo.0) * (y - lo.1) / (hi.1 - lo.1))
    }

    /// The most whole ones of the first with at least their second in `y`.
    fn most(&self, y: f64) -> u32 {
        let fit = self.rows.iter().rev().find(|r| r.1 <= y + 1e-9);
        let Some(fit) = fit else { return 0 };
        let more = match (self.rows.last(), self.step) {
            (Some(last), Some((a, b))) if fit.0 == last.0 && b > 0.0 => {
                ((y - last.1) / b + 1e-9).floor() * a
            }
            _ => 0.0,
        };
        (fit.0 + more) as u32
    }
}

/// The norm's tables.
#[derive(Clone, Debug)]
pub struct Rules {
    area: Curve,
    goods: Option<Curve>,
    persons: Curve,
    person_mass: f64,
    apron: Option<f64>,
    roof_gap: Option<f64>,
    handrail: Option<(f64, f64)>,
    /// Circle, toughened, laminated.
    glass: Vec<(f64, String, String)>,
}

/// The glass a car's walls need, as the norm writes it, in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Glass {
    pub toughened: String,
    pub laminated: String,
    /// The heights a handrail goes between.
    pub handrail: Option<(f64, f64)>,
}

/// What the norm says of one lift.
#[derive(Clone, Debug, PartialEq)]
pub struct CarCheck {
    /// The car's floor, m².
    pub area: f64,
    /// The largest for its load; none: the load is under the table.
    pub area_max: Option<f64>,
    pub persons_max: u32,
    /// The car's apron, which the pit has to take at the lowest stop.
    pub apron: Option<f64>,
    /// A hydraulic goods lift with a floor over table 6: the load its car,
    /// frame and safety gear are designed for, kg (5.4.2.2.4).
    pub design_load: Option<f64>,
    /// The sides without doors where the gap from the car to the shaft wall
    /// asks for a railing on the car's roof.
    pub roof_gaps: Vec<(LiftSide, f64)>,
    /// Of a glass car; none too when its walls are over the table.
    pub glass: Option<Glass>,
}

impl CarCheck {
    pub fn area_ok(&self) -> bool {
        self.area_max.is_some_and(|m| self.area <= m + 1e-6)
    }
}

impl Rules {
    /// From the project's own tables or the application's; none without
    /// the loads and the persons.
    pub fn read(own: &[ParamTable]) -> Option<Rules> {
        let curve = |id| Curve::read(find(own, id)?);
        let params = find(own, PARAMS)?;
        let value = |key| number(params.cell(key, "value"));
        let glass = find(own, CAR_GLASS).map_or(vec![], |t| {
            t.rows
                .iter()
                .filter_map(|r| match r.as_slice() {
                    [c, a, b, ..] => Some((number(c)?, a.clone(), b.clone())),
                    _ => None,
                })
                .collect()
        });
        Some(Rules {
            area: curve(CAR_AREA)?,
            goods: curve(CAR_AREA_GOODS),
            persons: curve(PERSONS)?,
            person_mass: value("person_mass").filter(|v| *v > 0.0)?,
            apron: value("apron"),
            roof_gap: value("roof_gap"),
            handrail: value("handrail_from").zip(value("handrail_to")),
            glass,
        })
    }

    /// The persons its load and its floor allow, the fewer of the two.
    pub fn persons(&self, l: &Lift) -> u32 {
        let by_load = (l.load / self.person_mass + 1e-9).floor() as u32;
        by_load.min(self.persons.most(l.car[0] * l.car[1]))
    }

    pub fn check(&self, l: &Lift, model: &Model) -> CarCheck {
        let area = l.car[0] * l.car[1];
        let goods = (l.goods && l.drive == LiftDrive::Hydraulic)
            .then_some(self.goods.as_ref())
            .flatten();
        let area_max = goods.unwrap_or(&self.area).at(l.load);
        let design_load = goods
            .and_then(|_| self.area.needed(area))
            .filter(|kg| *kg > l.load + 1e-6);

        let lay = l.layout(model);
        let doors = l.door_sides(&lay.stops);
        let half = DVec2::from(lay.clear) / 2.0;
        let [a, b] = lay.car;
        // from the car's outside
        let gap = |s: LiftSide| {
            let clear = match s {
                LiftSide::Front => a.y + half.y,
                LiftSide::Right => half.x - b.x,
                LiftSide::Back => half.y - b.y,
                LiftSide::Left => a.x + half.x,
            };
            clear - CAR_WALL
        };
        let roof_gaps = self.roof_gap.map_or(vec![], |max| {
            LiftSide::ALL
                .into_iter()
                .filter(|s| !doors.contains(s))
                .map(|s| (s, gap(s)))
                .filter(|(_, v)| *v > max + 1e-6)
                .collect()
        });

        // one pane to a wall: the circle in the largest one without doors
        let glass = l
            .glass_car
            .then(|| {
                let wide = LiftSide::ALL
                    .into_iter()
                    .filter(|s| !doors.contains(s))
                    .map(|s| match s {
                        LiftSide::Front | LiftSide::Back => l.car[0],
                        _ => l.car[1],
                    })
                    .fold(0.0, f64::max);
                let circle = wide.min(l.car[2]);
                self.glass.iter().find(|g| circle <= g.0 + 1e-6)
            })
            .flatten()
            .map(|(_, a, b)| Glass {
                toughened: a.clone(),
                laminated: b.clone(),
                handrail: self.handrail,
            });
        CarCheck {
            area,
            area_max,
            persons_max: self.persons(l),
            apron: self.apron,
            design_load,
            roof_gaps,
            glass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lift::KINDS;
    use crate::ElementId;

    /// Made-up values, not the norm's.
    const TABLES: &str = "#table lift_car_area
#columns load\tarea
100\t0,5
600\t1,5
1000\t2,5
+100\t0,2
#table lift_car_area_goods
#columns load\tarea
600\t3,0
1000\t5,0
+100\t0,5
#table lift_persons
#columns persons\tarea
1\t0,3
2\t0,5
3\t0,7
+1\t0,1
#table lift_car_glass
#columns circle\ttoughened\tlaminated
1\t1+1\t2+2
2\t3+3\t4+4
#table lift_params
#columns key\tvalue
person_mass\t80
apron\t0,7
roof_gap\t0,25
handrail_from\t0,8
handrail_to\t1,0
";

    fn rules() -> Rules {
        Rules::read(&crate::fireparams::parse(TABLES)).unwrap()
    }

    fn lift(load: f64, car: [f64; 2]) -> Lift {
        let mut l = Lift::new(ElementId::new(), DVec2::ZERO, &KINDS[2]);
        l.load = load;
        l.car = [car[0], car[1], 2.2];
        l
    }

    #[test]
    fn the_floor_goes_by_the_load_between_and_over_the_rows() {
        let (r, m) = (rules(), Model::default());
        let max = |kg: f64| r.check(&lift(kg, [1.0, 1.0]), &m).area_max;
        assert_eq!(max(90.0), None);
        assert_eq!(max(100.0), Some(0.5));
        assert!((max(800.0).unwrap() - 2.0).abs() < 1e-9);
        assert!((max(1250.0).unwrap() - 3.0).abs() < 1e-9);
        assert!(!r.check(&lift(600.0, [1.0, 1.6]), &m).area_ok());
        assert!(r.check(&lift(600.0, [1.0, 1.5]), &m).area_ok());
    }

    #[test]
    fn persons_are_the_fewer_by_the_load_and_the_floor() {
        let r = rules();
        assert_eq!(r.persons(&lift(800.0, [1.0, 0.6])), 2);
        assert_eq!(r.persons(&lift(800.0, [1.0, 1.0])), 6);
        assert_eq!(r.persons(&lift(300.0, [1.0, 1.0])), 3);
        assert_eq!(r.persons(&lift(300.0, [0.5, 0.5])), 0);
    }

    #[test]
    fn a_hydraulic_goods_lift_takes_more_floor_and_a_larger_design_load() {
        let (r, m) = (rules(), Model::default());
        let mut l = lift(600.0, [1.5, 2.0]);
        assert!(!r.check(&l, &m).area_ok());
        l.goods = true;
        assert!(!r.check(&l, &m).area_ok());
        l.drive = LiftDrive::Hydraulic;
        let c = r.check(&l, &m);
        assert!(c.area_ok());
        // 2.5 m² at 1000 kg and three steps of 0.2 for the rest
        assert_eq!(c.design_load, Some(1300.0));
    }

    #[test]
    fn glass_goes_by_the_largest_wall_and_the_railing_by_the_gap() {
        let (r, m) = (rules(), Model::default());
        let mut l = lift(600.0, [0.9, 1.0]);
        assert_eq!(r.check(&l, &m).glass, None);
        l.glass_car = true;
        assert_eq!(r.check(&l, &m).glass.unwrap().toughened, "1+1");
        l.car[1] = 1.4;
        assert_eq!(r.check(&l, &m).glass.unwrap().laminated, "4+4");
        l.car[1] = 2.4;
        l.car[2] = 2.2;
        assert_eq!(r.check(&l, &m).glass, None);
        let gaps = r.check(&l, &m).roof_gaps;
        assert!(gaps.iter().any(|g| g.0 == l.counterweight && g.1 > 0.25));
        assert!(!gaps.iter().any(|g| g.0 == LiftSide::Right));
    }
}
