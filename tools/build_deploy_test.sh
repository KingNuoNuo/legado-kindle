export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf > /tmp/legado-build.log 2>&1
rc=$?; echo "build_rc=$rc"; tail -8 /tmp/legado-build.log
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle root@127.0.0.1:/mnt/us/legado-kindle/legado-kindle
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us; echo LIST:; ./legado-kindle/legado-kindle --data /mnt/us/legado-kindle --list; echo list_rc=$?; echo RENDER:; date +%s; time ./legado-kindle/legado-kindle --data /mnt/us/legado-kindle --render-pgm /tmp/ui.pgm; echo render_rc=$?; date +%s; ls -lh /tmp/ui.pgm' 2>&1 | tail -20