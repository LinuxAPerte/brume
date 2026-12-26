"""Makes installer/fonts/brume-mono.ttf: Atkinson Hyperlegible Mono at the weight 400 only, with a name of its own.

Needs fontTools (`pip install fonttools`). Run from the root of the repository. The same file comes out each time.
"""

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FAMILY = "Brume Mono"

font = TTFont("installer/fonts/atkinson-hyperlegible-mono.ttf", recalcTimestamp=False)
font = instancer.instantiateVariableFont(font, {"wght": 400})
names = font["name"]
# The authors, the maker and the licence stay.
texts = {number: names.getDebugName(number) for number in (0, 8, 9, 11, 12, 13, 14)}
texts |= {1: FAMILY, 2: "Regular", 3: f"2.001;{FAMILY}", 4: FAMILY, 5: "Version 2.001", 6: FAMILY.replace(" ", "")}
names.names = []
for number, text in texts.items():
    if text:
        names.setName(text, number, 3, 1, 0x409)
del font["STAT"]
font["OS/2"].usWeightClass = 400
# Regular, with the measures of the lines kept as they were.
font["OS/2"].fsSelection = 0x40 | (font["OS/2"].fsSelection & 0x80)
font["head"].macStyle = 0
font["head"].modified = font["head"].created
font.save("installer/fonts/brume-mono.ttf")
