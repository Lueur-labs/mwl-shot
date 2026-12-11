"""Génère mockups/exemple-capture.png : un exemple de capture d'écran (faux bureau macOS 1280x800)."""

from PIL import Image, ImageDraw, ImageFont

W, H = 1280, 800
img = Image.new("RGB", (W, H))
d = ImageDraw.Draw(img)


def font(size):
    return ImageFont.load_default(size=size)


top, bottom = (58, 110, 165), (123, 94, 167)
for yy in range(H):
    t = yy / H
    c = tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
    d.line([(0, yy), (W, yy)], fill=c)

d.rectangle([0, 0, W, 24], fill=(245, 245, 245))
d.ellipse([12, 7, 22, 17], fill=(60, 60, 60))
for i in range(4):
    d.rounded_rectangle([36 + i * 56, 8, 36 + i * 56 + 40, 16], radius=4, fill=(90, 90, 90))


def fake_window(x, y, w, h, title):
    d.rounded_rectangle([x, y, x + w, y + h], radius=8, fill=(250, 250, 250), outline=(180, 180, 180))
    d.rectangle([x, y, x + w, y + 22], fill=(228, 228, 228))
    for i, color in enumerate(((255, 95, 87), (254, 188, 46), (40, 200, 64))):
        cx, cy, r = x + 14 + i * 16, y + 11, 5
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
    f = font(13)
    d.text((x + 66, y + 5), title, font=f, fill=(60, 60, 60))
    for j in range(6):
        d.rounded_rectangle([x + 16, y + 34 + j * 22, x + w - 24 - (j % 3) * 60, y + 43 + j * 22],
                            radius=4, fill=(210, 210, 210))


fake_window(60, 60, 520, 420, "Notes — réunion projet")
fake_window(640, 140, 560, 520, "Rapport.pdf")
fake_window(120, 540, 420, 200, "Musique")

img.save("mockups/exemple-capture.png")
print("exemple-capture.png généré", img.size)
