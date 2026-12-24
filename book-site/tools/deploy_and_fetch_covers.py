# -*- coding: utf-8 -*-
import os, time, paramiko
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd, timeout=180):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:90]); print((out + err).strip()[:1500])
sftp = c.open_sftp(); sftp.put(os.path.join(ROOT, "deploy", "bookd-linux"), "/opt/shiye/bookd.new"); sftp.close()
run("chmod +x /opt/shiye/bookd.new && sudo systemctl stop shiye && mv /opt/shiye/bookd.new /opt/shiye/bookd && sudo systemctl start shiye && sleep 1 && systemctl is-active shiye")
run("/opt/shiye/bookd -data /opt/shiye/data -fetch-covers 2>&1 | tail -12", timeout=180)
run("curl -s http://127.0.0.1:18080/api/stats")
run("ls -la /opt/shiye/data/covers | tail -8")
c.close()
