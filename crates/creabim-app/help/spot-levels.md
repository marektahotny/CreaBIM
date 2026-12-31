# Spot levels

A **spot level** writes the height of a point: the top of a floor, a terrace or a step. In a plan, it is also the **level marker** that says what level the plan is at.

## Placing a spot level

1. Pick the **Spot level** tool (in the Annotation group).
2. Click the point:
   - In a section or elevation, click a floor, slab or roof edge. A small triangle stands on the point.
   - In a plan, click a slab: the spot level reads the slab's top. Click anywhere else and it reads the plan's own level, as a level marker, drawn with a target symbol.
3. Click where its text goes.

The spot level follows what it was put on. Move the slab, or change its level, and the height changes.

## What it reads

Select it and type a pattern in **Reads** in *Properties*. These words in braces are filled in:

- `{elevation}`: the height in the project's units, with its sign: +450.
- `{m}`: in metres to two places: +0.45. `{m3}` gives three places.
- `{mm}`: in millimetres: +450.
- `{level}`: the name of the level at or below the point.

`{m} FFL` reads "+0.45 FFL", and `FFL {m} ({level})` reads "FFL +0.45 (Ground floor)". A new spot level reads like the last one made, so set the pattern once.

## Moving and styling

With the Select tool, drag its text to move it. A spot level takes a [style](styles) like a dimension. Spot levels are dimensions for [visibility](visibility): a view that hides dimensions hides them too.

## Top and bottom edge levels

**Top/bottom edge level** (Annotate tab) writes the heights of an element's top edge and bottom edge in a small box on a leader, as foundation plans do: `H.H.= -0,650` over `S.H.= -1,450`.

1. In a plan, click a footing, wall, slab, beam, column or pipe. A dot sits on it.
2. Click where the box goes. The leader meets the box halfway up.

The heights are read from the element where the dot sits and follow every change: lower the footing and the box reads the new heights. In the top bar, or later in *Properties*, pick **Both edges**, **Top edge** or **Bottom edge**, and whether the heights are from the project's ±0,000 or above sea level (Bpv, from the ±0,000 in Bpv in Project information). Drag the box to move it; the dot stays on the element. **Leader line** off leaves out the leader and its dot: only the box. **Text background** covers what is drawn under the box.
