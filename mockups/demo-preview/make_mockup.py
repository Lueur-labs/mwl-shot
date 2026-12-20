"""Maquette théorique du parcours de démo mwl-shot — 960x600 par scène."""
import imageio.v3 as iio
import numpy as np
from PIL import Image, ImageDraw, ImageFont

W, H = 960, 600
BARRE = 34
ACCENT = (77, 163, 255)
Sombre = (28, 28, 30)

def font(size, bold=False):
    p = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    try: return ImageFont.truetype(p, size)
    except Exception: return ImageFont.load_default(size=size)

def wallpaper():
    """Fond façon macOS Sequoia."""
    img = Image.new("RGB", (W, H))
    d = ImageDraw.Draw(img)
    top, mid, bot = (64, 89, 160), (140, 110, 180), (216, 150, 120)
    for yy in range(H):
        if yy < H//2:
            t = yy / (H//2)
            c = tuple(int(top[i] + (mid[i]-top[i])*t) for i in range(3))
        else:
            t = (yy - H//2) / (H//2)
            c = tuple(int(mid[i] + (bot[i]-mid[i])*t) for i in range(3))
        d.line([(0, yy), (W, yy)], fill=c)
    # halos
    for cx, cy, r, col in ((200, 120, 260, (255,255,255)), (760, 480, 300, (255,220,180))):
        halo = Image.new("RGBA", (W, H), (0,0,0,0))
        dh = ImageDraw.Draw(halo)
        dh.ellipse([cx-r, cy-r, cx+r, cy+r], fill=col + (60,))
        img = Image.alpha_composite(img.convert("RGBA"), halo).convert("RGB")
    return img

def barre_menu(img, app_ouverte=False):
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, W, BARRE], fill=(245, 245, 247, 235))
    d.text((16, 9), "", font=font(15, True), fill=(40, 40, 40))
    # icône pomme simulée
    d.ellipse([14, 10, 26, 24], fill=(60, 60, 60))
    d.text((38, 9), "mwl-shot", font=font(13, True), fill=(40, 40, 40))
    d.text((130, 9), "Fichier   Édition   Capture", font=font(13), fill=(60, 60, 60))
    # côté droit : icônes système + icône tray mwl-shot
    x = W - 300
    for i in range(3):
        d.rounded_rectangle([x, 9, x+18, 25], radius=4, outline=(80,80,80))
        x += 28
    # icône tray mwl-shot (appareil photo stylisé)
    tx = x + 6
    d.rounded_rectangle([tx, 7, tx+22, 27], radius=5, fill=Sombre if not app_ouverte else ACCENT)
    d.ellipse([tx+8, 13, tx+14, 21], outline=(255,255,255), width=2)
    d.text((W - 60, 9), "12:34", font=font(13), fill=(60, 60, 60))
    return img, tx + 11

def fenetre(img, x, y, w, h, titre, highlight=False):
    d = ImageDraw.Draw(img)
    ombre = Image.new("RGBA", (W, H), (0,0,0,0))
    do = ImageDraw.Draw(ombre)
    do.rounded_rectangle([x+6, y+10, x+w+6, y+h+10], radius=12, fill=(0,0,0,80))
    img.paste(Image.alpha_composite(img.convert("RGBA"), ombre).convert("RGB"), (0,0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([x, y, x+w, y+h], radius=12, fill=(250, 250, 252), outline=(200,200,205))
    d.rectangle([x, y, x+w, y+26], fill=(232, 232, 236))
    for i, c in enumerate(((255,95,87),(254,188,46),(40,200,64))):
        d.ellipse([x+12+i*16, y+8, x+20+i*16, y+18], fill=c)
    d.text((x+64, y+6), titre, font=font(12, True), fill=(70,70,70))
    for j in range(6):
        lw = w - 40 - (j % 3) * 60
        d.rounded_rectangle([x+20, y+40+j*24, x+20+lw, y+50+j*24], radius=4, fill=(222, 222, 228))
    if highlight:
        d.rounded_rectangle([x-4, y-4, x+w+4, y+h+4], radius=14, outline=ACCENT, width=4)
    return img

def menu_tray(img, cx, items, actif=None):
    """Menu déroulant sous l'icône tray. cx = centre de l'icône."""
    d = ImageDraw.Draw(img)
    mw, mh = 300, 30 + len(items) * 30
    mx = min(max(cx - mw + 40, 8), W - mw - 8)
    my = BARRE + 4
    ombre = Image.new("RGBA", (W, H), (0,0,0,0))
    do = ImageDraw.Draw(ombre)
    do.rounded_rectangle([mx+4, my+6, mx+mw+4, my+mh+6], radius=10, fill=(0,0,0,90))
    img.paste(Image.alpha_composite(img.convert("RGBA"), ombre).convert("RGB"), (0,0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([mx, my, mx+mw, my+mh], radius=10, fill=(40, 40, 44, 245), outline=(255,255,255))
    for i, (label, sep) in enumerate(items):
        if sep:
            d.line([(mx+10, my+26+i*30), (mx+mw-10, my+26+i*30)], fill=(255,255,255), width=1)
            continue
        iy = my + 8 + i * 30
        if actif == label:
            d.rounded_rectangle([mx+5, iy-2, mx+mw-5, iy+24], radius=6, fill=ACCENT)
            d.text((mx+16, iy+2), label, font=font(14, True), fill=(255,255,255))
        else:
            d.text((mx+16, iy+2), label, font=font(14), fill=(235, 235, 240))
    return img

def voile_selection(img, x, y, w, h, trace=False):
    d = ImageDraw.Draw(img)
    v = Image.new("RGBA", (W, H), (0,0,0,0))
    dv = ImageDraw.Draw(v)
    dv.rectangle([0, 0, W, y], fill=(110, 118, 130, 90))
    dv.rectangle([0, y+h, W, H], fill=(110, 118, 130, 90))
    dv.rectangle([0, y, x, y+h], fill=(110, 118, 130, 90))
    dv.rectangle([x+w, y, W, y+h], fill=(110, 118, 130, 90))
    img.paste(Image.alpha_composite(img.convert("RGBA"), v).convert("RGB"), (0,0))
    d = ImageDraw.Draw(img)
    dash, gap = 16, 12
    cx = x
    while cx < x+w:
        d.line([(cx, y), (min(cx+dash, x+w), y)], fill=(255,255,255), width=3)
        d.line([(cx, y+h), (min(cx+dash, x+w), y+h)], fill=(255,255,255), width=3)
        cx += dash+gap
    cy = y
    while cy < y+h:
        d.line([(x, cy), (x, min(cy+dash, y+h))], fill=(255,255,255), width=3)
        d.line([(x+w, cy), (x+w, min(cy+dash, y+h))], fill=(255,255,255), width=3)
        cy += dash+gap
    # étiquette dimensions
    label = f"{w} × {h} px"
    f = font(15, True)
    tw = d.textlength(label, font=f)
    d.rounded_rectangle([x+w//2-tw/2-12, y+h+12, x+w//2+tw/2+12, y+h+40], radius=8, fill=Sombre)
    d.text((x+w//2-tw/2, y+h+18), label, font=f, fill=(245,245,247))
    return img

def barre_outils(img, actif="sélection"):
    d = ImageDraw.Draw(img)
    labels = [("Sélection", "sélection"), ("Fenêtre", "fenêtre"), ("Écran", "écran")]
    bw = [110, 100, 90]
    tb_w = sum(bw) + 90
    tb_h = 44
    tx = W//2 - tb_w//2
    ty = H - 80
    d.rounded_rectangle([tx, ty, tx+tb_w, ty+tb_h], radius=12, fill=Sombre, outline=(255,255,255), width=1)
    bx = tx + 14
    for (label, key), w in zip(labels, bw):
        if actif == key:
            d.rounded_rectangle([bx, ty+7, bx+w, ty+tb_h-7], radius=8, fill=ACCENT)
            d.text((bx+14, ty+14), label, font=font(14, True), fill=(255,255,255))
        else:
            d.text((bx+14, ty+14), label, font=font(14), fill=(220,220,225))
        bx += w + 10
    d.line([(bx, ty+10), (bx, ty+tb_h-10)], fill=(255,255,255), width=1)
    d.text((bx+16, ty+14), "Capturer", font=font(14, True), fill=ACCENT)
    return img

def legende(img, text):
    d = ImageDraw.Draw(img)
    f = font(19, True)
    tw = d.textlength(text, font=f)
    d.rectangle([0, H-46, W, H], fill=(17, 17, 17))
    d.text(((W-tw)/2, H-36), text, font=f, fill=(255,255,255))
    return img

scenes = []

# 1. Bureau + barre de menu + icône tray
s = wallpaper()
s, tray_cx = barre_menu(s)
s = fenetre(s, 70, 90, 340, 380, "Notes")
s = fenetre(s, 450, 70, 420, 420, "Rapport.pdf")
s = fenetre(s, 180, 500, 300, 80, "Musique")
s = legende(s, "mwl-shot vit dans la barre de menu macOS")
scenes.append(s)

# 2. Menu tray ouvert avec les 3 choix
s = wallpaper()
s, tray_cx = barre_menu(s, app_ouverte=True)
s = fenetre(s, 70, 90, 340, 380, "Notes")
s = fenetre(s, 450, 70, 420, 420, "Rapport.pdf")
s = menu_tray(s, tray_cx, [
    ("Capturer l'écran", False),
    ("Capturer la fenêtre au premier plan", False),
    ("Capturer une sélection", True),
    ("", True),
    ("Réglages…", False),
    ("Quitter", False),
])
s = legende(s, "Clic sur l'icône : 3 types de capture au choix")
scenes.append(s)

# 3. Mode Fenêtre : fenêtre surlignée
s = wallpaper()
s, _ = barre_menu(s)
s = fenetre(s, 70, 90, 340, 380, "Notes")
s = fenetre(s, 450, 70, 420, 420, "Rapport.pdf", highlight=True)
s = fenetre(s, 180, 500, 300, 80, "Musique")
s = barre_outils(s, actif="fenêtre")
s = legende(s, "Mode Fenêtre : la fenêtre au premier plan est détectée")
scenes.append(s)

# 4. Mode Sélection : zone tracée
s = wallpaper()
s, _ = barre_menu(s)
s = fenetre(s, 70, 90, 340, 380, "Notes")
s = fenetre(s, 450, 70, 420, 420, "Rapport.pdf")
s = fenetre(s, 180, 500, 300, 80, "Musique")
s = voile_selection(s, 300, 180, 420, 260)
s = barre_outils(s, actif="sélection")
s = legende(s, "Mode Sélection : trace une zone à l'écran (420 × 260 px)")
scenes.append(s)

# 5. Résultat : capture affichée + notification
s = wallpaper()
s, _ = barre_menu(s)
# fenêtre Aperçu avec la capture
s = fenetre(s, 230, 90, 500, 400, "Aperçu — capture-2026-12-20.png")
d = ImageDraw.Draw(s)
d.rounded_rectangle([250, 130, 710, 460], radius=6, fill=(60, 60, 66))
d.rectangle([250, 130, 710, 460], outline=(120,120,128))
# contenu de la capture (mini bureau)
for j in range(5):
    d.rounded_rectangle([270, 150+j*30, 690-(j%3)*80, 168+j*30], radius=4, fill=(90, 90, 98))
# notification macOS en haut à droite
nx, ny, nw, nh = W-330, 50, 310, 64
d.rounded_rectangle([nx, ny, nx+nw, ny+nh], radius=14, fill=(245,245,247,235), outline=(200,200,205))
d.rounded_rectangle([nx+12, ny+12, nx+36, ny+36], radius=6, fill=Sombre)
d.text((nx+46, ny+10), "mwl-shot", font=font(13, True), fill=(40,40,40))
d.text((nx+46, ny+30), "Capture enregistrée et copiée", font=font(12), fill=(80,80,80))
d.text((nx+46, ny+44), "au presse-papiers (PNG).", font=font(12), fill=(80,80,80))
s = legende(s, "Résultat : PNG enregistré dans ~/Pictures/Captures-MCP")
scenes.append(s)

# GIF : 2,5 s par scène à 8 fps
frames = []
for sc in scenes:
    for _ in range(20):
        frames.append(np.array(sc))
# palette globale
contact = Image.new("RGB", (W*len(scenes), H))
for i, sc in enumerate(scenes):
    contact.paste(sc, (W*i, 0))
pal = contact.quantize(colors=128, method=Image.MEDIANCUT)
q = [f.quantize(palette=pal, dither=Image.FLOYDSTEINBERG) for f in [Image.fromarray(x) for x in frames]]
q[0].save("/tmp/mockup/demo-preview.gif", save_all=True, append_images=q[1:], duration=125, loop=0, optimize=True)
# planche d'aperçu (1 frame par scène)
contact.save("/tmp/mockup/demo-preview-planche.png")
for i, sc in enumerate(scenes):
    sc.save(f"/tmp/mockup/scene{i+1}.png")
import os
print("gif:", os.path.getsize("/tmp/mockup/demo-preview.gif"), "octets,", len(q), "frames")
print("planche:", os.path.getsize("/tmp/mockup/demo-preview-planche.png"), "octets")
