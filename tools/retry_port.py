import socket, time
host="10.0.0.147"; port=2222
for i in range(6):
    s=socket.socket(); s.settimeout(2)
    t0=time.time()
    try:
        s.connect((host,port)); print("attempt",i,"OPEN", round(time.time()-t0,2)); s.close(); break
    except Exception as e:
        print("attempt",i,"fail",type(e).__name__, round(time.time()-t0,2))
    finally:
        s.close()
    time.sleep(2)
