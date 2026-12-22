export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf > /tmp/legado-build.log 2>&1
rc=$?; echo "build_rc=$rc"; grep -E "^error" -A6 /tmp/legado-build.log | head -30; tail -3 /tmp/legado-build.log
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle root@127.0.0.1:/mnt/us/legado-kindle/legado-kindle
cat > /home/jinyu/ui-script.txt <<'EOF'
wait 500
tap 250 300
wait 5000
tap 1100 900
wait 5000
tap 636 900
wait 5000
tap 300 1260
wait 5000
tap 500 350
wait 5000
tap 636 900
wait 5000
tap 900 1386
wait 5000
tap 1100 1600
wait 5000
tap 380 1600
wait 5000
EOF
scp -O -q $KEY -P 2222 /home/jinyu/ui-script.txt root@127.0.0.1:/tmp/ui-script.txt
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /tmp/legado.log /home/jinyu/native-shot-*.ppm; nohup /mnt/us/legado-kindle/legado-kindle --data /mnt/us/legado-kindle --script /tmp/ui-script.txt > /tmp/legado.log 2>&1 </dev/null & echo APP_STARTED' 2>&1 | tail -1
mkdir -p /home/jinyu/native-shots
rm -f /home/jinyu/native-shots/*
last=0; idx=0
for i in $(seq 1 45); do
  sleep 2
  line=$(timeout 5 ssh $KEY -p 2222 root@127.0.0.1 'tail -1 /tmp/legado.log 2>/dev/null; pgrep -f "[y]uedu-eink" >/dev/null && echo RUNNING || echo EXITED' 2>/dev/null | tr '\n' '|')
  l=$(echo "$line" | cut -d'|' -f1)
  if [ "$l" != "$last" ]; then
    last="$l"
    idx=$((idx+1))
    echo "event[$idx] $line"
    if [ -d /proc ]; then
      python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/native-shots/shot-$idx.ppm >/dev/null 2>&1 || true
    fi
  fi
  if echo "$line" | grep -q EXITED; then echo "APP_EXITED"; break; fi
done
ls -lh /home/jinyu/native-shots/ | tail -15
cp /home/jinyu/native-shots/shot-*.ppm /home/jinyu/ 2>/dev/null || true
echo "== final log =="; timeout 6 ssh $KEY -p 2222 root@127.0.0.1 'cat /tmp/legado.log' 2>&1 | tail -25