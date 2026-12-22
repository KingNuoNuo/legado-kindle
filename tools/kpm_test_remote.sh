cd /home/jinyu/legado-kindle-rs/deploy && sh -n run.sh && sh -n extensions/legado-kindle/bin/start.sh && echo "OK deploy scripts"
cd /home/jinyu/legado-kindle-rs/kpm/legado-kindle && for f in install.sh uninstall.sh launch.sh; do sh -n $f && echo "OK $f"; done
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /home/jinyu/kpm-dist/legado-kindle_0.1.0_kindlehf.kpkg root@127.0.0.1:/tmp/
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'rm -rf /mnt/us/kpm; mkdir -p /mnt/us/kpm/packages/legado-kindle; cd /mnt/us/kpm/packages/legado-kindle; tar xzf /tmp/legado-kindle_0.1.0_kindlehf.kpkg; echo FILES:; ls -l; echo "== install.sh =="; sh install.sh; echo "== scriptlet =="; cat /mnt/us/documents/legado-kindle.sh; ls -l /mnt/us/legado-kindle/icon.png'
timeout 12 ssh $KEY -p 2222 root@127.0.0.1 'initctl start x >/dev/null 2>&1; sleep 3; echo X_BEFORE=$(pidof Xorg); cat > /tmp/quit-script.txt <<"EOF"
wait 800
tap 1113 1610
wait 2500
tap 300 1170
wait 2000
tap 900 1040
wait 500
EOF
rm -f /mnt/us/legado-kindle/legado.log; LEGADO_EXTRA_ARGS="--script /tmp/quit-script.txt" nohup sh /mnt/us/kpm/packages/legado-kindle/app/run.sh >/tmp/kpm-run.out 2>&1 </dev/null & echo KPM_APP_STARTED'
for i in $(seq 1 20); do
  sleep 2
  if timeout 6 ssh $KEY -p 2222 root@127.0.0.1 'grep -q "start touch=" /mnt/us/legado-kindle/legado.log 2>/dev/null' 2>/dev/null; then echo "LOG_READY at $((i*2))s"; break; fi
done
sleep 3
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo LOG_AT_RUN:; cat /mnt/us/legado-kindle/legado.log; echo X_DURING=$(pidof Xorg)'
for i in $(seq 1 60); do
  sleep 2
  if timeout 6 ssh $KEY -p 2222 root@127.0.0.1 'grep -q "exit rc=" /mnt/us/legado-kindle/legado.log 2>/dev/null' 2>/dev/null; then echo "APP_DONE at $((i*2))s"; break; fi
done
sleep 3
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'echo FINAL_LOG:; cat /mnt/us/legado-kindle/legado.log; echo X_AFTER=$(pidof Xorg); echo "== upgrade hook =="; cd /mnt/us/kpm/packages/legado-kindle; sh uninstall.sh upgrade; ls -l /mnt/us/documents/legado-kindle.sh; echo "== uninstall hook =="; sh uninstall.sh; ls /mnt/us/documents/legado-kindle.sh 2>&1; echo "== cleanup =="; rm -rf /mnt/us/kpm /tmp/legado-kindle_0.1.0_kindlehf.kpkg /tmp/kpm-run.out; echo DONE'
