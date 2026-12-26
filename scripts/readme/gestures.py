"""The strokes of the images. One idea, one gesture: docs/identite/CHARTE.md."""

import numpy as np
from PIL import Image, ImageDraw

from brush import stroke

# The B of the logo, in one stroke, on 32 by 32.
LOGO = [
    (9.8, 6.4), (8.9, 14), (7.9, 22), (7.0, 28.0), (7.8, 20), (8.9, 11), (10.8, 5.2), (17, 4.0), (23.6, 6.5), (21.8, 11.8),
    (12.4, 15.3), (20.4, 14.9), (27.0, 18.4), (25.0, 24.5), (17, 28.0), (6.5, 29.1), (0.4, 28.9),
]  # fmt: skip

# The way of the brush over a small window of 211 by 154, with a margin where it may run out; its radius, its seed, its end.
OVER = 232, 176
GESTURES = {
    "bar": ([(22, 150), (66, 118), (112, 86), (160, 54), (206, 22), (212, 34), (168, 68), (122, 102), (78, 134), (36, 164)], 7.6, 3, 0.90),
    "scribble": (
        [(96, 56), (150, 50), (204, 48), (210, 60), (150, 70), (98, 80), (100, 91), (156, 86), (208, 82), (212, 94), (160, 104),
         (100, 112), (104, 122), (165, 116), (214, 111)],
        8.4, 5, 0.88,
    ),
    "ring": (
        [(70, 24), (36, 50), (28, 96), (60, 140), (120, 152), (184, 134), (206, 92), (186, 46), (134, 22), (74, 30), (34, 66),
         (40, 120), (84, 156), (134, 166)],
        8.2, 7, 0.90,
    ),
    "erase": (
        [(16, 40), (80, 26), (160, 18), (214, 20), (216, 36), (140, 48), (50, 60), (22, 74), (40, 84), (130, 76), (214, 66),
         (220, 82), (150, 98), (60, 110), (24, 122), (44, 132), (140, 124), (222, 114)],
        10.6, 9, 0.93,
    ),
}  # fmt: skip
# The window of the images is drawn with fewer squares, which stay visible on a phone.
SMALLER = 0.625


def save(mask, path):
    cells = np.zeros((*mask.shape, 4), np.uint8)
    cells[mask] = 255
    Image.fromarray(cells).save(path)


def star(size):
    """A full star with five branches, a little tilted: no line crosses it. The brush goes around it, then fills it."""
    corners = []
    for index in range(10):
        angle = np.pi * index / 5 - np.pi / 2 + 0.12
        length = size * (0.42 if index % 2 == 0 else 0.215)
        corners.append((size * 0.5 + length * np.cos(angle), size * 0.53 + length * np.sin(angle)))
    # Three points for each side: the brush goes straight from one corner to the next.
    sides = zip(corners, corners[1:] + corners[:1])
    points = [(a + (c - a) * part, b + (d - b) * part) for (a, b), (c, d) in sides for part in (0, 0.3, 0.7)]
    inside = Image.new("1", (size, size))
    ImageDraw.Draw(inside).polygon(points, fill=1)
    return stroke(size, size, [*points, points[0]], size * 0.045, 8, 0.9) | np.array(inside)


def draw(folder):
    for name, (points, radius, seed, end) in GESTURES.items():
        width, height = (round(side * SMALLER) for side in OVER)
        points = [(x * SMALLER, y * SMALLER) for x, y in points]
        save(stroke(height, width, points, radius * SMALLER, seed, 1.0, end), folder / f"{name}.png")
    size = 250
    scale = size / 32 * 0.98
    points = [(x * scale + 2, (y - 0.6) * scale) for x, y in LOGO]
    save(stroke(size, size, points, 3.05 * scale, 22, 0.8, 0.85), folder / "logo.png")
    save(star(size), folder / "star.png")
    # The line between two parts of the page.
    points = [(4, 4.6), (60, 3.8), (130, 5), (210, 4), (290, 5), (350, 4.2), (396, 4.6)]
    save(stroke(10, 400, points, 1.9, 13, 1.0, 0.72), folder / "strip.png")
