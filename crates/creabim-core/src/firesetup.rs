//! What the fire safety check of a project goes by (George 2026-12-03,
//! PBS concept step 1): whether the building is new or a change, which
//! rules a change follows (decree 94/2004 Z. z. § 98 (2)), the kind of
//! building as the decree's eighth part and § 87, § 88 tell them apart,
//! and the fire equipment the designer gives it (EPS, SHZ, voice alarm).

use serde::{Deserialize, Serialize};

/// New building or a change of one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Work {
    #[default]
    New,
    Change,
}

/// The kinds of building the decree's requirements tell apart (§ 87,
/// § 88, § 90, § 94 to § 97, annex 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Not chosen yet.
    #[default]
    Unset,
    /// § 94 (3): at most two dwelling units, a family house.
    HousingA,
    /// § 94 (5): more than two dwelling units.
    HousingB,
    /// A hotel (§ 87 (4) a)).
    Hotel,
    /// Another building for lodging (§ 87 (4) b), § 88 (1) a), b)).
    Lodging,
    /// A health care building with beds (§ 88 (1) c), § 87 (4) c), § 95).
    HealthBeds,
    /// A health care building without beds (§ 95 (5)).
    Health,
    /// Care of children under three (§ 95).
    Childcare,
    /// Social services with persons severely disabled (§ 96).
    Social,
    Office,
    School,
    /// Shop spaces (§ 87 (4) e)).
    Shop,
    /// An exhibition hall (§ 87 (4) d)).
    Exhibition,
    /// A building with an indoor assembly space (§ 88 (1) d), § 92).
    Assembly,
    /// A garage (§ 88 (4), § 97, annex 1 item 6).
    Garage,
    Industrial,
    /// A store in a one-storey building (§ 87 (1), annex 13).
    StoreOneStorey,
    /// Agricultural production (annex 1 item 7).
    Agricultural,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 18] = [
        Kind::HousingA,
        Kind::HousingB,
        Kind::Hotel,
        Kind::Lodging,
        Kind::HealthBeds,
        Kind::Health,
        Kind::Childcare,
        Kind::Social,
        Kind::Office,
        Kind::School,
        Kind::Shop,
        Kind::Exhibition,
        Kind::Assembly,
        Kind::Garage,
        Kind::Industrial,
        Kind::StoreOneStorey,
        Kind::Agricultural,
        Kind::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Unset => "Not chosen",
            Kind::HousingA => {
                "Housing and lodging, group A (family house, at most 2 dwelling units)"
            }
            Kind::HousingB => "Housing and lodging, group B (more than 2 dwelling units)",
            Kind::Hotel => "Hotel",
            Kind::Lodging => "Other lodging",
            Kind::HealthBeds => "Health care with beds",
            Kind::Health => "Health care without beds",
            Kind::Childcare => "Care of children under three",
            Kind::Social => "Social services",
            Kind::Office => "Offices",
            Kind::School => "School",
            Kind::Shop => "Shop spaces",
            Kind::Exhibition => "Exhibition hall",
            Kind::Assembly => "With an indoor assembly space",
            Kind::Garage => "Garage",
            Kind::Industrial => "Production",
            Kind::StoreOneStorey => "Store in a one-storey building",
            Kind::Agricultural => "Agricultural production",
            Kind::Other => "Other",
        }
    }

    /// Lodging of persons (§ 88 (1) a), b)).
    pub fn lodges(self) -> bool {
        matches!(self, Kind::Hotel | Kind::Lodging)
    }

    /// Not production (§ 87 (5), § 88 (3)).
    pub fn non_production(self) -> bool {
        !matches!(
            self,
            Kind::Unset | Kind::Industrial | Kind::StoreOneStorey | Kind::Agricultural
        )
    }
}

/// The project's fire safety setup.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FireSetup {
    pub work: Work,
    /// A change: was the building's fire safety designed and built by
    /// 30. 9. 2000 (§ 98 (2))?
    pub pbs_by_2000: bool,
    /// A change: was its design documentation finished by 31. 12. 1981
    /// (STN 73 0802:2023 čl. 1, else STN 73 0834)?
    pub pd_by_1981: bool,
    pub kind: Kind,
    /// Electric fire alarm (EPS) and fixed extinguishing (SHZ) and voice
    /// alarm, as designed.
    pub eps: bool,
    pub shz: bool,
    pub voice: bool,
    /// A garage's places for vehicles (§ 88 (4)); none where not given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub garage_places: Option<u32>,
    /// How well the persons the escape routes are for can move (vyhl.
    /// 94/2004 § 67 ods. 1 písm. b), STN 92 0201-3, 9.4): the least able
    /// group the building has.
    pub mobility: Mobility,
    /// Emergency lighting of the escape routes, as designed (§ 73 (2)).
    pub emergency_light: bool,
    /// Hose devices (wall hydrants, hose reels), as designed (vyhl.
    /// 699/2004 § 10, § 12).
    pub hose_device: bool,
    /// A school's kind (STN 92 0202, tab. 6, items 1 to 5).
    pub school: School,
    /// A change by STN 73 0834: the use of the building changes (its
    /// 2.1.2 a) to h)), which takes the change out of group I.
    pub change_use: bool,
    /// A change by STN 73 0834 solved as group III though it is group
    /// II (2.2.3 allows it always).
    pub as_group3: bool,
    /// The building is an immovable cultural monument (STN 73 0834,
    /// 4.1.1): group III only by 2.2.5 b), chapter 4 applies.
    pub monument: bool,
    /// A garage: single, row or mass (STN 92 0201-2, 3.5).
    pub garage_type: GarageType,
    /// A garage's vehicles: group 1, or groups 2 and 3 (STN 92 0201-1,
    /// annex A items 14.1.1 and 14.1.2).
    pub garage_vehicles: GarageVehicles,
    /// A garage built into a building of another use (vstavaná), not
    /// standing free or attached (table 4).
    pub garage_built_in: bool,
    /// No access road is built to this free-standing building (decree
    /// 94/2004 Z. z. § 82 (2): its cost would be out of proportion, or
    /// the place is hard to reach or remote); the report gives why.
    pub access_exempt: bool,
    /// Why, for the report (§ 82 (2)).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub access_exempt_reason: String,
}

/// The kinds of garage STN 92 0201-2 3.5 tells apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GarageType {
    #[default]
    Unset,
    Single,
    Row,
    Mass,
}

impl GarageType {
    pub const ALL: [GarageType; 3] = [GarageType::Single, GarageType::Row, GarageType::Mass];

    pub fn label(self) -> &'static str {
        match self {
            GarageType::Unset => "Not chosen",
            GarageType::Single => "Single garage",
            GarageType::Row => "Row garage",
            GarageType::Mass => "Mass garage",
        }
    }
}

/// The groups of vehicles a garage is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GarageVehicles {
    #[default]
    Unset,
    /// Group 1: passenger cars and the like.
    Group1,
    /// Groups 2 and 3: lorries, buses, tractors.
    Group23,
}

impl GarageVehicles {
    pub const ALL: [GarageVehicles; 2] = [GarageVehicles::Group1, GarageVehicles::Group23];

    pub fn label(self) -> &'static str {
        match self {
            GarageVehicles::Unset => "Not chosen",
            GarageVehicles::Group1 => "Vehicles of group 1 (cars)",
            GarageVehicles::Group23 => "Vehicles of groups 2 and 3 (lorries, buses, tractors)",
        }
    }
}

/// The kinds of school table 6 of STN 92 0202 tells apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum School {
    #[default]
    Unset,
    Kindergarten,
    /// Basic schools, art schools and the like.
    Basic,
    /// Secondary schools, grammar schools, conservatories.
    Secondary,
    University,
    /// Scientific and research institutes.
    Research,
}

impl School {
    pub const ALL: [School; 5] = [
        School::Kindergarten,
        School::Basic,
        School::Secondary,
        School::University,
        School::Research,
    ];

    pub fn label(self) -> &'static str {
        match self {
            School::Unset => "Not chosen",
            School::Kindergarten => "Nursery school",
            School::Basic => "Basic school, art school and the like",
            School::Secondary => "Secondary school, grammar school, conservatory",
            School::University => "University",
            School::Research => "Scientific and research institute",
        }
    }

    /// Its row of the parameter table `extinguisher_k`.
    pub fn key(self) -> Option<&'static str> {
        match self {
            School::Unset => None,
            School::Kindergarten => Some("t6.kindergarten"),
            School::Basic => Some("t6.basic"),
            School::Secondary => Some("t6.secondary"),
            School::University => Some("t6.university"),
            School::Research => Some("t6.research"),
        }
    }
}

/// How persons can move (STN 92 0201-3, tab. 7, rows 1 to 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mobility {
    /// Able to move on their own.
    #[default]
    Able,
    /// With a limited ability to move (small children, the elderly...).
    Limited,
    /// Unable to move on their own.
    Unable,
}

impl Mobility {
    pub const ALL: [Mobility; 3] = [Mobility::Able, Mobility::Limited, Mobility::Unable];

    pub fn label(self) -> &'static str {
        match self {
            Mobility::Able => "Able to move on their own",
            Mobility::Limited => "With a limited ability to move",
            Mobility::Unable => "Unable to move on their own",
        }
    }

    /// The row of the parameter table `escape_s`.
    pub fn key(self) -> &'static str {
        match self {
            Mobility::Able => "able",
            Mobility::Limited => "limited",
            Mobility::Unable => "unable",
        }
    }
}

impl FireSetup {
    pub fn is_default(&self) -> bool {
        *self == FireSetup::default()
    }

    /// The rules the project goes by.
    pub fn regime(&self) -> Regime {
        match self.work {
            Work::New => Regime::New,
            Work::Change if !self.pbs_by_2000 => Regime::ChangeCurrent,
            Work::Change if self.pd_by_1981 => Regime::Change0834,
            Work::Change => Regime::Change0802,
        }
    }
}

/// Which rules the check follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    /// A new building: the decree and STN 92 0201-1 to -4.
    New,
    /// A change designed by the decree like a new building (§ 98 (2)
    /// first sentence).
    ChangeCurrent,
    /// A change of a building whose fire safety was designed by 30. 9.
    /// 2000 and documented by 31. 12. 1981: STN 73 0834.
    Change0834,
    /// The same documented after 1981: STN 73 0802.
    Change0802,
}

impl Regime {
    pub fn label(self) -> &'static str {
        match self {
            Regime::New => "New building: decree 94/2004 Z. z. and STN 92 0201-1 to -4",
            Regime::ChangeCurrent => "Change of a building, by decree 94/2004 Z. z. as a new one (§ 98 (2))",
            Regime::Change0834 => "Change of a building, fire safety by 30. 9. 2000, documentation by 31. 12. 1981: STN 73 0834 (§ 98 (2))",
            Regime::Change0802 => "Change of a building, fire safety by 30. 9. 2000, documentation after 31. 12. 1981: STN 73 0802 (§ 98 (2))",
        }
    }

    /// A change by a norm for older buildings.
    pub fn by_old_norm(self) -> bool {
        matches!(self, Regime::Change0834 | Regime::Change0802)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_picks_its_norm_by_the_dates() {
        let mut s = FireSetup {
            work: Work::Change,
            ..Default::default()
        };
        assert_eq!(s.regime(), Regime::ChangeCurrent);
        s.pbs_by_2000 = true;
        assert_eq!(s.regime(), Regime::Change0802);
        s.pd_by_1981 = true;
        assert_eq!(s.regime(), Regime::Change0834);
        s.work = Work::New;
        assert_eq!(s.regime(), Regime::New);
    }

    #[test]
    fn the_default_setup_is_not_saved() {
        assert!(FireSetup::default().is_default());
        let s = FireSetup {
            eps: true,
            ..Default::default()
        };
        assert!(!s.is_default());
    }
}
