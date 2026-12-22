import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect("10.0.0.147", port=2223, username="root", password="", timeout=8, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
i,o,e = c.exec_command("id; echo STANDALONE_SSH_OK", timeout=10)
print(o.read().decode("utf-8","replace").strip())
print(e.read().decode("utf-8","replace").strip())
c.close()