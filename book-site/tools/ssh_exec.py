import sys, os, paramiko
host = "40.233.123.183"
user = "ubuntu"
pw = open(os.path.join(os.path.dirname(__file__), "..", ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, username=user, password=pw, timeout=15, look_for_keys=False, allow_agent=False)
cmd = sys.stdin.read()
stdin, stdout, stderr = c.exec_command(cmd, timeout=60)
sys.stdout.write(stdout.read().decode("utf-8", "replace"))
sys.stderr.write(stderr.read().decode("utf-8", "replace"))
code = stdout.channel.recv_exit_status()
sys.exit(code)