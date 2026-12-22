import re, os
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
def printable_strings(p, minlen=4):
    d = open(p,'rb').read()
    return [m.group().decode('ascii','replace') for m in re.finditer(rb'[\x20-\x7e]{%d,}' % minlen, d)]
for f in ['kindle-worker','kindle-legado','kindle-mobi','kindle-pages']:
    p = os.path.join(root, f)
    strs = printable_strings(p)
    print('=====', f, 'strings', len(strs))
    kws = re.compile(r'epub|mobi|jsoup|html5ever|scraper|encoding_rs|quick-xml|reader-core|reader_core|chardet|umd|palm|pdf|docx|doc_parser|document|extract|rbook|zip|epub_parser|html_to_text|book_parser|parse_book', re.I)
    hits = []
    for s in strs:
        if kws.search(s) and len(s) < 400:
            hits.append(s)
    seen = set(); out = []
    for h in hits:
        if h not in seen:
            seen.add(h); out.append(h)
    for h in out[:120]: print(' ', h[:220])
