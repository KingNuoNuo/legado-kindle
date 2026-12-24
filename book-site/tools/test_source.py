# -*- coding: utf-8 -*-
import urllib.request, urllib.parse, json, sys, re
from bs4 import BeautifulSoup
BASE = "http://127.0.0.1:18080"
def get(path):
    with urllib.request.urlopen(BASE + path, timeout=20) as r:
        return r.read().decode("utf-8", "replace")

src = json.loads(get("/source.json"))
print("source.json ok:", src["bookSourceName"], "| url:", src["bookSourceUrl"], "| searchUrl:", src["searchUrl"])
print("rules:", sorted(src["ruleSearch"].keys()), "| toc:", sorted(src["ruleToc"].keys()))

# 1) search
soup = BeautifulSoup(get("/search?q=" + urllib.parse.quote("红楼梦")), "html.parser")
items = soup.select(".book-item")
print("search bookList count:", len(items))
it = items[0]
book_url = it.select_one("a")["href"]
print("  bookUrl:", book_url, "| name:", it.select_one(".book-title").get_text(strip=True), "| author:", it.select_one(".book-author").get_text(strip=True), "| kind:", it.select_one(".book-kind").get_text(strip=True), "| cover:", it.select_one("img")["data-cover"], "| intro:", it.select_one(".book-intro").get_text(strip=True)[:20])

# 2) book info + toc
soup = BeautifulSoup(get(book_url), "html.parser")
print("book info: name:", soup.select_one(".book-title").get_text(strip=True), "| author:", soup.select_one(".book-author").get_text(strip=True), "| kind:", soup.select_one(".book-kind").get_text(strip=True), "| intro:", soup.select_one(".book-intro").get_text(strip=True)[:20], "| cover:", soup.select_one(".book-cover")["data-cover"])
chs = soup.select(".chapter-item")
print("toc chapterList count:", len(chs), "| first:", chs[0].select_one(".chapter-name").get_text(strip=True), "->", chs[0].get("href"), "| last:", chs[-1].select_one(".chapter-name").get_text(strip=True), "->", chs[-1].get("href"))

# 3) content
ch_url = chs[0].get("href")
soup = BeautifulSoup(get(ch_url), "html.parser")
content = soup.select_one("#content")
print("content id=content found:", content is not None, "| len html:", len(content.decode_contents()) if content else 0, "| text head:", content.get_text(strip=True)[:40] if content else "")

# 4) explore (category)
soup = BeautifulSoup(get("/category/" + urllib.parse.quote("古典文学")), "html.parser")
print("explore category bookList count:", len(soup.select(".book-item")))

# 5) search by content keyword
soup = BeautifulSoup(get("/search?q=" + urllib.parse.quote("子曰")), "html.parser")
its = soup.select(".book-item")
print("fulltext search '子曰' count:", len(its), "| first:", its[0].select_one(".book-title").get_text(strip=True) if its else None, "| hit:", its[0].select_one(".book-hit").get_text(strip=True) if its and its[0].select_one(".book-hit") else None)
