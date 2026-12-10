"""Make the desktop app's fonts from the website's: the website's Sofia Sans and Sofia Sans Semi
Condensed come as variable WOFF2 files split by script (latin, latin-ext, cyrillic, cyrillic-ext,
greek), which the native text stack cannot load. The WOFF2 files are on the rust-rewrite branch:

    git archive rust-rewrite crates/ui/assets/fonts | tar -x -C target/fontsrc

This writes one static TTF per family and weight, every script merged, to
crates/desktop/assets/fonts (the app bundles Regular, Medium, SemiBold and Bold, and Semi Condensed
SemiBold and Bold). Ligatures and contextual
alternates are dropped, as the website switches them off: FM's "AM (R)" must never become "AM ®".
Tabular figures are made the default (the website sets font-variant-numeric: tabular-nums), so
columns of numbers line up. The standard Cyrillic forms are made the default (Sofia Sans' own
default is Bulgarian; see `standard_cyrillic`).

    python -m venv target/fontvenv
    target/fontvenv/Scripts/python -m pip install fonttools brotli
    target/fontvenv/Scripts/python crates/desktop/scripts/make-fonts.py
"""

import io
import os
import sys

from fontTools.merge import Merger
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
SRC = os.path.join(ROOT, "target", "fontsrc", "crates", "ui", "assets", "fonts")
OUT = os.path.join(ROOT, "crates", "desktop", "assets", "fonts")
SUBSETS = ["latin", "latin-ext", "cyrillic", "cyrillic-ext", "greek"]
FAMILIES = {
    "sofia-sans": ("Sofia Sans", "SofiaSans", [400, 500, 600, 700]),
    "sofia-sans-semi-condensed": ("Sofia Sans Semi Condensed", "SofiaSansSemiCondensed", [600, 700, 800]),
}
STYLE = {400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold", 800: "ExtraBold"}


def static_instance(path, weight):
    font = TTFont(path)
    inst = instantiateVariableFont(font, {"wght": weight}, updateFontNames=False)
    inst.flavor = None
    buf = io.BytesIO()
    inst.save(buf)
    buf.seek(0)
    return buf


def set_names(font, family, weight):
    style = STYLE[weight]
    name = font["name"]
    full = f"{family} {style}" if style != "Regular" else family
    ps = f"{family.replace(' ', '')}-{style}"
    for rec in list(name.names):
        if rec.nameID in (1, 2, 4, 6, 16, 17, 25):
            name.removeNames(nameID=rec.nameID)
    name.setName(family, 1, 3, 1, 0x409)
    name.setName("Regular", 2, 3, 1, 0x409)
    name.setName(full, 4, 3, 1, 0x409)
    name.setName(ps, 6, 3, 1, 0x409)
    name.setName(family, 16, 3, 1, 0x409)
    name.setName(style, 17, 3, 1, 0x409)
    font["OS/2"].usWeightClass = weight


def tabular_by_default(font):
    """Point the character map at the `tnum` glyphs."""
    table = font["GSUB"].table
    mapping = {}
    for record in table.FeatureList.FeatureRecord:
        if record.FeatureTag != "tnum":
            continue
        for index in record.Feature.LookupListIndex:
            lookup = table.LookupList.Lookup[index]
            for sub in lookup.SubTable:
                if lookup.LookupType == 7:
                    sub = sub.ExtSubTable
                if hasattr(sub, "mapping"):
                    mapping.update(sub.mapping)
    for cmap in font["cmap"].tables:
        for code, glyph in list(cmap.cmap.items()):
            if glyph in mapping:
                cmap.cmap[code] = mapping[glyph]


def standard_cyrillic(font):
    """Point the character map at the standard (Russian) Cyrillic forms.

    Sofia Sans is Bulgarian: its default Cyrillic letters are the Bulgarian forms (т like m, д like
    g, л like Λ), and the standard forms sit behind `locl` for language RUS. Browsers apply that for
    lang="ru"; the native text engine shapes without a language, so it would always get the
    Bulgarian forms. Bulgarian is not one of the app's languages, so the standard forms become the
    default for everyone (Russian, Ukrainian, ...)."""
    table = font["GSUB"].table
    mapping = {}
    for script in table.ScriptList.ScriptRecord:
        if script.ScriptTag != "cyrl":
            continue
        for rec in script.Script.LangSysRecord:
            if rec.LangSysTag.strip() != "RUS":
                continue
            for index in rec.LangSys.FeatureIndex:
                feature = table.FeatureList.FeatureRecord[index]
                if feature.FeatureTag != "locl":
                    continue
                for lookup_index in feature.Feature.LookupListIndex:
                    lookup = table.LookupList.Lookup[lookup_index]
                    for sub in lookup.SubTable:
                        if lookup.LookupType == 7:
                            sub = sub.ExtSubTable
                        for src, dst in getattr(sub, "mapping", {}).items():
                            if dst.endswith(".loclRUS"):
                                mapping[src] = dst
    if not mapping:
        raise SystemExit("no Russian locl forms found")
    for cmap in font["cmap"].tables:
        for code, glyph in list(cmap.cmap.items()):
            if glyph in mapping:
                cmap.cmap[code] = mapping[glyph]
    return len(mapping)


def drop_features(font, tags):
    """Remove GSUB features by tag (their lookups stay, unreferenced)."""
    table = font["GSUB"].table
    records = table.FeatureList.FeatureRecord
    keep = [i for i, r in enumerate(records) if r.FeatureTag not in tags]
    remap = {old: new for new, old in enumerate(keep)}
    table.FeatureList.FeatureRecord = [records[i] for i in keep]
    table.FeatureList.FeatureCount = len(keep)
    for script in table.ScriptList.ScriptRecord:
        systems = [script.Script.DefaultLangSys] + [r.LangSys for r in script.Script.LangSysRecord]
        for ls in systems:
            if ls is None:
                continue
            ls.FeatureIndex = [remap[i] for i in ls.FeatureIndex if i in remap]
            ls.FeatureCount = len(ls.FeatureIndex)
            if ls.ReqFeatureIndex != 0xFFFF:
                ls.ReqFeatureIndex = remap.get(ls.ReqFeatureIndex, 0xFFFF)


def main():
    os.makedirs(OUT, exist_ok=True)
    for stem, (family, file_stem, weights) in FAMILIES.items():
        for weight in weights:
            parts = [static_instance(os.path.join(SRC, f"{stem}-{s}.woff2"), weight) for s in SUBSETS]
            merged = Merger().merge(parts)
            set_names(merged, family, weight)
            tabular_by_default(merged)
            standard_cyrillic(merged)
            drop_features(merged, {"liga", "clig", "dlig", "calt"})
            target = os.path.join(OUT, f"{file_stem}-{STYLE[weight]}.ttf")
            merged.save(target)
            print(target, os.path.getsize(target))


if __name__ == "__main__":
    sys.exit(main())
