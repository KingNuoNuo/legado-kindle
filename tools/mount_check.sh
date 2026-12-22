#!/bin/bash
R=/home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
mkdir -p /mnt/r17
umount /mnt/r17 2>/dev/null || true
mount -o loop,ro $R /mnt/r17 && echo MOUNT_OK || echo MOUNT_FAIL
echo "usrolib_count=$(ls /mnt/r17/usr/lib 2>/tmp/r17err | wc -l)"
head -5 /tmp/r17err
ls -l /mnt/r17/usr/lib/libstackdump.so.1 /mnt/r17/usr/lib/libstackdump.so.1.0 2>&1
echo "stackdump_exists=$(test -e /mnt/r17/usr/lib/libstackdump.so.1.0 && echo yes || echo no)"
dmesg | grep -i -E 'EXT4-fs error|bad entry' | tail -5
umount /mnt/r17
echo "== base extract check =="
cd /home/jinyu/eink-emulator
BASE=build/images/kindle-paperwhite-6-c07b7ec9ada51324.qcow2
qemu/build/qemu-img convert -O raw $BASE /tmp/base.raw && echo CONVERT_OK
python3 - <<'PY'
import struct, json
f=open('/tmp/base.raw','rb')
f.seek(512); hdr=f.read(92)
lba=struct.unpack_from('<Q',hdr,72)[0]
nent,esz=struct.unpack_from('<II',hdr,80)
f.seek(lba*512)
for i in range(nent):
    e=f.read(esz); name=e[56:128].decode('utf-16le').split('\0')[0]
    if name=='rootfs':
        start,size=struct.unpack_from('<QQ',e,32)
        print('rootfs',start,size,'offset',start*512,'bytes',size*512)
        f.seek(start*512)
        out=open('/tmp/base-rootfs.img','wb')
        left=size*512
        while left>0:
            b=f.read(min(8*1024*1024,left))
            if not b: break
            out.write(b); left-=len(b)
        out.close()
        break
PY
ls -lh /tmp/base-rootfs.img
/usr/sbin/e2fsck -fn /tmp/base-rootfs.img 2>&1 | tail -8
rm -f /tmp/base.raw