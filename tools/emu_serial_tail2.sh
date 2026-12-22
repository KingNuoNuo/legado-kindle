cd /home/jinyu/eink-emulator
echo "=== serial raw tail 40 ==="
tail -40 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-180
echo "=== date ==="; date
echo "=== now guest ==="
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'for j in lab126_gui framework framework_setup pillow; do echo "$j: $(initctl status $j 2>&1 | head -1)"; done; echo kpp=$(pidof KPPMainApp); ps -ef | grep -E "kindle|power-ready|session" | grep -v grep | cut -c1-100 | head -5'
