# -*- coding: utf-8 -*-
import os, paramiko, json
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd, timeout=60):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    return (out + err).strip()
for term in ["资治通鉴 司马光", "资治通鉴"]:
    raw = run("curl -s -m 15 --get --data-urlencode 'term=%s' --data-urlencode 'entity=ebook' --data-urlencode 'limit=6' 'https://itunes.apple.com/search'" % term)
    try:
        d = json.loads(raw)
        print("term:", term, "count", d.get("resultCount"))
        for it in d.get("results", []):
            print("  ", it.get("trackName"), "|", it.get("artistName"), "|", it.get("artworkUrl100", "")[-40:])
    except Exception as e:
        print("parse fail", term, raw[:200])
c.close()
