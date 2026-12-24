# -*- coding: utf-8 -*-
import os, sys, time, stat, sqlite3, posixpath
import paramiko

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOST = "40.233.123.183"; USER = "ubuntu"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
REMOTE = "/opt/shiye"

# 1) consistent sqlite backup
src_db = os.path.join(ROOT, "data", "shiye.db")
dst_db = os.path.join(ROOT, "deploy", "shiye.db")
if os.path.exists(dst_db): os.remove(dst_db)
con = sqlite3.connect(src_db); bck = sqlite3.connect(dst_db); con.backup(bck); bck.close(); con.close()
print("db backup:", os.path.getsize(dst_db))

c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(HOST, username=USER, password=PW, timeout=20, look_for_keys=False, allow_agent=False)

def run(cmd, check=True):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=180)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    code = stdout.channel.recv_exit_status()
    if out.strip(): print("$", cmd[:70], "->", out.strip()[:600])
    if err.strip() and (check and code != 0 or "error" in err.lower() or "denied" in err.lower()): print("  err:", err.strip()[:600])
    if check and code != 0: raise RuntimeError("cmd failed (%d): %s" % (code, cmd))
    return out, err, code

run("sudo mkdir -p %s/importer %s/vendor_py %s/data/covers && sudo chown -R %s:%s %s" % (REMOTE, REMOTE, REMOTE, USER, USER, REMOTE))

sftp = c.open_sftp()
def put(local, remote):
    sftp.put(local, remote)
    print("put", os.path.basename(local), os.path.getsize(local))

def put_tree(local_dir, remote_dir):
    for name in sorted(os.listdir(local_dir)):
        lp = os.path.join(local_dir, name); rp = posixpath.join(remote_dir, name)
        if os.path.isdir(lp):
            try: sftp.mkdir(rp)
            except IOError: pass
            put_tree(lp, rp)
        else:
            if name.endswith(".pyc") or "__pycache__" in lp: continue
            put(lp, rp)

put(os.path.join(ROOT, "deploy", "bookd-linux"), REMOTE + "/bookd")
put(os.path.join(ROOT, "importer", "import_book.py"), REMOTE + "/importer/import_book.py")
put_tree(os.path.join(ROOT, "vendor_py"), REMOTE + "/vendor_py")
put(os.path.join(ROOT, "deploy", "shiye.db"), REMOTE + "/data/shiye.db")
covers = os.path.join(ROOT, "data", "covers")
if os.path.isdir(covers):
    for f in os.listdir(covers):
        put(os.path.join(covers, f), REMOTE + "/data/covers/" + f)
sftp.close()
run("chmod +x %s/bookd" % REMOTE)
run("ls -la %s; ls %s/data/covers | wc -l" % (REMOTE, REMOTE))

unit = """[Unit]
Description=Shiye Public Domain Library (book site)
After=network.target

[Service]
Type=simple
User=ubuntu
Group=ubuntu
WorkingDirectory=/opt/shiye
ExecStart=/opt/shiye/bookd -addr :18080 -data /opt/shiye/data -importer /opt/shiye/importer/import_book.py -pybin /usr/bin/python3
Environment=BOOKD_ADMIN_PASS=admin123456
Restart=always
RestartSec=3
MemoryMax=300M

[Install]
WantedBy=multi-user.target
"""
sftp = c.open_sftp()
with sftp.open("/tmp/shiye.service", "w") as f: f.write(unit)
sftp.close()
run("sudo mv /tmp/shiye.service /etc/systemd/system/shiye.service && sudo systemctl daemon-reload && sudo systemctl enable --now shiye")
time.sleep(1.5)
run("systemctl is-active shiye; systemctl status shiye --no-pager -l | head -14", check=False)
run("curl -s -o /dev/null -w 'local_http=%{http_code}\\n' http://127.0.0.1:18080/ ; curl -s http://127.0.0.1:18080/api/stats", check=False)
run("ps -o rss=,cmd= -C bookd; free -m | head -2; sudo ufw status 2>/dev/null | head -3", check=False)
c.close()
print("deploy done")
