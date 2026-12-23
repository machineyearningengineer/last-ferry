# Sets our lettering's space, then cuts the site's smaller copy from the app's. Run it after changing either.
#   uv run --with fonttools --with brotli python brand/words.py [more letters for the site]
import sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parent.parent
app, site = root / "app/assets/words.ttf", root / "site/words.woff2"
SPACE = 0.24  # Commissioner's own is 0.19, and in bold “Sites go” reads as one word

font = TTFont(app)
for letter in (0x20, 0xA0):
    name = font.getBestCmap()[letter]
    font["hmtx"][name] = (round(SPACE * font["head"].unitsPerEm), font["hmtx"][name][1])
font.save(app)

wanted = set(TTFont(site).getBestCmap()) | {ord(c) for c in "".join(sys.argv[1:])}
options = subset.Options(layout_features=["*"], flavor="woff2")
cut = subset.Subsetter(options)
cut.populate(unicodes=wanted)
cut.subset(font)
font.flavor = "woff2"
font.save(site)
print(f"{len(wanted)} letters, {site.stat().st_size // 1024} KB for the site")
