"""Prepares MakeHuman's clothes and hair for `asset-baker`.

Usage: garments.py <MakeHuman data folder> <base.obj> <work folder> <texture folder>

Splits the suits into single garments and derives neutral grey textures that can
be tinted. Writes `garments.json` to the work folder and one PNG per garment to
the texture folder. Needs numpy and Pillow.
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

# Name, folder, pieces of the suit (sorted by size), where the shading comes
# from, and texture size. "shade" uses the folds only and leaves out prints,
# "strands" is hair that needs no light or dark spots.
GARMENTS = [
    ("ShortHair", "hair/short02", None, "hair", 512),
    ("Tousled", "hair/short01", None, "hair", 512),
    ("Pixie", "hair/short03", None, "hair", 512),
    ("SidePart", "hair/short04", None, "hair", 512),
    ("Afro", "hair/afro01", None, "hair", 512),
    ("Bob", "hair/bob02", None, "hair", 512),
    ("LongBob", "hair/bob01", None, "hair", 512),
    ("Ponytail", "hair/ponytail01", None, "hair", 512),
    ("Braid", "hair/braid01", None, "hair", 512),
    ("LongHair", "hair/long01", None, "hair", 512),
    ("TShirt", "clothes/male_casualsuit04", [1], "shade", 512),
    ("FittedTShirt", "clothes/female_casualsuit01", [0], "shade", 512),
    ("CropTop", "clothes/female_sportsuit01", [0], "shade", 512),
    ("LongSleeve", "clothes/male_casualsuit02", [0], "shade", 512),
    ("Shirt", "clothes/male_casualsuit03", [0], "photo", 512),
    ("Blouse", "clothes/female_elegantsuit01", [0], "photo", 512),
    ("Jacket", "clothes/male_casualsuit05", [0, 2, 3], "photo", 512),
    ("SuitJacket", "clothes/male_elegantsuit01", [0], "photo", 512),
    ("Jeans", "clothes/male_casualsuit02", [1], "photo", 512),
    ("SkinnyJeans", "clothes/female_casualsuit01", [1], "photo", 512),
    ("Leggings", "clothes/female_sportsuit01", [1], "photo", 512),
    ("SuitTrousers", "clothes/male_elegantsuit01", [1], "photo", 512),
    ("Shorts", "clothes/female_casualsuit02", [0, 2], "photo", 512),
    ("Skirt", "clothes/female_elegantsuit01", [1], "photo", 512),
    ("Sneakers", "clothes/shoes02", None, "photo", 512),
    ("LeatherShoes", "clothes/shoes01", None, "photo", 512),
    ("CasualShoes", "clothes/shoes03", None, "photo", 512),
    ("NaturalBrows", "eyebrows/eyebrow001", None, "strands", 512),
    ("StrongBrows", "eyebrows/eyebrow002", None, "strands", 512),
    ("AngledBrows", "eyebrows/eyebrow003", None, "strands", 512),
    ("StraightBrows", "eyebrows/eyebrow004", None, "strands", 512),
    ("FlatBrows", "eyebrows/eyebrow005", None, "strands", 512),
    ("ThinArchedBrows", "eyebrows/eyebrow006", None, "strands", 512),
    ("ThinStraightBrows", "eyebrows/eyebrow007", None, "strands", 512),
    ("SoftBrows", "eyebrows/eyebrow008", None, "strands", 512),
    ("BushyBrows", "eyebrows/eyebrow009", None, "strands", 512),
    ("CurvedBrows", "eyebrows/eyebrow010", None, "strands", 512),
    ("LightBrows", "eyebrows/eyebrow011", None, "strands", 512),
    ("ThickBrows", "eyebrows/eyebrow012", None, "strands", 512),
    ("LightLashes", "eyelashes/eyelashes01", None, "strands", 512),
    ("FullLashes", "eyelashes/eyelashes02", None, "strands", 512),
    ("DramaticLashes", "eyelashes/eyelashes04", None, "strands", 512),
]


# So many positions at the start of base.obj are skin.
BODY = 13380


def read_mhclo(path):
    """Fit of each position, reference spans and hidden body positions."""
    spans, fits, hidden, mode, obj = {}, [], [], None, None
    for line in path.read_text().splitlines():
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] in ("x_scale", "y_scale", "z_scale"):
            spans[words[0][0]] = (int(words[1]), int(words[2]), float(words[3]))
        elif words[0] == "obj_file":
            obj = words[1]
        elif words[0] in ("verts", "delete_verts"):
            mode = words[0]
        elif mode == "verts" and words[0].isdigit():
            if len(words) == 1:
                fits.append(([int(words[0])] * 3, [1.0, 0.0, 0.0], [0.0] * 3))
            else:
                numbers = [float(word) for word in words[3:9]]
                fits.append(([int(w) for w in words[:3]], numbers[:3], numbers[3:]))
        elif mode == "delete_verts":
            numbers = line.replace("-", " - ").split()
            i = 0
            while i < len(numbers):
                first = last = int(numbers[i])
                if i + 2 < len(numbers) and numbers[i + 1] == "-":
                    last = int(numbers[i + 2])
                    i += 2
                hidden += range(first, last + 1)
                i += 1
    return obj, spans, fits, hidden


def pieces(count, faces):
    """Connected pieces, the largest first."""
    parent = list(range(count))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for face in faces:
        for corner in face[1:]:
            parent[find(int(face[0]))] = find(int(corner))
    groups = {}
    for i in range(count):
        groups.setdefault(find(i), []).append(i)
    return sorted(groups.values(), key=lambda group: (-len(group), group[0]))


def in_shirt(x, y):
    """Where shirt and tie are on the suit's texture, from the top left."""
    beside_jacket = (y < 0.1) | (x < 0.56 - y)
    return (x > 0.345) & (x < 0.49) & (y > 0.015) & (y < 0.19) & beside_jacket


def grey(image):
    return np.asarray(image.convert("L"), dtype=np.float32) / 255.0


def folds(folder, size):
    """Shading from ambient occlusion and normal map, without colours."""
    shade = np.ones((size, size), dtype=np.float32)
    for path in folder.glob("*_ao.png"):
        shade *= grey(Image.open(path).resize((size, size), Image.LANCZOS))
    for path in folder.glob("*_normal.png"):
        image = Image.open(path).convert("RGB").resize((size, size), Image.LANCZOS)
        normal = np.asarray(image, dtype=np.float32) / 127.5 - 1.0
        # Hollows get darker, edges brighter.
        slope = np.gradient(normal[..., 0], axis=1) - np.gradient(normal[..., 1], axis=0)
        shade *= np.clip(1.0 + 1.5 * slope, 0.6, 1.25)
    return shade


def picture_of(folder):
    return next(folder.glob("*diffuse.png"), folder / f"{folder.name}.png")


def texture(name, folder, kind, box, size, used):
    source = 2048
    crop = tuple(round(x * source) for x in box)
    if kind == "shade":
        image = Image.fromarray(folds(folder, source))
        alpha = None
    else:
        picture = Image.open(picture_of(folder))
        picture = picture.convert("RGBA").resize((source, source), Image.LANCZOS)
        image = Image.fromarray(grey(picture.convert("RGB")))
        alpha = picture.getchannel("A")
    values = np.asarray(image.crop(crop).resize((size, size), Image.LANCZOS))
    if kind in ("hair", "strands"):
        strength = np.asarray(alpha.crop(crop).resize((size, size), Image.LANCZOS))
        mask = strength > 128
    else:
        mask = used
    # Bright spots become white, so that the chosen colour shows as it is.
    # Eyelashes are entirely black.
    high = max(np.percentile(values[mask], 90), 0.01)
    middle = float(np.median(values[mask])) / high
    values = np.clip(values / high, 0.0, 1.0)
    if kind == "photo" and middle < 0.75:
        # Strong contrasts would let any colour look dirty.
        values = values ** (np.log(0.75) / np.log(max(middle, 0.05)))
    if name == "SuitTrousers":
        # The jacket's shadow is painted on.
        values = np.maximum(values, 0.85 * np.median(values[mask]))
    if name == "SuitJacket":
        # Shirt and tie are far brighter than the jacket.
        x = box[0] + (np.arange(size) + 0.5) / size * (box[2] - box[0])
        y = box[1] + (np.arange(size) + 0.5) / size * (box[3] - box[1])
        shirt = in_shirt(x[None, :], y[:, None])
        photo = np.asarray(image.crop(crop).resize((size, size), Image.LANCZOS))
        values = np.where(shirt, np.clip(photo / 0.85, 0.0, 1.0), values)
        used = used | shirt
    # Only the surroundings of the garment are needed, against seams.
    near = np.asarray(Image.fromarray(used).convert("L").filter(ImageFilter.MaxFilter(9))) > 0
    values = np.where(near, values, np.median(values[mask]))
    if kind in ("hair", "strands"):
        values = values**0.7 if kind == "hair" else 0.8 + 0.2 * values
        strength = np.where(near, strength, 0).astype(np.uint8)
        # Transparent areas take on the colour of the strands next to them.
        values = np.where(mask, values, np.median(values[mask]))
    result = Image.fromarray((values * 255).round().astype(np.uint8))
    if kind in ("hair", "strands"):
        result = Image.merge("LA", (result, Image.fromarray(strength)))
    return result


def main():
    data, base, work, textures = map(Path, sys.argv[1:5])
    points = np.array(
        [line.split()[1:4] for line in base.read_text().splitlines() if line.startswith("v ")],
        dtype=np.float64,
    )
    garments = []
    for name, folder, chosen, kind, size in GARMENTS:
        folder = data / folder
        obj, spans, fits, hidden = read_mhclo(folder / f"{folder.name}.mhclo")
        with np.load(folder / Path(obj).with_suffix(".npz"), allow_pickle=False) as file:
            faces, corners, uvs = file["fvert"], file["fuvs"], file["texco"]
        fits = fits[: int(faces.max()) + 1]
        scale = [
            abs(points[spans[a][0]][i] - points[spans[a][1]][i]) / spans[a][2]
            for i, a in enumerate("xyz")
        ]
        fitted = np.array(
            [
                sum(w * points[p] for p, w in zip(ids, weights)) + np.array(offset) * scale
                for ids, weights, offset in fits
            ]
        )
        groups = pieces(len(fits), faces)
        owner = np.empty(len(fits), dtype=int)
        for number, group in enumerate(groups):
            owner[group] = number
        chosen = list(range(len(groups))) if chosen is None else chosen
        # Each hidden spot of the body belongs to the piece next to it.
        hides = [
            point
            for point in hidden
            if point < BODY and owner[np.argmin(((fitted - points[point]) ** 2).sum(axis=1))] in chosen
        ]

        # The spot of the body next to each position. Eyes and mouth do not count.
        body = points[:BODY]
        skin = [int(((body - p) ** 2).sum(axis=1).argmin()) for p in fitted]

        kept = [i for i, face in enumerate(faces) if owner[face[0]] in chosen]
        span = uvs[np.unique(corners[kept])]
        low, high = span.min(axis=0), span.max(axis=0)
        if low.min() < -0.001 or high.max() > 1.001:
            low, high = np.zeros(2), np.ones(2)
        low, high = np.maximum(low - 0.004, 0), np.minimum(high + 0.004, 1)

        # The suit jacket and the bright shirt below it are one piece.
        photo = grey(Image.open(picture_of(folder)).convert("RGB"))
        ids, new_faces, mask = {}, [], Image.new("L", (size, size))
        draw = ImageDraw.Draw(mask)
        for i in kept:
            count = 3 if faces[i][3] == faces[i][0] else 4
            face = []
            for corner in range(count):
                point = ids.setdefault(int(faces[i][corner]), len(ids))
                u, v = (uvs[corners[i][corner]] - low) / (high - low)
                # OBJ counts V from the bottom, glTF from the top.
                face.append([point, round(float(u), 5), round(float(1.0 - v), 5)])
            part = "main"
            if name == "Jacket" and owner[faces[i][0]] != 0:
                part = "inner"
            if name == "SuitJacket":
                u, v = np.clip(uvs[corners[i][:count]].mean(axis=0), 0, 1)
                height, width = photo.shape
                bright = photo[int((1 - v) * (height - 1)), int(u * (width - 1))] > 0.45
                part = "inner" if bright or in_shirt(u, 1 - v) else "main"
            if name != "SuitJacket" or part == "main":
                draw.polygon([(u * size, v * size) for _, u, v in face], fill=255)
            new_faces.append((part, face))
        box = (low[0], 1 - high[1], high[0], 1 - low[1])
        image = texture(name, folder, kind, box, size, np.asarray(mask) > 0)
        image.save(textures / f"{name}.png", optimize=True)

        parts = {}
        for part, face in new_faces:
            parts.setdefault(part, []).append(face)
        garments.append(
            {
                "name": name,
                "spans": [[*spans[a]] for a in "xyz"],
                "fits": [fits[point] for point in ids],
                "skin": [skin[point] for point in ids],
                "hides": hides,
                "parts": parts,
            }
        )
        print(name, len(ids), {k: len(v) for k, v in parts.items()}, len(hides), len(hidden))
    (work / "garments.json").write_text(json.dumps(garments))


main()
