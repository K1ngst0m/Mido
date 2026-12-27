"""Build a fixed-weight fallback from Mido's pinned Noto Sans SC source."""
import hashlib
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont


def build(source, chars, output, family, *, keep_license=True):
    if hashlib.sha256(source.read_bytes()).hexdigest() != "a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da":
        raise SystemExit("Expected NotoSansSC[wght].ttf from the pinned Google Fonts revision")
    font = TTFont(source, recalcTimestamp=False)
    missing = chars.difference(font.getBestCmap())
    if missing:
        raise SystemExit(f"Missing code points {sorted(missing)}")
    opts = subset.Options()
    opts.layout_features = []
    if keep_license:
        opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    subsetter = subset.Subsetter(options=opts)
    subsetter.populate(unicodes=sorted(chars))
    subsetter.subset(font)
    instantiateVariableFont(font, {"wght": 550}, inplace=True)
    names = {1: f"{family} Menu", 2: "Regular", 3: f"{family}Menu-Regular",
             4: f"{family} Menu Regular", 6: f"{family}Menu-Regular", 17: "Regular"}
    for record in font["name"].names:
        if record.nameID in names:
            record.string = names[record.nameID].encode(record.getEncoding())
    font.save(output)
