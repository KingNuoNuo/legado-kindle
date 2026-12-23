from PIL import Image
import os

d = os.path.dirname(os.path.abspath(__file__))
names = ["01-package", "02-device", "03-jailbreak", "04-install", "05-done", "06-unsupported"]
w, h = 562, 374
pad, gap = 20, 20
W = pad * 2 + w * 2 + gap
H = pad * 2 + h * 3 + gap * 2
ov = Image.new("RGB", (W, H), (218, 214, 204))
for i, n in enumerate(names):
    im = Image.open(os.path.join(d, n + ".png")).convert("RGB").resize((w, h), Image.LANCZOS)
    col, row = i % 2, i // 2
    ov.paste(im, (pad + col * (w + gap), pad + row * (h + gap)))
ov.save(os.path.join(d, "overview.png"), optimize=True)
print(W, H, os.path.getsize(os.path.join(d, "overview.png")))
