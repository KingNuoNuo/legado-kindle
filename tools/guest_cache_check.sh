#!/bin/bash
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'python3 - <<"PY"
import json
p="/mnt/us/legado-kindle/books/0c0365cb30845962/chapters.json"
d=json.load(open(p, encoding="utf-8"))
for c in d:
    print(c["url"], c["title"], "text_len=", len(c.get("text","")), repr(c.get("text","")[:40]))
PY
rm -f /tmp/o*.pgm /tmp/ui*.pgm /tmp/legado-022 /tmp/online_script.txt
df -h /var | tail -1'
