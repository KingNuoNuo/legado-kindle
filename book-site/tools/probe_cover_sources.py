# -*- coding: utf-8 -*-
import os, paramiko
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=60)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:90]); print((out + err).strip()[:900])
run("curl -sL -m 15 -o /dev/null -w 'ol_cover_follow:%{http_code} %{size_download} %{content_type}\\n' 'https://covers.openlibrary.org/b/id/8739161-L.jpg'")
run("curl -s -m 15 --get --data-urlencode 'title=史记' --data-urlencode 'author=司马迁' --data-urlencode 'limit=3' --data-urlencode 'fields=cover_i,title,author_name' 'https://openlibrary.org/search.json' | head -c 500")
echo
run("curl -s -m 15 --get --data-urlencode 'title=资治通鉴' --data-urlencode 'limit=3' --data-urlencode 'fields=cover_i,title,author_name' 'https://openlibrary.org/search.json' | head -c 500")
echo
run("curl -s -m 15 --get --data-urlencode 'title=道德经' --data-urlencode 'limit=3' --data-urlencode 'fields=cover_i,title,author_name' 'https://openlibrary.org/search.json' | head -c 500")
echo
run("curl -s -m 15 -o /dev/null -w 'itunes:%{http_code} %{time_total}\\n' 'https://itunes.apple.com/search?term=pride+and+prejudice&entity=ebook&limit=1'")
run("curl -s -m 15 -o /dev/null -w 'gutenberg_cover_7337:%{http_code} %{size_download}\\n' 'https://www.gutenberg.org/cache/epub/7337/pg7337.cover.medium.jpg'")
c.close()
