cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== launch (smoke) ==="
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'KL_CORE_USB_TEST_SYS=/tmp/klfake sh /mnt/us/kindle-legado/start.sh --smoke-test; echo "start_rc=$?"'
echo "=== wait 25s ==="
sleep 25
echo "=== ps ==="
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'ps -ef | grep -E "kindle-legado|kindle-session|open-reader|fb-session|framework-session" | grep -v grep | cut -c1-110 | head -8'
echo "=== launch.log ==="
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'tail -40 /var/local/kindle-legado/launch.log 2>/dev/null | cut -c1-170'
echo "=== screendump ==="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/kl-smoke.ppm 2>&1 | tail -1
ls -la /home/jinyu/kl-smoke.ppm 2>/dev/null
