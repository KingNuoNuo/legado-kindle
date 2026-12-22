import socket, time, paramiko, sys
host="10.0.0.147"; port=2222
for i in range(3):
    try:
        s=socket.create_connection((host,port),timeout=8); s.close(); print("tcp ok try",i); break
    except Exception as e:
        print("tcp fail",i,repr(e)); time.sleep(2)
try:
    c=paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    c.connect(host, port=port, username="root", password="", timeout=40, banner_timeout=40, auth_timeout=40, allow_agent=False, look_for_keys=False)
    print("SSH OK")
    for cmd in ["date; uptime", "ps -ef | grep -E 'legado|Xorg|awesome|pillow|framework|reader.lua|dropbear' | grep -v framework.conf | grep -v grep | head -25", "initctl list 2>/dev/null | grep -E '^(x|framework|pillow|lab126_gui) '", "lipc-get-prop com.lab126.appmgrd activeApp 2>&1", "tail -8 /mnt/us/legado-kindle/legado.log 2>/dev/null"]:
        try:
            i,o,e=c.exec_command(cmd,timeout=15)
            print("$",cmd); print(o.read().decode("utf-8","replace")); err=e.read().decode("utf-8","replace")
            if err: print("ERR:",err[:300])
        except Exception as ex:
            print("CMD_FAIL", ex)
    c.close()
except Exception as e:
    print("SSH FAIL:", type(e).__name__, e)
