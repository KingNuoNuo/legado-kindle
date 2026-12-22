cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'date; uptime; echo "gui=$(initctl status lab126_gui 2>&1 | head -1)"; echo "fw=$(initctl status framework 2>&1 | head -1)"; echo "fws=$(initctl status framework_setup 2>&1 | head -1)"; echo kpp=$(pidof KPPMainApp)' 2>&1 | head -8
echo "=== serial markers ==="; grep -a -E "framework:starting|framework:started|Showing KPP" machines/pw186/pw186.serial.log | tail -3 | tr -d "\r" | cut -c1-120
tail -2 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-140
