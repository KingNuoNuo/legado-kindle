# -*- coding: utf-8 -*-
import os, sys, json, secrets, string, hashlib, time, urllib.request, paramiko

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOST = "40.233.123.183"; USER = "ubuntu"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()

# 1) generate strong random password
alphabet = string.ascii_letters + string.digits + "!@#$%^&*()-_=+"
while True:
    pwd = "".join(secrets.choice(alphabet) for _ in range(20))
    if any(c.islower() for c in pwd) and any(c.isupper() for c in pwd) and any(c.isdigit() for c in pwd) and any(c in "!@#$%^&*()-_=+" for c in pwd):
        break

# 2) same hash scheme as Go: hex(salt16) + "$" + hex(sha256 iterated 40000 starting from sha256(salt+pw))
salt = os.urandom(16)
h = hashlib.sha256(salt + pwd.encode()).digest()
for _ in range(40000):
    h = hashlib.sha256(h).digest()
stored = salt.hex() + "$" + h.hex()

c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(HOST, username=USER, password=PW, timeout=20, look_for_keys=False, allow_agent=False)
sftp = c.open_sftp()

def run(cmd, check=True):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=60)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    code = stdout.channel.recv_exit_status()
    print("$", cmd[:80], "->", (out + err).strip()[:400])
    if check and code != 0: raise RuntimeError("cmd failed: " + cmd)
    return out

update_py = """import sqlite3, sys
db = sqlite3.connect('/opt/shiye/data/shiye.db')
cur = db.cursor()
cur.execute("UPDATE users SET password_hash=? WHERE username='admin'", (sys.argv[1],))
cur.execute("DELETE FROM sessions WHERE user_id=(SELECT id FROM users WHERE username='admin')")
db.commit()
print('rows updated:', cur.rowcount)
"""
with sftp.open("/tmp/update_admin.py", "w") as f: f.write(update_py)
run("python3 /tmp/update_admin.py " + "'" + stored + "'")
run("rm -f /tmp/update_admin.py")

unit_py = """import sys
p = '/etc/systemd/system/shiye.service'
s = open(p).read()
lines = s.splitlines()
out = []
for ln in lines:
    if ln.startswith('Environment=BOOKD_ADMIN_PASS='):
        ln = 'Environment=BOOKD_ADMIN_PASS=' + sys.argv[1]
    out.append(ln)
open(p, 'w').write('\\n'.join(out) + '\\n')
print('unit updated')
"""
with sftp.open("/tmp/update_unit.py", "w") as f: f.write(unit_py)
run("sudo python3 /tmp/update_unit.py " + "'" + pwd.replace("'", "'\\''") + "'")
run("rm -f /tmp/update_unit.py")
run("sudo systemctl daemon-reload && sudo systemctl restart shiye && sleep 1 && systemctl is-active shiye")
sftp.close(); c.close()

# 3) verify login from local
def try_login(p):
    req = urllib.request.Request("http://40.233.123.183:18080/api/login", data=json.dumps({"username": "admin", "password": p}).encode(), headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()

print("new password login:", try_login(pwd))
print("old password login:", try_login("admin123456"))
print("NEW_ADMIN_PASSWORD=" + pwd)
