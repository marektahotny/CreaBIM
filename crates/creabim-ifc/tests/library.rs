//! A maker's IFC file read into objects of the element library (stage 6):
//! an object type with representation maps (as Revit writes a maker's
//! family; made-up makers, not real products) becomes one object with the maker and model the file gives as
//! its source; a file of products with their own bodies and no type (a
//! pump) becomes one object of all of them; CreaBIM's own export keeps
//! what its objects are. Every object is sound for the library.

use creabim_core::objects::{Mount, ObjectCategory};
use creabim_core::starter::starter_house;
use creabim_ifc::{export_ifc4, import_library_objects, ExportOptions};

/// The head of a small IFC4 file in millimetres: project, site, building,
/// storey, and the shared geometry (#100 origin, #101 axis).
fn head(body: &str) -> String {
    format!(
        "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('ViewDefinition [ReferenceView]'),'2;1');
FILE_NAME('maker.ifc','2026-12-06T10:00:00',(''),(''),'','','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCPROJECT('2Xn0dT3mH8aRJm7lYB6C$1',$,'Maker object',$,$,$,$,(#10),#20);
#10=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#102,$);
#11=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#10,$,.MODEL_VIEW.,$);
#20=IFCUNITASSIGNMENT((#21));
#21=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#100=IFCCARTESIANPOINT((0.,0.,0.));
#101=IFCDIRECTION((0.,0.,1.));
#103=IFCDIRECTION((1.,0.,0.));
#102=IFCAXIS2PLACEMENT3D(#100,$,$);
#30=IFCSITE('2Xn0dT3mH8aRJm7lYB6C$2',$,'Site',$,$,#31,$,$,.ELEMENT.,$,$,$,$,$);
#31=IFCLOCALPLACEMENT($,#102);
#32=IFCBUILDING('2Xn0dT3mH8aRJm7lYB6C$3',$,'Building',$,$,#33,$,$,.ELEMENT.,$,$,$);
#33=IFCLOCALPLACEMENT(#31,#102);
#34=IFCBUILDINGSTOREY('2Xn0dT3mH8aRJm7lYB6C$4',$,'Level 0',$,$,#35,$,$,.ELEMENT.,0.);
#35=IFCLOCALPLACEMENT(#33,#102);
#36=IFCRELAGGREGATES('2Xn0dT3mH8aRJm7lYB6C$5',$,$,$,#1,(#30));
#37=IFCRELAGGREGATES('2Xn0dT3mH8aRJm7lYB6C$6',$,$,$,#30,(#32));
#38=IFCRELAGGREGATES('2Xn0dT3mH8aRJm7lYB6C$7',$,$,$,#32,(#34));
{body}ENDSEC;
END-ISO-10303-21;
"
    )
}

/// A box `x` × `y` × `z` mm, its base's corner at the origin, as an
/// extruded rectangle (#id onwards).
fn block(id: u32, x: f64, y: f64, z: f64) -> String {
    format!(
        "#{a}=IFCCARTESIANPOINT(({cx},{cy}));
#{b}=IFCAXIS2PLACEMENT2D(#{a},$);
#{c}=IFCRECTANGLEPROFILEDEF(.AREA.,$,#{b},{x},{y});
#{d}=IFCEXTRUDEDAREASOLID(#{c},#102,#101,{z});
",
        a = id,
        b = id + 1,
        c = id + 2,
        d = id + 3,
        cx = x / 2.0,
        cy = y / 2.0,
    )
}

/// Revit's way: a type with its body as a representation map, the
/// maker's data on the type, one product mapping it.
fn revit_style() -> String {
    let mut b = block(200, 600.0, 480.0, 180.0);
    b.push_str(
        "#210=IFCSHAPEREPRESENTATION(#11,'Body','SweptSolid',(#203));
#211=IFCREPRESENTATIONMAP(#102,#210);
#212=IFCPROPERTYSINGLEVALUE('Manufacturer',$,IFCLABEL('Maker A'),$);
#213=IFCPROPERTYSINGLEVALUE('ModelReference',$,IFCLABEL('A-123'),$);
#214=IFCPROPERTYSET('2Xn0dT3mH8aRJm7lYB6C$8',$,'Pset_ManufacturerTypeInformation',$,(#212,#213));
#215=IFCSANITARYTERMINALTYPE('2Xn0dT3mH8aRJm7lYB6C$9',$,'Umývadlo 60',$,$,(#214),(#211),$,$,.WASHHANDBASIN.);
#220=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#100,1.,$);
#221=IFCMAPPEDITEM(#211,#220);
#222=IFCSHAPEREPRESENTATION(#11,'Body','MappedRepresentation',(#221));
#223=IFCPRODUCTDEFINITIONSHAPE($,$,(#222));
#224=IFCLOCALPLACEMENT(#35,#102);
#225=IFCSANITARYTERMINAL('2Xn0dT3mH8aRJm7lYB6C$A',$,'Umývadlo 60',$,$,#224,#223,$,.WASHHANDBASIN.);
#226=IFCRELDEFINESBYTYPE('2Xn0dT3mH8aRJm7lYB6C$B',$,$,$,(#225),#215);
#227=IFCRELCONTAINEDINSPATIALSTRUCTURE('2Xn0dT3mH8aRJm7lYB6C$C',$,$,$,(#225),#34);
",
    );
    head(&b)
}

/// A pump as products with their own bodies (motor and pump housing),
/// no type, the maker's data on the products.
fn products_only() -> String {
    let mut b = block(300, 120.0, 90.0, 130.0);
    b.push_str(&block(310, 60.0, 60.0, 60.0));
    b.push_str(
        "#320=IFCSHAPEREPRESENTATION(#11,'Body','SweptSolid',(#303));
#321=IFCPRODUCTDEFINITIONSHAPE($,$,(#320));
#322=IFCLOCALPLACEMENT(#35,#102);
#323=IFCPUMP('2Xn0dT3mH8aRJm7lYB6C$D',$,'Housing',$,$,#322,#321,$,.CIRCULATOR.);
#330=IFCCARTESIANPOINT((30.,15.,130.));
#331=IFCAXIS2PLACEMENT3D(#330,$,$);
#332=IFCLOCALPLACEMENT(#35,#331);
#333=IFCSHAPEREPRESENTATION(#11,'Body','SweptSolid',(#313));
#334=IFCPRODUCTDEFINITIONSHAPE($,$,(#333));
#335=IFCPUMP('2Xn0dT3mH8aRJm7lYB6C$E',$,'Motor',$,$,#332,#334,$,.CIRCULATOR.);
#336=IFCPROPERTYSINGLEVALUE('Manufacturer',$,IFCLABEL('Maker B'),$);
#337=IFCPROPERTYSINGLEVALUE('ModelLabel',$,IFCLABEL('P 15-14'),$);
#338=IFCPROPERTYSET('2Xn0dT3mH8aRJm7lYB6C$F',$,'Pset_ManufacturerTypeInformation',$,(#336,#337));
#339=IFCRELDEFINESBYPROPERTIES('2Xn0dT3mH8aRJm7lYB6C$G',$,$,$,(#323,#335),#338);
#340=IFCRELCONTAINEDINSPATIALSTRUCTURE('2Xn0dT3mH8aRJm7lYB6C$H',$,$,$,(#323,#335),#34);
",
    );
    head(&b)
}

#[test]
fn a_type_with_its_body_becomes_one_object_naming_its_maker() {
    let r = import_library_objects(&revit_style(), "maker-a-umyvadlo.ifc").unwrap();
    assert_eq!(r.objects.len(), 1, "{:?}", r.notes);
    let c = &r.objects[0];
    assert_eq!(c.key, "kniznica/ifc-maker-a-a-123-umyvadlo-60");
    assert_eq!(c.name, "Umývadlo 60");
    assert_eq!(
        c.source,
        "Maker A A-123; IFC súbor výrobcu maker-a-umyvadlo.ifc"
    );
    assert_eq!(c.object.ifc.class, "IfcSanitaryTerminal");
    assert_eq!(c.object.ifc.predefined, "WASHHANDBASIN");
    assert_eq!(c.object.category, ObjectCategory::Bathroom);
    assert_eq!(c.object.mount, Mount::Wall);
    assert_eq!(c.object.catalogue.as_deref(), Some(c.key.as_str()));
    // the maker's size, its back edge's middle on its floor the origin
    let s = c.object.size();
    assert!((s.x - 0.6).abs() < 1e-9 && (s.y - 0.48).abs() < 1e-9 && (s.z - 0.18).abs() < 1e-9);
    let (lo, hi) = bounds(c);
    assert!((lo.x + 0.3).abs() < 1e-9 && hi.y.abs() < 1e-9 && lo.z.abs() < 1e-9);
    c.check_library().unwrap();
    // as the library reads it back
    let text = serde_json::to_string(c).unwrap();
    let back: creabim_core::objects::CatalogueObject = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, c);
}

#[test]
fn products_without_a_type_become_one_object_of_them_all() {
    let r = import_library_objects(&products_only(), "maker-b-cerpadlo.ifc").unwrap();
    assert_eq!(r.objects.len(), 1, "{:?}", r.notes);
    let c = &r.objects[0];
    assert_eq!(c.key, "kniznica/ifc-maker-b-p-15-14");
    assert_eq!(c.name, "maker-b-cerpadlo");
    assert_eq!(
        c.source,
        "Maker B P 15-14; IFC súbor výrobcu maker-b-cerpadlo.ifc"
    );
    assert_eq!(c.object.parts.len(), 2);
    let s = c.object.size();
    // housing 120 × 90 × 130, motor 60 high on top of it
    assert!(
        (s.x - 0.12).abs() < 1e-9 && (s.y - 0.09).abs() < 1e-9 && (s.z - 0.19).abs() < 1e-9,
        "{s:?}"
    );
    assert_eq!(c.object.mount, Mount::Floor);
    c.check_library().unwrap();
}

#[test]
fn creabims_own_objects_keep_what_they_are() {
    let house = starter_house();
    let text = export_ifc4(&house, &ExportOptions::default());
    let r = import_library_objects(&text, "dom.ifc").unwrap();
    assert!(!r.objects.is_empty(), "{:?}", r.notes);
    let mut keys = std::collections::BTreeSet::new();
    for c in &r.objects {
        assert!(c.key.starts_with("kniznica/ifc-"), "{}", c.key);
        assert!(c.key.len() <= "kniznica/".len() + 80);
        assert!(keys.insert(c.key.clone()), "two objects keyed {}", c.key);
        assert_eq!(c.source, "IFC súbor výrobcu dom.ifc");
        c.check_library().unwrap();
    }
}

#[test]
fn what_is_not_ifc_is_refused() {
    assert!(import_library_objects("not an ifc file", "x.ifc").is_err());
}

fn bounds(c: &creabim_core::objects::CatalogueObject) -> (glam::DVec3, glam::DVec3) {
    let mut it = c.object.parts.iter().flat_map(|p| p.mesh.vertices.iter());
    let first = *it.next().unwrap();
    it.fold((first, first), |(lo, hi), v| (lo.min(*v), hi.max(*v)))
}
