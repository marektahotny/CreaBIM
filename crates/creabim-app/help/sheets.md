# Sheets and title blocks

A **sheet** is a page for printing, from A0 to A4, with a title block. Views placed on it are drawn from the current model, so they are never out of date.

## Making a sheet

*File › New sheet*, or **New sheet** on the *View* tab. Open a sheet from the browser's *Sheets* group, or in any [area](interface#view-areas) from its view-type menu. The *Sheets* and *Document* [workspaces](interface#workspaces) put a sheet beside the drawing you are placing on it. `PageUp` and `PageDown` step through the sheets.

Besides the A sizes and their lengthened kinds (3×A4 … 12×A4), a sheet takes any size: type its **Width** and **Height** in *Properties*, in cm (`59,4`) or with a unit (`594 mm`, `0,594 m`). *Paper* then reads *Custom*.

## The sheet's header

The header of an area showing a sheet holds what belongs to the paper, in groups:

- **Place view…**;
- **Text**, **North arrow**, **Scale bar**, **Revision cloud**, **Revisions table** and **Key plan**;
- **Measure**: click two points on the paper and the distance between them shows 1:1 in paper mm, with its run across and up (`Shift`: level or plumb). It snaps to the paper's and views' corners, to what the views draw and to guides. Nothing is added to the sheet; `Esc` ends it;
- **Guides**: the rulers and guides (below);
- the **PDF** of this sheet and **Print preview**: the sheet as it prints, on white.

## Placing views

1. Open the sheet.
2. Click **Place view…** and pick a view: plan, section, elevation, 3D view or schedule.
3. Drag it where it belongs on the paper.

Each placed view (a **viewport**) shows its view at the view's scale, with what the view hides left out.

- **Scale** a viewport: select it and pick a scale in *Properties* (1:1 to 1:500, or type any other after *1:*), or right-click it and choose **Scale**. The viewport grows or shrinks about its middle. The scale is the view's own, so the view shows at that scale on every sheet it is placed on.
- **Crop** a viewport: select it and drag its dashed crop frame's edge handles, or set the crop in *Properties*.
- **Prints in** (*Properties* of a view on the sheet): **Colour**, **Shades of grey** (each colour by its lightness) or **Black and white** (lines and text black, fills grey). The sheet shows it as it prints.
- **Line views up**: while you drag a view, its centre snaps in line with another view's centre, with a dashed guide.
- **Work through it**: double-click a viewport to edit the model right there, with every tool; the rest of the sheet greys out. Drag to orbit a 3D view. `Esc` finishes.

![The Sheets workspace: a sheet beside the plan placed on it](img/sheet.jpg)

### View titles

Under each viewport is its **title**. In the viewport's *Properties*: show or hide it, its **Number in a circle**, the **Scale under it**, its **Words** (the view's name, or your own), its **Size** and **Text style**. Drag the title on the sheet to place it.

## Selecting and moving on the paper

- Drag a box on empty paper to select views, marks and notes: left to right catches what is inside, right to left what it touches; `Shift` adds.
- **Move** (`M`, or `G` to follow the pointer) moves what is selected on the sheet. It snaps to the paper, the marks, notes, views and guides. Dragging one of several selected items moves them all.
- The zoom column at the area's right zooms, fits and frames the selection.

## Table columns

Select a placed legend of rooms or any other list and its column lines show handles. Drag the line between two columns to make the column on its left wider or narrower, by half a millimetre; the columns after it move along. The legends of services and of materials have two columns, the sample or symbol and its words, which wrap to the width you set. Double-click a line to give its column its own width back. The widths belong to the list's view, so it looks the same on every sheet it is placed on.

## Legend of surface finishes

The sheet of the elevations carries a legend of their surface finishes: a number, a sample in the elevation's colour and the finish's name, read from the model. The same number stands on the façade in every elevation on that sheet. Drag a number to move it; a line leads back to its surface. `Delete` switches the picked number off in that elevation, and the elevation's Properties switch it on again. Open the legend itself to write a finish's own words over its name; its Properties leave a finish out.

## Title pages

**Drawings to print** makes a title page for the project and one for each part of the documentation that has drawings (C, D.1 ASR, D.3 ZTI, D.4 VYK, D.5 ELI, D.6 VZT, D.7 PLY, D.8 MPL), numbered before the part's drawings (`S01_ZTI_000_TIT`). They are filled from *Project information*: the design office and its contact, the stage's heading (or your own *Heading*), the building, the client, the site and plots, the three names, the job number and the date. A part's page shows its mark and name, the project's page the building in 3D in its frame. Four A6 title pages fit an A4, one for each set, numbered volume 1 to 4. Set *Sets* in the sheet's properties: fewer than four leaves places empty, more than four adds pages numbered on (5 to 8 on the second, 9 to 12 on the third). A title page stays upright whatever paper is picked. Title pages are not listed in the list of documentation.

## Rulers and guides

Turn **Guides** on in the sheet's header: rulers run along the top and left edges.

- Drag a guide out of a ruler; drag it to move it; drag it back onto a ruler to remove it.
- Views (their centre or edges), marks, notes and revision clouds snap to the guides.
- In the sheet's *Properties*: **Copy guides to all sheets**, so a set lines up page after page, or **Clear guides**.

Guides never print. Turned off, they are kept with the sheet.

## Text, north arrow and scale bar

What belongs to the paper, not to a view, goes on the sheet itself:

- **Text** (`N`): click where it starts, then type. It is a [note](notes) on the sheet.
- **North arrow**: turned to the project's true north (*Project information*). Give it an angle of its own in *Properties*.
- **Scale bar**: at the scale of the sheet's views. Set its scale, length, parts and thickness in *Properties*.
- **Picture**: a photo, a render, a logo or a stamp. Pick any number of PNG, JPEG and SVG files at once and they are laid side by side. A picture's pixels are kept in the project; an SVG comes in as crisp vector shapes. Its box grips size it (the corners keep its proportions), and *Properties* has its size, opacity and, for an SVG, one colour.

They are placed clear of the title block. Drag them where they go, or type their **X** and **Y** on the sheet, to the millimetre; `Delete` removes them. Dimensions, tags and notes about the building stay in the views, so they show on every sheet a view is placed on.

## Revisions

- **Revision cloud**: a scalloped outline round what changed, with its revision letter in a triangle (the letter after the project's last). Say what changed and when in *Properties*. Drag its corner and edge grips to size the box, or make it **Freeform**: drag its points, drag a **+** to add one, right-click a point to remove it. **Scallops** sets how long each arc is; it can have its own colour.
- **Revisions table**: a row for each revision cloud on the sheet. Drag it where it goes.

## Key plan

**Key plan** places the lowest floor plan again as a small view of its own at 1:500, over the title block, with its dimensions, tags, notes, grids, section marks and furniture hidden. Drag it where it goes; it is a view in the browser, to change like any other.

## Title blocks and masters

Fill in the title block in the sheet's *Properties*. Project-wide fields (project, client, address, status) come from *Manage › Project information*, and a sheet's own values win over them.

The frame and title block a sheet sits on is its **master**. Pick it in the sheet's *Title block*, or click **Edit the master** to open it in a Masters view, where it is drawn with lines, shapes, text, fields, logos and pictures: what you change shows on every sheet on it. See [Masters: title blocks](masters).

*File › Sheet templates…* is the list of masters: *Copy of the built-in block*, *Import DXF or SVG…* for your own drawing, or another project's masters and styles. Any `{name}` in a master's text becomes a field. `{sheet}`, `{number}`, `{project}`, `{scale}` and `{date}` are filled in by each sheet; other fields get a value per sheet in its *Properties*. Use *Use on this sheet*, *Use on every sheet* or *New sheet from it*.

## Printing and exporting

- `Ctrl+P`, *File › Print sheets…* or **Print…** in the sheet's header: the **Print sheets** window. Pick the **Printer** (any printer or plotter of Windows, or **PDF file**) and **Printer properties…** for its own settings (tray, quality, roll, cutter). **Sheets**: **All**, **Chosen** (ticked in the list, or selected in the project browser) or **This one**; they go out as one job, a page a sheet. **Paper**: **As the sheet** (each sheet on paper of its own size, A4 to A0; 3×A4 and other long sheets as a custom size on a plotter), **As set in the printer**, A4 to A0 (turned the sheet's way) or a **Roll** 297 to 1067 mm wide (cut as long as the sheet). **Scale**: **1:1** keeps the drawings' scales, what does not fit is cut off and the window says how much; **Fit to paper** makes the sheet smaller to fit what the printer can reach. **Colour**: **As on the sheets** (each drawing as its **Prints in** says), or every drawing in **Shades of grey** or **Black and white**; and **Copies**. The **Preview** shows each page on its paper, the blue dashed line where the printer cannot reach. Title pages are A4 sheets with four labels and print on A4 whole.
- The PDF button in the sheet's header: the sheet in front, as a PDF named by its number and name.
- `Ctrl+Shift+P`, or *File › Export › Sheets as PDF*: the **Export sheets** window. Choose **All**, **Chosen** (the sheets selected in the project browser, or ticked in the list) or **This one**, and **One PDF** or **A PDF each** (into a folder, each named by number and name). Sheets print on white at their own sizes.
- *File › This view or sheet as SVG* writes the open sheet. See [PDF, SVG and DXF](dxf-svg).
