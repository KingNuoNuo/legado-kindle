import struct
p=r'D:\deepseek\legado-kindle\stock-jars\liblab126IGL.so.1.0'
d=open(p,'rb').read()
base=0x194d0
for off in range(0, 0x420, 4):
    addr=base+off
    if addr+4<=len(d):
        v=struct.unpack_from('<I', d, addr)[0]
        if v!=0:
            print(f'+0x{off:03x} ({off:4d}) = 0x{v:08x}  {v}')
