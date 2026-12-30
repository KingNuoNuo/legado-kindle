"""从 Noto Sans SC 可变字体生成 400/500 静态字重，并子集化为 UI 字体 ui-font.ttf。

流程：
1. 用 fontTools.varLib.instancer 把 NotoSansSC-VF.ttf 固定为 wght=400 Regular / 500 Medium
   两个静态 TTF（缓存到 .mcode-work/fonts-noto/，不入库；换机器可用 LEGADO_NOTO_VF 指定源文件）。
2. 以 Regular(400) 为源，按界面源码字符 + GB2312 常用字子集化，写入各项目的 ui-font.ttf。
3. Medium(500) 同样子集化为 .mcode-work/fonts-noto/ui-font-500.ttf 备用（暂不入包）。
"""
import os, sys, shutil, glob
import unicodedata as _ud
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VF_SRC = os.environ.get('LEGADO_NOTO_VF') or r'C:\Windows\Fonts\NotoSansSC-VF.ttf'
STATIC_DIR = os.path.join(ROOT, '.mcode-work', 'fonts-noto')

# 静态字重缓存：(文件名, wght)
STATIC_WEIGHTS = [
    ('NotoSansSC-Regular-400.ttf', 400),
    ('NotoSansSC-Medium-500.ttf', 500),
]

# 400 Regular 作为默认 UI 字体，写入两个项目的 KPM 资产（只跟踪 legado-kindle-rs 那份）
OUTS_REGULAR = [
    os.path.join(ROOT, 'legado-kindle-rs', 'kpm', 'legado-kindle', 'assets', 'ui-font.ttf'),
    os.path.join(ROOT, 'yuedu-eink-rs', 'kpm', 'yuedu-eink', 'assets', 'ui-font.ttf'),
]
# 500 Medium 子集备用，暂不随包分发
OUT_MEDIUM = os.path.join(STATIC_DIR, 'ui-font-medium.ttf')

# 两个项目的源码都参与字符收集，保证同一份字体覆盖两边界面文案
SRC_ROOTS = [
    os.path.join(ROOT, 'legado-kindle-rs', 'src'),
    os.path.join(ROOT, 'yuedu-eink-rs', 'src'),
]


def ensure_static(vf_path, out_path, wght):
    """把可变字体固定到指定字重；缓存有效（新于源文件）则直接复用。"""
    if os.path.isfile(out_path) and (not os.path.isfile(vf_path) or os.path.getmtime(out_path) >= os.path.getmtime(vf_path)):
        return out_path
    if not os.path.isfile(vf_path):
        raise SystemExit('缺少可变字体源 %s，且缓存 %s 不存在' % (vf_path, out_path))
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    font = TTFont(vf_path)
    inst = instantiateVariableFont(font, {'wght': wght}, inplace=True, updateFontNames=True)
    inst.save(out_path)
    inst.close()
    print('instanced', os.path.basename(out_path), 'wght=%d' % wght, os.path.getsize(out_path), 'bytes')
    return out_path


def build_chars():
    text = ''
    src_glob = []
    for root in SRC_ROOTS:
        src_glob += sorted(glob.glob(os.path.join(root, '*.rs')))
        src_glob += sorted(glob.glob(os.path.join(root, '**', '*.rs'), recursive=True))
    for p in sorted(set(src_glob)):
        text += open(p, encoding='utf-8-sig').read()
    chars = set(text) | set(chr(c) for c in range(0x20, 0x7f))
    chars |= set('，。、；：？！“”‘’（）《》【】「」『』…·—－％％＋－×÷‹›→←↑↓℃')
    # 收全 GB2312 常用简体汉字（6763 字），避免界面动态中文缺字
    for _hi in range(0xB0, 0xF8):
        for _lo in range(0xA1, 0xFF):
            try:
                chars.add(bytes([_hi, _lo]).decode('gb2312'))
            except UnicodeDecodeError:
                pass
    # 去掉控制字符和 BOM 等不可见字符
    chars = {c for c in chars if ord(c) >= 0x20 and _ud.category(c)[0] != 'C'}
    return ''.join(sorted(chars))


def subset_ui(src_path, s, out_paths):
    opts = subset.Options()
    opts.name_IDs = ['*']
    opts.name_legacy = True
    opts.name_languages = ['*']
    opts.notdef_outline = True
    opts.recommended_glyphs = True
    font = TTFont(src_path)
    ss = subset.Subsetter(options=opts)
    ss.populate(text=s)
    ss.subset(font)
    # 先写第一份，其余路径复制同一份字节，确保各项目 ui-font.ttf 完全一致
    first = out_paths[0]
    os.makedirs(os.path.dirname(first), exist_ok=True)
    font.save(first)
    for out in out_paths[1:]:
        os.makedirs(os.path.dirname(out), exist_ok=True)
        shutil.copyfile(first, out)
    for out in out_paths:
        f2 = TTFont(out)
        cmap = f2.getBestCmap()
        missing = [c for c in s if ord(c) not in cmap and c not in ' \u3000']
        print('saved', out, os.path.getsize(out), 'bytes',
              '| weight', f2['OS/2'].usWeightClass, '| fvar', 'fvar' in f2,
              '| glyphs', len(f2.getGlyphOrder()), '| missing', len(missing))
        f2.close()


def main():
    os.makedirs(STATIC_DIR, exist_ok=True)
    statics = {}
    for name, wght in STATIC_WEIGHTS:
        statics[wght] = ensure_static(VF_SRC, os.path.join(STATIC_DIR, name), wght)
    s = build_chars()
    print('chars:', len(s))
    subset_ui(statics[400], s, OUTS_REGULAR)
    subset_ui(statics[500], s, [OUT_MEDIUM])


if __name__ == '__main__':
    main()
