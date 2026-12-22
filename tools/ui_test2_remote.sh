export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf > /tmp/legado-build.log 2>&1
rc=$?; echo "build_rc=$rc"; grep -E "^error" -A6 /tmp/legado-build.log | head -30
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle root@127.0.0.1:/mnt/us/legado-kindle/legado-kindle
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/deploy/run.sh /home/jinyu/legado-kindle-rs/deploy/install.sh root@127.0.0.1:/mnt/us/legado-kindle/
cat > /home/jinyu/ui-script2.txt <<'EOF'
wait 500
dump /tmp/s1-shelf.pgm
tap 240 300
wait 3500
dump /tmp/s2-reader.pgm
longpress 636 800
wait 3500
dump /tmp/s3-bookmarked.pgm
tap 636 900
wait 2500
dump /tmp/s4-menu.pgm
tap 900 1060
wait 2500
dump /tmp/s5-bookmarks.pgm
tap 400 200
wait 2500
dump /tmp/s6-jump.pgm
tap 636 900
wait 2500
tap 300 1400
wait 2500
dump /tmp/s7-dark.pgm
tap 636 900
wait 2500
tap 900 1400
wait 2500
dump /tmp/s8-shelf.pgm
tap 477 1610
wait 2500
dump /tmp/s9-library.pgm
longpress 300 460
wait 2500
dump /tmp/s10-dialog.pgm
tap 370 1040
wait 2000
tap 1113 1610
wait 2000
dump /tmp/s12-settings-dark.pgm
tap 1080 738
wait 2000
dump /tmp/s13-settings-light.pgm
EOF
scp -O -q $KEY -P 2222 /home/jinyu/ui-script2.txt root@127.0.0.1:/tmp/ui-script2.txt
timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'rm -f /tmp/s*.pgm /tmp/legado.log; nohup /mnt/us/legado-kindle/legado-kindle --data /mnt/us/legado-kindle --script /tmp/ui-script2.txt > /tmp/legado.log 2>&1 </dev/null & echo APP_STARTED'
for i in $(seq 1 140); do
  sleep 2
  if ! timeout 5 ssh $KEY -p 2222 root@127.0.0.1 'pgrep -f "[y]uedu-eink" >/dev/null' 2>/dev/null; then echo "APP_EXITED after $((i*2))s"; break; fi
done
echo "== log =="
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'cat /tmp/legado.log; echo; ls -l /tmp/s*.pgm 2>/dev/null'
rm -rf /home/jinyu/native-shots2 && mkdir -p /home/jinyu/native-shots2
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'cd /tmp && tar cf - s*.pgm' > /home/jinyu/shots2.tar 2>/dev/null
cd /home/jinyu/native-shots2 && tar xf /home/jinyu/shots2.tar 2>/dev/null
ls -lh /home/jinyu/native-shots2
