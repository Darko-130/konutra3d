"""Prepares the textures of skin and eyes from MakeHuman's asset packs.

Usage: look.py <base.obj> <texture folder> <skins01 folder> <eye pack folder>...

Writes `skin.png` (red: shading, green: lips, blue: reddish areas), `mouth.png`
(what keeps its colour) and one PNG per kind of eye. Needs numpy and Pillow.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SIZE = 2048
SKIN = "skins/bobby_03_young_female_hairless/Young_Female_Hairless.png"
# A shading of 1 is stored as this, so that there is room for brighter spots.
MIDDLE = 200
# Side of the area for the eye, see `look.rs`.
EYE_SIZE = 344
EYES = [
    ("Amber", "bobby_03_diffuse_amber_eyes"),
    ("Blue", "bobby_03_diffuse_blue_eyes"),
    ("Grey", "bobby_03_diffuse_grey_eyes"),
    ("Hazel", "bobby_03_diffuse_hazel_eyes"),
    ("SeaBreeze", "bobby_03_diffuse_sea_breeze_eyes"),
    ("DarkBrown", "mindfront_brown_eye_02"),
    ("Sapphire", "nyloseth_sapphire_blue_eyes"),
    ("GreyGreen", "callharvey3d_harvey_eye1"),
    ("GreyBlue", "callharvey3d_harvey_eye2"),
    ("Violet", "mtknife_violet_eyes"),
    ("CatBlue", "nyloseth_bluecateyes"),
    ("CatBrown", "nyloseth_brown_cat_eyes"),
    ("CatGreen", "nyloseth_green_cat_eyes"),
    ("CatDarkBlue", "nyloseth_sapphire_cat_eyes"),
    ("CatYellow", "nyloseth_yellow_cat_eyes"),
    ("CatRainbow", "elvs_bads_hippy-cat_eye"),
    ("Snake", "culturalibre_snake_eyes"),
    ("Reptile", "hatshj_reptile_eyes"),
    ("Dragon", "bobby_03_daz_dragon_eyes"),
    ("Blurple", "elvs_blurple_eye"),
    ("SapphireRainbow", "elvs_saphire_rainbow_eyes"),
    ("FuchsiaRainbow", "elvs_fushia_rainbow_eye"),
    ("GoldRainbow", "elvs_catyellow_rainbow_eye"),
    ("MidnightRainbow", "elvs_midnight_rainbow_eyes"),
    ("Fruitcake", "elvs_fruitcake_eyes"),
    ("Rainbow", "elvs_rainbow_hueshift_eyes"),
    ("Devil", "elvs_devilian_eye1"),
    ("Glowing", "elvs_zfashion_eye1"),
    ("Sunspot", "elvs_sunspot_eyes"),
    ("Earth", "elvs_earth_moon_eyes"),
    ("Snowflake", "elvs_santa_helpers_eyes"),
    ("Bionic", "elvs_bionic_eye_red"),
    ("Target", "culturalibre_target_eyes"),
    ("AlienBrown", "hatshj_alien_eye_2"),
    ("AlienGreen", "hatshj_alien_eyes"),
    ("Cross", "hatshj_cross_eye"),
    ("Orc", "sonntag78_orcifyhead_eye"),
    ("Zombie", "culturalibre_zombie_eyes"),
    ("Blind", "gpedroso_blank_eye"),
    ("White", "culturalibre_hero_white_eyes"),
    ("Yellow", "culturalibre_hero_yellow_eyes"),
    ("Triple", "culturalibre_6_eyes"),
    ("Pastel", "titleknown_trans_eyes"),
    ("AnimeViolet", "elvs_anime_eye_1"),
    ("AnimeNavy", "spamrakuen_sr_anime_eyes_navy"),
    ("AnimeBlue", "spamrakuen_sr_anime_maid-san_blue_eyes"),
    ("AnimeRed", "spamrakuen_sr_anime_maid-san_red_eyes"),
    ("ToonBlue", "wojackowl_blue_eyes_toon"),
    ("ToonBrown", "wojackowl_brown_eyes_toon"),
    ("ToonGreen", "wojackowl_green_eyes_toon"),
]
# The whites of these photos have quite different tints and are rather dark.
WHITEN = {"Amber", "Blue", "Grey", "Hazel", "SeaBreeze", "DarkBrown", "Sapphire", "GreyGreen", "GreyBlue", "Violet", "CatBlue", "CatBrown", "CatGreen", "CatDarkBlue", "CatYellow", "CatRainbow", "Blurple", "SapphireRainbow", "FuchsiaRainbow", "GoldRainbow", "MidnightRainbow", "Fruitcake", "Rainbow", "Snowflake", "Earth", "AnimeViolet", "Bionic", "Reptile", "Triple", "ToonBlue", "ToonBrown", "ToonGreen"}
# Places that become plain skin: centre and radii. The figure stays a mannequin.
PLAIN = [
    (666, 618, 95, 95),
    (893, 618, 95, 95),
    (779, 1220, 190, 170),
    (285, 1030, 110, 140),
    (1275, 1030, 110, 140),
]
LIPS = (1820, 1008, 1908, 1110)
# Darker than usual, because lights without shadows also reach into the mouth.
TEETH, TONGUE = (112, 104, 95), (112, 58, 56)


def blur(values, radius):
    # Pillow only blurs bytes, so shrink and enlarge floats instead.
    small = max(SIZE // max(radius // 2, 1), 8)
    image = Image.fromarray(values.astype(np.float32))
    image = image.resize((small, small), Image.BOX)
    return np.asarray(image.resize((SIZE, SIZE), Image.BICUBIC))


def read_faces(path):
    uvs, faces, group = [], {}, ""
    for line in path.read_text().splitlines():
        words = line.split()
        if line.startswith("vt "):
            uvs.append((float(words[1]) * SIZE, (1 - float(words[2])) * SIZE))
        elif line.startswith("g "):
            group = words[1]
        elif line.startswith("f "):
            corners = [int(corner.split("/")[1]) - 1 for corner in words[1:]]
            faces.setdefault(group, []).append([uvs[i] for i in corners])
    return faces


def area(faces, margin):
    mask = Image.new("L", (SIZE, SIZE))
    draw = ImageDraw.Draw(mask)
    for face in faces:
        draw.polygon(face, fill=255)
    return mask.filter(ImageFilter.MaxFilter(2 * margin + 1))


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def skin(source, faces, folder):
    rgb = np.asarray(Image.open(source).convert("RGB"), dtype=np.float32) / 255
    light = rgb @ np.array([0.3, 0.59, 0.11], dtype=np.float32)
    red = rgb[..., 0] / np.maximum(rgb[..., 1], 0.02)

    body = faces["body"]
    centre = [np.mean(face, axis=0) for face in body]
    # Pieces of the body that belong to the inside of the mouth and the eyes.
    inner = [
        face
        for face, (x, y) in zip(body, centre)
        if (x < 318 and 745 < y < 940) or (x > 1530 and y > 1750 and (x > 1572 or y > 1870))
    ]
    inside = np.asarray(area(inner, 10)) > 0

    average = np.median(light[~inside])
    wide = blur(np.where(inside, average, light), 160)
    # Large differences in brightness are toned down, small ones stay.
    shade = light / (wide**0.75 * average**0.25)
    blush = np.clip((red / np.median(red[~inside]) - 1) * 2.2, 0, 1)

    y, x = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    for cx, cy, rx, ry in PLAIN:
        distance = np.hypot((x - cx) / rx, (y - cy) / ry)
        keep = smooth(0.6, 1.0, distance)
        shade = 1 + (shade - 1) * keep
        blush = blush * keep

    left, top, right, bottom = LIPS
    near = np.zeros((SIZE, SIZE), dtype=bool)
    near[top:bottom, left:right] = True
    # The lips are the red outline with everything inside of it.
    red_box = np.where(near, red, 0)[top:bottom, left:right] > 1.38
    red_box = np.asarray(Image.fromarray(red_box).convert("L").filter(ImageFilter.MedianFilter(5))) > 0
    filled = np.ones_like(red_box)
    for axis in (0, 1):
        before = np.maximum.accumulate(red_box, axis=axis)
        after = np.flip(np.maximum.accumulate(np.flip(red_box, axis), axis=axis), axis)
        filled &= before & after
    lips = np.zeros((SIZE, SIZE), dtype=np.uint8)
    lips[top:bottom, left:right] = filled * 255
    lips = Image.fromarray(lips).filter(ImageFilter.GaussianBlur(2.5))
    share = np.asarray(lips, dtype=np.float32) / 255
    around = np.asarray(lips.filter(ImageFilter.MaxFilter(15)), dtype=np.float32) / 255
    # Highlights and the dark gap are painted on; the light adds its own.
    shade = shade + (np.clip(shade, 0.86, 1.04) - shade) * np.maximum(share, around)
    shade = np.where(inside, 1, shade)
    blush = np.where(inside | near, 0, blush)
    channels = [
        Image.fromarray(np.clip(shade * MIDDLE, 0, 255).round().astype(np.uint8)),
        lips,
        Image.fromarray((blush * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(2)),
    ]
    Image.merge("RGB", channels).save(folder / "skin.png", optimize=True)

    mouth = Image.new("RGBA", (SIZE, SIZE))
    flesh = Image.fromarray((np.clip(rgb * 0.5, 0, 1) * 255).astype(np.uint8))
    mouth.paste(flesh, mask=Image.fromarray(inside))
    for group, color in [
        ("helper-upper-teeth", TEETH),
        ("helper-lower-teeth", TEETH),
        ("helper-tongue", TONGUE),
    ]:
        mouth.paste((*color, 255), mask=area(faces[group], 6))
    pixels = np.asarray(mouth).copy()
    pixels[pixels[..., 3] < 255] = 0
    Image.fromarray(pixels).quantize(64).convert("RGBA").save(folder / "mouth.png", optimize=True)


def eye(name, source, path):
    image = Image.open(source).convert("RGB").resize((1024, 1024), Image.LANCZOS)
    # Both eyes are on the picture; one is enough. The other one is the earth.
    box = (416, 8, 1008, 600) if name == "Earth" else (8, 416, 600, 1008)
    eye = image.crop(box).resize((EYE_SIZE, EYE_SIZE), Image.LANCZOS)
    pixels = np.asarray(eye, dtype=np.float32) / 255
    axis = np.linspace(-1, 1, EYE_SIZE)
    distance = np.hypot(axis[None, :], axis[:, None])
    if name in WHITEN:
        ring = (distance > 0.52) & (distance < 0.7)
        white = np.median(pixels[ring], axis=0)
        gain = np.clip(np.array([0.90, 0.88, 0.86]) / white, 0.9, 1.7)
        outside = smooth(0.38, 0.5, distance)[..., None]
        pixels = np.clip(pixels * (1 + (gain - 1) * outside), 0, 1)
    eye = Image.fromarray((pixels * 255).round().astype(np.uint8))
    eye.quantize(255, dither=Image.Dither.FLOYDSTEINBERG).convert("RGB").save(path, optimize=True)


def main():
    base, folder, skins, *packs = map(Path, sys.argv[1:])
    folder.mkdir(parents=True, exist_ok=True)
    skin(skins / SKIN, read_faces(base), folder)
    for name, asset in EYES:
        found = [f for pack in packs for f in (pack / "eyes/materials" / asset).glob("*.png")]
        found = [file for file in found if "spec" not in file.name.lower()]
        eye(name, found[0], folder / f"{name}.png")


main()
