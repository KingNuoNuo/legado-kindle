python3 - <<'PY'
import urllib.request, json
url="https://raw.githubusercontent.com/FTVDB/FTVDB/main/database/firmware/com.lab126.eink.sangria.os.json"
req=urllib.request.Request(url, headers={"User-Agent":"eink-emulator"})
data=json.load(urllib.request.urlopen(req, timeout=30))
for r in data:
    v=str(r.get("versionName",""))
    if v.startswith("5.17.1"):
        print(v, r.get("versionCode"), r.get("uploaded"), r.get("md5"))
        print("  ", r.get("url"))
print("total entries", len(data))
PY