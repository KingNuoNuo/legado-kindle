import os, sys, paramiko
host = os.environ.get("KINDLE_HOST", "10.0.0.147")
port = int(os.environ.get("KINDLE_PORT", "2222"))
pw = os.environ.get("KINDLE_PASS", "")
remote, local = sys.argv[1], sys.argv[2]
c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, port=port, username="root", password=pw, timeout=15, banner_timeout=15, auth_timeout=15, allow_agent=False, look_for_keys=False)
sftp = c.open_sftp(); sftp.get(remote, local); sftp.close(); c.close()
print("downloaded", local, os.path.getsize(local))
