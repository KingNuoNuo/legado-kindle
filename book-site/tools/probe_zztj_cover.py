# -*- coding: utf-8 -*-
import os, paramiko
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd, timeout=60):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:100]); print((out + err).strip()[:1000])
run("curl -s -m 15 --get --data-urlencode 'title=资治通鉴' --data-urlencode 'limit=5' --data-urlencode 'fields=cover_i,title,author_name' 'https://openlibrary.org/search.json'")
run("curl -s -m 15 --get --data-urlencode 'title=資治通鑑' --data-urlencode 'limit=5' --data-urlencode 'fields=cover_i,title,author_name' 'https://openlibrary.org/search.json'")
run("curl -s -m 15 --get --data-urlencode 'term=资治通鉴' --data-urlencode 'entity=ebook' --data-urlencode 'limit=5' 'https://itunes.apple.com/search' | head -c 700")
run("curl -s -m 15 -o /dev/null -w 'googlebooks_zh:%{http_code}\\n' --get --data-urlencode 'q=intitle:资治通鉴' --data-urlencode 'maxResults=3' 'https://www.googleapis.com/books/v1/volumes'")
run("curl -s -m 15 --get --data-urlencode 'q=资治通鉴' --data-urlencode 'limit=3' --data-urlencode 'fields=cover_i,title' 'https://openlibrary.org/search.json'")
# download fetched covers for visual check
sftp = c.open_sftp()
for bid in (8, 12, 21, 28):
    try:
        sftp.get("/opt/shiye/data/covers/%d.jpg" % bid, os.path.join(ROOT, "deploy", "cover_%d.jpg" % bid))
        print("got cover", bid, os.path.getsize(os.path.join(ROOT, "deploy", "cover_%d.jpg" % bid)))
    except Exception as e:
        print("fail", bid, e)
sftp.close(); c.close()
