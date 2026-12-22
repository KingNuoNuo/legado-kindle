cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/deploy/run.sh /home/jinyu/legado-kindle-rs/deploy/install.sh /home/jinyu/legado-kindle-rs/deploy/README.md root@127.0.0.1:/mnt/us/legado-kindle/
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'printf "临时测试书\n第一章 开始\n这是一段临时测试文本。\n第二章 结束\n最后一段。\n" > /mnt/us/books/tmpdel.txt; cat > /tmp/del-script.txt <<"EOF"
wait 500
dump /tmp/d1-shelf.pgm
longpress 240 300
wait 2500
dump /tmp/d2-dialog-book.pgm
tap 900 1040
wait 2500
dump /tmp/d3-shelf-after-book-delete.pgm
tap 477 1610
wait 2500
dump /tmp/d4-library.pgm
longpress 300 650
wait 2500
dump /tmp/d5-dialog-file.pgm
tap 900 1040
wait 2500
dump /tmp/d6-library-after-file-delete.pgm
tap 1113 1610
wait 2000
tap 300 1170
wait 2000
dump /tmp/d7-exit-dialog.pgm
tap 900 1040
wait 500
EOF
rm -f /tmp/d*.pgm /tmp/legado-del.log; nohup /mnt/us/legado-kindle/legado-kindle --data /mnt/us/legado-kindle --script /tmp/del-script.txt > /tmp/legado-del.log 2>&1 </dev/null & echo DEL_STARTED'
for i in $(seq 1 100); do
  sleep 2
  if ! timeout 5 ssh $KEY -p 2222 root@127.0.0.1 'pgrep -f "[y]uedu-eink" >/dev/null' 2>/dev/null; then echo "DEL_EXITED after $((i*2))s"; break; fi
done
echo "== del log =="
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'cat /tmp/legado-del.log; echo; ls /mnt/us/books; echo; grep -c "title" /mnt/us/legado-kindle/library.json'
# launcher test: restore X first
timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'initctl start x >/dev/null 2>&1; sleep 3; echo X_BEFORE=$(pidof Xorg)'
timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'cat > /tmp/quit-script.txt <<"EOF"
wait 800
tap 1113 1610
wait 2500
tap 300 1170
wait 2000
tap 900 1040
wait 500
EOF
rm -f /mnt/us/legado-kindle/legado.log; LEGADO_EXTRA_ARGS="--script /tmp/quit-script.txt" nohup sh /mnt/us/legado-kindle/run.sh >/tmp/runsh.out 2>&1 </dev/null & echo RUNSH_STARTED'
sleep 6
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo X_DURING=$(pidof Xorg); tail -3 /mnt/us/legado-kindle/legado.log 2>/dev/null'
for i in $(seq 1 60); do
  sleep 2
  if timeout 6 ssh $KEY -p 2222 root@127.0.0.1 'grep -q "exit rc=" /mnt/us/legado-kindle/legado.log 2>/dev/null' 2>/dev/null; then echo "RUNSH_DONE after $((i*2))s"; break; fi
done
sleep 3
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo LOG:; cat /mnt/us/legado-kindle/legado.log; echo; echo OUT:; cat /tmp/runsh.out; echo X_AFTER=$(pidof Xorg)'
rm -rf /home/jinyu/native-shots3 && mkdir -p /home/jinyu/native-shots3
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'cd /tmp && tar cf - d*.pgm' > /home/jinyu/shots3.tar 2>/dev/null
cd /home/jinyu/native-shots3 && tar xf /home/jinyu/shots3.tar 2>/dev/null; ls -lh
