# -*- coding: utf-8 -*-
import os, paramiko
ROOT = r"D:\deepseek\legado-kindle\book-site"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd, timeout=120):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:90]); print((out + err).strip()[:900])
sftp = c.open_sftp(); sftp.put(os.path.join(ROOT, "deploy", "bookd-linux"), "/opt/shiye/bookd.new"); sftp.close()
run("chmod +x /opt/shiye/bookd.new && sudo systemctl stop shiye && mv /opt/shiye/bookd.new /opt/shiye/bookd && sudo systemctl start shiye && sleep 1 && systemctl is-active shiye")
run("/opt/shiye/bookd -data /opt/shiye/data -fetch-covers -cover-id 21 2>&1 | tail -2")
run("/opt/shiye/bookd -data /opt/shiye/data -fetch-covers -cover-id 29 2>&1 | tail -2")
run("ls -la /opt/shiye/data/covers/21.jpg /opt/shiye/data/covers/29.jpg 2>&1")
run("curl -s -m 5 -o /dev/null -w 'cover29_http:%{http_code} %{content_type} %{size_download}\\n' http://127.0.0.1:18080/cover/29.jpg")
sftp = c.open_sftp()
for bid in (21, 29):
    try:
        sftp.get("/opt/shiye/data/covers/%d.jpg" % bid, os.path.join(ROOT, "deploy", "cover_%d.jpg" % bid))
        print("got", bid, os.path.getsize(os.path.join(ROOT, "deploy", "cover_%d.jpg" % bid)))
    except Exception as e:
        print("fail", bid, e)
sftp.close(); c.close()
