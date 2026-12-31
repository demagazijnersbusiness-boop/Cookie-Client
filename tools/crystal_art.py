import sys
from PIL import Image, ImageEnhance, ImageFilter
import numpy as np

src = Image.open(sys.argv[1]).convert('RGBA')
W, H = src.size
sx, sy = W / 1092, H / 1092
# The reference is 16x15 pixel art; sample the middle of every cell.
cell, x0, y0 = 63.5, 38, 101
base = Image.new('RGBA', (16, 16), (0, 0, 0, 0))
for gy in range(15):
    for gx in range(16):
        p = src.getpixel((int((x0 + (gx + .5) * cell) * sx), int((y0 + (gy + .5) * cell) * sy)))
        if not (p[0] > 245 and p[1] > 245 and p[2] > 245):
            base.putpixel((gx, gy), p[:3] + (255,))

def big(im, n):
    return im.resize((n, n), Image.NEAREST)

def gold(im):
    a = np.array(im).astype(float)
    lum = a[..., :3] @ [0.3, 0.55, 0.15] / 255
    for i, (lo, hi) in enumerate([(120, 255), (70, 250), (10, 190)]):
        a[..., i] = np.clip(lo + (hi - lo) * (lum - 0.3) * 1.5, 0, 255)
    return Image.fromarray(a.astype(np.uint8), 'RGBA')

plus = gold(base)
icons, mod = 'assets/icons', 'mod/src/main/resources/assets/cookieclient'
big(base, 256).save(f'{icons}/cookie.png')
big(base, 256).save(f'{icons}/cookie-original.png')
big(plus, 256).save(f'{icons}/cookie-plus.png')
big(base, 256).save(f'{icons}/cookie.ico', sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
broken = Image.new('RGBA', (20, 18), (0, 0, 0, 0))
left, right = base.crop((0, 0, 8, 16)), base.crop((8, 0, 16, 16))
# A jagged crack: every third row bites one pixel further.
for y in range(16):
    bite = (y // 2) % 2
    for x in range(8 - bite):
        broken.putpixel((x, y + 2), left.getpixel((x, y)))
    for x in range(1 - bite, 8):
        broken.putpixel((12 + x, y), right.getpixel((x, y)))
broken.resize((400, 360), Image.NEAREST).save(f'{icons}/cookie-broken.png')
big(base, 96).save(f'{mod}/textures/logo.png')
big(plus, 96).save(f'{mod}/textures/logo_plus.png')
# The badge in front of names is drawn by hand: at text height the big picture turns to mush.
# l light, m middle, d dark, w shine.
BADGE = ["....w....",
         "...wld...",
         "...lmd...",
         ".w.lmd.w.",
         "wl.lmd.lm",
         "lmllmdlmd",
         ".lmlmdmd.",
         ".dmdmdmd.",
         "..ddddd.."]
for name, colours in [('badge', {'w': (255, 224, 250), 'l': (214, 165, 255), 'm': (160, 100, 235), 'd': (100, 56, 170)}),
                      ('badge_plus', {'w': (255, 252, 214), 'l': (255, 222, 90), 'm': (240, 170, 30), 'd': (168, 102, 8)})]:
    badge = Image.new('RGBA', (9, 9), (0, 0, 0, 0))
    for y, row in enumerate(BADGE):
        for x, key in enumerate(row):
            if key in colours:
                badge.putpixel((x, y), colours[key] + (255,))
    badge.save(f'{mod}/textures/font/{name}.png')
big(base, 256).save(f'{mod}/icon.png')

# Purple dusk version of the valley artwork.
art = np.array(Image.open(sys.argv[2]).convert('RGB')).astype(float)
lum = (art @ [0.3, 0.55, 0.15]) / 255
stops = [0, .25, .5, .75, 1]
colours = np.array([[10, 6, 22], [52, 22, 82], [122, 58, 160], [200, 130, 230], [255, 232, 255]])
mapped = np.stack([np.interp(lum, stops, colours[:, i]) for i in range(3)], -1)
out = Image.fromarray((mapped * .82 + art * .18).astype(np.uint8))
out.save('assets/art/hero.jpg', quality=90)
out.resize((1280, 720)).filter(ImageFilter.GaussianBlur(3)).save(f'{mod}/textures/art.jpg', quality=88)
