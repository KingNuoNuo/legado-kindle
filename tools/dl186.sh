export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink download --model kindle-paperwhite-6 5.18.6; echo DL186_RC=$?; date' > /home/jinyu/fw186.log 2>&1 < /dev/null &
echo started
sleep 8
tail -4 /home/jinyu/fw186.log
ls -lh build/downloads/ | tail -3
echo "== guest files manager =="
timeout 10 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'find / -xdev \( -iname "*manager*" -o -iname "*servicemanager*" \) 2>/dev/null | head -30; echo ---; ls -l /etc/upstart/ipcservicemanager.conf; sed -n "1,40p" /etc/upstart/ipcservicemanager.conf' 2>&1 | tail -40