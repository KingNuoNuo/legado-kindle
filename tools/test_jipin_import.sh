#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
timeout 120 scp -O -q $KEY -P 2222 /home/jinyu/testbooks/jipin.epub root@127.0.0.1:/mnt/us/y023/jipin.epub </dev/null
timeout 30 ssh $KEY -p 2222 root@127.0.0.1 "mv -f /mnt/us/y023/jipin.epub '/mnt/us/y023/data/inbox/极品公子 (烽火戏诸侯).epub' && ls -l '/mnt/us/y023/data/inbox/极品公子 (烽火戏诸侯).epub'" </dev/null 2>&1 | tail -2
cat > /home/jinyu/run_jipin_import.sh <<'EOS'
#!/bin/sh
chmod +x /mnt/us/y023/legado-kindle
cd /mnt/us/y023
t0=$(date +%s)
./legado-kindle --data /mnt/us/y023/data --import "/mnt/us/y023/data/inbox/极品公子 (烽火戏诸侯).epub" 2>&1
rc=$?
t1=$(date +%s)
echo "import_rc=$rc seconds=$((t1-t0))"
echo ===LIB===
cat /mnt/us/y023/data/library.json | tail -42
F=$(ls -t /mnt/us/y023/data/books/*/chapters.json | head -1)
echo ===FILE===$F
ls -l "$F"
echo ===TITLECOUNT===
grep -o '"title":"[^"]*"' "$F" | wc -l
echo ===FIRSTTITLES===
grep -o '"title":"[^"]*"' "$F" | head -12
echo ===LASTTITLES===
grep -o '"title":"[^"]*"' "$F" | tail -5
echo ===FIRST700===
head -c 700 "$F"
EOS
timeout 40 scp -O -q $KEY -P 2222 /home/jinyu/run_jipin_import.sh root@127.0.0.1:/mnt/us/y023/run_jipin_import.sh </dev/null
timeout 240 ssh $KEY -p 2222 root@127.0.0.1 'sh /mnt/us/y023/run_jipin_import.sh' </dev/null 2>&1 | tail -100
