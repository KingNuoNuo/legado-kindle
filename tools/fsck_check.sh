cd /home/jinyu/eink-emulator
for V in 5.17.1.0.4 5.18.6; do
  R=firmware/versions/kindle-paperwhite-6/$V/rootfs.img
  echo "== e2fsck -fn $V =="
  /usr/sbin/e2fsck -fn $R 2>&1 | tail -12
  echo "rc=$?"
done
echo "== base images =="
ls -lh build/images/ 2>/dev/null;
python3 - <<'PY'
import json
m=json.load(open('/home/jinyu/eink-emulator/machines/pw12/machine.json'))
print(m)
PY