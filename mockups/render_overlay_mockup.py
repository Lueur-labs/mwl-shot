"""Génère mockups/overlay-capture.png : rendu de la maquette HTML (overlay de capture) en PNG."""

from PIL import Image, ImageDraw, ImageFont

W, H = 1280, 800
img = Image.new("RGB", (W, H))
d = ImageDraw.Draw(img)


def font(size, bold=False):
    return ImageFont.load_default(size=size)


# fond bureau macOS
top, bottom = (88, 120, 165), (140, 110, 180)
for yy in range(H):
    t = yy / H
    d.line([(0, yy), (W, yy)], fill=tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3)))

# barre de menu
d.rectangle([0, 0, W, 26], fill=(245, 245, 245))
d.text((14, 6), "Capture MCP   Fichier  Édition  Capture", font=font(13), fill=(60, 60, 60))
d.text((W - 60, 6), "12:34", font=font(13), fill=(60, 60, 60))


def fake_window(x, y, w, h, title):
    d.rounded_rectangle([x, y, x + w, y + h], radius=10, fill=(250, 250, 252), outline=(190, 190, 195))
    d.rectangle([x, y, x + w, y + 24], fill=(228, 228, 228))
    for i, color in enumerate(((255, 95, 87), (254, 188, 46), (40, 200, 64))):
        cx, cy, r = x + 14 + i * 16, y + 12, 5
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
    d.text((x + 64, y + 6), title, font=font(13), fill=(60, 60, 60))
    for j in range(5):
        d.rounded_rectangle([x + 16, y + 36 + j * 22, x + w - 24 - (j % 3) * 70, y + 45 + j * 22],
                            radius=4, fill=(215, 215, 220))


fake_window(90, 100, 380, 420, "Notes")
fake_window(560, 70, 590, 500, "Rapport.pdf")
fake_window(150, 560, 420, 180, "Musique")

# voile grisé hors sélection
sel = (384, 170, 530, 380)
veil = Image.new("RGBA", (W, H), (0, 0, 0, 0))
dv = ImageDraw.Draw(veil)
dv.rectangle([0, 0, W, sel[1]], fill=(120, 128, 140, 72))
dv.rectangle([0, sel[1] + sel[3], W, H], fill=(120, 128, 140, 72))
dv.rectangle([0, sel[1], sel[0], sel[1] + sel[3]], fill=(120, 128, 140, 72))
dv.rectangle([sel[0] + sel[2], sel[1], W, sel[1] + sel[3]], fill=(120, 128, 140, 72))
img.paste(veil, (0, 0), veil)
d = ImageDraw.Draw(img)

# contour pointillé long de la sélection
x, y, w, h = sel
dash, gap = 14, 10
cx = x
while cx < x + w:
    d.line([(cx, y), (min(cx + dash, x + w), y)], fill=(28, 28, 30), width=2)
    d.line([(cx, y + h), (min(cx + dash, x + w), y + h)], fill=(28, 28, 30), width=2)
    cx += dash + gap
cy = y
while cy < y + h:
    d.line([(x, cy), (x, min(cy + dash, y + h))], fill=(28, 28, 30), width=2)
    d.line([(x + w, cy), (x + w, min(cy + dash, y + h))], fill=(28, 28, 30), width=2)
    cy += dash + gap

# étiquette dimensions
d.rounded_rectangle([x + w // 2 - 55, y + h + 20, x + w // 2 + 55, y + h + 44], radius=6, fill=(28, 28, 30))
d.text((x + w // 2 - 42, y + h + 26), f"{w} × {h} px", font=font(13), fill=(245, 245, 247))

# barre d'outils
tb_x, tb_y, tb_h = x + w // 2 - 240, y + h + 58, 34
d.rounded_rectangle([tb_x, tb_y, tb_x + 480, tb_y + tb_h], radius=10, fill=(28, 28, 30),
                  outline=(255, 255, 255), width=1)


def tb_button(bx, label, active=False, accent=False, cancel=False):
    bw = 14 + len(label) * 7
    color = (77, 163, 255) if (active or accent) else ((255, 107, 107) if cancel else (216, 216, 220))
    if active:
        d.rounded_rectangle([bx, tb_y + 5, bx + bw, tb_y + tb_h - 5], radius=6, fill=(77, 163, 255, 60))
    d.text((bx + 7, tb_y + 10), label, font=font(12), fill=color)
    return bx + bw + 8


bx = tb_x + 8
bx = tb_button(bx, "Sélection", active=True)
bx = tb_button(bx, "Fenêtre")
bx = tb_button(bx, "Écran")
d.line([(bx, tb_y + 9), (bx, tb_y + tb_h - 9)], fill=(255, 255, 255), width=1)
bx += 12
bx = tb_button(bx, "Détection des zones")
d.ellipse([bx, tb_y + 10, bx + 26, tb_y + 25], fill=(52, 168, 83))
d.ellipse([bx + 13, tb_y + 12, bx + 25, tb_y + 24], fill=(255, 255, 255))
bx += 34
d.line([(bx, tb_y + 9), (bx, tb_y + tb_h - 9)], fill=(255, 255, 255), width=1)
bx += 12
bx = tb_button(bx, "✕", cancel=True)
bx = tb_button(bx, "Capturer", accent=True)

img.save("mockups/overlay-capture.png")
print("overlay-capture.png généré", img.size)
