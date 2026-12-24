# Sets our lettering's space, then cuts the app's three weights and the site's smaller copy from it. Run it after changing either.
#   uv run --with fonttools --with brotli python brand/words.py [more letters for the site]
import sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

root = Path(__file__).resolve().parent.parent
whole, app, site = root / "brand/words.ttf", root / "app/assets", root / "site/words.woff2"
SPACE = 0.24  # Commissioner's own is 0.19, and in bold “Sites go” reads as one word

font = TTFont(whole)
for letter in (0x20, 0xA0):
    name = font.getBestCmap()[letter]
    font["hmtx"][name] = (round(SPACE * font["head"].unitsPerEm), font["hmtx"][name][1])
font.save(whole)

# A file for each weight. A Mac shows a font that can be any weight at its lightest, whatever it's asked for.
for weight in (400, 600, 700):
    one = instantiateVariableFont(TTFont(whole), {"wght": weight})
    for name_id, says in ((1, f"Ferry Words {weight}"), (2, "Regular"), (3, f"FerryWords-{weight}"), (4, f"Ferry Words {weight}"), (6, f"FerryWords-{weight}")):
        one["name"].setName(says, name_id, 3, 1, 0x409)
    for old in (16, 17, 25):
        one["name"].removeNames(nameID=old)
    one["OS/2"].usWeightClass = weight
    one.save(app / f"words-{weight}.ttf")

wanted = set(TTFont(site).getBestCmap()) | {ord(c) for c in "".join(sys.argv[1:])}
options = subset.Options(layout_features=["*"], flavor="woff2")
cut = subset.Subsetter(options)
cut.populate(unicodes=wanted)
cut.subset(font)
font.flavor = "woff2"
font.save(site)
print(f"{len(wanted)} letters, {site.stat().st_size // 1024} KB for the site")
