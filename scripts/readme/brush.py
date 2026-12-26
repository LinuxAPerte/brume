"""The stroke of mist: full inside, and falling apart into squares at its edge. Everything is counted in squares."""

import numpy as np


def noise(height, width, size, dice):
    """Smooth shapes between 0 and 1, `size` squares wide."""
    points = dice.random((int(height / size) + 3, int(width / size) + 3)).astype(np.float32)
    y, x = np.arange(height) / size, np.arange(width) / size
    row, column = y.astype(int), x.astype(int)
    down, right = (y - row)[:, None], (x - column)[None]
    down, right = down * down * (3 - 2 * down), right * right * (3 - 2 * right)
    top = points[row][:, column] * (1 - right) + points[row][:, column + 1] * right
    low = points[row + 1][:, column] * (1 - right) + points[row + 1][:, column + 1] * right
    return top * (1 - down) + low * down


def smooth(points, steps=40):
    """A curve through every point."""
    points = np.array(points, float)
    points = np.vstack([2 * points[0] - points[1], points, 2 * points[-1] - points[-2]])
    parts = []
    for index in range(1, len(points) - 2):
        t = np.linspace(0, 1, steps, endpoint=False)[:, None]
        a, b, c, d = points[index - 1 : index + 3]
        parts.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3))
    return np.vstack([*parts, points[-2:-1]])


def distances(height, width, points):
    """For each square: how far the curve is, and which part of it is the nearest, from 0 to 1."""
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    x, y = x + 0.5, y + 0.5
    far, part = np.full((height, width), 1e9, np.float32), np.zeros((height, width), np.float32)
    count = len(points) - 1
    for index in range(count):
        (left, top), (right, low) = points[index], points[index + 1]
        across, down = right - left, low - top
        length = across * across + down * down + 1e-9
        t = np.clip(((x - left) * across + (y - top) * down) / length, 0, 1)
        away = np.hypot(x - left - t * across, y - top - t * down)
        is_nearer = away < far
        far[is_nearer] = away[is_nearer]
        part[is_nearer] = ((index + t) / count)[is_nearer]
    return far, part


def stroke(height, width, points, radius, seed, rough=1.0, end=None):
    """Which squares the brush covers. After `end`, a part of the way, the stroke vanishes."""
    dice = np.random.default_rng(seed)
    far, part = distances(height, width, smooth(points))
    edge = (noise(height, width, radius * 0.55, dice) - 0.5) * radius * 0.50
    edge = edge + (noise(height, width, radius * 0.20, dice) - 0.5) * radius * 0.42
    squares = np.zeros((height, width), np.float32)
    for size, weight in ((1, 0.42), (2, 0.34), (4, 0.24)):
        grains = dice.random((height // size + 1, width // size + 1)).astype(np.float32)
        squares += weight * np.repeat(np.repeat(grains, size, 0), size, 1)[:height, :width]
    value = (radius - far + edge * rough) / (radius * 0.30 * rough + 1e-6) + (squares - 0.5) * 2.2 * rough
    if end:
        value = value - np.clip((part - end) / (1 - end), 0, 1) * squares * 6.0
    return value > 0
