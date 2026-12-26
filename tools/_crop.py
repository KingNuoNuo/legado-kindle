from PIL import Image
im = Image.open(r'D:/deepseek/legado-kindle/design/real-device-effective.png')
im.crop((420, 750, 1272, 1600)).save(r'D:/deepseek/legado-kindle/design/_crop_popup.png')
print('ok')
