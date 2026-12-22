import os, sys, time, hashlib, paramiko
host = os.environ.get("KINDLE_HOST", "10.0.0.147")
port = int(os.environ.get("KINDLE_PORT", "2222"))
pw = os.environ.get("KINDLE_PASS", "")
local, remote = sys.argv[1], sys.argv[2]
data = open(local, "rb").read()
total = len(data)
md5 = hashlib.md5(data).hexdigest()

def connect():
    last = None
    for _ in range(12):
        try:
            c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
            c.connect(host, port=port, username="root", password=pw, timeout=6, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
            c.get_transport().set_keepalive(5)
            return c
        except Exception as e:
            last = e; time.sleep(1)
    raise last

for attempt in range(30):
    if attempt:
        time.sleep(1)
    try:
        c = connect(); sftp = c.open_sftp()
        offset = 0
        try:
            st = sftp.stat(remote); offset = st.st_size
        except IOError:
            offset = 0
        if offset > total:
            offset = 0
        if offset > 0:
            # 校验已存在的前缀是否与本地一致，不一致则重新上传，避免旧内容残留
            with sftp.open(remote, "rb") as rf:
                prefix = rf.read(offset)
            if prefix != data[:offset]:
                offset = 0
        if offset < total:
            mode = "r+" if offset > 0 else "wb"
            with sftp.open(remote, mode) as rf:
                if offset > 0:
                    rf.seek(offset)
                    rf.truncate(total)
                else:
                    rf.truncate(0)
                pos = offset
                while pos < total:
                    chunk = data[pos:pos+16384]
                    rf.write(chunk)
                    rf.flush()
                    pos += len(chunk)
        sftp.close(); c.close()
        c2 = connect(); s2 = c2.open_sftp(); st = s2.stat(remote); s2.close(); c2.close()
        if st.st_size == total:
            print("uploaded", remote, total, "bytes in", attempt+1, "attempts", "md5", md5)
            break
        else:
            print("size mismatch", st.st_size, "of", total, "retry")
    except Exception as e:
        print("attempt", attempt, "error", type(e).__name__, str(e)[:120])
else:
    raise SystemExit("upload failed")
