python3 - <<'PY'
import struct, shutil, os
R='/home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img'
f=open(R,'rb'); f.seek(203316*1024); b=f.read(1024)
off=0; n=0
while off < 1024 and n < 40:
    ino, rec, nl, ft = struct.unpack_from('<IHBB', b, off)
    if rec == 0:
        print('STOP off', off, 'ino', ino, 'rec', rec, 'nl', nl, 'ft', ft, 'bytes', b[off:off+32].hex())
        break
    name=b[off+8:off+8+nl].decode('latin1')
    print(off, ino, rec, nl, name)
    off += rec; n+=1
print('reached', off)
PY
echo "== try e2fsck repair on copy =="
cp /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img /tmp/r17fix.img
/usr/sbin/e2fsck -fyD /tmp/r17fix.img 2>&1 | tail -25
echo "== after fix count via debugfs =="
/usr/sbin/debugfs -R 'ls -l /usr/lib' /tmp/r17fix.img 2>/dev/null | wc -l
rm -f /tmp/r17fix.img