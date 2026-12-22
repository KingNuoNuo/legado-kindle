echo "== IPv4 tests =="
for u in https://raw.githubusercontent.com/FTVDB/FTVDB/main/database/firmware/kindle-paperwhite-6.json https://ftvdb.com/ https://www.amazon.com/ https://gitlab.freedesktop.org/ https://github.com/; do
  printf "%s -> " "$u"
  curl -4 -s -o /dev/null -w "%{http_code} %{time_total}s err=%{errormsg}\n" --max-time 15 "$u" || echo "FAIL($?)"
done
echo "== getent v4 =="
getent ahostsv4 raw.githubusercontent.com | head -3
getent ahostsv4 www.amazon.com | head -3
echo "== routes =="
ip -4 route show default
ip -6 route show default 2>&1 | head -3
echo "== python urllib test =="
python3 - <<'PY'
import urllib.request
for u in ["https://raw.githubusercontent.com/FTVDB/FTVDB/main/database/firmware/kindle-paperwhite-6.json"]:
    try:
        r=urllib.request.urlopen(urllib.request.Request(u,headers={"User-Agent":"eink-emulator"}),timeout=20)
        print(u, r.status, len(r.read()))
    except Exception as e:
        print("ERR", repr(e))
PY
echo "== slirp =="
du -sh /home/jinyu/eink-emulator/qemu/subprojects/slirp 2>/dev/null
ps -eo pid,etime,pcpu,cmd | grep -E 'git clone|meson' | grep -v grep | head -5
tail -3 /home/jinyu/eink-build.log