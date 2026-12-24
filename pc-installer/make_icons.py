from PIL import Image, ImageDraw
import os

d = os.path.join(os.path.dirname(os.path.abspath(__file__)), "src-tauri", "icons")
os.makedirs(d, exist_ok=True)
S = 512
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
dr = ImageDraw.Draw(im)
dr.rounded_rectangle([16, 16, S - 16, S - 16], radius=96, fill=(23, 22, 20, 255))
# book glyph
white = (247, 245, 240, 255)
dr.rounded_rectangle([140, 120, 372, 392], radius=18, outline=white, width=26)
dr.line([(140, 352), (372, 352)], fill=white, width=22)
dr.line([(196, 190), (320, 190)], fill=white, width=22)
dr.line([(196, 250), (300, 250)], fill=white, width=22)
dr.rounded_rectangle([108, 120, 150, 392], radius=14, fill=(23, 22, 20, 255), outline=white, width=26)
im.resize((256, 256), Image.LANCZOS).save(os.path.join(d, "icon.png"))
im.resize((128, 128), Image.LANCZOS).save(os.path.join(d, "128x128.png"))
im.resize((32, 32), Image.LANCZOS).save(os.path.join(d, "32x32.png"))
im.save(os.path.join(d, "icon.ico"), sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("icons ok", sorted(os.listdir(d)))
