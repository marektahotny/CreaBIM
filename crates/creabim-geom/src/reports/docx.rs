//! A Word document (.docx) written from blocks of text, in one of the
//! two looks of the office's own reports (George 2026-12-05):
//! - [`Look::Modern`]: the new A and B (zoznam dokumentácie, súhrnná
//!   správa): Calibri, blue headings, the identification in a table with
//!   a light blue label column, the project and job number in the page
//!   header, "Strana x z y" in the footer;
//! - [`Look::Classic`]: the technical reports of the professions (ZTI,
//!   VYK) as the office's .odt: Times New Roman 12, a frame round the
//!   page, the project and stage in a black band at the top, "TECHNICKÁ
//!   SPRÁVA" over "( časť … )", the identification as "label : value"
//!   lines, "x / y" in the footer.
//!
//! What the designer still has to write (`[doplniť…]`) is highlighted in
//! yellow, so it is found at a glance.

/// The look of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Modern,
    Classic,
}

/// A piece of a paragraph.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

impl Run {
    pub fn plain(t: impl Into<String>) -> Run {
        Run {
            text: t.into(),
            ..Default::default()
        }
    }
    pub fn bold(t: impl Into<String>) -> Run {
        Run {
            text: t.into(),
            bold: true,
            ..Default::default()
        }
    }
}

/// A row of a [`Block::Table`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRow {
    pub cells: Vec<String>,
    /// A heading row (a part of the documentation): filled blue, bold.
    pub group: bool,
}

/// One block of the document, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// The office and its contact at the top of the first page.
    Office { name: String, contact: String },
    /// The document's title ("B. Súhrnná správa", "TECHNICKÁ SPRÁVA").
    Title(String),
    /// Under the title ("Súhrnná správa", "( časť ZDRAVOTECHNIKA )").
    Subtitle(String),
    /// A heading of the identification ("Identifikačné údaje"; classic:
    /// "1.1 Identifikačné údaje stavby").
    Heading(String),
    /// A chapter ("2) Údaje o navrhovanej stavbe…"; classic
    /// "1, Kanalizácia :").
    Chapter(String),
    /// A part of a chapter ("Urbanistická koncepcia"; classic
    /// "1.1 Kanalizačná prípojka:").
    Sub(String),
    /// A smaller part ("Základy", "Koncepcia postupu výstavby").
    Minor(String),
    /// A paragraph, justified.
    Para(Vec<Run>),
    /// A list with bullets, an item a paragraph.
    Bullets(Vec<Vec<Run>>),
    /// Labels and their values: a two-column table (modern), "label :
    /// value" lines (classic).
    KeyValues(Vec<(String, String)>),
    /// A table: its columns' widths (twips), the header and the rows.
    Table {
        widths: Vec<u32>,
        header: Vec<String>,
        rows: Vec<TableRow>,
    },
    /// An empty line.
    Gap,
    /// The rest of the page left empty (classic: the identification
    /// alone on the first page, as the .odt).
    PageBreak,
    /// The signature at the end: the place and date (classic), the
    /// dotted line and the name under it.
    Signature { place_date: String, name: String },
}

/// A paragraph of plain text.
pub fn para(t: impl Into<String>) -> Block {
    Block::Para(vec![Run::plain(t)])
}

/// A whole document.
#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub look: Look,
    /// The page header: one line (modern) or the band's lines (classic).
    pub header: Vec<String>,
    pub blocks: Vec<Block>,
}

const INK: &str = "1A2028";
const BLUE: &str = "2563EB";
const PALE: &str = "E8F0FE";
const LINE: &str = "B6D0FA";
/// An empty line 14 pt bold (the classic title page's spacing).
const EMPTY14: &str =
    "<w:p><w:pPr><w:spacing w:after=\"0\"/><w:rPr><w:b/><w:sz w:val=\"28\"/></w:rPr></w:pPr></w:p>";

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Run properties: bold, italic, colour, size (half points), underline.
#[derive(Clone, Copy, Default)]
struct Rp<'a> {
    b: bool,
    i: bool,
    u: bool,
    color: Option<&'a str>,
    sz: Option<u32>,
}

impl Rp<'_> {
    fn xml(&self, mark: bool) -> String {
        let mut s = String::new();
        if self.b {
            s += "<w:b/><w:bCs/>";
        }
        if self.i {
            s += "<w:i/><w:iCs/>";
        }
        if let Some(c) = self.color {
            s += &format!("<w:color w:val=\"{c}\"/>");
        }
        if let Some(z) = self.sz {
            s += &format!("<w:sz w:val=\"{z}\"/><w:szCs w:val=\"{z}\"/>");
        }
        if mark {
            s += "<w:highlight w:val=\"yellow\"/>";
        }
        if self.u {
            s += "<w:u w:val=\"single\"/>";
        }
        if s.is_empty() {
            s
        } else {
            format!("<w:rPr>{s}</w:rPr>")
        }
    }
}

/// The runs of `text`: what is still to be written ("[doplniť…]")
/// highlighted.
fn runs(text: &str, rp: Rp) -> String {
    let mut out = String::new();
    let mut rest = text;
    let one = |t: &str, mark: bool| {
        if t.is_empty() {
            return String::new();
        }
        // a line break inside a paragraph
        let parts: Vec<String> = t.split('\n').map(xml).collect();
        let body = parts.join("</w:t><w:br/><w:t xml:space=\"preserve\">");
        format!(
            "<w:r>{}<w:t xml:space=\"preserve\">{body}</w:t></w:r>",
            rp.xml(mark)
        )
    };
    while let Some(i) = rest.find("[doplniť") {
        out += &one(&rest[..i], false);
        let end = rest[i..].find(']').map_or(rest.len(), |j| i + j + 1);
        out += &one(&rest[i..end], true);
        rest = &rest[end..];
    }
    out += &one(rest, false);
    out
}

fn p(ppr: &str, body: &str) -> String {
    if ppr.is_empty() {
        format!("<w:p>{body}</w:p>")
    } else {
        format!("<w:p><w:pPr>{ppr}</w:pPr>{body}</w:p>")
    }
}

impl Doc {
    fn body(&self) -> String {
        let modern = self.look == Look::Modern;
        let mut out = String::new();
        let just = "<w:jc w:val=\"both\"/>";
        // classic: justified with the first line indented, as the .odt
        let classic_para =
            "<w:spacing w:after=\"0\"/><w:ind w:firstLine=\"709\"/><w:jc w:val=\"both\"/>";
        for b in &self.blocks {
            match b {
                Block::Office { name, contact } => {
                    if modern {
                        let rp = Rp {
                            b: true,
                            color: Some(INK),
                            sz: Some(24),
                            ..Default::default()
                        };
                        out += &p("<w:jc w:val=\"center\"/>", &runs(name, rp));
                        let rp = Rp {
                            color: Some(INK),
                            sz: Some(20),
                            ..Default::default()
                        };
                        out += &p("<w:jc w:val=\"center\"/>", &runs(contact, rp));
                        out += "<w:p/>";
                    } else {
                        // 14 pt bold, as the .odt's first lines
                        let rp = Rp {
                            b: true,
                            sz: Some(28),
                            ..Default::default()
                        };
                        let ppr = "<w:spacing w:after=\"0\"/><w:jc w:val=\"center\"/>";
                        out += &p(ppr, &runs(name, rp));
                        out += &p(ppr, &runs(contact, rp));
                    }
                }
                Block::Title(t) => {
                    if modern {
                        let rp = Rp {
                            b: true,
                            color: Some(BLUE),
                            sz: Some(40),
                            ..Default::default()
                        };
                        out += &p(
                            "<w:spacing w:after=\"120\"/><w:jc w:val=\"center\"/>",
                            &runs(t, rp),
                        );
                    } else {
                        // four empty 14 pt lines, the title 36 pt
                        out += &EMPTY14.repeat(4);
                        let rp = Rp {
                            b: true,
                            sz: Some(72),
                            ..Default::default()
                        };
                        out += &p(
                            "<w:spacing w:after=\"0\"/><w:jc w:val=\"center\"/>",
                            &runs(t, rp),
                        );
                    }
                }
                Block::Subtitle(t) => {
                    if modern {
                        let rp = Rp {
                            i: true,
                            color: Some(INK),
                            sz: Some(20),
                            ..Default::default()
                        };
                        out += &p("<w:jc w:val=\"center\"/>", &runs(t, rp));
                        out += "<w:p/>";
                    } else {
                        let rp = Rp {
                            sz: Some(28),
                            ..Default::default()
                        };
                        out += &p("<w:jc w:val=\"center\"/>", &runs(t, rp));
                        out += &EMPTY14.repeat(3);
                    }
                }
                Block::Heading(t) => {
                    if modern {
                        out += &p("<w:pStyle w:val=\"Nadpis2\"/>", &runs(t, Rp::default()));
                    } else {
                        let rp = Rp {
                            b: true,
                            sz: Some(28),
                            ..Default::default()
                        };
                        // "1) Identifikačné údaje" right over "1.1 …"
                        // and "1.1 …" with an empty line under it
                        let ppr = if t.starts_with("1)") {
                            "<w:keepNext/>"
                        } else if t.starts_with("1.1") {
                            "<w:keepNext/><w:spacing w:after=\"322\"/>"
                        } else {
                            "<w:keepNext/><w:spacing w:before=\"200\" w:after=\"120\"/>"
                        };
                        out += &p(ppr, &runs(t, rp));
                    }
                }
                Block::Chapter(t) => {
                    if modern {
                        let rp = Rp {
                            b: true,
                            color: Some(BLUE),
                            sz: Some(23),
                            ..Default::default()
                        };
                        out += &p("<w:keepNext/>", &runs(t, rp));
                    } else {
                        let rp = Rp {
                            b: true,
                            u: true,
                            sz: Some(28),
                            ..Default::default()
                        };
                        out += &p(
                            "<w:keepNext/><w:spacing w:before=\"276\" w:after=\"276\"/>",
                            &runs(t, rp),
                        );
                    }
                }
                Block::Sub(t) => {
                    if modern {
                        let rp = Rp {
                            b: true,
                            color: Some(BLUE),
                            ..Default::default()
                        };
                        out += &p("<w:keepNext/>", &runs(t, rp));
                    } else {
                        let rp = Rp {
                            u: true,
                            ..Default::default()
                        };
                        out += &p(
                            "<w:keepNext/><w:spacing w:before=\"276\" w:after=\"138\"/>",
                            &runs(t, rp),
                        );
                    }
                }
                Block::Minor(t) => {
                    if modern {
                        let rp = Rp {
                            i: true,
                            ..Default::default()
                        };
                        out += &p(&format!("<w:keepNext/>{just}"), &runs(t, rp));
                    } else {
                        let rp = Rp {
                            b: true,
                            i: true,
                            ..Default::default()
                        };
                        out += &p(
                            "<w:keepNext/><w:spacing w:before=\"120\" w:after=\"60\"/>",
                            &runs(t, rp),
                        );
                    }
                }
                Block::Para(rs) => {
                    let body: String = rs
                        .iter()
                        .map(|r| {
                            runs(
                                &r.text,
                                Rp {
                                    b: r.bold,
                                    i: r.italic,
                                    ..Default::default()
                                },
                            )
                        })
                        .collect();
                    out += &p(if modern { just } else { classic_para }, &body);
                }
                Block::Bullets(items) => {
                    for rs in items {
                        let body: String = rs
                            .iter()
                            .map(|r| {
                                runs(
                                    &r.text,
                                    Rp {
                                        b: r.bold,
                                        i: r.italic,
                                        ..Default::default()
                                    },
                                )
                            })
                            .collect();
                        if modern {
                            let ppr =
                                "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>";
                            out += &p(ppr, &body);
                        } else {
                            // the .odt writes its lists as "- " lines
                            let ppr = "<w:tabs><w:tab w:val=\"left\" w:pos=\"284\"/></w:tabs><w:spacing w:after=\"0\"/><w:ind w:left=\"284\" w:hanging=\"284\"/><w:jc w:val=\"both\"/>";
                            out += &p(
                                ppr,
                                &format!(
                                    "<w:r><w:t xml:space=\"preserve\">-</w:t><w:tab/></w:r>{body}"
                                ),
                            );
                        }
                    }
                }
                Block::KeyValues(rows) => {
                    if modern {
                        out += &table(
                            &[2600, 6000],
                            None,
                            &rows
                                .iter()
                                .map(|(k, v)| (vec![k.clone(), v.clone()], false))
                                .collect::<Vec<_>>(),
                            true,
                        );
                    } else {
                        // 14 pt, the colon and the value on the .odt's
                        // default tab stops (1,25 cm): 3,75 / 5,0 cm, the
                        // builder's block with its longer labels 5,0 /
                        // 6,25 cm; "List vlastníctva č." 13 pt to fit
                        let long = rows.iter().any(|(k, _)| k.chars().count() > 19);
                        let (colon, value) = if long { (2835, 3544) } else { (2126, 2835) };
                        let rp = Rp {
                            sz: Some(28),
                            ..Default::default()
                        };
                        for (k, v) in rows {
                            let ppr = format!(
                                "<w:tabs><w:tab w:val=\"left\" w:pos=\"{colon}\"/><w:tab w:val=\"left\" w:pos=\"{value}\"/></w:tabs><w:spacing w:after=\"0\"/><w:ind w:left=\"{value}\" w:hanging=\"{value}\"/>"
                            );
                            let label = Rp {
                                sz: Some(if !long && k.chars().count() >= 18 {
                                    26
                                } else {
                                    28
                                }),
                                ..Default::default()
                            };
                            let body = format!(
                                "{}<w:r>{}<w:tab/><w:t xml:space=\"preserve\">:</w:t><w:tab/></w:r>{}",
                                runs(k, label),
                                rp.xml(false),
                                runs(v, rp)
                            );
                            out += &p(&ppr, &body);
                        }
                    }
                }
                Block::Table {
                    widths,
                    header,
                    rows,
                } => {
                    out += &table(
                        widths,
                        Some(header),
                        &rows
                            .iter()
                            .map(|r| (r.cells.clone(), r.group))
                            .collect::<Vec<_>>(),
                        false,
                    );
                    if !modern {
                        out += "<w:p/>";
                    }
                }
                Block::Gap => out += "<w:p/>",
                Block::PageBreak => out += "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>",
                Block::Signature { place_date, name } => {
                    out += "<w:p/>";
                    if modern {
                        out += &p(
                            "<w:jc w:val=\"right\"/>",
                            &runs(".....................................", Rp::default()),
                        );
                        out += &p(
                            "<w:jc w:val=\"right\"/>",
                            &runs(
                                name,
                                Rp {
                                    b: true,
                                    ..Default::default()
                                },
                            ),
                        );
                    } else {
                        // a few empty lines, "Vypracoval" at 10 cm, the
                        // name centred under the dots
                        out += &"<w:p/>".repeat(5);
                        let ppr = "<w:tabs><w:tab w:val=\"left\" w:pos=\"5669\"/></w:tabs><w:spacing w:after=\"0\"/>";
                        let body = format!(
                            "{}<w:r><w:tab/><w:t xml:space=\"preserve\">Vypracoval : ................................</w:t></w:r>",
                            runs(place_date, Rp::default())
                        );
                        out += &p(ppr, &body);
                        out += &p(
                            "<w:ind w:left=\"5669\"/><w:jc w:val=\"center\"/>",
                            &runs(name, Rp::default()),
                        );
                    }
                }
            }
        }
        out
    }

    /// The document's files, each with its name in the zip.
    pub fn files(&self) -> Vec<(String, Vec<u8>)> {
        let modern = self.look == Look::Modern;
        let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
        let ns = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
                  xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
        let sect = if modern {
            "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId3\"/>\
             <w:footerReference w:type=\"default\" r:id=\"rId4\"/>\
             <w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1000\" w:right=\"1000\" \
             w:bottom=\"1000\" w:left=\"1000\" w:header=\"500\" w:footer=\"500\" w:gutter=\"0\"/>\
             <w:cols w:space=\"720\"/></w:sectPr>"
                .to_string()
        } else {
            // a thin frame round the text, as the .odt's page border
            "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId3\"/>\
             <w:footerReference w:type=\"default\" r:id=\"rId4\"/>\
             <w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"2041\" w:right=\"1191\" \
             w:bottom=\"2041\" w:left=\"1191\" w:header=\"1191\" w:footer=\"1191\" w:gutter=\"0\"/>\
             <w:pgBorders w:offsetFrom=\"text\"><w:top w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"000000\"/>\
             <w:left w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"000000\"/>\
             <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"000000\"/>\
             <w:right w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"000000\"/></w:pgBorders>\
             <w:cols w:space=\"720\"/></w:sectPr>"
                .to_string()
        };
        let document = format!(
            "{head}<w:document {ns}><w:body>{}{sect}</w:body></w:document>",
            self.body()
        );
        // the page header
        let header_body = if modern {
            let text = self.header.join(" — ");
            format!(
                "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{LINE}\"/></w:pBdr>\
                 <w:spacing w:after=\"100\"/><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
                runs(&text, Rp { color: Some(BLUE), sz: Some(17), ..Default::default() })
            )
        } else {
            self.header
                .iter()
                .map(|l| {
                    format!(
                        "<w:p><w:pPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"000000\"/>\
                         <w:spacing w:after=\"0\"/><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
                        runs(
                            l,
                            Rp {
                                b: true,
                                color: Some("FFFFFF"),
                                sz: Some(18),
                                ..Default::default()
                            }
                        )
                    )
                })
                .collect()
        };
        let header = format!("{head}<w:hdr {ns}>{header_body}</w:hdr>");
        let field = |instr: &str, rp: &str| {
            format!(
                "<w:r>{rp}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{rp}<w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r>\
                 <w:r>{rp}<w:fldChar w:fldCharType=\"separate\"/></w:r><w:r>{rp}<w:t>1</w:t></w:r><w:r>{rp}<w:fldChar w:fldCharType=\"end\"/></w:r>"
            )
        };
        let footer_body = if modern {
            let rp = "<w:rPr><w:color w:val=\"888888\"/><w:sz w:val=\"17\"/><w:szCs w:val=\"17\"/></w:rPr>";
            format!(
                "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r>{rp}<w:t xml:space=\"preserve\">Strana </w:t></w:r>{}\
                 <w:r>{rp}<w:t xml:space=\"preserve\"> z </w:t></w:r>{}</w:p>",
                field("PAGE", rp),
                field("NUMPAGES", rp)
            )
        } else {
            let rp = "<w:rPr><w:b/><w:bCs/></w:rPr>";
            format!(
                "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr>{}<w:r>{rp}<w:t xml:space=\"preserve\"> / </w:t></w:r>{}</w:p>",
                field("PAGE", rp),
                field("NUMPAGES", rp)
            )
        };
        let footer = format!("{head}<w:ftr {ns}>{footer_body}</w:ftr>");
        let (font, size, after) = if modern {
            ("Calibri", 21, 160)
        } else {
            ("Times New Roman", 24, 0)
        };
        let heading2 = format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Nadpis2\"><w:name w:val=\"heading 2\"/>\
             <w:basedOn w:val=\"Normlny\"/><w:next w:val=\"Normlny\"/><w:uiPriority w:val=\"9\"/><w:qFormat/>\
             <w:pPr><w:keepNext/><w:spacing w:before=\"240\"/><w:outlineLvl w:val=\"1\"/></w:pPr>\
             <w:rPr><w:b/><w:bCs/><w:color w:val=\"{BLUE}\"/><w:sz w:val=\"26\"/><w:szCs w:val=\"26\"/></w:rPr></w:style>"
        );
        let styles = format!(
            "{head}<w:styles {ns}><w:docDefaults><w:rPrDefault><w:rPr>\
             <w:rFonts w:ascii=\"{font}\" w:eastAsia=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>\
             <w:color w:val=\"000000\"/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>\
             <w:lang w:val=\"sk-SK\" w:eastAsia=\"sk-SK\" w:bidi=\"ar-SA\"/></w:rPr></w:rPrDefault>\
             <w:pPrDefault><w:pPr><w:spacing w:after=\"{after}\" w:line=\"{}\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
             <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normlny\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
             {heading2}\
             <w:style w:type=\"table\" w:default=\"1\" w:styleId=\"Normlnatabuka\"><w:name w:val=\"Normal Table\"/>\
             <w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/>\
             <w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/>\
             </w:tblCellMar></w:tblPr></w:style></w:styles>",
            if modern { 278 } else { 240 }
        );
        let numbering = format!(
            "{head}<w:numbering {ns}><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>\
             <w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{}\"/>\
             <w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr>\
             <w:rPr><w:rFonts w:ascii=\"Symbol\" w:hAnsi=\"Symbol\" w:hint=\"default\"/></w:rPr></w:lvl></w:abstractNum>\
             <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>",
            '\u{F0B7}'
        );
        let ct = "application/vnd.openxmlformats-officedocument.wordprocessingml";
        let types = format!(
            "{head}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
             <Override PartName=\"/word/document.xml\" ContentType=\"{ct}.document.main+xml\"/>\
             <Override PartName=\"/word/styles.xml\" ContentType=\"{ct}.styles+xml\"/>\
             <Override PartName=\"/word/numbering.xml\" ContentType=\"{ct}.numbering+xml\"/>\
             <Override PartName=\"/word/header1.xml\" ContentType=\"{ct}.header+xml\"/>\
             <Override PartName=\"/word/footer1.xml\" ContentType=\"{ct}.footer+xml\"/>\
             </Types>"
        );
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let rels = format!(
            "{head}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
        );
        let doc_rels = format!(
            "{head}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"{rel}/styles\" Target=\"styles.xml\"/>\
             <Relationship Id=\"rId2\" Type=\"{rel}/numbering\" Target=\"numbering.xml\"/>\
             <Relationship Id=\"rId3\" Type=\"{rel}/header\" Target=\"header1.xml\"/>\
             <Relationship Id=\"rId4\" Type=\"{rel}/footer\" Target=\"footer1.xml\"/></Relationships>"
        );
        vec![
            ("[Content_Types].xml".into(), types.into_bytes()),
            ("_rels/.rels".into(), rels.into_bytes()),
            ("word/document.xml".into(), document.into_bytes()),
            ("word/styles.xml".into(), styles.into_bytes()),
            ("word/numbering.xml".into(), numbering.into_bytes()),
            ("word/header1.xml".into(), header.into_bytes()),
            ("word/footer1.xml".into(), footer.into_bytes()),
            ("word/_rels/document.xml.rels".into(), doc_rels.into_bytes()),
        ]
    }

    /// The document as the bytes of a .docx file.
    pub fn bytes(&self) -> Vec<u8> {
        crate::raster::zip(&self.files())
    }

    /// The document's text, a block a line: for tests and the command
    /// line.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let line = |rs: &[Run]| rs.iter().map(|r| r.text.as_str()).collect::<String>();
        for b in &self.blocks {
            match b {
                Block::Office { name, contact } => out += &format!("{name}\n{contact}\n"),
                Block::Title(t)
                | Block::Subtitle(t)
                | Block::Heading(t)
                | Block::Chapter(t)
                | Block::Sub(t)
                | Block::Minor(t) => out += &format!("{t}\n"),
                Block::Para(rs) => out += &format!("{}\n", line(rs)),
                Block::Bullets(items) => {
                    for rs in items {
                        out += &format!("- {}\n", line(rs));
                    }
                }
                Block::KeyValues(rows) => {
                    for (k, v) in rows {
                        out += &format!("{k} : {v}\n");
                    }
                }
                Block::Table { header, rows, .. } => {
                    out += &format!("{}\n", header.join(" | "));
                    for r in rows {
                        out += &format!("{}\n", r.cells.join(" | "));
                    }
                }
                Block::Gap | Block::PageBreak => out += "\n",
                Block::Signature { place_date, name } => {
                    out += &format!("{place_date} ......... {name}\n")
                }
            }
        }
        out
    }
}

/// A table in the modern look: thin blue lines; the header row, the
/// labels (a key-value table's first column) and group rows filled.
fn table(
    widths: &[u32],
    header: Option<&Vec<String>>,
    rows: &[(Vec<String>, bool)],
    labels: bool,
) -> String {
    let border = |side: &str| {
        format!("<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"{LINE}\"/>")
    };
    let mut out = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblInd w:w=\"120\" w:type=\"dxa\"/>\
         <w:tblBorders>{}{}{}{}{}{}</w:tblBorders><w:tblCellMar><w:top w:w=\"60\" w:type=\"dxa\"/>\
         <w:left w:w=\"120\" w:type=\"dxa\"/><w:bottom w:w=\"60\" w:type=\"dxa\"/><w:right w:w=\"120\" w:type=\"dxa\"/>\
         </w:tblCellMar><w:tblLook w:val=\"04A0\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>",
        border("top"),
        border("left"),
        border("bottom"),
        border("right"),
        border("insideH"),
        border("insideV"),
        widths
            .iter()
            .map(|w| format!("<w:gridCol w:w=\"{w}\"/>"))
            .collect::<String>()
    );
    let cell = |w: u32, fill: Option<&str>, text: &str, rp: Rp| {
        let shd = fill.map_or(String::new(), |f| {
            format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{f}\"/>")
        });
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"{w}\" w:type=\"dxa\"/>{shd}</w:tcPr><w:p>{}</w:p></w:tc>",
            runs(text, rp)
        )
    };
    if let Some(h) = header {
        out += "<w:tr><w:trPr><w:tblHeader/></w:trPr>";
        for (i, t) in h.iter().enumerate() {
            let w = widths.get(i).copied().unwrap_or(2000);
            out += &cell(
                w,
                Some(PALE),
                t,
                Rp {
                    b: true,
                    color: Some(INK),
                    sz: Some(18),
                    ..Default::default()
                },
            );
        }
        out += "</w:tr>";
    }
    for (cells, group) in rows {
        out += "<w:tr>";
        for (i, t) in cells.iter().enumerate() {
            let w = widths.get(i).copied().unwrap_or(2000);
            out += &if *group {
                cell(
                    w,
                    Some(LINE),
                    t,
                    Rp {
                        b: true,
                        color: Some(BLUE),
                        sz: Some(18),
                        ..Default::default()
                    },
                )
            } else if labels && i == 0 {
                cell(
                    w,
                    Some(PALE),
                    t,
                    Rp {
                        b: true,
                        color: Some(INK),
                        sz: Some(19),
                        ..Default::default()
                    },
                )
            } else if labels {
                cell(
                    w,
                    None,
                    t,
                    Rp {
                        color: Some(INK),
                        sz: Some(19),
                        ..Default::default()
                    },
                )
            } else {
                cell(
                    w,
                    None,
                    t,
                    Rp {
                        sz: Some(18),
                        ..Default::default()
                    },
                )
            };
        }
        out += "</w:tr>";
    }
    out + "</w:tbl>"
}
