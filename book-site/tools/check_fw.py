# -*- coding: utf-8 -*-
import os, sys, paramiko
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("40.233.123.183", username="ubuntu", password=PW, timeout=20, look_for_keys=False, allow_agent=False)
for cmd in ["sudo ufw status verbose 2>&1 | head -8", "sudo iptables -S 2>&1 | head -20", "sudo nft list ruleset 2>&1 | head -20", "curl -s -m 5 -o /dev/null -w 'ext_self=%{http_code}\\n' http://40.233.123.183:18080/ || true", "ss -ltn | grep -E '18080|28633|:80 '"]:
    stdin, stdout, stderr = c.exec_command(cmd, timeout=30)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    print("$", cmd); print(out.strip()[:700]); 
    if err.strip(): print("ERR:", err.strip()[:300])
c.close()
