# -*- coding: utf-8 -*-
import os, paramiko, urllib.request, urllib.parse, json, re
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
sftp = c.open_sftp(); sftp.put(os.path.join(ROOT, "deploy", "bookd-linux"), "/opt/shiye/bookd.new"); sftp.close()
stdin, stdout, stderr = c.exec_command("chmod +x /opt/shiye/bookd.new && sudo systemctl stop shiye && mv /opt/shiye/bookd.new /opt/shiye/bookd && sudo systemctl start shiye && sleep 1 && systemctl is-active shiye", timeout=60)
print("deploy:", (stdout.read().decode() + stderr.read().decode()).strip())
c.close()

BASE = "http://40.233.123.183:18080"
body = urllib.request.urlopen(BASE + "/category/" + urllib.parse.quote("经史子集") + "?page=1", timeout=20).read().decode("utf-8", "replace")
covers = re.findall(r'data-cover="([^"]+)"', body)
print("category data-cover:", covers[:6])

def req(url, timeout=60):
    try:
        with urllib.request.urlopen(url, timeout=timeout) as r:
            return r.status, r.headers.get("Content-Type"), r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("Content-Type"), e.read()

st, ct, b = req("http://10.0.0.147:1122/exploreBooks?source=" + urllib.parse.quote(BASE, safe="") + "&url=" + urllib.parse.quote("/category/经史子集?page={{page}}", safe="") + "&page=1")
d = json.loads(b); arr = d.get("data") or []
print("kindle explore covers:", [(x.get("name"), x.get("coverUrl")) for x in arr[:4]])
cu = next((x.get("coverUrl") for x in arr if "史记" in x.get("name", "")), "")
if cu:
    st, ct, b = req("http://10.0.0.147:1122/image?url=" + urllib.parse.quote(cu, safe=""))
    print("kindle fetch versioned cover:", st, ct, len(b))
