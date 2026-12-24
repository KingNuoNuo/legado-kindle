# -*- coding: utf-8 -*-
import os, paramiko
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd, timeout=60):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:100]); print((out + err).strip()[:700])
run("curl -s -m 15 -A 'Mozilla/5.0 (compatible; ShiyeLibrary/1.0)' -o /tmp/g2701.jpg -w 'g2701:%{http_code} %{size_download} %{content_type} %{redirect_url}\\n' 'https://www.gutenberg.org/cache/epub/2701/pg2701.cover.medium.jpg'; file /tmp/g2701.jpg; head -c 100 /tmp/g2701.jpg | od -c | head -3")
run("python3 -c \"import sqlite3; db=sqlite3.connect('/opt/shiye/data/shiye.db'); print(db.execute('select id,title,source_url,cover_path from books where id in (21,29)').fetchall())\"")
c.close()
