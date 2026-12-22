#!/bin/bash
df -h / /tmp /home | tail -4
rm -f /tmp/base.raw /tmp/base-rootfs.img
cd /home/jinyu/eink-emulator
BASE=build/images/kindle-paperwhite-6-c07b7ec9ada51324.qcow2
qemu/build/qemu-img check $BASE 2>&1 | tail -3
qemu/build/qemu-img convert -O raw $BASE /tmp/base.raw && echo CONVERT_OK
python3 - <<'PY'
import struct
f=open('/tmp/base.raw','rb')
f.seek(512); hdr=f.read(92)
lba=struct.unpack_from('<Q',hdr,72)[0]
nent,esz=struct.unpack_from('<II',hdr,80)
f.seek(lba*512)
for i in range(nent):
    e=f.read(esz); name=e[56:128].decode('utf-16le').split('\0')[0]
    if name=='rootfs':
        start,last=struct.unpack_from('<QQ',e,32)
        size=(last-start+1)
        print('rootfs',start,last,size,'bytes',size*512)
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
/usr/sbin/e2fsck -fn /tmp/base-rootfs.img 2>&1 | tail -15
rm -f /tmp/base.raw /tmp/base-rootfs.img