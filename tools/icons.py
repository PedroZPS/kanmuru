"""Genera assets/icons.ttf: los símbolos de los botones, iguales en todos los sistemas.

Sin esto, cada sistema los saca de una fuente distinta, con otro tamaño y grosor.

    pip install fonttools && python3 tools/icons.py
"""

from math import cos, pi, sin

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

EM, ASCENT, DESCENT = 1000, 800, -200
WIDTH = 840
# En el centro de la línea, para que queden centrados en el botón.
X, Y = WIDTH / 2, (ASCENT + DESCENT) / 2
STROKE = 95
# fontTools la marca como estrecha, y entonces iced no la encuentra por su nombre.
NORMAL_WIDTH = 5


def line(x1, y1, x2, y2):
    """Trazo entre dos puntos, medidos desde el centro."""
    length = ((x2 - x1) ** 2 + (y2 - y1) ** 2) ** 0.5
    dx, dy = (x2 - x1) / length * STROKE / 2, (y2 - y1) / length * STROKE / 2
    return [(x1 - dy, y1 + dx), (x2 - dy, y2 + dx), (x2 + dy, y2 - dx), (x1 + dy, y1 - dx)]


def square(half):
    return [(-half, -half), (-half, half), (half, half), (half, -half)]


def circle(radius, points=32):
    return [(radius * sin(2 * pi * i / points), radius * cos(2 * pi * i / points)) for i in range(points)]


def gear(teeth=8, outer=400, inner=295):
    step = 2 * pi / teeth
    corners = [(inner, -0.30), (outer, -0.19), (outer, 0.19), (inner, 0.30)]
    return [
        (radius * sin((tooth + offset) * step), radius * cos((tooth + offset) * step))
        for tooth in range(teeth)
        for radius, offset in corners
    ]


def hole(contour):
    return contour[::-1]


ICONS = {
    "×": [line(-250, -250, 250, 250), line(-250, 250, 250, -250)],
    "+": [line(-300, 0, 300, 0), line(0, -300, 0, 300)],
    "–": [line(-270, 0, 270, 0)],
    "□": [square(300), hole(square(300 - STROKE))],
    "⚙": [gear(), hole(circle(150))],
    "↑": [line(0, -300, 0, 270), line(-220, 60, 20, 300), line(220, 60, -20, 300)],
    "↓": [line(0, 300, 0, -270), line(-220, -60, 20, -300), line(220, -60, -20, -300)],
}


def glyph(contours):
    pen = TTGlyphPen(None)
    for contour in contours:
        points = [(round(X + x), round(Y + y)) for x, y in contour]
        pen.moveTo(points[0])
        for point in points[1:]:
            pen.lineTo(point)
        pen.closePath()
    return pen.glyph()


names = {symbol: f"uni{ord(symbol):04X}" for symbol in ICONS}
order = [".notdef", *names.values()]
font = FontBuilder(EM, isTTF=True)
font.setupGlyphOrder(order)
font.setupCharacterMap({ord(symbol): name for symbol, name in names.items()})
font.setupGlyf({".notdef": glyph([])} | {names[symbol]: glyph(contours) for symbol, contours in ICONS.items()})
font.setupHorizontalMetrics({name: (WIDTH, 0) for name in order})
font.setupHorizontalHeader(ascent=ASCENT, descent=DESCENT)
# Sin `psName`, la librería que carga las fuentes la descarta sin avisar.
font.setupNameTable({"familyName": "Terminal Icons", "styleName": "Regular", "psName": "TerminalIcons-Regular"})
font.setupOS2(sTypoAscender=ASCENT, sTypoDescender=DESCENT, usWinAscent=ASCENT, usWinDescent=-DESCENT, usWidthClass=NORMAL_WIDTH)
font.setupPost()
font.save("assets/icons.ttf")
