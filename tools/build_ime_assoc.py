#!/usr/bin/env python3
"""生成输入法中英文联想词库（随二进制内置，无需联网）。

输出（均为 UTF-8、LF）：
  legado-kindle-rs/assets/ime_zh_words.tsv   pinyin<TAB>中文词（按词频降序，用于拼音整词候选）
  legado-kindle-rs/assets/ime_zh_assoc.tsv   上文<TAB>后续词1,后续词2,...（按语料频次降序，中文词序联想）
  legado-kindle-rs/assets/ime_en_words.tsv   english word（按词频降序，用于英文前缀补全）
  legado-kindle-rs/assets/ime_en_assoc.tsv   前一个词<TAB>后续词1,...（英文下一个词预测）

数据来源（均为可再分发/署名许可）：
  1. FrequencyWords（Hermit Dave, MIT）
     https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/zh_cn/zh_cn_50k.txt
     https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/en/en_50k.txt
  2. Tatoeba 句子语料（CC BY 2.0 FR，https://tatoeba.org）
     https://downloads.tatoeba.org/exports/per_language/cmn/cmn_sentences.tsv.bz2
     https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences.tsv.bz2
  3. jieba 词典（MIT）https://raw.githubusercontent.com/fxsjy/jieba/master/jieba/dict.txt
     用于中文分词与补充常用词（建议与 FrequencyWords 合并使用）。
  4. 简繁转换复用项目已有 assets/t2s.raw；拼音由 pypinyin（MIT）生成。

用法：
  先把以上文件下到 .mcode-work/ime_assoc/，再执行
    python tools/build_ime_assoc.py
依赖：pypinyin（项目已有 .mcode-work/pydeps/pypinyin）。
"""
import bz2
import collections
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, '.mcode-work', 'pydeps'))
from pypinyin import lazy_pinyin, Style  # noqa: E402

BASE = os.path.join(ROOT, '.mcode-work', 'ime_assoc')
ASSET = os.path.join(ROOT, 'legado-kindle-rs', 'assets')

ZH_WORD_LIMIT = 25000
ZH_JIEBA_SUPPLEMENT = 5000
EN_WORD_LIMIT = 12000
ZH_ASSOC_SINGLE_TRIGGERS = 1200
ZH_ASSOC_WORD_TRIGGERS = 4200
ZH_ASSOC_PAIR_TRIGGERS = 1800
EN_ASSOC_TRIGGERS = 5000
MAX_CANDS = 6


# ---------- 简繁转换（读取 assets/t2s.raw，TCD4 格式） ----------
def load_t2s(path):
    raw = open(path, 'rb').read()
    pos = 0

    def u16():
        nonlocal pos
        v = int.from_bytes(raw[pos:pos + 2], 'big')
        pos += 2
        return v

    def u32():
        nonlocal pos
        v = int.from_bytes(raw[pos:pos + 4], 'big')
        pos += 4
        return v

    def units():
        nonlocal pos
        n = raw[pos]
        pos += 1
        s = raw[pos:pos + n * 2].decode('utf-16-be', errors='replace')
        pos += n * 2
        return s

    magic = u32()
    assert magic == 0x54434434, hex(magic)
    u16()
    n_single = u32()
    n_multi = u32()
    u32()
    single, multi = {}, {}
    for _ in range(n_single):
        k, v = units(), units()
        if k:
            single[k] = v
    for _ in range(n_multi):
        k, v = units(), units()
        if len(k) >= 2:
            multi[k] = v
    return single, multi


T2S_SINGLE, T2S_MULTI = load_t2s(os.path.join(ASSET, 't2s.raw'))
T2S_MAX = max((len(k) for k in T2S_MULTI), default=0)


def to_simp(text):
    out, i, n = [], 0, len(text)
    while i < n:
        hit = False
        for l in range(min(T2S_MAX, n - i), 1, -1):
            seg = text[i:i + l]
            if seg in T2S_MULTI:
                out.append(T2S_MULTI[seg])
                i += l
                hit = True
                break
        if hit:
            continue
        c = text[i]
        out.append(T2S_SINGLE.get(c, c))
        i += 1
    return ''.join(out)


CJK_ONLY = re.compile(r'^[\u4e00-\u9fff]+$')
CJK_RUN = re.compile(r'[\u4e00-\u9fff]+')


def load_zh_freq():
    m = {}
    for line in open(os.path.join(BASE, 'zh_cn_50k.txt'), encoding='utf-8'):
        p = line.rstrip('\n').split(' ')
        if len(p) != 2 or not p[1].isdigit():
            continue
        w = to_simp(p[0])
        if CJK_ONLY.fullmatch(w) and 1 <= len(w) <= 6:
            f = int(p[1])
            if f > m.get(w, 0):
                m[w] = f
    return sorted(m.items(), key=lambda x: -x[1])


def load_jieba():
    path = os.path.join(BASE, 'jieba_dict.txt')
    words = []
    if not os.path.exists(path):
        return words
    for line in open(path, encoding='utf-8', errors='replace'):
        p = line.split()
        if len(p) < 2:
            continue
        w, f = p[0], p[1]
        if CJK_ONLY.fullmatch(w) and 1 <= len(w) <= 6 and f.isdigit():
            words.append((w, int(f)))
    words.sort(key=lambda x: -x[1])
    return words


JIEBA_WORDS = load_jieba()


def build_zh_words(zh_sorted):
    words = [(w, f) for w, f in zh_sorted if 2 <= len(w) <= 6][:ZH_WORD_LIMIT]
    seen_words = {w for w, _ in words}
    extra = 0
    for w, f in JIEBA_WORDS:
        if len(w) < 2 or w in seen_words:
            continue
        if extra >= ZH_JIEBA_SUPPLEMENT:
            break
        seen_words.add(w)
        words.append((w, f))
        extra += 1
    lines = []
    seen = set()
    for w, _ in words:
        py = ''.join(lazy_pinyin(w, style=Style.NORMAL, errors='ignore')).lower()
        if not py or not py.isascii() or not py.isalpha():
            continue
        key = py + '\t' + w
        if key in seen:
            continue
        seen.add(key)
        lines.append(key)
    with open(os.path.join(ASSET, 'ime_zh_words.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(lines) + '\n')
    print('ime_zh_words.tsv:', len(lines), 'entries (jieba supplement=%d)' % extra)


def build_zh_assoc(zh_sorted):
    # 用 jieba 词典（回退高频词表）做最大正向匹配分词，避免把「你是/你给」切成词；单字始终可切
    vocab = {w for w, _ in JIEBA_WORDS if 2 <= len(w) <= 4}
    if not vocab:
        vocab = {w for w, _ in zh_sorted if 2 <= len(w) <= 4}
    bi = collections.Counter()
    ctx = collections.Counter()
    for line in bz2.open(os.path.join(BASE, 'cmn_sentences.tsv.bz2'), 'rt', encoding='utf-8'):
        parts = line.rstrip('\n').split('\t')
        if len(parts) < 3:
            continue
        text = to_simp(parts[2])
        toks = []
        for chunk in CJK_RUN.findall(text):
            i, n = 0, len(chunk)
            while i < n:
                matched = None
                for l in range(min(4, n - i), 1, -1):
                    w = chunk[i:i + l]
                    if w in vocab:
                        matched = w
                        break
                if not matched:
                    matched = chunk[i]
                toks.append(matched)
                i += len(matched)
        for a, b in zip(toks, toks[1:]):
            bi[(a, b)] += 1
        for a, b, c in zip(toks, toks[1:], toks[2:]):
            if 3 <= len(a) + len(b) <= 6:
                ctx[(a + b, c)] += 1

    # key -> Counter(candidate)
    table = collections.defaultdict(collections.Counter)

    # 按触发词分桶，避免反复扫描全表
    bi_by_a = collections.defaultdict(collections.Counter)
    for (a, b), c in bi.items():
        bi_by_a[a][b] += c
    ctx_by_a = collections.defaultdict(collections.Counter)
    for (a, b), c in ctx.items():
        ctx_by_a[a][b] += c

    # 单字触发：取最常见的单字
    single_triggers = []
    for a, cnt in bi_by_a.items():
        if len(a) != 1:
            continue
        cands = [(b, c) for b, c in cnt.items() if b != a and c >= 3]
        if cands:
            single_triggers.append((max(c for _, c in cands), a))
    single_triggers.sort(key=lambda x: -x[0])
    n_single = 0
    for _, a in single_triggers[:ZH_ASSOC_SINGLE_TRIGGERS]:
        table[a].update(bi_by_a[a])
        n_single += 1

    # 多字词触发：按每个触发词的最强搭配计数排序
    word_best = {}
    for a, cnt in bi_by_a.items():
        if 2 <= len(a) <= 6 and cnt:
            best = max((c for b, c in cnt.items() if b != a), default=0)
            if best >= 2:
                word_best[a] = best
    n_word = 0
    for a, _ in sorted(word_best.items(), key=lambda kv: -kv[1])[:ZH_ASSOC_WORD_TRIGGERS]:
        table[a].update(bi_by_a[a])
        n_word += 1

    # 双词上下文触发：如「今天天气」→「不错」
    pair_best = {}
    for a, cnt in ctx_by_a.items():
        if 3 <= len(a) <= 6 and cnt:
            best = max(cnt.values())
            if best >= 3:
                pair_best[a] = best
    n_pair = 0
    for a, _ in sorted(pair_best.items(), key=lambda kv: -kv[1])[:ZH_ASSOC_PAIR_TRIGGERS]:
        table[a].update(ctx_by_a[a])
        n_pair += 1

    lines = []
    total_cands = 0
    for trig, counter in sorted(table.items(), key=lambda kv: -sum(kv[1].values())):
        if not trig or len(trig) > 6:
            continue
        cands = [w for w, _ in counter.most_common(MAX_CANDS) if w and w != trig]
        if not cands:
            continue
        total_cands += len(cands)
        lines.append(trig + '\t' + ','.join(cands))
    with open(os.path.join(ASSET, 'ime_zh_assoc.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(lines) + '\n')
    print('ime_zh_assoc.tsv:', len(lines), 'triggers', total_cands, 'candidates',
          '(single=%d word=%d pair=%d)' % (n_single, n_word, n_pair))


def load_en_words():
    words, seen = [], set()
    for line in open(os.path.join(BASE, 'en_50k.txt'), encoding='utf-8'):
        p = line.rstrip('\n').split(' ')
        if len(p) != 2 or not p[1].isdigit():
            continue
        w = p[0]
        if re.fullmatch(r'[a-z]+', w) and 1 <= len(w) <= 20 and w not in seen:
            seen.add(w)
            words.append(w)
            if len(words) >= EN_WORD_LIMIT:
                break
    return words


CONTRACT = {
    "don't": "do not", "doesn't": "does not", "didn't": "did not",
    "can't": "can not", "won't": "will not", "isn't": "is not",
    "aren't": "are not", "wasn't": "was not", "weren't": "were not",
    "haven't": "have not", "hasn't": "has not", "hadn't": "had not",
    "i'm": "i am", "i've": "i have", "i'll": "i will", "i'd": "i would",
    "you're": "you are", "you've": "you have", "you'll": "you will",
    "we're": "we are", "we've": "we have", "they're": "they are",
    "they've": "they have", "it's": "it is", "that's": "that is",
    "there's": "there is", "he's": "he is", "she's": "she is",
    "what's": "what is", "who's": "who is", "let's": "let us",
}
EN_TOKEN = re.compile(r"[a-z]+(?:'[a-z]+)?")


def build_en(en_words):
    with open(os.path.join(ASSET, 'ime_en_words.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(en_words) + '\n')
    print('ime_en_words.tsv:', len(en_words), 'entries')

    en_set = set(en_words)
    pairs = collections.Counter()
    for line in bz2.open(os.path.join(BASE, 'eng_sentences.tsv.bz2'), 'rt', encoding='utf-8'):
        parts = line.rstrip('\n').split('\t')
        if len(parts) < 3:
            continue
        toks = []
        for m in EN_TOKEN.finditer(parts[2].lower()):
            t = m.group(0)
            if "'" in t:
                exp = CONTRACT.get(t)
                if not exp:
                    continue
                toks.extend(exp.split())
            elif t in en_set:
                toks.append(t)
        for a, b in zip(toks, toks[1:]):
            if a != b:
                pairs[(a, b)] += 1

    per_trigger = collections.defaultdict(list)
    for (a, b), c in pairs.items():
        per_trigger[a].append((b, c))
    scored = []
    for a, lst in per_trigger.items():
        if len(a) > 12:
            continue
        lst.sort(key=lambda x: -x[1])
        if lst[0][1] < 20:
            continue
        score = lst[0][1] * 3 + sum(c for _, c in lst[:MAX_CANDS])
        scored.append((score, a, lst))
    scored.sort(key=lambda x: -x[0])
    lines = []
    total_cands = 0
    for _, a, lst in scored[:EN_ASSOC_TRIGGERS]:
        cands = [b for b, _ in lst[:MAX_CANDS]]
        if not cands:
            continue
        total_cands += len(cands)
        lines.append(a + '\t' + ','.join(cands))
    with open(os.path.join(ASSET, 'ime_en_assoc.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(lines) + '\n')
    print('ime_en_assoc.tsv:', len(lines), 'triggers', total_cands, 'candidates')


def main():
    zh_sorted = load_zh_freq()
    build_zh_words(zh_sorted)
    build_zh_assoc(zh_sorted)
    en_words = load_en_words()
    build_en(en_words)
    for name in ['ime_zh_words.tsv', 'ime_zh_assoc.tsv', 'ime_en_words.tsv', 'ime_en_assoc.tsv']:
        p = os.path.join(ASSET, name)
        print(name, os.path.getsize(p), 'bytes')


if __name__ == '__main__':
    main()
