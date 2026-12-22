cd /tmp/legado-bin
arm-linux-gnueabihf-readelf -SW liblab126IGL.so.1.0 | grep -E "\.data|\.bss|Name|\.rodata"
python3 - <<'PY'
import subprocess,struct
# locate section containing 0x194d0 via readelf output parsing
out=subprocess.check_output(['arm-linux-gnueabihf-readelf','-SW','liblab126IGL.so.1.0']).decode()
sec=None
for line in out.splitlines():
    parts=line.split()
    if len(parts)>=7 and parts[0].startswith('['):
        pass
print(out[:4000])
PY
