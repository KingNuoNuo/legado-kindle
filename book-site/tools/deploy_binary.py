# -*- coding: utf-8 -*-
import os, sys, time, paramiko
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=120)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:70], "->", (out + err).strip()[:300])
    return out
sftp = c.open_sftp(); sftp.put(os.path.join(ROOT, "deploy", "bookd-linux"), "/opt/shiye/bookd.new"); sftp.close()
run("chmod +x /opt/shiye/bookd.new && sudo systemctl stop shiye && mv /opt/shiye/bookd.new /opt/shiye/bookd && sudo systemctl start shiye && sleep 1 && systemctl is-active shiye")
run("curl -s http://127.0.0.1:18080/source.json | head -c 700")
c.close()
