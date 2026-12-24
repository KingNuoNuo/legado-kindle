import re, sys, urllib.request, json, html
def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent":"Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", "replace")

out = {}
for key, url in [("zh", "https://www.gutenberg.org/ebooks/search/?query=l.zh&submit_search=Go%21"),
                 ("zh2", "https://www.gutenberg.org/ebooks/search/?query=chinese+language&submit_search=Go%21"),
                 ("pop", "https://www.gutenberg.org/ebooks/search/?sort_order=downloads&submit_search=Go%21")]:
    try:
        h = fetch(url)
    except Exception as e:
        out[key] = str(e); continue
    items = re.findall(r'<li class="booklink">.*?href="/ebooks/(\d+)".*?class="title">(.*?)</span>.*?class="subtitle">(.*?)</span>', h, re.S)
    out[key] = [(i, html.unescape(t).strip(), html.unescape(a).strip()) for i,t,a in items][:25]
print(json.dumps(out, ensure_ascii=False, indent=1))
