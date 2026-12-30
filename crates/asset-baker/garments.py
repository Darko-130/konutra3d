"""Prepares MakeHuman's clothes and hair for `asset-baker`.

Usage: garments.py <MakeHuman data folder> <base.obj> <work folder> <texture folder>
                   <folder with the unpacked asset packs>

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
# "strands" is hair that needs no light or dark spots, "plain" has no shading,
# "lace" keeps holes, "clear" and "dark" are the lenses of glasses. "white" keeps
# bright areas white, "teeth" keep the colour of the gums. The socks inside of shoes are left out.
# Folders that start with "pack:" are in the asset packs.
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
    ("Sneakers", "clothes/shoes02", [0, 1], "photo", 512),
    ("LeatherShoes", "clothes/shoes01", [0, 1], "photo", 512),
    ("CasualShoes", "clothes/shoes03", [0, 1, *range(4, 12)], "photo", 512),
    ("BluntBob", "pack:hair01/toigo_blunt_bob", None, "hair", 512),
    ("BobWithBangs", "pack:hair01/toigo_blunt_bob_with_bangs", None, "hair", 512),
    ("InvertedBob", "pack:hair01/toigo_inverted_bob", None, "hair", 512),
    ("StraightBangs", "pack:hair01/cortu_straight_bangs", None, "hair", 512),
    ("Wild", "pack:hair01/culturalibre_hair_05", None, "hair", 512),
    ("PoloShirt", "pack:shirts01/namuhekam_male_polo_shirt", None, "shade", 512),
    ("Sweater", "pack:shirts01/toigo_fisherman_sweater", None, "photo", 512),
    ("TankTop", "pack:shirts01/toigo_keyhole_tank_top", None, "plain", 512),
    ("HalterTop", "pack:shirts01/toigo_turtleneck_halter_top", None, "photo", 512),
    ("WoolTrousers", "pack:pants01/toigo_wool_pants", None, "photo", 512),
    ("HaremTrousers", "pack:pants01/toigo_harem_pants", None, "photo", 512),
    ("LongSkirt", "pack:skirts01/toigo_long_full_skirt", None, "plain", 512),
    ("LaceSkirt", "pack:skirts01/toigo_skirt_with_lace_ruffle", None, "lace", 512),
    ("AnkleBoots", "pack:shoes01/toigo_ankle_boots_male", None, "photo", 512),
    ("Boots", "pack:shoes01/culturalibre_hero_boots_2", None, "photo", 512),
    ("BalletFlats", "pack:shoes01/toigo_ballet_flats", None, "photo", 512),
    ("StrapShoes", "pack:shoes01/toigo_mj_cloth_shoes", None, "photo", 512),
    ("SummerDress", "pack:dress01/toigo_camisole_dress_with_full_skirt", None, "plain", 512),
    ("CocktailDress", "pack:dress01/toigo_bodice_dress_with_lace_ruffle_skirt", None, "lace", 512),
    ("HalterDress", "pack:dress01/toigo_halter_dress_knee_length", None, "photo", 512),
    ("MidiDress", "pack:dress01/toigo_halter_dress_midi", None, "photo", 512),
    ("EveningGown", "pack:dress01/toigo_halter_dress_with_fluted_skirt", None, "plain", 512),
    ("PartyDress", "pack:dress01/toigo_cut_out_dress", None, "photo", 512),
    ("Kimono", "pack:dress01/mindfront_kimono", None, "photo", 512),
    ("VikingBeard", "pack:bodyparts05/rehmanpolanski_beard_viking", None, "strands", 512),
    ("FullBeard", "pack:bodyparts06/elvs_scruffy_beard1", None, "strands", 512),
    ("ChinBeard", "pack:bodyparts05/culturalibre_faun_beard", None, "strands", 512),
    ("Moustache", "pack:bodyparts05/rehmanpolanski_moustache_viking", None, "strands", 512),
    ("CurledMoustache", "pack:bodyparts06/culturalibre_dal_moustache", None, "strands", 512),
    ("BaseballCap", "pack:hats01/toigo_maga_hat", None, "plain", 512),
    ("FlatCap", "pack:hats03/elvs_male_flat_cap1", None, "photo", 512),
    ("PatrolCap", "pack:hats03/mindfront_patrol_cap", None, "photo", 512),
    ("KnittedHat", "pack:hats03/mindfront_knitted_hat_01", None, "photo", 512),
    ("BrimmedHat", "pack:hats03/mindfront_fishing_hat_01", None, "photo", 512),
    ("BowlerHat", "pack:hats03/culturalibre_cl_bowler_hat", None, "photo", 512),
    ("TopHat", "pack:hats03/elvs_tophat1", None, "photo", 512),
    ("Cloche", "pack:hats01/aethelraed_unraed_cloche_hat", None, "photo", 512),
    ("SantaHat", "pack:hats01/joepal_xmas_cap", None, "white", 512),
    ("Rectangular", "pack:glasses01/spamrakuen_sagerfrogs_glasses_02", None, "clear", 512),
    ("Angular", "pack:glasses01/spamrakuen_sagerfrogs_glasses_01", None, "clear", 512),
    ("ThickRim", "pack:glasses01/spamrakuen_tbm_glasses_frames_01", None, "clear", 512),
    ("RoundSunglasses", "pack:glasses01/toigo_round_glasses_leopard", None, "dark", 512),
    ("Sunglasses", "pack:glasses02/punkduck_glasses_modern_form", None, "dark", 512),
    ("SportGlasses", "pack:glasses02/punkduck_sport-sunglasses", None, "dark", 512),
    ("AnkleSocks", "pack:underwear04/joepal_crude_low_socks", None, "plain", 512),
    ("KneeSocks", "pack:underwear04/joepal_crude_high_socks", None, "plain", 512),
    ("FrillSocks", "pack:underwear04/toigo_lace_frill_socks", None, "lace", 512),
    ("LegWarmers", "pack:underwear04/toigo_leg_warmer_socks", None, "photo", 512),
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
    ("NaturalTeeth", "teeth/teeth_shape01", None, "teeth", 512),
    ("EvenTeeth", "teeth/teeth_base", None, "teeth", 512),
    ("LargeTeeth", "teeth/teeth_shape02", None, "teeth", 512),
    ("UnevenTeeth", "teeth/teeth_shape05", None, "teeth", 512),
]


# So many positions at the start of base.obj are skin.
BODY = 13380
# Simple teeth in base.obj, which the detailed ones replace.
TEETH = range(14992, 15128)
# Lower and upper edge of the upper ones in the middle.
UPPER_TEETH = 15069, 15061


def read_mhclo(path):
    """Fit of each position, reference spans and hidden body positions."""
    spans, fits, hidden, mode, obj = {}, [], [], None, None
    for line in path.read_text().splitlines():
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] in ("x_scale", "y_scale", "z_scale"):
            spans[words[0][0]] = (int(words[1]), int(words[2]), float(words[3]))
        elif words[0] in ("l_shear_x", "l_shear_y", "l_shear_z"):
            # The right side mirrors it, so only the length matters.
            low, high = float(words[3]), float(words[4])
            spans[words[0][-1]] = (int(words[1]), int(words[2]), abs(low - high))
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


def read_obj(path):
    """Faces, corners and texture coordinates like in MakeHuman's own files, where
    triangles repeat their first corner."""
    uvs, faces, corners = [], [], []
    for line in path.read_text(errors="replace").splitlines():
        words = line.split()
        if not words:
            continue
        if words[0] == "vt":
            uvs.append([float(words[1]), float(words[2])])
        elif words[0] == "f":
            ids = [[int(x or 1) - 1 for x in (word + "/1").split("/")[:2]] for word in words[1:]]
            while len(ids) >= 3:
                part = ids[:4]
                part += [part[0]] * (4 - len(part))
                faces.append([point for point, _ in part])
                corners.append([uv for _, uv in part])
                ids = ids[:1] + ids[3:]
    return np.array(faces), np.array(corners), np.array(uvs or [[0.0, 0.0]])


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
    if folder.parent.name == "teeth":
        return folder.parent / "materials/teeth.png"
    for path in folder.glob("*diffuse.png"):
        return path
    for path in folder.glob("*.mhmat"):
        for line in path.read_text(errors="replace").splitlines():
            if line.lower().startswith("diffusetexture"):
                picture = folder / Path(line.split(None, 1)[1].strip()).name
                if picture.exists():
                    return picture
    return folder / f"{folder.name}.png"


def teeth(picture, size, gums):
    """Teeth in shades of white that take on a colour, gums as they are."""
    picture = picture.convert("RGBA").resize((size, size), Image.LANCZOS)
    pixels = np.asarray(picture, dtype=np.float32) / 255
    rgb, empty = pixels[..., :3], pixels[..., 3] < 0.9
    light = rgb @ np.array([0.3, 0.59, 0.11], dtype=np.float32)
    light = np.clip(light / np.percentile(light[~gums & (light > 0.3)], 80), 0, 1)
    # Photos of whole teeth: their roots are dark.
    light = 0.35 + 0.65 * light
    # Around the pieces the colour goes on, against seams.
    light = np.where(empty, 0.9, light)
    rgb = np.where(empty[..., None], np.median(rgb[gums & ~empty], axis=0), rgb)
    rgb = np.where(gums[..., None], rgb, light[..., None])
    return Image.fromarray((rgb * 255).round().astype(np.uint8)).quantize(96)


def texture(name, folder, kind, box, size, used, lens):
    source = 2048
    crop = tuple(round(x * source) for x in box)
    if kind == "shade":
        image = Image.fromarray(folds(folder, source))
        alpha = None
    elif kind == "plain":
        return Image.new("L", (size, size), 255)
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
    if kind not in ("shade", "hair", "strands") and middle < 0.75:
        # Strong contrasts would let any colour look dirty.
        values = values ** (np.log(0.75) / np.log(max(middle, 0.05)))
    if name in ("Sweater", "Boots", "AnkleBoots", "BrimmedHat"):
        # The surroundings of the seams are black.
        values = np.maximum(values, 0.6 * np.median(values[mask]))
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
    if kind == "dark":
        values = np.where(lens, 0.07, values)
        used = used | lens
    if kind == "white":
        used = used | lens
    # Only the surroundings of the garment are needed, against seams.
    near = np.asarray(Image.fromarray(used).convert("L").filter(ImageFilter.MaxFilter(9))) > 0
    values = np.where(near, values, np.median(values[mask]))
    if kind in ("hair", "strands"):
        values = values**0.7 if kind == "hair" else 0.8 + 0.2 * values
        strength = np.where(near, strength, 0).astype(np.uint8)
        # Transparent areas take on the colour of the strands next to them.
        values = np.where(mask, values, np.median(values[mask]))
    result = Image.fromarray((values * 255).round().astype(np.uint8))
    if kind == "lace":
        strength = np.asarray(alpha.crop(crop).resize((size, size), Image.LANCZOS))
    if name == "FullBeard":
        # Skin and shirt would show through the many small holes.
        closed = Image.fromarray(strength).filter(ImageFilter.MaxFilter(11))
        closed = closed.filter(ImageFilter.MinFilter(11))
        # The edge keeps its strands.
        inside = np.asarray(closed.filter(ImageFilter.MinFilter(25))) > 128
        strength = np.where(inside, np.asarray(closed), strength)
    if kind in ("hair", "strands", "lace"):
        result = Image.merge("LA", (result, Image.fromarray(strength)))
    return result


def main():
    data, base, work, textures, packs = map(Path, sys.argv[1:6])
    points = np.array(
        [line.split()[1:4] for line in base.read_text().splitlines() if line.startswith("v ")],
        dtype=np.float64,
    )
    garments = []
    for name, folder, chosen, kind, size in GARMENTS:
        if folder.startswith("pack:"):
            pack, asset = folder.removeprefix("pack:").split("/")
            folder = next((packs / pack).glob(f"*/{asset}"))
            obj, spans, fits, hidden = read_mhclo(folder / f"{folder.name}.mhclo")
            faces, corners, uvs = read_obj(folder / obj)
        else:
            folder = data / folder
            obj, spans, fits, hidden = read_mhclo(folder / f"{folder.name}.mhclo")
            with np.load(folder / Path(obj).with_suffix(".npz"), allow_pickle=False) as file:
                faces, corners, uvs = file["fvert"], file["fuvs"], file["texco"]
        fits = fits[: int(faces.max()) + 1]
        if kind == "teeth":
            # The usual reference reaches from jaw to jaw and would stretch the
            # teeth when the mouth opens.
            low, high, size_y = spans["y"]
            share = np.subtract(*points[list(UPPER_TEETH), 1]) / (points[low][1] - points[high][1])
            spans["y"] = (*UPPER_TEETH, size_y * abs(share))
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

        if kind == "teeth":
            hides = list(TEETH)

        # The spot of the body next to each position. Eyes and mouth do not count.
        body = points[:BODY]
        skin = [int(((body - p) ** 2).sum(axis=1).argmin()) for p in fitted]

        kept = [i for i, face in enumerate(faces) if owner[face[0]] in chosen]
        span = uvs[np.unique(corners[kept])]
        low, high = span.min(axis=0), span.max(axis=0)
        if low.min() < -0.001 or high.max() > 1.001:
            low, high = np.zeros(2), np.ones(2)
            # Only then the whole texture is in use.
            repeats = folder.is_relative_to(packs)
        else:
            repeats = False
        low, high = np.maximum(low - 0.004, 0), np.minimum(high + 0.004, 1)
        if kind == "teeth":
            low, high = np.zeros(2), np.ones(2)

        # The suit jacket and the bright shirt below it are one piece.
        picture = Image.open(picture_of(folder)).convert("RGBA")
        photo, opacity = grey(picture.convert("RGB")), grey(picture.getchannel("A"))
        colors = np.asarray(picture, dtype=np.float32)
        ids, new_faces, mask = {}, [], Image.new("L", (size, size))
        lens = Image.new("L", (size, size))
        draw, draw_lens = ImageDraw.Draw(mask), ImageDraw.Draw(lens)
        for i in kept:
            count = 3 if faces[i][3] == faces[i][0] else 4
            u, v = uvs[corners[i][:count]].mean(axis=0) % 1.0
            height, width = photo.shape
            at = int((1 - v) * (height - 1)), int(u * (width - 1))
            special = opacity[at] < 0.95 if kind in ("clear", "dark") else photo[at] > 0.8
            if name == "RoundSunglasses":
                # The glass gets less transparent towards the top.
                special = at[0] < 0.35 * height
            if kind == "clear" and special:
                # Frames look best without glass.
                continue
            if kind == "teeth":
                special = colors[at][0] > 1.35 * colors[at][1]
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
            if kind in ("dark", "white", "teeth") and special:
                part = "inner"
                draw_lens.polygon([(u * size, v * size) for _, u, v in face], fill=255)
            elif name != "SuitJacket" or part == "main":
                draw.polygon([(u * size, v * size) for _, u, v in face], fill=255)
            new_faces.append((part, face))
        box = (low[0], 1 - high[1], high[0], 1 - low[1])
        used = np.asarray(mask) > 0
        if repeats:
            used = np.ones_like(used)
        if kind == "teeth":
            wide = lens.filter(ImageFilter.MaxFilter(9))
            image = teeth(Image.open(picture_of(folder)), size, np.asarray(wide) > 0)
        else:
            image = texture(name, folder, kind, box, size, used, np.asarray(lens) > 0)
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
