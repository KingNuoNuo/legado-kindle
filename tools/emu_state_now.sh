cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "lab126_gui: $(initctl status lab126_gui 2>&1 | head -1)"
echo "framework: $(initctl status framework 2>&1 | head -1)"
echo "framework_setup: $(initctl status framework_setup 2>&1 | head -1)"
echo "powerd: $(lipc-get-prop com.lab126.powerd state)"
echo "volumd: $(pidof volumd)"
echo "appmgrd: $(pidof appmgrd)"
echo "KPPMainApp: $(pidof KPPMainApp)"
echo "--- preflight ---"
KL_CORE_USB_TEST_SYS=/tmp/klfake sh /mnt/us/kindle-legado/preflight.sh >/tmp/pf.out 2>&1; echo "pf_rc=$?"; tail -5 /tmp/pf.out
'
