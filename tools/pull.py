import os, sys, paramiko
host=os.environ.get("TARGET_HOST","10.0.0.210"); user=os.environ.get("TARGET_USER","jinyu"); pw=os.environ["TARGET_PASS"]
remote, local = sys.argv[1], sys.argv[2]
os.makedirs(os.path.dirname(os.path.abspath(local)), exist_ok=True)
c=paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, username=user, password=pw, timeout=20)
sftp=c.open_sftp(); sftp.get(remote, local); sftp.close(); c.close()
print("downloaded", local, os.path.getsize(local))
