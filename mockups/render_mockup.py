"""Rendu du mockup de l'app Capture MCP (fenêtre 520x640, thème du frontend Tauri)."""

from PIL import Image, ImageDraw, ImageFont

S = 2  # échelle 2x pour un PNG net
W, H = 520 * S, 640 * S

BG = (30, 30, 30)
PANEL = (42, 42, 42)
BORDER = (68, 68, 68)
TEXT = (238, 238, 238)
ACCENT_TEXT = (158, 203, 255)
BTN = (47, 111, 221)

img = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(img)


def font(size):
    return ImageFont.load_default(size=size * S)


def text(x, y, s, size, fill=TEXT):
    d.text((x * S, y * S), s, font=font(size), fill=fill)


def button(x, y, w, h, label, size=13, bg=BTN, fg=(255, 255, 255)):
    d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + h) * S], radius=6 * S, fill=bg)
    f = font(size)
    bb = d.textbbox((0, 0), label, font=f)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    d.text(((x + w / 2 - tw / 2) * S, (y + h / 2 - th / 2 - bb[1]) * S), label, font=f, fill=fg)


# --- Barre de titre façon macOS ---
d.rectangle([0, 0, W, 28 * S], fill=(45, 45, 45))
for i, color in enumerate(((255, 95, 87), (254, 188, 46), (40, 200, 64))):
    cx, cy, r = (18 + i * 18) * S, 14 * S, 6 * S
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
text(W / S / 2 - 30, 7, "Capture MCP", 12, fill=(200, 200, 200))

# --- Contenu (identique au frontend) ---
text(16, 38, "Capture MCP", 20)
button(16, 70, 132, 30, "Capturer l'écran")
button(156, 70, 152, 30, "Lister les fenêtres")

# Panneau liste des fenêtres
d.rounded_rectangle([16 * S, 112 * S, 504 * S, 262 * S], radius=4 * S, fill=PANEL)
rows = [
    ("Safari", "Page d'accueil — Mistral AI", 128),
    ("Terminal", "zsh — capture-mcp", 42),
    ("Code", "main.rs — capture-app", 87),
]
for i, (app, title, wid) in enumerate(rows):
    y = 122 + i * 44
    button(24, y, 62, 22, "Capturer", size=11)
    text(94, y + 3, f"{app} — {title} (id {wid})", 12)

# Statut
text(16, 272, "~/Pictures/Captures-MCP/capture-ecran-20260105-090703.png", 13, fill=ACCENT_TEXT)

# --- Aperçu : fausse capture d'écran (mini bureau macOS) ---
px, py, pw, ph = 16, 296, 488, 328
d.rectangle([px * S, py * S, (px + pw) * S, (py + ph) * S], outline=BORDER, width=S)

# dégradé fond d'écran
top, bottom = (58, 110, 165), (123, 94, 167)
for yy in range(ph):
    t = yy / ph
    c = tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
    d.line([(px * S, (py + yy) * S), ((px + pw) * S, (py + yy) * S)], fill=c)

# barre de menu
d.rectangle([px * S, py * S, (px + pw) * S, (py + 16) * S], fill=(245, 245, 245))
for i in range(4):
    d.rounded_rectangle(
        [(px + 8 + i * 34) * S, (py + 5) * S, (px + 8 + i * 34 + 22) * S, (py + 11) * S],
        radius=3 * S, fill=(90, 90, 90),
    )

# deux fausses fenêtres
def fake_window(x, y, w, h, title):
    d.rounded_rectangle([(px + x) * S, (py + y) * S, (px + x + w) * S, (py + y + h) * S],
                        radius=5 * S, fill=(250, 250, 250), outline=(180, 180, 180))
    d.rectangle([(px + x) * S, (py + y) * S, (px + x + w) * S, (py + y + 18) * S], fill=(228, 228, 228))
    for i, color in enumerate(((255, 95, 87), (254, 188, 46), (40, 200, 64))):
        cx, cy, r = (px + x + 10 + i * 12) * S, (py + y + 9) * S, 3.5 * S
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
    text(px + x + 44, py + y + 3, title, 10, fill=(60, 60, 60))
    for j in range(4):
        d.rounded_rectangle(
            [(px + x + 10) * S, (py + y + 26 + j * 14) * S,
             (px + x + w - 20 - j * 30) * S, (py + y + 33 + j * 14) * S],
            radius=2 * S, fill=(210, 210, 210),
        )


fake_window(24, 34, 250, 190, "Safari")
fake_window(292, 80, 172, 210, "Terminal")

img.save("mockups/app-mockup.png")
print("mockup généré : mockups/app-mockup.png", img.size)
