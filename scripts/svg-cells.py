import re, sys

path, advance = sys.argv[1], float(sys.argv[2])
svg = open(path).read()
size = float(re.search(r'font-size="([0-9.]+)px"', svg).group(1))
origin = float(re.search(r'<text x="([0-9.]+)px"', svg).group(1))
cell, glyph = size / 1.68, size * advance

def moved(m):
    column = round((float(m.group(2)) - origin) / cell)
    cells = round(float(m.group(4)) / cell - 0.5)
    return f'<rect fill="{m.group(1)}" x="{origin + column * glyph:.2f}px" {m.group(3)} width="{cells * glyph:.2f}px"/>'

svg = re.sub(r'<rect fill="([^"]*)" x="([0-9.]+)px" (y="[^"]*" height="[^"]*") width="([0-9.]+)px"/>', moved, svg)
def braille(m):
    run = m.group(0)
    return f'<tspan textLength="{len(run) * glyph:.2f}px" lengthAdjust="spacingAndGlyphs">{run}</tspan>'

svg = re.sub('[\u2800-\u28ff]+', braille, svg)
open(path, "w").write(svg)
