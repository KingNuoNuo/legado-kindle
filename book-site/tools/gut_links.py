import re, sys, urllib.request, html
url = "https://www.gutenberg.org/ebooks/23962"
req = urllib.request.Request(url, headers={"User-Agent":"Mozilla/5.0"})
h = urllib.request.urlopen(req, timeout=30).read().decode("utf-8","replace")
links = re.findall(r'href="([^"]+)"', h)
for l in links:
    if any(k in l.lower() for k in ("epub", "kindle", "mobi", "azw", ".txt", "html")):
        print(l)
