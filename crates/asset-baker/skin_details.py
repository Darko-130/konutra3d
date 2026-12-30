"""Makes the masks for wrinkles, freckles, make-up and other details of the skin.

Usage: skin_details.py <base.obj> <default.mhskel> <texture folder>
           <skins01 folder> <skins02 folder>

Writes one grey PNG per detail, in the layout of the body texture. Wrinkles and
the edges of the eyes come from photos of the asset packs; everything else is
computed from the shape of the body. Needs `skin.png` of `look.py` in the folder
above. Needs numpy and Pillow.
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

SIZE = 2048
OLD = "skins/onlytheghosts_old_eurasian_female/old_eurasian_female_diffuse.png"
LINER = "skins/toigo_light_skin_male_with_eyeliner/young_lightskinned_male_diffuse_Eyeliner.png"
# In metres, with the middle of the body as the origin.
EYE = np.array([0.034, 0.733, 0.139])
MOUTH = np.array([0, 0.662, 0.156])
# On the texture: left, top, right, bottom.
EYES = [(1660, 930, 1780, 1040), (1660, 1080, 1780, 1190)]
# Skin that stays plain, as in `look.py`.
PLAIN = [
    (666, 618, 95, 95),
    (893, 618, 95, 95),
    (779, 1220, 190, 170),
    (285, 1030, 110, 140),
    (1275, 1030, 110, 140),
]


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def blur(values, radius):
    """Pillow only blurs bytes, hence a box filter that is applied three times."""
    for _ in range(3):
        for axis in (0, 1):
            pad = [(0, 0), (0, 0)]
            pad[axis] = (radius + 1, radius)
            total = np.cumsum(np.pad(values, pad, "edge"), axis=axis, dtype=np.float64)
            size = values.shape[axis]
            high = np.take(total, np.arange(2 * radius + 1, 2 * radius + 1 + size), axis)
            values = (high - np.take(total, np.arange(size), axis)) / (2 * radius + 1)
    return values.astype(np.float32)


def read(path):
    points, uvs, triangles, group = [], [], [], ""
    for line in path.read_text().splitlines():
        words = line.split()
        if line.startswith("v "):
            points.append([float(x) / 10 for x in words[1:4]])
        elif line.startswith("vt "):
            uvs.append((float(words[1]) * SIZE, (1 - float(words[2])) * SIZE))
        elif line.startswith("g "):
            group = words[1]
        elif line.startswith("f ") and group == "body":
            corners = [[int(i) - 1 for i in corner.split("/")[:2]] for corner in words[1:]]
            triangles += [[corners[0], corners[i], corners[i + 1]] for i in range(1, len(corners) - 1)]
    return np.array(points), np.array(uvs), np.array(triangles)


def spread(points, uvs, triangles):
    """Position and normal of the skin for each pixel; NaN where there is none."""
    normals = np.zeros_like(points)
    for a, b, c in triangles[:, :, 0]:
        normals[[a, b, c]] += np.cross(points[b] - points[a], points[c] - points[a])
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    place = np.full((SIZE, SIZE, 3), np.nan, np.float32)
    normal = np.zeros((SIZE, SIZE, 3), np.float32)
    # A second round without the edges lets the right triangle win.
    for margin in (0.4, 0.0):
        for corners in triangles:
            at = uvs[corners[:, 1]]
            left, top = np.maximum(np.floor(at.min(0) - 1).astype(int), 0)
            right, bottom = np.minimum(np.ceil(at.max(0) + 1).astype(int), SIZE)
            x, y = np.meshgrid(np.arange(left, right) + 0.5, np.arange(top, bottom) + 0.5)
            (ax, ay), (bx, by), (cx, cy) = at
            area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
            if abs(area) < 1e-9:
                continue
            u = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / area
            v = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / area
            inside = (u >= -margin) & (v >= -margin) & (u + v <= 1 + margin)
            shares = np.stack([1 - u - v, u, v], -1)[inside]
            place[top:bottom, left:right][inside] = shares @ points[corners[:, 0]]
            normal[top:bottom, left:right][inside] = shares @ normals[corners[:, 0]]
    return place, normal


def light(path):
    rgb = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32) / 255
    return rgb @ np.array([0.3, 0.59, 0.11], dtype=np.float32)


def plain():
    y, x = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    keep = np.ones((SIZE, SIZE), np.float32)
    for cx, cy, rx, ry in PLAIN:
        keep *= smooth(0.6, 1.0, np.hypot((x - cx) / rx, (y - cy) / ry))
    return keep


class Body:
    def __init__(self, points, uvs, triangles):
        self.place, self.normal = spread(points, uvs, triangles)
        self.place = np.nan_to_num(self.place, nan=9.0)
        # Both halves count as one where they are the same.
        self.half = self.place * [1, 1, 1]
        self.half[..., 0] = np.abs(self.half[..., 0])
        self.skin = self.place[..., 0] < 5
        # The insides of eyes and mouth have places of their own.
        y, x = np.mgrid[0:SIZE, 0:SIZE]
        self.skin &= ~((x < 318) & (y > 745) & (y < 940)) & ~((x > 1530) & (y > 1750))

    def blob(self, centre, radii, soft=0.0):
        """1 in the middle, 0 from the radii on; on both sides."""
        distance = np.linalg.norm((self.half - centre) / radii, axis=-1)
        return (1 - smooth(soft, 1.0, distance)) * self.skin

    def spots(self, random, count, density, radius, strength):
        """Round spots of the given sizes in metres, scattered over the skin."""
        # Bigger triangles on the texture must not get more spots.
        chance = density * self.skin
        step = [np.linalg.norm(np.diff(self.place, axis=a, append=9.0), axis=-1) for a in (0, 1)]
        chance = chance * np.minimum(step[0], 0.004) * np.minimum(step[1], 0.004)
        total = np.cumsum(chance.ravel(), dtype=np.float64)
        picked = np.searchsorted(total, random.random(count) * total[-1])
        mask = np.zeros((SIZE, SIZE), np.float32)
        for index in picked:
            y, x = divmod(int(index), SIZE)
            box = np.s_[max(y - 14, 0) : y + 15, max(x - 14, 0) : x + 15]
            size = random.uniform(*radius)
            # Never quite round.
            offset = (self.place[box] - self.place[y, x]) * random.uniform(0.75, 1.3, 3)
            distance = np.linalg.norm(offset, axis=-1)
            spot = random.uniform(*strength) * (1 - smooth(size * 0.5, size * 1.25, distance))
            mask[box] = np.maximum(mask[box], spot)
        return mask * self.skin


def save(name, mask, folder, levels=64):
    # Few levels make the files small and are not visible.
    mask = np.clip(mask, 0, 1)
    values = (np.round(mask * (levels - 1)) * 255 / (levels - 1)).round().astype(np.uint8)
    image = Image.fromarray(values)
    image.quantize(256).convert("L").save(folder / f"{name}.png", optimize=True)


def wrinkles(body, source):
    shade = np.log(np.maximum(light(source), 0.03))
    fine = shade - blur(shade, 14)
    fine = fine - np.median(fine[body.skin])
    x, y, z = np.moveaxis(body.half, -1, 0)
    # The photo shows short hair on the head, also on the temples; keep the face
    # and the neck, with wide transitions.
    hairline = np.interp(z, [0.07, 0.10, 0.13], [0.75, 0.775, 0.80])
    hairy = smooth(-0.035, 0.0, y - hairline)
    side = np.interp(y, [0.66, 0.70, 0.74, 0.78], [0.055, 0.08, 0.105, 0.115])
    hairy = np.maximum(hairy, (1 - smooth(0.0, 0.03, z - side)) * smooth(0.60, 0.66, y))
    keep = np.where(y > 0.58, 1 - np.clip(hairy, 0, 1), 0.55 + 0.45 * smooth(0.5, 0.58, y))
    keep *= 1 - body.blob(MOUTH, [0.03, 0.013, 0.05], 0.6) * 0.7
    # Eyes that are painted on.
    keep *= 1 - body.blob(EYE, [0.021, 0.0085, 0.03], 0.7)
    # The photo ends at the seams.
    keep *= smooth(0.8, 1.0, blur(body.skin.astype(np.float32), 5))
    # A highlight.
    keep *= 1 - body.blob([0, 0.695, 0.166], [0.02, 0.016, 0.02], 0.4)
    keep *= plain() * body.skin
    # 0.5 changes nothing, darker is darker. Bright spots would look like chalk.
    return 0.5 + np.clip(fine * 1.6, -0.5, 0.035) * keep


def liner(body, source):
    dark = 1 - smooth(0.2, 0.42, light(source))
    mask = np.zeros_like(dark)
    for left, top, right, bottom in EYES:
        mask[top:bottom, left:right] = dark[top:bottom, left:right]
    return mask


def shadow(body, eyes):
    """On the upper lid and fading towards the eyebrow."""
    mask = np.zeros((SIZE, SIZE), np.float32)
    for left, top, right, bottom in EYES:
        box = np.s_[top - 60 : bottom + 60, left - 60 : right + 20]
        place, painted = body.place[box], eyes[box] > 0.5
        rim = place[painted]
        middle = rim.mean(0)
        distance = np.full(painted.shape, 9.0, np.float32)
        for point in rim[::3]:
            distance = np.minimum(distance, np.linalg.norm(place - point, axis=-1))
        above = smooth(-0.004, 0.003, place[..., 1] - middle[1])
        lid = 1 - smooth(0.0015, 0.0135, distance)
        below = (1 - smooth(0.0, 0.004, distance)) * 0.35
        mask[box] = np.maximum(mask[box], np.maximum(lid * above, below))
    return mask * body.skin


def nails(body, points, rig):
    joints = {name: points[ids].mean(0) for name, ids in rig["joints"].items()}
    mask = np.zeros((SIZE, SIZE), np.float32)
    for side in "LR":
        for limb, count in [("finger", 5), ("toe", 5)]:
            for number in range(1, count + 1):
                names = [f"{limb}{number}-{i}.{side}" for i in (1, 2, 3)]
                names = [name for name in names if name in rig["bones"]]
                start = joints[rig["bones"][names[-1]]["head"]]
                tip = joints[rig["bones"][names[-1]]["tail"]]
                first = joints[rig["bones"][names[0]]["head"]]
                along = tip - start
                length = np.linalg.norm(along)
                along /= length
                # Relaxed fingers are bent a little, away from the nails.
                up = np.array([0, 1, 0]) if limb == "toe" else start - (first + tip) / 2
                up = up - along * (up @ along)
                up /= np.linalg.norm(up)
                across = np.cross(along, up)
                offset = body.place - tip
                near = np.linalg.norm(offset, axis=-1) < length * 1.6
                a, s = offset @ along, offset @ across
                facing = body.normal @ up / np.maximum(np.linalg.norm(body.normal, axis=-1), 1e-6)
                width = {"finger": 0.0052, "toe": 0.0048}[limb] * (1.25 if number == 1 else 1.0)
                if limb == "toe" and number == 1:
                    width = 0.0085
                reach = width * (1.55 if limb == "finger" else 1.05)
                shape = np.hypot(s / width, (a + reach * 0.85) / reach)
                nail = (1 - smooth(0.94, 1.04, shape)) * smooth(0.35, 0.6, facing) * near
                mask = np.maximum(mask, nail)
                print(names[-1], "pixels", int((nail > 0.5).sum()), "length", round(length, 4))
    return mask * body.skin


def stubble(body, random):
    x, y, z = np.moveaxis(body.half, -1, 0)
    # The edge runs from the ear past the corner of the mouth to the nose.
    edge = np.interp(x, [0, 0.012, 0.026, 0.045, 0.06, 0.075], [0.682, 0.681, 0.672, 0.678, 0.70, 0.735])
    area = 1 - smooth(-0.005, 0.004, y - edge)
    # In front of the ear, below it along the jaw, and fading down the neck.
    back = np.interp(y, [0.60, 0.63, 0.655, 0.675, 0.74], [0.075, 0.045, 0.030, 0.050, 0.056])
    area *= smooth(-0.004, 0.016, z - back)
    area *= smooth(0.585, 0.635, y)
    area *= 1 - body.blob(MOUTH, [0.031, 0.0125, 0.05], 0.75)
    area *= 1 - 0.5 * body.blob([0.022, 0.648, 0.14], [0.012, 0.012, 0.04])
    area *= body.skin
    # Hairs in metres, because the texture is not equally fine everywhere.
    near = (y > 0.57) & (y < 0.75) & (z > 0.01)
    kept = Body.__new__(Body)
    kept.place, kept.skin = body.place, body.skin & near
    hairs = kept.spots(random, 34000, 1.0, (0.0003, 0.0005), (0.55, 1))
    return area * (0.22 + 0.78 * hairs)


def patches(body, random, size):
    """Soft, irregular patches between 0 and 1, about this large in metres."""
    waves = np.zeros((SIZE, SIZE), np.float32)
    for _ in range(24):
        way = random.normal(size=3)
        way *= random.uniform(0.6, 2.2) * np.pi / size / np.linalg.norm(way)
        waves += np.sin(body.place @ way + random.uniform(0, 2 * np.pi)).astype(np.float32)
    return smooth(-6, 6, waves)


def main():
    base, rig, folder, skins, more = map(Path, sys.argv[1:])
    folder.mkdir(parents=True, exist_ok=True)
    random = np.random.default_rng(13)
    points, uvs, triangles = read(base)
    body = Body(points, uvs, triangles)
    x, y, z = np.moveaxis(body.half, -1, 0)
    eyes = liner(body, more / LINER)
    lids = np.maximum(body.blob(EYE, [0.02, 0.011, 0.04], 0.8), eyes)

    save("Wrinkles", wrinkles(body, skins / OLD), folder)
    # Most of them where the sun shines: nose, cheeks, shoulders and arms.
    density = 0.05 + 0.2 * smooth(0.3, 0.5, y)
    density += 5 * body.blob([0.022, 0.702, 0.145], [0.05, 0.036, 0.05]) + 0.3 * smooth(0.06, 0.1, z) * (y > 0.62)
    density *= (1 - body.blob(MOUTH, [0.03, 0.013, 0.05], 0.6)) * (1 - lids)
    save("Freckles", body.spots(random, 5200, density, (0.0005, 0.0014), (0.3, 1)), folder)
    density = (0.6 + (y > 0.62) * 1.5) * (1 - lids) * plain()
    density *= 1 - body.blob(MOUTH, [0.03, 0.013, 0.05], 0.6)
    save("Moles", body.spots(random, 85, density, (0.0010, 0.0024), (0.7, 1)), folder)
    # Cheeks and nose in one, uneven like real skin, and a little on the chin.
    cheek = body.blob([0.040, 0.697, 0.135], [0.034, 0.027, 0.04])
    bridge = body.blob([0.014, 0.702, 0.155], [0.028, 0.016, 0.028])
    nose = body.blob([0, 0.698, 0.162], [0.02, 0.018, 0.024])
    red = 1 - (1 - 0.75 * cheek) * (1 - 0.5 * bridge) * (1 - 0.6 * nose)
    red = np.maximum(red, body.blob([0, 0.625, 0.147], [0.024, 0.016, 0.024]) * 0.4)
    red *= 0.65 + 0.35 * patches(body, random, 0.012)
    save("Redness", red, folder, 32)
    rings = body.blob([0.031, 0.7215, 0.14], [0.021, 0.0125, 0.03])
    save("DarkCircles", np.maximum(rings, body.blob([0.0165, 0.731, 0.137], [0.008, 0.012, 0.02]) * 0.7), folder)
    save("Stubble", stubble(body, random), folder, 32)
    save("Eyeliner", eyes, folder)
    save("Eyeshadow", shadow(body, eyes), folder)
    # From the cheek up towards the ear.
    steps = [body.blob([0.043 + 0.018 * i, 0.699 + 0.015 * i, 0.132 - 0.024 * i], [0.027, 0.02, 0.035]) * (1 - 0.35 * i) for i in np.linspace(0, 1, 5)]
    save("Rouge", np.maximum.reduce(steps), folder)
    lips = Image.open(folder.parent / "skin.png").getchannel("G")
    save("Lipstick", np.asarray(lips, dtype=np.float32) / 255, folder)
    save("NailPolish", nails(body, points, json.loads(rig.read_text())), folder)


main()
