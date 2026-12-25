#!/usr/bin/env python3
"""Draws every Flare picture that is not a screenshot, from one definition of the mark.

The mark is a signal flare that rises and bends into the letter "f".
The bar of the letter is a link between two phones.

Run:   python3 scripts/make-graphics.py
Needs: rsvg-convert (librsvg) and magick (ImageMagick), to turn SVG into PNG.
"""

import math
import random
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGES = ROOT / "docs/images"
DRAWABLES = ROOT / "android/app/src/main/res/drawable"
ASSETS = ROOT / "ios/Flare/Resources/Assets.xcassets"

NIGHT, DEEP, DUSK = "#10172B", "#0A0F1E", "#3D2F6B"
FLARE, GLOW, LIGHT, PAPER = "#FF6B35", "#FFC857", "#FFFFFF", "#F3F1FA"
FONT = "ui-rounded, 'SF Pro Rounded', 'Avenir Next', 'Segoe UI', system-ui, sans-serif"

# ---- The mark, in its own units. It fills x 10 to 78 and y 17 to 93. ----

# The middle line of the trail: two cubic curves, from the sea to the light.
TRAIL = [((38, 93), (38, 76), (37, 64), (38.3, 51)), ((38.3, 51), (40.5, 31), (50, 21.5), (64, 26))]
TRAIL_START, TRAIL_END = 4, 16  # Width in the sea and at the light.
LAMP, LAMP_RADIUS, GLOW_RADIUS = (66, 29), 12, 30
LINK, LINK_WIDTH, PHONE_RADIUS = ((17, 58), (64, 58)), 6, 7.4
MARK_MIDDLE = (44, 55)
BASELINE = 93


def curve_point(curve, t):
    return tuple(
        sum(k * p[axis] for k, p in zip(((1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t**3), curve))
        for axis in (0, 1)
    )


def trail(steps):
    """The outline of the trail: thin in the sea, wide at the light."""
    middle = [curve_point(TRAIL[0], k / steps) for k in range(steps)]
    middle += [curve_point(TRAIL[1], k / steps) for k in range(steps + 1)]
    walked = [0.0]
    for a, b in zip(middle, middle[1:]):
        walked.append(walked[-1] + math.dist(a, b))
    left, right = [], []
    for i, (x, y) in enumerate(middle):
        a, b = middle[max(i - 1, 0)], middle[min(i + 1, len(middle) - 1)]
        length = math.dist(a, b)
        dx, dy = (b[0] - a[0]) / length, (b[1] - a[1]) / length
        half = (TRAIL_START + (TRAIL_END - TRAIL_START) * (walked[i] / walked[-1]) ** 0.8) / 2
        left.append((x - dy * half, y + dx * half))
        right.append((x + dy * half, y - dx * half))
    return "M" + "L".join(f"{x:.1f},{y:.1f}" for x, y in left + right[::-1]) + "Z"


def circle(x, y, r, fill, more=""):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}"{more}/>'


def mark(steps=24):
    (x1, y), (x2, _) = LINK
    return (
        f'<path d="M{x1},{y}H{x2}" stroke="{GLOW}" stroke-width="{LINK_WIDTH}"/>'
        + circle(x1, y, PHONE_RADIUS, GLOW)
        + circle(x2, y, PHONE_RADIUS, GLOW)
        + f'<path d="{trail(steps)}" fill="url(#trail)"/>'
        + circle(*LAMP, LAMP_RADIUS, LIGHT)
    )


# ---- The name "flare": the mark is the f, four round letters follow. ----

STROKE, BOWL = 10.5, 16.5


def name():
    base, x = BASELINE - STROKE / 2, 91
    middle, top = base - BOWL, base - 2 * BOWL
    parts = [f"M{x},22V{base}"]
    x += 21
    parts.append(
        f"M{x + 2 * BOWL},{middle}a{BOWL},{BOWL} 0 1 0 {-2 * BOWL},0a{BOWL},{BOWL} 0 1 0 {2 * BOWL},0"
        f"M{x + 2 * BOWL},{top}V{base}"
    )
    x += 2 * BOWL + 21
    parts.append(f"M{x},{top}V{base}M{x},{middle + 2}C{x},{top + 7} {x + 6},{top} {x + 15},{top + 0.5}")
    dot = circle(x + 17, top + 1.5, 6.9, PAPER)
    x += 35
    end = math.radians(52)
    parts.append(
        f"M{x},{middle}H{x + 2 * BOWL}A{BOWL},{BOWL} 0 1 0 "
        f"{x + BOWL + BOWL * math.cos(end):.2f},{middle + BOWL * math.sin(end):.2f}"
    )
    letters = (
        f'<path d="{"".join(parts)}" fill="none" stroke="{PAPER}" stroke-width="{STROKE}" '
        'stroke-linecap="round" stroke-linejoin="round"/>'
    )
    return letters + dot, x + 2 * BOWL + STROKE / 2


# ---- SVG pictures ----


def stop(offset, color, opacity=1):
    return f'<stop offset="{offset}" stop-color="{color}" stop-opacity="{opacity}"/>'


DEFINITIONS = (
    f'<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">{stop(0, NIGHT)}{stop(1, DUSK)}</linearGradient>'
    f'<linearGradient id="sea" x1="0" y1="0" x2="0" y2="1">{stop(0, "#141A33")}{stop(1, DEEP)}</linearGradient>'
    '<linearGradient id="trail" gradientUnits="userSpaceOnUse" x1="38" y1="93" x2="56" y2="26">'
    f"{stop(0, FLARE, 0)}{stop(0.42, FLARE)}{stop(0.7, FLARE)}{stop(1, GLOW)}</linearGradient>"
    f'<radialGradient id="glow">{stop(0, GLOW, 0.9)}{stop(0.25, FLARE, 0.5)}{stop(1, FLARE, 0)}</radialGradient>'
    f'<radialGradient id="lamp">{stop(0, GLOW, 0.6)}{stop(1, GLOW, 0)}</radialGradient>'
)


def picture(width, height, body, label, style="", more=""):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" '
        f'role="img" aria-label="{label}">\n<defs>{DEFINITIONS}{more}</defs>{style}\n{body}\n</svg>\n'
    )


def text(x, y, size, words, color=PAPER, anchor="middle", weight=600, more=""):
    return (
        f'<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" font-weight="{weight}" fill="{color}" '
        f'text-anchor="{anchor}"{more}>{words}</text>'
    )


def stars(width, height, count):
    sky = random.Random(7)  # Always the same stars.
    return "".join(
        circle(sky.randrange(width), sky.randrange(height), sky.choice((0.7, 0.9, 1.2)), LIGHT,
               f' opacity="{sky.uniform(0.15, 0.5):.2f}"')
        for _ in range(count)
    )


def far_phone(x, horizon):
    """A small light on the horizon, with its reflection."""
    waves = "".join(
        f'<rect x="{x - 9 + 2 * i}" y="{horizon + 9 + 9 * i}" width="{18 - 4 * i}" height="2.4" rx="1.2" '
        f'fill="{GLOW}" opacity="{0.5 - 0.12 * i:.2f}"/>'
        for i in range(4)
    )
    return circle(x, horizon - 2, 20, "url(#lamp)") + circle(x, horizon - 2, 4, "#FFF3D6") + waves


def sea_view(width, height, horizon, scale, corner, far):
    """The name "flare" stands on the horizon, and the sea reflects it."""
    letters, end = name()
    left = (width - (end - 9.6) * scale) / 2 - 9.6 * scale
    top = horizon - BASELINE * scale
    flat = 0.42  # The reflection is lower than the name.
    waves = "".join(
        f'<rect y="{horizon + 6 + 11 * i}" width="{width}" height="{6.5 - 0.55 * i:.2f}"/>' for i in range(7)
    )
    clips = (
        f'<clipPath id="card"><rect width="{width}" height="{height}" rx="{corner}"/></clipPath>'
        f'<clipPath id="waves">{waves}</clipPath>'
    )
    word = mark() + letters
    body = (
        f'<g clip-path="url(#card)"><rect width="{width}" height="{horizon}" fill="url(#sky)"/>'
        + stars(width, horizon - 60, 70)
        + circle(round(left + LAMP[0] * scale), round(top + LAMP[1] * scale), round(84 * scale), "url(#glow)")
        + f'<rect y="{horizon}" width="{width}" height="{height - horizon}" fill="url(#sea)"/>'
        + f'<g clip-path="url(#waves)" opacity="0.22"><g transform="translate({left:.1f},'
        + f'{horizon + BASELINE * scale * flat:.1f}) scale({scale},{-scale * flat:.3f})">{word}</g></g>'
        + "".join(far_phone(x, horizon) for x in far)
        + f'<g transform="translate({left:.1f},{top:.1f}) scale({scale})">{word}</g></g>'
    )
    return body, clips


def banner():
    body, clips = sea_view(1280, 440, 322, 2.75, 28, (60, 150, 205, 262, 1015, 1080, 1130, 1218))
    return picture(1280, 440, body, "Flare", more=clips)


def social_preview():
    """The picture that other sites show next to a link to the project."""
    body, clips = sea_view(1280, 640, 380, 3.1, 0, (70, 160, 215, 1065, 1140, 1225))
    body += text(640, 548, 42, "Encrypted messages without internet")
    body += text(640, 598, 30, "Phone to phone. No network, no account, no phone number.", "#B9B5D6", weight=500)
    return picture(1280, 640, body, "Flare", more=clips)


def app_icon(size, scale, corner=0):
    x, y = (size / 2 - m * scale for m in MARK_MIDDLE)
    body = (
        f'<rect width="{size}" height="{size}" rx="{corner}" fill="url(#sky)"/>'
        f'<g transform="translate({x:.1f},{y:.1f}) scale({scale})">'
        f'{circle(*LAMP, GLOW_RADIUS, "url(#glow)")}{mark(40)}</g>'
    )
    return picture(size, size, body, "Flare")


def app_mark():
    """The mark alone, for the lock page and the cover of the iPhone app."""
    x, y = (54 - m * 0.74 for m in MARK_MIDDLE)
    body = (
        f'<g transform="translate({x:.2f},{y:.2f}) scale(0.74)">'
        f'{circle(*LAMP, GLOW_RADIUS, "url(#glow)")}{mark()}</g>'
    )
    return picture(108, 108, body, "Flare")


PHONE = (96, 168)
LOCK = (
    f'<path d="M-11,-2v-8a11,11 0 0 1 22,0v8" fill="none" stroke="{GLOW}" stroke-width="5"/>'
    f'<rect x="-17" y="-3" width="34" height="27" rx="6" fill="{GLOW}"/>'
)
WORDS = "".join(
    f'<rect x="{x}" y="{y}" width="{w}" height="9" rx="4.5" fill="{c}"/>'
    for x, y, w, c in ((-28, -24, 56, LIGHT), (-28, -6, 44, LIGHT), (-28, 12, 50, LIGHT))
)


def phone(x, y, inside, edge, more=""):
    w, h = PHONE
    return (
        f'<g transform="translate({x},{y})"{more}><rect x="{-w / 2}" y="{-h / 2}" width="{w}" height="{h}" rx="18" '
        f'fill="{NIGHT}" stroke="{edge}" stroke-width="5"/>{inside}</g>'
    )


def link(x1, x2, y):
    return (
        f'<path d="M{x1},{y}H{x2}" stroke="{GLOW}" stroke-width="7"/>'
        + circle(x1, y, 9, GLOW)
        + circle(x2, y, 9, GLOW)
    )


def journey():
    """How a message travels: four moments, and a light that runs through them."""
    width, height, y = 1280, 430, 196
    you, near, later, friend = 130, 440, 840, 1150
    walk = f"M{near + 66},{y - 30}C{near + 150},{y - 130} {later - 150},{y - 130} {later - 66},{y - 30}"
    route = f"M{you},{y}H{near}C{near + 100},{y - 150} {later - 100},{y - 150} {later},{y}H{friend}"
    style = (
        "<style>.spark{offset-path:path('" + route + "');animation:run 7s cubic-bezier(.45,.05,.55,.95) infinite}"
        "@keyframes run{0%{offset-distance:0;opacity:0}6%{opacity:1}92%{opacity:1}100%{offset-distance:100%;opacity:0}}"
        "@media (prefers-reduced-motion:reduce){.spark{animation:none;opacity:0}}</style>"
    )
    quiet = "#B9B5D6"
    body = (
        f'<rect width="{width}" height="{height}" rx="28" fill="url(#sky)"/>'
        + link(you + 80, near - 80, y)
        + link(later + 80, friend - 80, y)
        + f'<path d="{walk}" fill="none" stroke="{GLOW}" stroke-width="5" stroke-linecap="round" stroke-dasharray="1 15"/>'
        + phone(near, y, LOCK, quiet, ' opacity="0.55"')
        + phone(later, y, LOCK, quiet)
        + circle(you, y, 150, "url(#glow)", ' opacity="0.45"')
        + circle(friend, y, 150, "url(#glow)", ' opacity="0.45"')
        + phone(you, y, WORDS, FLARE)
        + phone(friend, y, WORDS, FLARE)
        + '<g class="spark" opacity="0">'
        + circle(0, 0, 30, "url(#glow)")
        + circle(0, 0, 11, LIGHT)
        + "</g>"
        + text((you + near) / 2, y - 24, 25, "Bluetooth", quiet)
        + text((later + friend) / 2, y - 24, 25, "Bluetooth", quiet)
        + text((near + later) / 2, y + 20, 27, "somebody walks", quiet)
        + text(you, 334, 32, "You")
        + text(you, 372, 25, "write a message", quiet, weight=500)
        + text((near + later) / 2, 334, 32, "A stranger’s phone")
        + text((near + later) / 2, 372, 25, "carries it, but cannot open it", quiet, weight=500)
        + text(friend, 334, 32, "Your friend")
        + text(friend, 372, 25, "can read it", quiet, weight=500)
    )
    label = "You write a message. A stranger's phone gets it by Bluetooth and carries it, but cannot open it. Your friend's phone gets it by Bluetooth and opens it."
    return picture(width, height, body, label, style)


# ---- Android pictures ----


def android(size, comment, body):
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        f"<!-- {comment} Made by scripts/make-graphics.py. -->\n"
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    xmlns:aapt="http://schemas.android.com/aapt"\n'
        f'    android:width="{size}dp" android:height="{size}dp" android:viewportWidth="108" android:viewportHeight="108">\n'
        f"{body}</vector>\n"
    )


def android_gradient(shape, kind, *stops):
    items = "".join(f'                <item android:offset="{o}" android:color="{c}" />\n' for o, c in stops)
    return (
        f'        <path android:pathData="{shape}">\n            <aapt:attr name="android:fillColor">\n'
        f"            <gradient {kind}>\n{items}            </gradient>\n            </aapt:attr>\n        </path>\n"
    )


def ring(x, y, r):
    return f"M{x - r},{y}a{r},{r} 0,1 1,{2 * r} 0a{r},{r} 0,1 1,{-2 * r} 0"


def android_mark(scale, one_colour):
    (x1, y), (x2, _) = LINK
    link_colour, lamp_colour = (LIGHT, LIGHT) if one_colour else (GLOW, LIGHT)
    x, top = (54 - m * scale for m in MARK_MIDDLE)
    shape = trail(12)
    parts = "" if one_colour else android_gradient(
        ring(*LAMP, GLOW_RADIUS),
        f'android:type="radial" android:centerX="{LAMP[0]}" android:centerY="{LAMP[1]}" android:gradientRadius="{GLOW_RADIUS}"',
        (0, "#E6" + GLOW[1:]), (0.35, "#80" + FLARE[1:]), (1, "#00" + FLARE[1:]),
    )
    parts += (
        f'        <path android:strokeColor="{link_colour}" android:strokeWidth="{LINK_WIDTH}" android:pathData="M{x1},{y}H{x2}" />\n'
        f'        <path android:fillColor="{link_colour}" android:pathData="{ring(x1, y, PHONE_RADIUS)}" />\n'
        f'        <path android:fillColor="{link_colour}" android:pathData="{ring(x2, y, PHONE_RADIUS)}" />\n'
    )
    parts += f'        <path android:fillColor="{LIGHT}" android:pathData="{shape}" />\n' if one_colour else android_gradient(
        shape,
        'android:type="linear" android:startX="38" android:startY="93" android:endX="56" android:endY="26"',
        (0, "#00" + FLARE[1:]), (0.42, FLARE), (0.7, FLARE), (1, GLOW),
    )
    parts += f'        <path android:fillColor="{lamp_colour}" android:pathData="{ring(*LAMP, LAMP_RADIUS)}" />\n'
    return (
        f'    <group android:scaleX="{scale}" android:scaleY="{scale}" android:translateX="{x:.2f}" '
        f'android:translateY="{top:.2f}">\n{parts}    </group>\n'
    )


# ---- Files ----


def png(svg, target, width):
    """An opaque PNG without metadata. Apple does not accept a transparent icon."""
    with tempfile.TemporaryDirectory() as folder:
        source, raw = Path(folder, "in.svg"), Path(folder, "out.png")
        source.write_text(svg)
        subprocess.run(["rsvg-convert", "-w", str(width), source, "-o", raw], check=True)
        subprocess.run(["magick", raw, "-alpha", "off", "-strip", f"PNG24:{target}"], check=True)


def main():
    (IMAGES / "banner.svg").write_text(banner())
    (IMAGES / "logo.svg").write_text(app_icon(256, 2.3, 58))
    (IMAGES / "journey.svg").write_text(journey())
    png(social_preview(), IMAGES / "social-preview.png", 1280)
    png(app_icon(1024, 9.2), ASSETS / "AppIcon.appiconset/icon.png", 1024)
    (ASSETS / "Mark.imageset").mkdir(exist_ok=True)
    (ASSETS / "Mark.imageset/mark.svg").write_text(app_mark())
    (ASSETS / "Mark.imageset/Contents.json").write_text(
        '{\n  "images" : [ { "filename" : "mark.svg", "idiom" : "universal" } ],\n'
        '  "info" : { "author" : "xcode", "version" : 1 },\n'
        '  "properties" : { "preserves-vector-representation" : true }\n}\n'
    )
    sky = android_gradient(
        "M0,0H108V108H0Z",
        'android:type="linear" android:startX="54" android:startY="0" android:endX="54" android:endY="108"',
        (0, NIGHT), (1, DUSK),
    )
    # A launcher can cut the icon to a circle, so the mark stays in the middle. A notification has no edge to lose.
    for file, size, comment, body in (
        ("ic_flare_background", 108, "The night sky.", sky),
        ("ic_flare_foreground", 108, "The mark: a flare that bends into an f, and a link between two phones.", android_mark(0.74, False)),
        ("ic_flare_monochrome", 108, "The mark in one colour. Android paints it.", android_mark(0.74, True)),
        ("ic_notification", 24, "The mark in one colour, for the status bar.", android_mark(1.3, True)),
    ):
        (DRAWABLES / f"{file}.xml").write_text(android(size, comment, body))


if __name__ == "__main__":
    main()
