# Draws the logo files. uv run --with fonttools --with brotli python make.py <font.woff2>
import sys, os
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
here=os.path.dirname(os.path.abspath(__file__)); INK,PALE,AMBER="#0e1b1e","#eef2f2","#ffc845"
A="M10 6H36L31.500 34H10Z"; B="M42 6H54V34H37.500Z"; HULL="M3 40H61L51 58H13Z"
def mark(c,lit): return f'<path fill="{c}" d="{A}{HULL}"/><path {lit} d="{B}"/>'
def svg(box,body,title="Last Ferry"): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img"><title>{title}</title>{body}</svg>\n'
def put(n,s): open(f"{here}/{n}","w").write(s)
amber=f'fill="{AMBER}"'
put("mark.svg",svg("0 0 64 64",mark(INK,f'fill="{AMBER}" stroke="{INK}" stroke-width="0"')).replace(f' stroke="{INK}" stroke-width="0"',""))
put("mark-dark.svg",svg("0 0 64 64",mark(PALE,amber)))
put("mark-mono.svg",svg("0 0 64 64",f'<path fill="currentColor" d="{A}{HULL}"/><path fill="none" stroke="currentColor" stroke-width="4" d="M43.700 8H52V32H39.900Z"/>'))
put("favicon.svg",svg("0 0 16 16",f'<rect width="16" height="16" rx="3.500" fill="{INK}"/><path fill="{PALE}" d="M3 3H8.600L7.900 8H3ZM1 9H15L13 13H3Z"/><path fill="{AMBER}" d="M10.200 3H13V8H9.500Z"/>'))
f=TTFont(sys.argv[1]); f=instantiateVariableFont(f,{"wght":700}) if "fvar" in f else f
g=f.getGlyphSet(); cm=f.getBestCmap(); up=f["head"].unitsPerEm; size=46; k=size/up; x=78; pen=SVGPathPen(g,ntos=lambda v:f"{v:.2f}".rstrip("0").rstrip("."))
for ch in "Last Ferry":
    n=cm[ord(ch)]; g[n].draw(TransformPen(pen,(k,0,0,-k,x,48))); x+=g[n].width*k-0.700
w=round(x+2)
for n,c in (("lockup.svg",INK),("lockup-dark.svg",PALE)): put(n,svg(f"0 0 {w} 64",mark(c,amber)+f'<path fill="{c}" d="{pen.getCommands()}"/>'))
