# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.1"]
# ///
"""Build Geist-Figures.ttf, the fixed-width digits of Geist.

egui cannot select the OpenType `tnum` feature. Map the digits straight to the
glyphs that feature would substitute, and keep nothing else in the subset.
"""
from pathlib import Path
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont

fonts = Path(__file__).resolve().parents[1] / "assets/fonts"
font = TTFont(fonts / "Geist-Medium.ttf", recalcTimestamp=False)
gsub = font["GSUB"].table
figures = {}
for record in gsub.FeatureList.FeatureRecord:
    if record.FeatureTag == "tnum":
        for index in record.Feature.LookupListIndex:
            for table in gsub.LookupList.Lookup[index].SubTable:
                figures |= getattr(table, "ExtSubTable", table).mapping
digits = [ord(c) for c in "0123456789"]
for table in font["cmap"].tables:
    for code in digits:
        if code in table.cmap:
            table.cmap[code] = figures.get(table.cmap[code], table.cmap[code])
options = Options()
options.layout_features = []
options.name_IDs = ["*"]
subset = Subsetter(options)
subset.populate(unicodes=digits)
subset.subset(font)
widths = {font["hmtx"][name][0] for name in font.getBestCmap().values()}
assert len(widths) == 1, widths
for record in font["name"].names:
    if record.nameID in (1, 3, 4, 6, 16):
        text = record.toUnicode().replace("Geist", "GeistFigures", 1)
        font["name"].setName(text, record.nameID, record.platformID, record.platEncID, record.langID)
font.save(fonts / "Geist-Figures.ttf")
