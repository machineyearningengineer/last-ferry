"""Turns the icons in brand/icons, drawn with a pen, into the solid shapes a phone can tint. Run: uv run --with picosvg python brand/icons.py"""
from pathlib import Path
from picosvg.svg import SVG

here = Path(__file__).parent
for file in sorted((here / "icons").glob("*.svg")):
    shapes = SVG.parse(str(file)).topicosvg(ndigits=2).shapes()
    paths = "".join(f'<path d="{s.as_path().d}"/>' for s in shapes)
    out = here.parent / "app/assets/icons" / file.name
    out.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#000">{paths}</svg>\n')
    print(out.name)
