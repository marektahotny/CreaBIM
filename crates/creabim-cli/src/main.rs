//! `creabim` command-line tool: build the sample model and export it.
//!
//! Every command that reads a project takes either a `.creabim` database or
//! a legacy `.creabim.json` file, chosen by extension.

use creabim_core::{sample::sample_house, starter::starter_house, Document, Model};
use creabim_geom::sheet::{sheet_svg, sheets, sheets_pdf, SheetInfo};
use creabim_ifc::{export_ifc4, export_ifcx, import_ifc, import_ifcx, ExportOptions, ImportResult};
use std::process::ExitCode;

const USAGE: &str = "\
usage: (<model> is a .creabim project or a legacy .creabim.json file)
  creabim sample <out.creabim|out.creabim.json>
                                       write the starter house, with its sheets
  creabim sample-simple <out.creabim.json>
                                       the simple box house the tests use
  creabim sample-layered <out.creabim.json>
                                       the sample house built of layered assemblies
  creabim sample-typed <out.creabim.json>
                                       the sample house built of element types,
                                       with a curtain wall, openings and a shaft
  creabim sample-furnished <out.creabim.json>
                                       the sample house furnished from the
                                       starter catalogue
  creabim sample-garden <out.creabim.json>
                                       the sample house in its garden: a
                                       chimney, a screen wall, terrain,
                                       paving, planting and a car
  creabim catalogue [out-dir]          list the starter catalogue, or write
                                       each object as a catalogue file
  creabim catalogue-import <file> <dir>
                                       read a .blend, .FCStd, .gltf or .glb
                                       file as one catalogue object into dir
  creabim build <spec.json> <out>      build a model from a JSON description
                                       (docs/json-format.md)
  creabim build --check <spec.json>    check a JSON description, reporting each
                                       problem at its path, without saving
  creabim export-json <model> <out.json>
                                       describe a model in that JSON format
  creabim json-schema [out.json]       print or save the format's JSON Schema
  creabim save-db <in.creabim.json> <out.creabim>
                                       convert a JSON model to a project file
  creabim xlsx <model> <out.xlsx>      export the schedules to Excel
  creabim ifc <model> <out.ifc>        export a model to IFC4
  creabim import-ifc <in.ifc> <out>    import an IFC2X3, IFC4 or IFC4X3 file
  creabim ifcx <model> <out.ifcx>      export to IFC5 IFCX JSON (experimental)
  creabim fragment <model> <out.json>  export the heated envelope as an ISOVER
                                       Fragment project (docs/fragment-export.md)
  creabim import-ifcx <in.ifcx> <out>  import an IFC5 IFCX file (experimental)
  creabim plan <model> <level-name> <out.svg>
                                       draw a level's plan at 1:100
  creabim view <model> <view-name> <out.svg>
                                       draw any view (plan, section, elevation)
  creabim record <model> <out.json>    note what every view, sheet, schedule,
                                       report, calculation and IFC entity of
                                       the project holds, element by element
  creabim compare <before.json> <after.json> [--allow]
                                       list which drawings changed between two
                                       such notes and with which elements;
                                       fails if any did, unless --allow
  creabim views <model>                list the model's views
  creabim drawing-set <model> <out>    add the views and sheets still missing
                                       from the drawing set and save
  creabim label-clashes <model>        list labels, tags and notes that still
                                       overlap in each plan
  creabim sheets <model>               list the model's sheets
  creabim sheet <model> <number> <out.svg>
                                       draw one sheet
  creabim pdf <model> <out.pdf>        export every sheet to one PDF
  creabim trusses <model> [layout <spacing m> <out> | wind <zone> <terrain> <tables.tsv>...]
  creabim report-docx <model> <list|summary|zti|vyk|fire|all> <out>
  creabim floor-check <model> [norm tables .tsv…] [plaster=1] [a=1,5] [eib=<kNm²/m>] [deck=<kind>[:<grade>]:<t mm>] [write=<out.creabim>]
  creabim roof-check <model> <out.pdf> [norm tables .tsv…] [wind=2 terrain=III snow=2 alt=300]
  creabim steel-frame <model|sample> <out.pdf> [norm tables .tsv…] [wind=2 terrain=III snow=2 alt=300 g=0,2 s=1,0]
                                       the steel frame as a space frame: forces,
                                       deflections, the feet's forces for the anchors
  creabim fire-check <model> [tables.tsv]   the fire safety check's rows (Kontrola PBS)
  creabim masonry-fire <model> <out.pdf> [norm tables .tsv…]
                                       the masonry walls' fire resistance by
                                       STN EN 1996-1-2 annex B as a protocol
  creabim chimney-check <model>             every chimney's outlet height (vyhl. 248/2023 príl. 9)
                                       a report for Word (A list of documents,
                                       B summary, ZTI and VYK technical reports,
                                       E fire safety); with all, <out> is a
                                       folder and the files are named per
                                       annex 24 of decree 60/2025
  creabim apply-style <model> <pack> [--out <model>] [--pdf <out.pdf>]
                                       load a style pack (a .json file, or a
                                       shipped one by name: Standard, Light
                                       linework) into the project and make it
                                       the default; saved in place unless
                                       --out names another file
  creabim style-packs [out-dir]        list the shipped style packs, or write
                                       each as a .json file to start one from
  creabim schedule <model> <doors|windows|walls|slabs|rooms> [out.csv]
                                       print or save a schedule as CSV
  creabim stats <model>                count elements by IFC class
  creabim check <model>                list objects standing in doorways or in
                                       a door's swing, and wall layers moved
                                       by hand into a gap or an overlap at a
                                       join; fails if there are any
  creabim rooms-from-notes <model> <out>
  creabim dimension-openings <model> <plan view> <out>
                                       turn room labels written as notes
                                       (a name over an area) into rooms
  creabim glb <model> <out.glb>        export glTF for Blender, with element ids
  creabim fbx <model> <out.fbx>        export the model in 3D as FBX for visualisation
  creabim gbxml <model> <out.xml>      export the energy model (rooms, envelope) as gbXML
  creabim fcstd <model> <out.FCStd>    export a FreeCAD document
  creabim link <model> <file.blend|file.FCStd> <out-model>
                                       bring in (or reload) a linked file's objects";

fn main() -> ExitCode {
    // the element library's objects, where CREABIM_LIBRARY names folders
    creabim_core::catalogue::set_library(creabim_services::extlib::library_objects);
    creabim_core::catalogue::radiators::set_library(creabim_services::extlib::library_radiators);
    creabim_core::catalogue::towels::set_library(creabim_services::extlib::library_towels);
    creabim_core::catalogue::ufhmanifold::set_library(creabim_services::extlib::library_manifolds);
    creabim_core::skbase::set_library(creabim_services::extlib::library_base);
    creabim_services::libtables::set_providers();
    // the data standard (DSS): a newer dss.json in the folder DSS beside
    // the program wins over the built-in one (George 2026-12-11)
    creabim_core::dss::set_dir(creabim_core::dss::folder_beside_program());
    creabim_core::mep::set_library(creabim_services::extlib::library_systems);
    creabim_core::takeoff::set_rebar_lines(creabim_geom::rebardetail::takeoff_lines);
    // the long profiles name the parcels of the cadastre's map
    creabim_geom::parcels::set_provider(creabim_exchange::kataster::model_parcels);
    // the norms' tables (the private pbs folder) where CREABIM_TABLES
    // names a folder of them: sheets drawn as the program draws them
    if let Some(dir) = std::env::var_os("CREABIM_TABLES") {
        let mut app = vec![];
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
            files.sort();
            for f in files
                .iter()
                .filter(|f| f.extension().is_some_and(|x| x == "tsv"))
            {
                if let Ok(t) = std::fs::read_to_string(f) {
                    app.extend(creabim_core::fireparams::parse(&t));
                }
            }
        }
        if !app.is_empty() {
            creabim_core::fireparams::set_app_tables(app);
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["sample", out] if is_json(out) => {
            std::fs::write(out, starter_house().to_json()).map_err(|e| e.to_string())
        }
        ["sample-simple", out] if is_json(out) => {
            std::fs::write(out, sample_house().to_json()).map_err(|e| e.to_string())
        }
        ["sample-layered", out] if is_json(out) => {
            std::fs::write(out, creabim_core::sample::layered_house().to_json())
                .map_err(|e| e.to_string())
        }
        ["sample-typed", out] if is_json(out) => {
            std::fs::write(out, creabim_core::sample::typed_house().to_json())
                .map_err(|e| e.to_string())
        }
        ["sample-furnished", out] if is_json(out) => {
            std::fs::write(out, creabim_core::sample::furnished_house().to_json())
                .map_err(|e| e.to_string())
        }
        ["sample-garden", out] if is_json(out) => {
            std::fs::write(out, creabim_core::garden::garden_house().to_json())
                .map_err(|e| e.to_string())
        }
        ["catalogue"] => {
            for c in creabim_core::catalogue::starters() {
                let s = c.object.size();
                println!(
                    "{:10} {:28} {:.2} × {:.2} × {:.2} m  {} {}",
                    c.object.category.label(),
                    c.name,
                    s.x,
                    s.y,
                    s.z,
                    c.object.ifc.class,
                    c.object.ifc.predefined
                );
            }
            Ok(())
        }
        ["catalogue-import", file, dir] => {
            let path = std::path::Path::new(file);
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("object")
                .to_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
            creabim_exchange::catalogue::read_file(path, &format!("user/{stem}"))
                .map_err(|e| e.to_string())
                .and_then(|c| {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    let out = std::path::Path::new(dir).join(format!("{stem}.json"));
                    std::fs::write(&out, c.to_json()).map_err(|e| e.to_string())?;
                    let s = c.object.size();
                    println!(
                        "{}: {} parts, {:.2} × {:.2} × {:.2} m, {} {} → {}",
                        c.name,
                        c.object.parts.len(),
                        s.x,
                        s.y,
                        s.z,
                        c.object.ifc.class,
                        c.object.ifc.predefined,
                        out.display()
                    );
                    Ok(())
                })
        }
        ["catalogue", dir] => std::fs::create_dir_all(dir)
            .map_err(|e| e.to_string())
            .and_then(|_| {
                for c in creabim_core::catalogue::starters() {
                    let name = c.key.rsplit('/').next().unwrap_or("object");
                    let path = std::path::Path::new(dir).join(format!("{name}.json"));
                    std::fs::write(&path, c.to_json()).map_err(|e| e.to_string())?;
                }
                Ok(())
            }),
        ["library-export", dir] => library_export(std::path::Path::new(dir)),
        ["library-write", dir] => {
            let dir = std::path::Path::new(dir);
            creabim_services::extlib::write_built_in(dir, "")
                .map(|w| {
                    println!(
                        "{} built-in items in {}: {} written, {} changed by hand kept, {} removed, {} failed",
                        w.items,
                        dir.display(),
                        w.written,
                        w.kept,
                        w.removed,
                        w.failed
                    )
                })
                .map_err(|e| format!("{}: {e}", dir.display()))
        }
        ["library-check", dirs @ ..] if !dirs.is_empty() => {
            library_check(dirs.iter().map(std::path::PathBuf::from).collect())
        }
        ["sample", out] => creabim_store::save(out, &Document::from_model(starter_house()))
            .map_err(|e| format!("{out}: {e}")),
        ["build", "--check", spec] | ["build", spec, "--check"] => build_spec(spec, None),
        ["build", spec, out] => build_spec(spec, Some(out)),
        ["export-json", input, out] => load(input).and_then(|m| {
            let x = creabim_spec::export(&m);
            for s in &x.skipped {
                eprintln!("left out: {s}");
            }
            std::fs::write(out, creabim_spec::to_text(&x.spec)).map_err(|e| format!("{out}: {e}"))
        }),
        ["json-schema", rest @ ..] if rest.len() <= 1 => {
            let text = creabim_spec::schema().pretty();
            match rest {
                [out] => std::fs::write(out, text).map_err(|e| format!("{out}: {e}")),
                _ => {
                    print!("{text}");
                    Ok(())
                }
            }
        }
        ["save-db", input, out] => creabim_store::import_json(input)
            .map_err(|e| format!("{input}: {e}"))
            .and_then(|doc| creabim_store::save(out, &doc).map_err(|e| format!("{out}: {e}"))),
        ["xlsx", input, out] => load(input).and_then(|m| {
            let project = std::path::Path::new(input)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.trim_end_matches(".creabim").to_string())
                .unwrap_or_default();
            creabim_geom::xlsx::schedules_xlsx(&m, &project)
                .and_then(|b| std::fs::write(out, b).map_err(|e| format!("{out}: {e}")))
        }),
        ["glb", input, out] => load(input).and_then(|m| {
            std::fs::write(out, creabim_exchange::gltf::export_glb(&m)).map_err(|e| e.to_string())
        }),
        ["fbx", input, out] => load(input).and_then(|m| {
            let title = project_name(input);
            std::fs::write(out, creabim_exchange::fbx::export_fbx(&m, &title)).map_err(|e| e.to_string())
        }),
        ["gbxml", input, out] => load(input).and_then(|m| {
            let (text, warnings) = creabim_geom::gbxml::export(&m);
            for w in &warnings {
                eprintln!("{w}");
            }
            std::fs::write(out, text).map_err(|e| e.to_string())
        }),
        ["fcstd", input, out] => load(input).and_then(|m| {
            let label = std::path::Path::new(out)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            creabim_exchange::freecad::export_fcstd(&m, &label)
                .map_err(|e| e.to_string())
                .and_then(|b| std::fs::write(out, b).map_err(|e| e.to_string()))
        }),
        ["link", input, linked, out] => load(input).and_then(|m| {
            let file = std::fs::canonicalize(linked)
                .map_err(|e| format!("{linked}: {e}"))?
                .display()
                .to_string();
            let path = std::path::Path::new(&file);
            let lower = file.to_ascii_lowercase();
            let incoming = if lower.ends_with(".fcstd") {
                creabim_exchange::freecad::read_file(path)
            } else {
                creabim_exchange::blend::read_file(path)
            }
            .map_err(|e| e.to_string())?;
            let (tx, report) = creabim_exchange::sync(&m, &file, &incoming);
            let mut doc = Document::from_model(m);
            doc.commit(tx).map_err(|e| e.to_string())?;
            println!("{}", report.summary());
            for n in &report.notes {
                println!("  {n}");
            }
            if is_json(out) {
                std::fs::write(out, doc.model().to_json()).map_err(|e| e.to_string())
            } else {
                creabim_store::save(out, &doc).map_err(|e| format!("{out}: {e}"))
            }
        }),
        ["ifc", input, out] => load(input).and_then(|mut m| {
            // the underfloor heating's pipes and valves as its design lays them
            let _ = creabim_geom::ufhpipes::bring_up_to_date(&m).apply(&mut m);
            let name = std::path::Path::new(out)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "CreaBIM Project".into());
            let opts = ExportOptions::for_model(&m, &name);
            std::fs::write(out, export_ifc4(&m, &opts)).map_err(|e| e.to_string())
        }),
        ["plan", input, level, out] => load(input).and_then(|m| {
            let (le, _) = m
                .levels()
                .find(|(e, _)| e.name == *level)
                .ok_or_else(|| format!("no level named {level:?}"))?;
            let svg = creabim_geom::plan_view(&m, le.id, 1.2).to_svg(100.0);
            std::fs::write(out, svg).map_err(|e| e.to_string())
        }),
        ["view", input, name, out] => load(input).and_then(|m| {
            let e = m
                .iter()
                .find(|e| e.name == *name && matches!(e.kind, creabim_core::ElementKind::View(_)))
                .ok_or_else(|| format!("no view named {name:?}"))?;
            let creabim_core::ElementKind::View(v) = &e.kind else {
                unreachable!("found as a view")
            };
            let scale = v.paper_scale();
            let d = creabim_geom::section::view_drawing(&m, e.id).expect("is a view");
            // as a sheet prints it: the view's styles and overrides
            let v = creabim_core::styles::resolved(&m, v);
            let looks = creabim_geom::looks::Looks::for_view(&m, e.id, &v);
            std::fs::write(out, d.to_svg_looks(scale, &looks)).map_err(|e| e.to_string())
        }),
        ["drawing-set", input, out] => creabim_store::load(input)
            .map_err(|e| format!("{input}: {e}"))
            .and_then(|mut doc| {
                match creabim_geom::docset::drawing_set(doc.model()) {
                    Some((tx, made)) => {
                        doc.commit(tx).map_err(|e| e.to_string())?;
                        println!("{} views, {} sheets made", made.views, made.sheets);
                    }
                    None => println!("nothing missing"),
                }
                creabim_store::save(out, &doc).map_err(|e| format!("{out}: {e}"))
            }),
        ["record", input, out] => record(input).and_then(|r| {
            let text = serde_json::to_string(&r).map_err(|e| e.to_string())?;
            std::fs::write(out, text).map_err(|e| format!("{out}: {e}"))?;
            println!(
                "{} drawings, {} tables, {} IFC entities",
                r.drawings.len(),
                r.tables.len(),
                r.ifc.len()
            );
            Ok(())
        }),
        ["compare", before, after] | ["compare", before, after, "--allow"] => {
            slovak_words();
            let read = |p: &str| {
                read_text(p).and_then(|t| {
                    serde_json::from_str::<creabim_geom::drawcompare::Record>(&t)
                        .map_err(|e| format!("{p}: {e}"))
                })
            };
            read(before).and_then(|a| {
                let d = creabim_geom::drawcompare::compare(&a, &read(after)?)?;
                print!("{}", creabim_geom::drawcompare::report(&d));
                if d.is_empty() || args.len() == 4 {
                    Ok(())
                } else {
                    Err("the drawings or tables differ".into())
                }
            })
        }
        ["views", input] => load(input).map(|m| {
            for e in m.iter() {
                if let creabim_core::ElementKind::View(v) = &e.kind {
                    let kind = match v.kind {
                        creabim_core::ViewKind::Plan { .. } => "plan",
                        creabim_core::ViewKind::Section { cut: true, .. } => "section",
                        creabim_core::ViewKind::Section { cut: false, .. } => "elevation",
                        creabim_core::ViewKind::Axonometric { .. } => "3d",
                        creabim_core::ViewKind::Schedule { .. } => "schedule",
                    };
                    println!("{kind:10} 1:{:<5} {}", v.scale, e.name);
                }
            }
        }),
        ["label-clashes", input] => load(input).map(|m| {
            for e in m.iter() {
                let creabim_core::ElementKind::View(v) = &e.kind else {
                    continue;
                };
                if !matches!(v.kind, creabim_core::ViewKind::Plan { .. }) {
                    continue;
                }
                let Some(d) = creabim_geom::section::view_drawing(&m, e.id) else {
                    continue;
                };
                let mm = v.scale / 1000.0;
                let clashes = creabim_geom::declutter::overlapping_labels(&d.items, mm);
                println!("{}: {} overlapping", e.name, clashes.len());
                for (a, b) in clashes {
                    let text = |k: usize| creabim_geom::declutter::label_text(&d.items[k]);
                    println!("  {:?} and {:?}", text(a), text(b));
                }
            }
        }),
        // the rows a legend of materials lists, as on its sheet
        ["legend", input, name] => load(input).map(|m| {
            for e in m.iter() {
                if e.name == *name && matches!(e.kind, creabim_core::ElementKind::View(_)) {
                    let sections = creabim_geom::matlegend::sections_of(&m, e.id);
                    let names: Vec<&str> = sections
                        .iter()
                        .filter_map(|s| m.get(*s).map(|x| x.name.as_str()))
                        .collect();
                    println!("{} beside sections {names:?}", e.name);
                    for r in creabim_geom::matlegend::rows_of_view(&m, e.id) {
                        println!("  {:?}  {}", r.hatch, r.text);
                    }
                    for r in creabim_geom::taglegend::candidates(&m, e.id) {
                        let off = if r.on { "" } else { "  (left out)" };
                        println!("  [{}]  {}{off}", r.mark.replace('\n', " / "), r.words);
                    }
                }
            }
        }),
        ["sheets", input] => load(input).map(|m| {
            for (id, s) in sheets(&m) {
                let name = m.get(id).map(|e| e.name.as_str()).unwrap_or("");
                let size = s.size_name().unwrap_or("custom");
                println!("{:8} {size:6} {name}", s.number);
            }
        }),
        ["sheet", input, number, out] => load(input).and_then(|m| {
            let (id, _) = sheets(&m)
                .into_iter()
                .find(|(_, s)| s.number == *number)
                .ok_or_else(|| format!("no sheet numbered {number:?}"))?;
            let svg = sheet_svg(&m, id, &info(input)).expect("is a sheet");
            std::fs::write(out, svg).map_err(|e| e.to_string())
        }),
        // the data standard's check of a model: what has no class and
        // which required properties lack a value, by property
        ["dss", input] => load(input).map(|m| {
            let c = creabim_core::dss::check(&m);
            println!("{}", creabim_core::dss::source());
            println!(
                "classified {}, without a class {}, not in the standard {}, with missing values {}",
                c.classified,
                c.unclassified.len(),
                c.outside.len(),
                c.missing.len()
            );
            for e in c.unclassified.iter().filter_map(|id| m.get(*id)) {
                println!("  without a class: {} ({})", e.name, e.ifc_class());
            }
            let mut by: std::collections::BTreeMap<&str, usize> = Default::default();
            for (_, miss) in &c.missing {
                for n in miss {
                    *by.entry(n).or_default() += 1;
                }
            }
            for (n, k) in by {
                println!("  {k:4}  {n}");
            }
        }),
        ["pdf", input, out] => load(input).and_then(|m| {
            if sheets(&m).is_empty() {
                return Err("the model has no sheets".into());
            }
            // the drawings' face, as the app's (CREABIM_FONT: its file)
            if let Some(f) = std::env::var("CREABIM_FONT")
                .ok()
                .and_then(|p| std::fs::read(p).ok())
                .and_then(creabim_geom::font::DrawingFont::parse)
            {
                creabim_geom::font::set_setup(Some(std::sync::Arc::new(f)), 1.0);
            }
            std::fs::write(out, sheets_pdf(&m, &info(input))).map_err(|e| e.to_string())
        }),
        // the roof trusses laid out on each roof (and saved), and their
        // reactions as the statics finds them
        ["trusses", input] => load(input).map(|m| print!("{}", trusses_text(&m, None))),
        // the take-down's lintels, beams, columns and footings, with the
        // norms' table files given (George 2026-12-10)
        ["statics", input, rest @ ..] => load(input).map(|m| {
            let mut app = vec![];
            for p in rest.iter() {
                if let Ok(t) = std::fs::read_to_string(p) {
                    app.extend(creabim_core::fireparams::parse(&t));
                }
            }
            if !app.is_empty() {
                creabim_core::fireparams::set_app_tables(app);
            }
            print!("{}", statics_text(&m))
        }),
        // each ceiling's and roof's build-up: R and U, with the timber
        // set into its insulation (STN EN ISO 6946, 6.7.2)
        ["thermal", input] => load(input).map(|m| print!("{}", thermal_text(&m))),
        // the ceilings' metal substructure as the take-off lists it
        ["ceiling-grid", input] => load(input).map(|m| {
            for l in creabim_core::takeoff::grid_lines(&m) {
                println!(
                    "{:<10} {}",
                    if l.quantity.count > 0 {
                        format!("{} ks", l.quantity.count)
                    } else if l.quantity.length > 0.0 {
                        format!("{:.1} m", l.quantity.length)
                    } else {
                        String::new()
                    },
                    l.label.unwrap_or_default()
                );
            }
        }),
        // with the norm tables from files and a wind zone and terrain
        // category set (to check the wind on a project without them)
        ["trusses", input, "wind", zone, terrain, files @ ..] => load(input).map(|m| {
            let mut t = String::new();
            for f in files {
                t.push_str(&std::fs::read_to_string(f).unwrap_or_default());
                t.push('\n');
            }
            creabim_core::fireparams::set_app_tables(creabim_core::fireparams::parse(&t));
            print!("{}", trusses_text(&m, Some((zone.to_string(), terrain.to_string()))))
        }),
        ["trusses", input, "layout", spacing, out] => creabim_store::load(input)
            .map_err(|e| format!("{input}: {e}"))
            .and_then(|mut doc| {
                let s = creabim_core::truss::LayoutSettings {
                    spacing: spacing.replace(',', ".").parse().map_err(|_| "spacing?")?,
                    ..Default::default()
                };
                let roofs: Vec<_> = doc
                    .model()
                    .iter()
                    .filter(|e| matches!(e.kind, creabim_core::ElementKind::Roof(_)))
                    .map(|e| e.id)
                    .collect();
                for r in roofs {
                    match creabim_core::truss::place(doc.model(), r, &s) {
                        Ok((tx, p)) => {
                            doc.commit(tx).map_err(|e| e.to_string())?;
                            println!(
                                "roof: {} common, {} girders, {} jacks, bearing {:.3} m, roof raised {:.0} mm",
                                p.common, p.girders, p.jacks, p.bearing, p.raised * 1000.0
                            );
                        }
                        Err(e) => println!("roof: {e}"),
                    }
                }
                print!("{}", trusses_text(doc.model(), None));
                creabim_store::save(out, &doc).map_err(|e| format!("{out}: {e}"))
            }),
        ["report-docx", input, which, out] => load(input).and_then(|m| {
            use creabim_geom::reports::Report;
            slovak_words();
            if *which == "all" {
                std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
                for r in Report::ALL {
                    let path = std::path::Path::new(out).join(format!("{}.docx", r.number()));
                    std::fs::write(&path, r.docx(&m)).map_err(|e| e.to_string())?;
                    println!("{}", path.display());
                }
                return Ok(());
            }
            let r = Report::of_key(which)
                .ok_or_else(|| format!("no report {which:?}: list, summary, zti, vyk, fire or all"))?;
            std::fs::write(out, r.docx(&m)).map_err(|e| e.to_string())
        }),
        ["steel-frame", input, out, rest @ ..] => {
            let m = if *input == "sample" {
                Ok(creabim_services::steelframe::sample_shelter(4, 1.5, 4.0, 2.6, 2.2))
            } else if *input == "bosaniho" {
                Ok(creabim_services::steelframe::bosaniho_shelter())
            } else {
                load(input)
            };
            m.and_then(|m| steel_frame(&m, out, rest))
        }
        ["floor-check", input, rest @ ..] => load(input).and_then(|m| {
            use creabim_core::results;
            use creabim_services::{floorcheck, statics};
            // the timber floor's members checked (STN EN 1995-1-1), with
            // the norms' tables given as files
            let mut app = vec![];
            for p in rest.iter().filter(|p| !p.contains('=')) {
                if let Ok(t) = std::fs::read_to_string(p) {
                    app.extend(creabim_core::fireparams::parse(&t));
                }
            }
            if !app.is_empty() {
                creabim_core::fireparams::set_app_tables(app);
            }
            let mut tables = m
                .project_info()
                .map(|(_, p)| creabim_core::fireparams::effective(&p.fire_params))
                .unwrap_or_else(|| creabim_core::fireparams::app_tables().to_vec());
            for t in statics::template() {
                if !tables.iter().any(|x| x.id == t.id) {
                    tables.push(t);
                }
            }
            let mut ss: statics::Settings = results::settings_of(&m, "statics").unwrap_or_default();
            if rest.contains(&"plaster=1") {
                ss.floor_plaster = true;
            }
            for a in rest.iter().filter_map(|a| a.split_once('=')) {
                match a {
                    ("eib", v) => ss.floor_ei_b = v.replace(',', ".").parse().ok(),
                    ("a", v) => ss.vib_a = v.replace(',', ".").parse().unwrap_or(ss.vib_a),
                    // deck=<kind>[:<grade>]:<t mm>, e.g. deck=osb3:22,
                    // deck=ply:E40:21, deck=boards:C24:24
                    ("deck", v) => {
                        let p: Vec<&str> = v.split(':').collect();
                        ss.deck_kind = p[0].to_string();
                        if p.len() > 2 {
                            ss.deck_grade = p[1].to_string();
                        }
                        if let Some(t) = p.last().and_then(|t| t.replace(',', ".").parse().ok()) {
                            ss.deck_t = t;
                        }
                    }
                    _ => {}
                }
            }
            let (ei_b, how) = floorcheck::deck_stiffness(&ss, &tables);
            println!("(EI)b = {ei_b:?} kNm²/m – {how}");
            let td = statics::take_down(&m, &ss, &tables);
            let rows = floorcheck::check(&m, &ss, &tables, &td);
            // write=<out.creabim>: the results on the members, saved
            if let Some(out) = rest.iter().find_map(|a| a.strip_prefix("write=")) {
                let mut m2 = m.clone();
                let tx = results::write(&m2, floorcheck::results(&rows, &ss), "");
                tx.apply(&mut m2).map_err(|e| e.to_string())?;
                creabim_store::save(out, &Document::from_model(m2))
                    .map_err(|e| format!("{out}: {e}"))?;
            }
            // pdf=<out.pdf>: the protocol with the diagrams
            if let Some(out) = rest.iter().find_map(|a| a.strip_prefix("pdf=")) {
                let set = vec![(
                    "Medzné priehyby:".to_string(),
                    if ss.floor_plaster { "s omietkou" } else { "bez omietky" }.to_string(),
                )];
                std::fs::write(out, creabim_geom::floorreport::pdf(&rows, &set, ""))
                    .map_err(|e| format!("{out}: {e}"))?;
            }
            for r in rows {
                println!(
                    "{} {} {:?} | L {:.3} m | {} / {} | Md {:.2} kNm Vd {:.2} kN ({}) | {}",
                    r.name,
                    r.sect,
                    r.id,
                    r.span,
                    r.ends[0],
                    r.ends[1],
                    r.md,
                    r.vd,
                    r.combo,
                    r.util.map_or("waits".into(), |u| format!("{u:.2}"))
                );
                for n in &r.notes {
                    println!("    {n}");
                }
                for l in &r.lines {
                    println!(
                        "    {} | {} | {} | {}",
                        l.0,
                        l.1.map_or("-".into(), |u| format!("{u:.2}")),
                        l.2,
                        l.3
                    );
                }
                for w in &r.waits {
                    println!("    waits: {w}");
                }
            }
            Ok(())
        }),
        ["roof-check", input, out, rest @ ..] => load(input).and_then(|m| {
            use creabim_core::results;
            use creabim_services::{roofcheck, statics};
            // the norms' tables kept in the application, as the app reads them
            // table files, then statics settings to try: wind=2 terrain=III
            // snow=2 alt=300
            let mut app = vec![];
            for p in rest.iter().filter(|p| !p.contains('=')) {
                if let Ok(t) = std::fs::read_to_string(p) {
                    app.extend(creabim_core::fireparams::parse(&t));
                }
            }
            if !app.is_empty() {
                creabim_core::fireparams::set_app_tables(app);
            }
            let mut tables = m
                .project_info()
                .map(|(_, p)| creabim_core::fireparams::effective(&p.fire_params))
                .unwrap_or_else(|| creabim_core::fireparams::app_tables().to_vec());
            for t in statics::template() {
                if !tables.iter().any(|x| x.id == t.id) {
                    tables.push(t);
                }
            }
            let s: roofcheck::Settings = results::settings_of(&m, roofcheck::CALC).unwrap_or_default();
            let mut ss: statics::Settings =
                results::settings_of(&m, "statics").unwrap_or_default();
            for a in rest.iter().filter_map(|a| a.split_once('=')) {
                match a {
                    ("wind", v) => ss.wind_zone = v.into(),
                    ("terrain", v) => ss.terrain = v.into(),
                    ("snow", v) => ss.snow_zone = v.into(),
                    ("region", v) => ss.snow_region = v.into(),
                    ("existing", v) => ss.existing = v == "1",
                    ("alt", v) => ss.altitude = v.replace(',', ".").parse().ok(),
                    _ => {}
                }
            }
            let rc = roofcheck::check(&m, &ss, &s, &tables);
            for c in &rc.checks {
                println!(
                    "{} | {} {} {} | N {:.1} V {:.1} M {:.2} | {} | {}",
                    c.frame,
                    c.mark,
                    c.role,
                    c.sect,
                    c.n,
                    c.v,
                    c.m,
                    c.util.map_or("waits".into(), |u| format!("{u:.2}")),
                    c.combo
                );
                for w in &c.waits {
                    println!("    waits: {w}");
                }
            }
            for r in &rc.reactions {
                println!("{} | {} | Rz,d {:?} min {:?} kN", r.frame, r.what, r.rz_d, r.rz_min);
            }
            if std::env::var_os("CREABIM_ROOF_DEBUG").is_some() {
                for f in &rc.frames {
                    println!("{} combos {} supports {:?}", f.name, f.combos.len(), f.supports.iter().map(|s| (s.node, s.holds_x)).collect::<Vec<_>>());
                    for (i, n) in f.fe.nodes.iter().enumerate() {
                        println!("  node {i} {:.3} {:.3} {:?}", n.x, n.z, n.fix);
                    }
                    for (i, m) in f.fe.members.iter().enumerate() {
                        println!("  fe {i} {}-{} {:?} owner {}", m.a, m.b, m.hinge, f.members[f.owner[i]].label());
                    }
                }
            }
            for w in rc.notes.iter().chain(&rc.waits).chain(&rc.left_out) {
                println!("- {w}");
            }
            let name = m
                .project_info()
                .map(|(_, p)| p.name.clone())
                .unwrap_or_default();
            std::fs::write(out, creabim_geom::roofreport::pdf(&rc, &s, &tables, &name))
                .map_err(|e| e.to_string())
        }),
        ["fire-check", input, rest @ ..] => load(input).map(|m| {
            slovak_words();
            // the norms' tables kept in the application, as the app reads them
            if let Some(t) = rest.first().and_then(|p| std::fs::read_to_string(p).ok()) {
                creabim_core::fireparams::set_app_tables(creabim_core::fireparams::parse(&t));
            }
            for f in creabim_geom::firecheck::check(&m) {
                println!(
                    "{} | {} | {} | {} | {} | {}",
                    creabim_core::words::tr(f.step.label()),
                    creabim_core::words::tr(f.verdict.label()),
                    f.what,
                    f.need,
                    f.have,
                    f.article
                );
            }
        }),
        ["masonry-fire", input, out, rest @ ..] => load(input).and_then(|m| {
            slovak_words();
            let mut app = vec![];
            for p in rest {
                if let Ok(t) = std::fs::read_to_string(p) {
                    app.extend(creabim_core::fireparams::parse(&t));
                }
            }
            creabim_core::fireparams::set_app_tables(app);
            let name = m
                .project_info()
                .map(|(_, p)| p.name.clone())
                .unwrap_or_default();
            for it in creabim_geom::masonryfirereport::items(&m) {
                let r = &it.result;
                println!(
                    "{} | {} | {} | {} | {}",
                    it.name,
                    if r.bearing { "nosná" } else { "nenosná" },
                    r.rating().unwrap_or_else(|| "–".into()),
                    r.rows.iter().map(|x| format!("{} {}: {}", x.tab, x.row, x.how)).collect::<Vec<_>>().join("; "),
                    r.problems.join("; ")
                );
            }
            // a font with the Slovak letters, as the app's drawing font
            if let Some(f) = std::env::var("CREABIM_FONT")
                .ok()
                .and_then(|p| std::fs::read(p).ok())
                .and_then(creabim_geom::font::DrawingFont::parse)
            {
                creabim_geom::font::set_setup(Some(std::sync::Arc::new(f)), 1.0);
            }
            std::fs::write(out, creabim_geom::masonryfirereport::pdf(&m, &name))
                .map_err(|e| e.to_string())
        }),
        ["apply-style", input, pack, rest @ ..] => apply_style(input, pack, rest),
        ["style-packs"] => {
            for p in creabim_core::styles::StylePack::shipped() {
                println!("{:16} {}", p.name, p.description);
            }
            Ok(())
        }
        ["style-packs", dir] => std::fs::create_dir_all(dir)
            .map_err(|e| e.to_string())
            .and_then(|_| {
                for p in creabim_core::styles::StylePack::shipped() {
                    let name = p.name.to_lowercase().replace(' ', "-");
                    let path = std::path::Path::new(dir).join(format!("{name}.json"));
                    std::fs::write(&path, p.to_json()).map_err(|e| e.to_string())?;
                }
                Ok(())
            }),
        ["schedule", input, category, rest @ ..] if rest.len() <= 1 => load(input).and_then(|m| {
            let cat = creabim_core::ScheduleCategory::ALL
                .into_iter()
                .find(|c| c.label().eq_ignore_ascii_case(category))
                .ok_or_else(|| {
                    format!("no schedule of {category:?}; try doors, windows, walls, slabs, rooms, furniture or fixtures")
                })?;
            let csv = creabim_geom::schedule::to_csv(&creabim_geom::schedule::schedule(&m, cat));
            match rest {
                [out] => std::fs::write(out, csv).map_err(|e| e.to_string()),
                _ => {
                    print!("{csv}");
                    Ok(())
                }
            }
        }),
        ["import-ifc", input, out] => read_text(input)
            .and_then(|text| import_ifc(&text).map_err(|e| format!("{input}: {e}")))
            .and_then(|r| save_import(r, out)),
        ["ifcx", input, out] => load(input)
            .and_then(|m| std::fs::write(out, export_ifcx(&m)).map_err(|e| e.to_string())),
        ["fragment", input, out] => load(input).and_then(|m| {
            let (text, warnings) = creabim_geom::fragment::export(&m);
            for w in &warnings {
                eprintln!("{w}");
            }
            std::fs::write(out, text).map_err(|e| e.to_string())
        }),
        ["import-ifcx", input, out] => read_text(input)
            .and_then(|text| import_ifcx(&text).map_err(|e| format!("{input}: {e}")))
            .and_then(|r| save_import(r, out)),
        ["stats", input] => load(input).map(|m| {
            let mut counts = std::collections::BTreeMap::new();
            for e in m.iter() {
                *counts.entry(e.ifc_class().to_string()).or_insert(0) += 1;
            }
            for (class, n) in counts {
                println!("{class:28} {n}");
            }
        }),
        ["chimney-check", input] => load(input).and_then(|m| {
            use creabim_core::chimneycheck::{self, Reference, Rules};
            let tables = creabim_core::room::project_tables(&m);
            let found = chimneycheck::check(&m, &Rules::read(&tables));
            if found.is_empty() {
                println!("no chimney");
            }
            let mut bad = 0;
            for f in &found {
                let name = m.get(f.id).map_or("?", |e| e.name.as_str());
                println!(
                    "{name}: outlet {:.3}, {:?}, {} kW, roof {:?}, terrain {:?}",
                    f.outlet, f.fuel, f.input_kw, f.roof, f.terrain
                );
                for r in &f.reqs {
                    let what = match r.reference {
                        Reference::Terrain => "terrain".to_string(),
                        Reference::Penetration => "roof penetration".to_string(),
                        Reference::Ridge => "ridge".to_string(),
                        Reference::FlatRoof => "flat roof".to_string(),
                        Reference::Parapet(_) => "parapet".to_string(),
                        Reference::Near { distance, a, .. } => {
                            format!("superstructure at {distance:.2} m, A {a:.2} m")
                        }
                    };
                    if !r.ok() {
                        bad += 1;
                    }
                    println!(
                        "  {what} {:.3}: need {:.2} m, have {:.2} m {} [{}]",
                        r.at,
                        r.need,
                        r.have,
                        if r.ok() { "OK" } else { "TOO LOW" },
                        r.rule.source()
                    );
                }
                for n in &f.notes {
                    println!("  note: {n:?}");
                }
            }
            if bad == 0 {
                Ok(())
            } else {
                Err(format!("{bad} chimney heights too low"))
            }
        }),
        ["check", input] => load(input).and_then(|m| {
            let clashes = creabim_core::checks::objects_in_openings(&m);
            for line in creabim_core::checks::report(&m, &clashes) {
                println!("{line}");
            }
            let layers = creabim_core::checks::layer_issues(&m);
            for line in creabim_core::checks::layer_report(&m, &layers) {
                println!("{line}");
            }
            // a warning: which way it goes is the designer's to say
            let pipes = creabim_core::downroute::astray(&m);
            for line in creabim_core::checks::downpipe_report(&m, &pipes) {
                println!("{line}");
            }
            // detached by the designer: listed, not a fault
            let hand = creabim_core::checks::hand_edited(&m);
            for line in creabim_core::checks::hand_report(&m, &hand) {
                println!("{line}");
            }
            // a drawing by hand does not follow the model: said where the
            // element has changed since
            for (id, view) in creabim_geom::redraw::outdated(&m) {
                let name = |id| m.get(id).map_or("?", |e| e.name.as_str());
                println!(
                    "{} has changed since it was redrawn in {}",
                    name(id),
                    name(view)
                );
            }
            match (clashes.len(), layers.len()) {
                (0, 0) => {
                    println!("no objects in doorways or door swings, no layer gaps or overlaps at joins");
                    Ok(())
                }
                (n, 0) => Err(format!("{n} objects in the way of doors or windows")),
                (0, 1) => Err("1 layer end leaves a gap or overlap at a join".into()),
                (0, k) => Err(format!("{k} layer ends leave a gap or overlap at a join")),
                (n, k) => Err(format!(
                    "{n} objects in the way of doors or windows, {k} layer ends leave a gap or overlap at a join"
                )),
            }
        }),
        ["rooms-from-notes", input, out] => creabim_store::load(input)
            .map_err(|e| format!("{input}: {e}"))
            .and_then(|mut doc| rooms_from_notes(&mut doc, out)),
        ["dimension-openings", input, view, out] => creabim_store::load(input)
            .map_err(|e| format!("{input}: {e}"))
            .and_then(|mut doc| {
                let id = doc
                    .model()
                    .iter()
                    .find(|e| {
                        e.name == *view && matches!(e.kind, creabim_core::ElementKind::View(_))
                    })
                    .map(|e| e.id)
                    .ok_or_else(|| format!("no view named {view:?}"))?;
                let (tx, n) = creabim_geom::autodims::dimension_openings(doc.model(), id);
                doc.commit(tx).map_err(|e| e.to_string())?;
                println!("{n} dimension chains added");
                creabim_store::save(out, &doc).map_err(|e| format!("{out}: {e}"))
            }),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn info(path: &str) -> SheetInfo {
    let name = std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    SheetInfo {
        // the name without its ending: one with dots of its own keeps
        // them (`House-1.1.1.creabim` was `House-1` on its sheets)
        project: project_name(&name),
        date: creabim_geom::sheet::today(),
    }
}

/// Read a text file; IFC files are ASCII by the standard, but some tools
/// write Latin-1 or UTF-8 into strings, so invalid bytes are replaced, not fatal.
fn read_text(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Save an imported model in the format `out` names, reporting what was skipped.
fn save_import(r: ImportResult, out: &str) -> Result<(), String> {
    for w in &r.warnings {
        eprintln!("warning: {w}");
    }
    if !r.details.is_empty() {
        eprintln!("details, element by element:");
        for d in &r.details {
            eprintln!("  {d}");
        }
    }
    // native elements and meshes apart: "13 IfcWall (6 meshes)"
    let mut counts = std::collections::BTreeMap::new();
    for e in r.model.iter() {
        let c: &mut (usize, usize) = counts.entry(e.ifc_class().to_string()).or_default();
        c.0 += 1;
        c.1 += usize::from(matches!(e.kind, creabim_core::ElementKind::FreeMesh(_)));
    }
    let summary: Vec<String> = counts
        .iter()
        .map(|(c, (n, meshes))| match meshes {
            0 => format!("{n} {c}"),
            m if m == n => format!("{n} {c} (meshes)"),
            1 => format!("{n} {c} (1 mesh)"),
            m => format!("{n} {c} ({m} meshes)"),
        })
        .collect();
    eprintln!("imported {} ({})", r.schema, summary.join(", "));
    if is_json(out) {
        std::fs::write(out, r.model.to_json()).map_err(|e| e.to_string())
    } else {
        creabim_store::save(out, &Document::from_model(r.model)).map_err(|e| format!("{out}: {e}"))
    }
}

/// Turn the room labels written as notes into rooms, and save the result.
fn rooms_from_notes(doc: &mut Document, out: &str) -> Result<(), String> {
    let (tx, skipped) = creabim_core::room::from_notes(doc.model());
    let made = tx
        .ops
        .iter()
        .filter(|o| {
            matches!(o, creabim_core::Op::Insert(e)
                if matches!(e.kind, creabim_core::ElementKind::Room(_)))
        })
        .count();
    if made > 0 {
        doc.commit(tx).map_err(|e| e.to_string())?;
    }
    println!("{made} rooms made from notes");
    for name in skipped {
        println!("  left as a note (no walls close it off, or a room is there): {name}");
    }
    if is_json(out) {
        std::fs::write(out, doc.model().to_json()).map_err(|e| e.to_string())
    } else {
        creabim_store::save(out, doc).map_err(|e| format!("{out}: {e}"))
    }
}

/// `apply-style`: the pack into the project, one undo step, then saved and
/// the sheets exported with it.
fn apply_style(input: &str, pack: &str, rest: &[&str]) -> Result<(), String> {
    use creabim_core::styles::{apply_pack, StylePack};
    let (mut out, mut pdf) = (input.to_string(), None);
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match *flag {
            "--out" => out = value.to_string(),
            "--pdf" => pdf = Some(value.to_string()),
            _ => return Err(format!("unknown option {flag}\n{USAGE}")),
        }
    }
    let pack = match StylePack::shipped()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(pack))
    {
        Some(p) => p,
        None => std::fs::read_to_string(pack)
            .map_err(|e| format!("{pack}: {e}"))
            .and_then(|t| StylePack::from_json(&t).map_err(|e| format!("{pack}: {e}")))?,
    };
    let mut doc = if is_json(input) {
        creabim_store::import_json(input).map_err(|e| format!("{input}: {e}"))?
    } else {
        creabim_store::load(input).map_err(|e| format!("{input}: {e}"))?
    };
    doc.commit(apply_pack(doc.model(), &pack))
        .map_err(|e| e.to_string())?;
    if is_json(&out) {
        std::fs::write(&out, doc.model().to_json()).map_err(|e| e.to_string())?;
    } else {
        creabim_store::save(&out, &doc).map_err(|e| format!("{out}: {e}"))?;
    }
    println!("{}: style pack {} applied", out, pack.name);
    if let Some(pdf) = pdf {
        if sheets(doc.model()).is_empty() {
            return Err("the model has no sheets".into());
        }
        std::fs::write(&pdf, sheets_pdf(doc.model(), &info(&out))).map_err(|e| e.to_string())?;
        println!("{pdf}: sheets exported");
    }
    Ok(())
}

/// Build a model from a JSON description (or only check it, with no
/// `out`), reporting each problem at its path in the file.
fn build_spec(spec: &str, out: Option<&str>) -> Result<(), String> {
    let text = std::fs::read_to_string(spec).map_err(|e| format!("{spec}: {e}"))?;
    let report = |problems: Vec<creabim_spec::Problem>| {
        for p in &problems {
            eprintln!("{spec}: {p}");
        }
        match problems.len() {
            1 => "1 problem; nothing was built".to_string(),
            n => format!("{n} problems; nothing was built"),
        }
    };
    let parsed = creabim_spec::parse(&text).map_err(report)?;
    let built = creabim_spec::build(&parsed).map_err(report)?;
    for w in &built.warnings {
        eprintln!("{spec}: warning: {w}");
    }
    let m = &built.model;
    let mut counts = std::collections::BTreeMap::new();
    for e in m.iter() {
        *counts.entry(e.kind.name()).or_insert(0) += 1;
    }
    let summary: Vec<String> = counts.iter().map(|(k, n)| format!("{n} {k}")).collect();
    println!("{} elements: {}", m.len(), summary.join(", "));
    match out {
        None => {
            println!("{spec} is valid");
            Ok(())
        }
        Some(out) if is_json(out) => {
            std::fs::write(out, m.to_json()).map_err(|e| format!("{out}: {e}"))
        }
        Some(out) => creabim_store::save(out, &Document::from_model(built.model))
            .map_err(|e| format!("{out}: {e}")),
    }
}

fn is_json(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".json")
}

/// The trusses' reactions, one line a support.
/// `println!` into a text: the calculations are printed and compared.
macro_rules! say {
    ($out:expr, $($arg:tt)*) => {{
        use std::fmt::Write;
        let _ = writeln!($out, $($arg)*);
    }};
}

fn thermal_text(m: &Model) -> String {
    let mut out = String::new();
    use creabim_core::thermal;
    for e in m.iter() {
        let creabim_core::ElementKind::Assembly(a) = &e.kind else {
            continue;
        };
        let (timbers, on) = thermal::timbers_of_assembly(m, e.id);
        if on.is_empty() {
            continue;
        }
        let th = thermal::of_assembly(m, a, None);
        say!(
            out,
            "{}: R {:.3} RT {:.3} U {} (Rsi {:.2} Rse {:.2}), {} prvkov, požadované R {}",
            e.name,
            th.r,
            th.r_total,
            th.u.map_or("—".into(), |u| format!("{u:.4}")),
            th.rsi,
            th.rse,
            on.len(),
            a.r_required.map_or("—".into(), |r| format!("{r:.2}"))
        );
        for t in &timbers {
            say!(
                out,
                "    {:?} {} ×{} {} λ {} hĺbka {:.0}–{:.0} mm podiel {:.2} %{}",
                t.role,
                t.section,
                t.count,
                t.material,
                t.lambda.map_or("—".into(), |l| format!("{l}")),
                t.from * 1000.0,
                t.to * 1000.0,
                t.fraction * 100.0,
                if t.assumed {
                    " (prvok bez materiálu)"
                } else {
                    ""
                }
            );
        }
        if let Some(b) = thermal::bridged(&th, &timbers) {
            say!(
                out,
                "    s drevom: R'T {:.3} R''T {:.3} RT {:.3} R {:.3} U {:.4} e {:.1} %",
                b.r_upper,
                b.r_lower,
                b.r_total,
                b.r,
                b.u,
                b.error * 100.0
            );
        }
    }
    out
}

fn statics_text(m: &Model) -> String {
    let mut out = String::new();
    use creabim_services::statics;
    let mut s = creabim_geom::statics::settings(m);
    // a soil to try the footings' check with (`CREABIM_SOIL=<json>`)
    if let Some(soil) = std::env::var("CREABIM_SOIL")
        .ok()
        .and_then(|j| serde_json::from_str(&j).ok())
    {
        s.soil = soil;
    }
    // and the bearing Rd of a survey or a prescription (`CREABIM_RD=<kPa>`)
    if let Some(rd) = std::env::var("CREABIM_RD")
        .ok()
        .and_then(|v| v.replace(',', ".").parse::<f64>().ok())
    {
        s.ground_rd = Some(rd);
    }
    // and the region of exceptional snow (`CREABIM_SNOW_REGION=<1–4, 0>`)
    if let Ok(r) = std::env::var("CREABIM_SNOW_REGION") {
        s.snow_region = r;
    }
    // and an existing structure assessed (`CREABIM_EXISTING=1`)
    if let Ok(v) = std::env::var("CREABIM_EXISTING") {
        s.existing = v == "1";
    }
    let t = creabim_geom::statics::tables(m);
    let td = statics::take_down(m, &s, &t);
    let o = |v: Option<f64>| v.map_or("—".to_string(), |x| format!("{x:.2}"));
    for (title, rows) in [
        ("Preklady", &td.lintels),
        ("Prievlaky", &td.beams),
        ("Základové pásy", &td.footings),
    ] {
        say!(out, "== {title}");
        for r in rows {
            say!(
                out,
                "{} | {} | L {:.2} | g {:.2} q {} s {} kN/m | b {:.2} | {}",
                r.name,
                r.storey,
                r.length,
                r.base.g,
                o(r.base.q),
                o(r.base.s),
                r.width,
                r.notes.join("; ")
            );
        }
    }
    for (title, rows) in [("Stĺpy", &td.columns), ("Základové pätky", &td.pads)] {
        say!(out, "== {title}");
        for r in rows {
            say!(
                out,
                "{} | {} | {} | zhora G {:.2} | vl. {:.2} | G {:.2} Q {} S {} kN | σ {} | {}",
                r.name,
                r.storey,
                r.size,
                r.top.g,
                r.own,
                r.base.g,
                o(r.base.q),
                o(r.base.s),
                o(r.sigma()),
                r.notes.join("; ")
            );
        }
    }
    let fc = creabim_services::foundation::check(m, &td, &t, &s);
    say!(out, "== Základy (STN 73 1001), {}. GK", fc.category);
    for r in &fc.rows {
        say!(out, "{}: {}", r.name, r.verdict);
        for (k, v) in &r.lines {
            say!(out, "   {k}: {v}");
        }
    }
    for (k, v) in &fc.summary {
        say!(out, "{k}: {v}");
    }
    for x in &fc.missing {
        say!(out, "  chýba: {x}");
    }
    for x in &fc.notes {
        say!(out, "  · {x}");
    }
    if let Some(text) = creabim_services::foundation::report_text(&s.soil, s.ground_rd, &fc, &t) {
        say!(out, "== Správa B, 7) Základy – základová pôda\n{text}");
    }
    let cc = creabim_services::rccolumn::check_columns(m, &td, &t, &s);
    if !cc.missing.is_empty() {
        say!(out, "== ŽB stĺpy: chýba {}", cc.missing.join(", "));
    }
    say!(out, "== Rám ŽB prievlakov");
    for b in &cc.beams {
        say!(
            out,
            "{} | L {:.2} | konce: {} / {}",
            b.name,
            b.length,
            b.ends[0],
            b.ends[1]
        );
        for (model, mp, mn, v) in &b.cases {
            say!(
                out,
                "   {model}: M+ {mp:.2} kNm, M− {mn:.2} kNm, V {v:.2} kN"
            );
        }
        match &b.check {
            Some(Ok(c)) => {
                say!(
                    out,
                    "   výstuž: {} | využitie {:.2}",
                    c.reinforcement(),
                    c.utilisation()
                );
                for i in &c.items {
                    say!(out, "   {}: {} [{:.2}]", i.0, i.1, i.2);
                }
                for n in &c.notes {
                    say!(out, "   · {n}");
                }
            }
            Some(Err(e)) => say!(out, "   chyba: {e}"),
            None => {}
        }
    }
    say!(out, "== ŽB stĺpy");
    for (_, c) in &cc.columns {
        match c {
            Err(e) => say!(out, "  chyba: {e}"),
            Ok(c) => {
                say!(
                    out,
                    "{} | {} | l {:.2} l0 {:.2} | {} | využitie {:.2} | {}",
                    c.name,
                    c.shape.label(),
                    c.l,
                    c.l0,
                    c.reinforcement(),
                    c.utilisation(),
                    if c.braced { "stužený" } else { "nestužený" }
                );
                for i in &c.items {
                    say!(out, "   {}: {} [{:.2}]", i.0, i.1, i.2);
                }
                for n in &c.notes {
                    say!(out, "   · {n}");
                }
            }
        }
    }
    for n in &cc.notes {
        say!(out, "· {n}");
    }
    for w in &td.warnings {
        say!(out, "! {w}");
    }
    out
}

fn trusses_text(m: &Model, wind: Option<(String, String)>) -> String {
    let mut out = String::new();
    use creabim_services::statics;
    let mut s = creabim_geom::statics::settings(m);
    if let Some((zone, terrain)) = wind {
        s.wind_zone = zone;
        s.terrain = terrain;
    }
    let t = creabim_geom::statics::tables(m);
    let td = statics::take_down(m, &s, &t);
    let o = |v: Option<f64>| v.map_or("—".to_string(), |x| format!("{x:.2}"));
    for tr in &td.trusses {
        say!(
            out,
            "{} {:?}{} L={:.2} h={:.2} A={:.2} m² own={} ({}) G={:.2} S={} kN",
            tr.name,
            tr.kind,
            if tr.plies > 1 {
                format!(" {}×", tr.plies)
            } else {
                String::new()
            },
            tr.length,
            tr.height,
            tr.area,
            o(tr.own),
            tr.own_source,
            tr.total.g,
            o(tr.total.s)
        );
        for r in &tr.reactions {
            say!(
                out,
                "    {:>6.2} m  {:<18} G {:>6.2}  S {:>6}  W {}",
                r.t,
                r.onto_name,
                r.r.g,
                o(r.r.s),
                r.wind.map_or("—".to_string(), |w| format!(
                    "+{:.2} / {:.2}{}",
                    w.push,
                    w.lift,
                    w.uplift_ed
                        .map_or(String::new(), |u| format!("  Fd,up {u:.2}"))
                ))
            );
        }
        for n in &tr.notes {
            say!(out, "    ! {n}");
        }
    }
    for w in &td.wind {
        say!(
            out,
            "vietor {}: {}, ze {:.2} m, qp {:.3} kN/m², e {:.2} m, {} prípadov",
            w.roof,
            w.form,
            w.ze,
            w.qp,
            w.e,
            w.cases.len()
        );
    }
    for w in &td.warnings {
        say!(out, "! {w}");
    }
    out
}

/// Read a project in either format; the history is not needed here.
/// What the project holds as this build of the program draws, lists and
/// computes it, to compare with another build's.
fn record(path: &str) -> Result<creabim_geom::drawcompare::Record, String> {
    use creabim_geom::drawcompare as dc;
    slovak_words();
    let stored = creabim_store::load(path)
        .map_err(|e| format!("{path}: {e}"))?
        .model()
        .iter()
        .map(|e| e.id)
        .collect();
    let m = load(path)?;
    let keys = dc::Keys::new(&m, &stored);
    let mut tables = dc::tables(&m);
    let texts = [
        ("Výpočet: statika", statics_text(&m)),
        ("Výpočet: väzníky", trusses_text(&m, None)),
        ("Výpočet: tepelný odpor", thermal_text(&m)),
    ];
    for (title, text) in texts {
        tables.insert(title.into(), text.lines().map(String::from).collect());
    }
    let drawings = dc::drawings(&keys);
    let mut piped = m.clone();
    let _ = creabim_geom::ufhpipes::bring_up_to_date(&m).apply(&mut piped);
    let own = m.iter().map(|e| e.id.ifc_guid()).collect();
    let step = export_ifc4(&piped, &ExportOptions::for_model(&piped, "CreaBIM"));
    Ok(dc::Record {
        format: dc::FORMAT,
        version: env!("CARGO_PKG_VERSION").into(),
        drawings,
        tables,
        ifc: dc::ifc_entities(&step, &own),
    })
}

fn load(path: &str) -> Result<Model, String> {
    let mut m = creabim_store::load(path)
        .map(|doc| doc.into_parts().0)
        .map_err(|e| format!("{path}: {e}"))?;
    // as the app opens it: a sheet of sections with the legend of what
    // its sections cut (George 2026-12-12)
    if let Some(tx) = creabim_geom::docset::section_sheet_legends(&m) {
        let _ = tx.apply(&mut m);
    }
    // and the roof sheet with its table of sheet-metal items
    if let Some(tx) = creabim_geom::flashingtable::roof_sheet_table(&m) {
        let _ = tx.apply(&mut m);
    }
    if let Some(tx) = creabim_geom::flashingtable::clear_of_title_block(&m) {
        let _ = tx.apply(&mut m);
    }
    // and a VZT sheet with its legend (George 2026-12-14)
    if let Some(tx) = creabim_services::recuperation::mend_supplies(&m) {
        let _ = tx.apply(&mut m);
    }
    if let Some(tx) = creabim_geom::docset::vzt_sheet_legends(&m) {
        let _ = tx.apply(&mut m);
    }
    // and the elevations with the legend of their surface finishes
    // (George 2026-12-24)
    if let Some(tx) = creabim_geom::finishlegend::elevation_sheet_legends(&m) {
        let _ = tx.apply(&mut m);
    }
    Ok(m)
}

/// A project file's name without its ending (`.creabim`, `.creabim.json`
/// or any other one ending).
fn project_name(file: &str) -> String {
    let lower = file.to_ascii_lowercase();
    let cut = [".creabim.json", ".creabim"]
        .iter()
        .find(|e| lower.ends_with(**e))
        .map(|e| file.len() - e.len())
        .or_else(|| file.rfind('.'))
        .filter(|at| *at > 0)
        .unwrap_or(file.len());
    match &file[..cut] {
        "" => "CreaBIM project".to_string(),
        name => name.to_string(),
    }
}

/// The reports are Slovak: the names the model keeps in English are
/// looked up in the app's Slovak words.
fn slovak_words() {
    static WORDS: std::sync::OnceLock<std::collections::HashMap<String, String>> =
        std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        serde_json::from_str(include_str!("../../creabim-app/i18n/sk.json")).unwrap_or_default()
    });
    fn sk(english: &str) -> String {
        WORDS
            .get()
            .and_then(|w| w.get(english).cloned())
            .unwrap_or_else(|| english.to_string())
    }
    creabim_core::words::set_slovak(sk);
}

/// Write the built-in library items into `dir` as the library holds them
/// (`potrubia/<code>.json`, `objekty/<name>.json`), as a pattern to copy
/// and change.
fn library_export(dir: &std::path::Path) -> Result<(), String> {
    use creabim_services::{extlib, pipe_types};
    let n = pipe_types::write_pattern(dir).map_err(|e| e.to_string())?;
    println!(
        "{n} pipe types → {}",
        dir.join(extlib::PIPE_TYPES).display()
    );
    let n = extlib::write_object_pattern(dir).map_err(|e| e.to_string())?;
    println!("{n} objects → {}", dir.join(extlib::OBJECTS).display());
    let n = extlib::write_device_patterns(dir).map_err(|e| e.to_string())?;
    println!(
        "{n} devices (systems, radiator and towel radiator ranges, valves, pumps, fans, extract valves, outlets, heat recovery)"
    );
    Ok(())
}

/// Read the library in `dirs` as the program does when it starts and
/// tell what each file and item gives; an error when any is left out.
fn library_check(dirs: Vec<std::path::PathBuf>) -> Result<(), String> {
    use creabim_core::catalogue;
    use creabim_services::{extlib, pipe_types};
    extlib::set_dirs(dirs);
    let ms = |t0: std::time::Instant| t0.elapsed().as_secs_f64() * 1000.0;
    let t0 = std::time::Instant::now();
    pipe_types::built_in();
    let ms_pipes_built_in = ms(t0);
    let t0 = std::time::Instant::now();
    let pipes = pipe_types::all().len();
    let ms_pipes = ms(t0);
    let t0 = std::time::Instant::now();
    catalogue::built_in_starters();
    let ms_objects_built_in = ms(t0);
    let t0 = std::time::Instant::now();
    let objects = catalogue::all_starters().len();
    let ms_objects = ms(t0);
    let t0 = std::time::Instant::now();
    let devices = extlib::device_counts();
    let ms_devices = ms(t0);
    let mut bad = 0;
    for note in &extlib::notes() {
        let what = match &note.outcome {
            extlib::Outcome::Added => "added".to_string(),
            extlib::Outcome::Replaced => "replaces the built-in one".to_string(),
            extlib::Outcome::Same => "same as built-in".to_string(),
            extlib::Outcome::Rejected(why) => {
                bad += 1;
                format!("LEFT OUT: {why}")
            }
        };
        println!("{}  {}  {}  {what}", note.category, note.id, note.from);
    }
    println!(
        "{pipes} pipe types ({} built in, read in {ms_pipes_built_in:.1} ms), library read in {ms_pipes:.1} ms",
        pipe_types::built_in().len()
    );
    println!(
        "{objects} objects ({} built in, made in {ms_objects_built_in:.1} ms), library read in {ms_objects:.1} ms",
        catalogue::built_in_starters().len()
    );
    for (cat, what, built, all) in &devices {
        println!("{all} {what} ({built} built in) [{cat}]");
    }
    println!("devices: library read in {ms_devices:.1} ms");
    if bad > 0 {
        Err(format!("{bad} left out"))
    } else {
        Ok(())
    }
}

/// `creabim steel-frame`: the steel frame's space calculation, printed and
/// saved as its PDF protocol.
fn steel_frame(m: &creabim_core::Model, out: &str, rest: &[&str]) -> Result<(), String> {
    use creabim_core::results;
    use creabim_services::{statics, steelframe};
    let mut app = vec![];
    for p in rest.iter().filter(|p| !p.contains('=') && **p != "nowind") {
        if let Ok(t) = std::fs::read_to_string(p) {
            app.extend(creabim_core::fireparams::parse(&t));
        }
    }
    if !app.is_empty() {
        creabim_core::fireparams::set_app_tables(app);
    }
    let mut tables = m
        .project_info()
        .map(|(_, p)| creabim_core::fireparams::effective(&p.fire_params))
        .unwrap_or_else(|| creabim_core::fireparams::app_tables().to_vec());
    for t in statics::template() {
        if !tables.iter().any(|x| x.id == t.id) {
            tables.push(t);
        }
    }
    let mut s: steelframe::Settings = results::settings_of(m, steelframe::CALC).unwrap_or_default();
    let mut ss: statics::Settings = results::settings_of(m, "statics").unwrap_or_default();
    let num = |v: &str| v.replace(',', ".").parse::<f64>().ok();
    for a in rest.iter().filter_map(|a| a.split_once('=')) {
        match a {
            ("wind", v) => ss.wind_zone = v.into(),
            ("terrain", v) => ss.terrain = v.into(),
            ("snow", v) => ss.snow_zone = v.into(),
            ("region", v) => ss.snow_region = v.into(),
            ("existing", v) => ss.existing = v == "1",
            ("alt", v) => ss.altitude = num(v),
            ("g", v) => s.roof_g = num(v),
            ("s", v) => s.snow = num(v),
            _ => {}
        }
    }
    if rest.contains(&"nowind") {
        s.wind = false;
    }
    if rest.contains(&"held=1") {
        s.flange_held = true;
    }
    // swap=<from>><to>: members of one section given another (a check of
    // other sections on the same frame)
    let swaps: Vec<(&str, &str)> = rest
        .iter()
        .filter_map(|a| a.strip_prefix("swap="))
        .filter_map(|v| v.split_once('>'))
        .collect();
    let swapped = if swaps.is_empty() {
        m.clone()
    } else {
        let els = m.iter().cloned().map(|mut e| {
            if let creabim_core::ElementKind::Beam(b) = &mut e.kind {
                if let Some(f) = b.framing.as_mut() {
                    if let Some((_, to)) = swaps.iter().find(|(from, _)| f.section == *from) {
                        f.section = to.to_string();
                    }
                }
            }
            e
        });
        creabim_core::Model::from_elements(els).map_err(|e| format!("{e:?}"))?
    };
    // plate=L,B,T[,M16,4.6,ex,e] (mm) [enc=<slab mm>] [axis]: every steel
    // column on that base plate, its foot "by base plate"
    let plate = rest.iter().find_map(|a| a.strip_prefix("plate="));
    let swapped = match plate {
        None => swapped,
        Some(v) => {
            let p: Vec<&str> = v.split(',').collect();
            let mut bp = creabim_core::baseplate::BasePlate::default();
            let f = |i: usize, d: f64| p.get(i).and_then(|x| num(x)).unwrap_or(d);
            bp.l = f(0, bp.l);
            bp.b = f(1, bp.b);
            bp.t = f(2, bp.t);
            if let Some(x) = p.get(3) {
                bp.size = x.to_string();
            }
            if let Some(x) = p.get(4) {
                bp.class = x.to_string();
            }
            bp.ex = f(5, bp.ex);
            bp.e = f(6, bp.e);
            bp.encased = rest
                .iter()
                .find_map(|a| a.strip_prefix("enc="))
                .and_then(num)
                .unwrap_or(0.0);
            if rest.contains(&"axis") {
                bp.layout = creabim_core::baseplate::AnchorLayout::Axis;
            }
            let els = swapped.iter().cloned().map(|mut e| {
                if let creabim_core::ElementKind::Column(c) = &mut e.kind {
                    if let Some(f) = c.framing.as_mut() {
                        if f.role == creabim_core::framing::Role::SteelColumn {
                            f.ends[0] = creabim_core::framing::EndFix::Base;
                            f.base = Some(bp.clone());
                        }
                    }
                }
                e
            });
            creabim_core::Model::from_elements(els).map_err(|e| format!("{e:?}"))?
        }
    };
    let m = &swapped;
    let r = steelframe::calc(m, &ss, &s, &tables);
    for (bi, c) in &r.bases {
        println!(
            "BASE {} {} (passes {})",
            r.bars[*bi].mark,
            c.plate.describe(),
            r.base_passes
        );
        for i in &c.info {
            println!("  {i}");
        }
        for (k, a) in c.axes.iter().enumerate() {
            println!(
                "  plane {k}: {} Sj,ini {:.0} limit {:.0} kNm/rad {}",
                a.class.sk(),
                a.sj_pure,
                a.rigid_limit,
                a.why
            );
            if let Some(sd) = &a.side {
                for h in &sd.how {
                    println!("    {h}");
                }
            }
        }
        for l in &c.lines {
            println!("  {} | {} | {} | {:.3}", l.what, l.ed, l.rd, l.util);
        }
        for n in &c.notes {
            println!("  ! {n}");
        }
        if !c.missing.is_empty() {
            println!("  MISSING {:?}", c.missing);
        }
    }
    println!("springs {:?}", r.base_springs);
    println!(
        "{} members, {} nodes, {} supports, {} cases, {} combinations; {:.2} kg",
        r.bars.len(),
        r.fe.nodes.len(),
        r.supports.len(),
        r.cases.len(),
        r.combos.len(),
        r.mass()
    );
    for c in &r.cases {
        println!("  {} {}: ΣFz {:.2} kN", c.mark, c.name, c.total.z);
    }
    for (bi, b) in r.bars.iter().enumerate() {
        if let Some(e) = r.env.get(bi) {
            println!(
                "{} {} | N {:.2}/{:.2} | My {:.2}/{:.2} | Mz {:.2}/{:.2} | w {:.1} mm on {:.2} m",
                b.mark,
                b.section.name,
                e.max[0].v,
                e.min[0].v,
                e.max[4].v,
                e.min[4].v,
                e.max[5].v,
                e.min[5].v,
                e.w * 1000.0,
                e.span
            );
        }
    }
    for (k, sp) in r.supports.iter().enumerate() {
        let Some(f) = r.feet.get(k) else { continue };
        let show = |f: Option<steelframe::FootForce>| {
            f.map_or("—".into(), |f| {
                format!(
                    "N {:.2} Vx {:.2} Vy {:.2} (k{})",
                    f.n,
                    f.vx,
                    f.vy,
                    f.combo + 1
                )
            })
        };
        println!(
            "{} | ťah {} | tlak {} | šmyk {}",
            sp.name,
            show(f.tension),
            show(f.compression),
            show(f.shear)
        );
    }
    for w in r.notes.iter().chain(&r.waits).chain(r.error.iter()) {
        println!("- {w}");
    }
    for (b, c) in r.bars.iter().zip(&r.checks) {
        if let Some(c) = c {
            println!(
                "check {} {} | {:?} | trieda {} | využitie {:.3} ({}) | prierez {:.3} | prút {:?} | Lcr {:?} | návrh {:?} {}",
                b.mark, b.section.name, c.verdict, c.class, c.util, c.what, c.section, c.member, c.lcr, c.proposal, c.note
            );
        }
    }
    let project = m
        .project_info()
        .map(|(_, p)| p.name.clone())
        .unwrap_or_default();
    let bytes = creabim_geom::steelreport::pdf(&r, &s, &tables, &project);
    std::fs::write(out, bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod project_name_tests {
    #[test]
    fn a_projects_name_keeps_its_own_dots() {
        assert_eq!(super::project_name("House-1.1.1.creabim"), "House-1.1.1");
        assert_eq!(super::project_name("house.creabim.json"), "house");
        assert_eq!(super::project_name("house.ifc"), "house");
        assert_eq!(super::project_name("house"), "house");
        assert_eq!(super::project_name(""), "CreaBIM project");
    }
}
