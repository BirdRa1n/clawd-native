#!/usr/bin/env python3
"""Draws what the pet can wear, from the maps below, into `assets/accessories`.

One letter is one square of the pet, `.` is nothing. The drawings are this project's own; only
the ids and the places come from the original. Run it from anywhere after changing a map.
"""

from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "assets" / "accessories"

HATS = {
    "cowboy-hat": (
        {"b": "#a5692f", "h": "#c98a48", "d": "#7a4a1e", "r": "#5a2f16", "o": "#8f5826"},
        """
        .....bb.bb.....
        ....bhhbbbd....
        ....bhbbbbd....
        o...rrrrrrr...o
        bo.bbbbbbbbb.ob
        .bbhhhbbbbbbbb.
        ...ddddddddd...
        """,
    ),
    "western-cowboy-hat": (
        {"k": "#2b2830", "g": "#4d4856", "d": "#19171d", "s": "#b9bcc6", "y": "#f0c040"},
        """
        ....kkk.kkk....
        ....kgkkkkd....
        ....kgkkkkd....
        ....sssysss....
        gkkkkkkkkkkkkkg
        .ddddddddddddd.
        """,
    ),
    "party-hat": (
        {"p": "#e4508f", "l": "#f58bb8", "c": "#4cc3e0", "y": "#ffd34d", "w": "#fff3c4"},
        """
        ....y....
        ...ywy...
        ....y....
        ....p....
        ...lpp...
        ...lcp...
        ..lpppp..
        ..ypppc..
        .lpppypp.
        .lpcpppp.
        wywywywyw
        """,
    ),
    "wizard-hat": (
        {"b": "#4b3fa0", "l": "#6c5fc9", "d": "#332a78", "y": "#ffd95a", "g": "#d9a520"},
        """
        .........lb....
        .......lbbd....
        ......lbbd.....
        ......lbb......
        .....lbybd.....
        .....lbbbd.....
        ....lbbbbbd....
        ....lybbbbd....
        ....lbbbybd....
        ...ggggyygggg..
        lbbbbbbbbbbbbbb
        .ddddddddddddd.
        """,
    ),
    "top-hat": (
        {"k": "#2a2a33", "g": "#4a4a58", "d": "#17171d", "r": "#b3263c"},
        """
        ..gkkkkkkkd..
        ..gkkkkkkkd..
        ..gkkkkkkkd..
        ..gkkkkkkkd..
        ..gkkkkkkkd..
        ..rrrrrrrrr..
        ..rrrrrrrrr..
        gkkkkkkkkkkkd
        """,
    ),
    "santa-hat": (
        {"r": "#d02a33", "l": "#ea5058", "d": "#9c1b25", "w": "#ffffff", "s": "#d9e0ea"},
        """
        .....lrrrr.....
        ....lrrrrrrr...
        ...lrrrrrrrrd..
        ...lrrrrrrddrd.
        ..lrrrrrrrd.www
        ..lrrrrrrrd.wws
        .wwwwwwwwwwwww.
        .wswwswwswwsws.
        """,
    ),
    "pumpkin-hat": (
        {"o": "#ec7a1c", "l": "#ff9f43", "d": "#c25a0c", "g": "#4f8a34", "v": "#356324"},
        """
        ......gg.....
        ....g.v......
        ....ggvgg....
        ..lodoooodoo.
        .loodoooodood
        .loodoooodood
        .loodoooodood
        .loodoooodood
        ..lodoooodoo.
        """,
    ),
    "halo": (
        {"y": "#ffe27a", "w": "#fff8d6", "g": "#eab830"},
        """
        ..ywwwwwwwy..
        yy.........yy
        gy.........yg
        ..ggyyyyygg..
        """,
    ),
}

# Its frame is five squares wide: it starts on the face and ends past it.
CIGARETTE = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 5 9" shape-rendering="crispEdges">
  <!-- Drawn for this project by tools/draw-accessories.py. AGPL-3.0-only. -->
  <style>
    #ember { animation: glow 2000ms step-end infinite; }
    .puff { opacity: 0; animation: rise 3000ms step-end infinite; }
    .second { animation-delay: 1000ms; } .third { animation-delay: 2000ms; }
    @keyframes glow { 0%, 100% { opacity: 1; } 50% { opacity: 0.35; } }
    @keyframes rise {
      0% { transform: translate(0px, 0px); opacity: 0.75; }
      20% { transform: translate(0.5px, -1.25px); opacity: 0.65; }
      40% { transform: translate(0px, -2.5px); opacity: 0.5; }
      60% { transform: translate(-0.5px, -3.75px); opacity: 0.35; }
      80% { transform: translate(0px, -5px); opacity: 0.18; }
      100% { transform: translate(0.5px, -6px); opacity: 0; }
    }
  </style>
  <path fill="#d99a4e" d="M0.5 7h1v1h-1z"/>
  <path fill="#f4f1e8" d="M1.5 7h2v1h-2z"/>
  <path fill="#a33a12" d="M3.5 7h1v1h-1z"/>
  <path id="ember" fill="#ff7a26" d="M3.5 7h1v1h-1z"/>
  <path class="puff" fill="#a9a9b2" d="M3.5 5.5h1v1h-1z"/>
  <path class="puff second" fill="#b8b8c0" d="M3.5 5.5h1v1h-1z"/>
  <path class="puff third" fill="#c6c6cd" d="M3.5 5.5h1v1h-1z"/>
</svg>
"""


def hat(colours, drawing):
    rows = drawing.split()
    width = len(rows[0])
    assert all(len(row) == width for row in rows), rows
    paths = {}
    for y, row in enumerate(rows):
        x = 0
        while x < width:
            end = x + 1
            while end < width and row[end] == row[x]:
                end += 1
            if row[x] != ".":
                run = f"M{x} {y}h{end - x}v1h-{end - x}z"
                paths.setdefault(row[x], []).append(run)
            x = end
    lines = [f'  <path fill="{colours[c]}" d="{"".join(d)}"/>' for c, d in paths.items()]
    return "\n".join(
        [
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {len(rows)}"'
            ' shape-rendering="crispEdges">',
            "  <!-- Drawn for this project by tools/draw-accessories.py. AGPL-3.0-only. -->",
            *lines,
            "</svg>",
            "",
        ]
    )


OUT.mkdir(parents=True, exist_ok=True)
for name, (colours, drawing) in HATS.items():
    (OUT / f"{name}.svg").write_text(hat(colours, drawing))
(OUT / "cigarette.svg").write_text(CIGARETTE)
