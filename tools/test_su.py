import os, time, paramiko

host="10.0.0.210"; user="jinyu"; pw=os.environ["TARGET_PASS"]; rootpw=os.environ["ROOT_PASS"]
c=paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, username=user, password=pw, timeout=20)
ch=c.invoke_shell(width=200, height=50)
time.sleep(0.8)
def readall(t=1.0):
    out=""; end=time.time()+t
    while time.time()<end:
        if ch.recv_ready():
            out+=ch.recv(65536).decode("utf-8","replace"); time.sleep(0.05)
        else:
            time.sleep(0.05)
    return out
readall(1)
ch.send("su -c 'id; hostname; echo ROOT_OK'\n")
time.sleep(1)
o1=readall(1)
ch.send(rootpw+"\n")
time.sleep(1.5)
o2=readall(2)
print("=== SU RESULT ===")
print((o1+o2)[-1500:])
try:
    ch.send("exit\n")
except Exception: pass
c.close()
