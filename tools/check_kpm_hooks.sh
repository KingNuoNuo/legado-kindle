cd /home/jinyu/legado-kindle-rs/kpm/legado-kindle
for f in install.sh uninstall.sh launch.sh; do sh -n "$f" && echo "OK $f"; done
python3 - <<'PY'
import json
m=json.load(open('manifest.json', encoding='utf-8'))
print('manifest', m['id'], m['version'], m['supported_platforms'])
PY
