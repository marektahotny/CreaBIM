#!/usr/bin/env python3
"""Turn a snapshot of the Rigips SK Selektor data into CreaBIM's drywall
catalogue (crates/creabim-core/data/rigips-steny.json).

The snapshot is what the Selektor (app.bimproject.cloud/rigips/sk/selektor/)
loads without signing in, from api.bimcloud.cz/rest/nonrel/elements/?o=36,
.../materials/?o=36 and /rest/bim/public/parameters/, cut down in the
browser to the wall systems and the products they name
(rigips-selektor-steny-<date>.json(.gz), George's project files
creabim/rigips-selektor/).

Every value is the maker's. A system whose layer names a material with no
maker's sheet (its lambda and density) is left out and listed.

Usage: rigips_selektor.py <snapshot.json[.gz]> <out.json> <produkty-jednotky.json>
"""
import gzip, json, re, sys, collections

DATE = "2026-12-09"
SOURCE = ("Rigips SK Selektor (app.bimproject.cloud/rigips/sk/selektor/, "
          "dáta api.bimcloud.cz, stiahnuté " + DATE + ")")

# layer text -> material id of data/sk-drywall.json ("" = cavity, no material)
BOARDS = [
    ("x-ray", "rigips-xray"),
    ("rfi (dfh2)", "rigips-rfi"),
    ("rf (df)", "rigips-rf"),
    ("rbi (h2)", "rigips-rbi"),
    ("rb (a)", "rigips-rb"),
    ("impregnovaná doska (dfh2)", "rigips-mai"),
    ("mai", "rigips-mai"),
    ("ma (df)", "rigips-ma"),
    ("habito", "rigips-habito"),
    ("rigistabil", "rigips-rigistabil"),
    ("glasroc x", "rigips-glasroc-x"),
    ("ridurit", "rigips-ridurit"),
    ("d25", "rigips-d25"),
    ("w20", "rigips-w20"),
    ("rigidur", "rigips-rigidur"),
]
SHORT = {"rigips-xray": "X-Ray", "rigips-rfi": "RFI", "rigips-rf": "RF",
         "rigips-rbi": "RBI", "rigips-rb": "RB", "rigips-mai": "MAI",
         "rigips-ma": "MA", "rigips-habito": "Habito",
         "rigips-rigistabil": "RigiStabil", "rigips-glasroc-x": "Glasroc X",
         "rigips-ridurit": "Ridurit", "rigips-d25": "D25", "rigips-w20": "W20",
         "rigips-rigidur": "Rigidur"}
# least bulk density in the text -> Isover product Rigips names for it
WOOLS = {15: "isover-akuplat", 30: "isover-orsik", 38: "isover-woodsil",
         40: "isover-uni", 50: "isover-fassil", 60: "isover-topsil",
         100: "isover-n"}
NAMED_WOOL = [("akuplat", 15), ("orsik", 30), ("woodsil", 38), ("uni ", 40),
              ("aku ", 40), ("fassil", 50), ("topsil", 60), ("isover n", 100)]

KIND = {"walls_mounted": "partition", "front_walls": "prewall"}


def density_of(text):
    m = re.search(r"(\d+(?:[.,]\d+)?)\s*kg\s*/\s*m3", text or "")
    return round(float(m.group(1).replace(",", "."))) if m else None


def material_of(text, about, products=()):
    t = (text or "").lower()
    if not t or t == "none":
        return None
    for key, mat in BOARDS:
        if key in t:
            return ("board", mat)
    if "vzduchov" in t or "penové tesnenie" in t:
        return ("air", "")
    if "kovová konštrukcia" in t:
        return ("air", "")
    if "oceľový plech" in t:
        return ("steel", "plech-pozink")
    if "minerál" in t or "mineral" in t or t.startswith("isover"):
        d = density_of(t)
        if d is None:
            for k, v in NAMED_WOOL:
                if k in t + " ":
                    d = v
        # the products the layer names, the wool of the first known one
        for n in products:
            if d is not None:
                break
            n = (n or "").lower() + " "
            d = density_of(n)
            for k, v in NAMED_WOOL:
                if d is None and k in n:
                    d = v
        if d is None:
            d = density_of(about)
        if d in WOOLS:
            return ("wool", WOOLS[d])
        # wool the Selektor names no product of: no λ to give
        return ("wool", f"mw-{d}" if d else "mw")
    if "parozábrana" in t:
        return None
    return None


def fire_of(v):
    if not v:
        return ""
    m = re.fullmatch(r"(ei|rei|ew)(\d+)", str(v).lower())
    return f"{m.group(1).upper()} {m.group(2)}" if m else str(v)


def first_product(group, prods):
    """The group's item: its plainest name (a profile without a length,
    the smallest pack), the amount being the same for all. Returns the
    name and the product's guid."""
    named = [(prods.get(g, {}).get("n"), g) for _, g in group]
    named = [ng for ng in named if ng[0]]
    if not named:
        return None
    return min(named, key=lambda ng: (len(ng[0]), ng[0]))


def main(src, out, units_file):
    with open(units_file, encoding="utf-8") as f:
        units = json.load(f)["units"]
    op = gzip.open if src.endswith(".gz") else open
    with op(src, "rt", encoding="utf-8") as f:
        data = json.load(f)
    prods = data["prods"]
    systems, left, seen = [], collections.Counter(), set()
    for x in data["sys"]:
        kind = KIND.get(x["c"])
        if not kind or x["p"].get("construction_type") in ("divceiling", "standalonefloor"):
            continue
        p = x["p"]
        about = x.get("a") or ""
        # the name the Selektor lists it by; its code_id where it has none
        # (a variant copied from another keeps the other's code_id)
        code = x.get("n") or p.get("code_id")
        if not code:
            left["no code"] += 1
            continue
        if x.get("lab") and code.endswith(f"({x['lab']})"):
            code = code[: -len(x["lab"]) - 2].strip()
        layers, bad = [], None
        for l in sorted(x["l"], key=lambda l: l[0]):
            mm, fn = l[1], l[2]
            text = l[5][0][0] if l[5] else None
            if fn == 100 or not mm:
                continue  # a vapour barrier foil, a seal: no thickness
            names = [prods.get(q[1], {}).get("n") for q in (l[5][0][1] if l[5] else [])]
            m = material_of(text, about, names)
            if m is None:
                bad = text
                break
            layers.append([mm, m[1], m[0], text])
        if bad is not None or not layers:
            left[f"material without a sheet: {bad}"] += 1
            continue
        parts = []
        for g, items in sorted((x.get("x") or {}).items()):
            if not isinstance(items, list) or not items or not items[0][0]:
                continue
            got = first_product(items, prods)
            if got:
                # the unit the Rigips calculator measures the item in
                unit = units.get(got[1])
                if not unit:
                    raise SystemExit(f"no unit for {got[0]} ({got[1]})")
                # a cartridge in ml: the Selektor gives its amount now in
                # ml, now in cartridges, now as metres of joint (0,03 / 10 /
                # 61 of one adhesive, 1,3 of a sealant like the 1,3 m of
                # seal tape): its unit is not known ("?")
                if unit == "ml":
                    unit = "?"
                parts.append([g, items[0][0], got[0], unit])
        sheet = next((d.split(" ", 1)[1] for d in x.get("d", [])
                      if d.startswith("datasheet ")), "")
        s = {
            "id": " ".join(re.sub(r"[()+]", " ", f"{code} {x['g'][:7]}").split()),
            "code": code,
            "variant": x.get("lab") or "",
            "kind": p.get("construction_type") or kind,
            "about": about.strip(),
            "fire": fire_of(p.get("fire_resistance_rating")),
            "layers": [[l[0], l[1], l[2]] for l in layers],
            "layerText": [l[3] for l in layers],
            "parts": parts,
        }
        for k_in, k_out in [("thickness", "mm"), ("air_sound_insulation", "rw"),
                            ("sound_insulation_improvement", "rwPlus"),
                            ("max_height_area_a", "hA"),
                            ("max_height_area_bcd", "hBCD"),
                            ("max_height", "hMax"),
                            ("construction_weight_per_area", "kg"),
                            ("environment_humidity", "humidity"),
                            ("board_name", "board"), ("safety_class", "safety"),
                            ("mechanical_strength", "impact")]:
            v = p.get(k_in)
            if v is not None and v != "":
                s[k_out] = v
        # values of another variant: the board they are filed under is
        # none of the system's (3.40.10 XR carries 3.40.10's, RF)
        if s.get("board"):
            want = set()
            for b in s["board"].split("+"):
                m = material_of(b, "")
                if m and m[0] == "board":
                    want.add(m[1])
            have = {l[1] for l in s["layers"] if l[2] == "board"}
            # the layers are the description's: the values are wrong;
            # else the layers are, and the system is left out
            said = all(SHORT[m].lower() in about.lower() for m in have)
            if want and not (want & have) and not said:
                left["layers unlike its description and values"] += 1
                continue
            if want and not (want & have):
                s["warn"] = ("Parametre v Selektore patria inej skladbe (doska "
                             + s["board"].strip() + "): Rw, hmotnosť, výšky a "
                             "hrúbku over v technickom liste")
                for k in ("rw", "kg", "hA", "hBCD", "hMax", "mm", "board"):
                    s.pop(k, None)
        if sheet:
            s["sheet"] = sheet
        if x.get("u"):
            s["updated"] = x["u"]
        sig = json.dumps({k: v for k, v in s.items() if k != "id"},
                         sort_keys=True, ensure_ascii=False)
        if sig in seen:
            left["identical to another"] += 1
            continue
        seen.add(sig)
        systems.append(s)
    systems.sort(key=lambda s: (s["kind"] != "partition", s["code"], s["variant"],
                                sum(l[0] for l in s["layers"])))
    with open(out, "w", encoding="utf-8") as f:
        json.dump({"source": SOURCE, "date": DATE, "systems": systems}, f,
                  ensure_ascii=False, separators=(",", ":"))
        f.write("\n")
    print(len(systems), "systems;", collections.Counter(s["kind"] for s in systems))
    for k, v in left.most_common():
        print("left out", v, k)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3])
