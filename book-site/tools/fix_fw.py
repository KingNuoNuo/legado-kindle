# -*- coding: utf-8 -*-
import os, paramiko
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=40)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd[:100]); print((out + err).strip()[:900])
run("ls -la /etc/iptables/ 2>&1; systemctl is-active netfilter-persistent 2>&1")
run("sudo iptables -C INPUT -p tcp --dport 18080 -j ACCEPT 2>/dev/null || sudo iptables -I INPUT -p tcp -m tcp --dport 18080 -j ACCEPT; sudo iptables -S INPUT | head -12")
run("if [ -d /etc/iptables ]; then sudo sh -c 'iptables-save > /etc/iptables/rules.v4' && echo saved-rules-v4; fi")
run("sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -q iptables-persistent 2>&1 | tail -3 || true")
run("curl -s -m 5 -o /dev/null -w 'self_ext=%{http_code}\\n' http://40.233.123.183:18080/ || true")
c.close()
