from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ORANGE = "#d9501c"
SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><mask id="m"><path fill="#fff" d="M0 0h64v64H0z"/>'
    '<path d="M4 27.500H60" stroke="#000" stroke-width="3.600"/></mask>'
    '<g mask="url(#m)" fill="{0}"><path d="M13 27.500a19 19 0 1 1 38 0z"/>'
    '<path d="M13 32.500H51L32 58z" stroke="{0}" stroke-width="6" stroke-linejoin="round"/></g></svg>\n'
)


def picture(size):
    big = max(size * 8, 512)
    scale = big / 64
    mask = Image.new("L", (big, big), 0)
    pen = ImageDraw.Draw(mask)
    cone = [(13, 32.5), (51, 32.5), (32, 58)]
    pen.polygon([(x * scale, y * scale) for x, y in cone], fill=255)
    for (ax, ay), (bx, by) in zip(cone, cone[1:] + cone[:1]):
        pen.line((ax * scale, ay * scale, bx * scale, by * scale), fill=255, width=round(6 * scale))
        for x, y in ((ax, ay), (bx, by)):
            pen.ellipse([(x - 3) * scale, (y - 3) * scale, (x + 3) * scale, (y + 3) * scale], fill=255)
    pen.pieslice([13 * scale, 8.5 * scale, 51 * scale, 46.5 * scale], 180, 360, fill=255)
    pen.rectangle([0, 25.7 * scale, big, 29.3 * scale], fill=0)
    image = Image.new("RGBA", (big, big), ORANGE)
    image.putalpha(mask)
    return image.resize((size, size), Image.LANCZOS)


sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
pictures = [picture(size) for size in sizes]
pictures[-1].save(ROOT / "crates/app/assets/vibesert.ico", append_images=pictures[:-1], sizes=[(size, size) for size in sizes])
picture(512).save(ROOT / "docs/logo.png")
(ROOT / "docs/logo.svg").write_text(SVG.format(ORANGE), newline="\n")
(ROOT / "crates/app/assets/icons/logo.svg").write_text(SVG.format("#000"), newline="\n")
