cd /home/jinyu/legado-kindle-rs/deploy
python3 - <<'PY'
import json
print(json.load(open('extensions/legado-kindle/menu.json')))
PY
for f in run.sh install.sh extensions/legado-kindle/bin/start.sh extensions/legado-kindle/bin/status.sh; do
  sh -n "$f" && echo "OK $f"
done
if grep -q "$(printf '\r')" run.sh extensions/legado-kindle/bin/start.sh; then echo "HAS_CRLF"; else echo "no CRLF"; fi
