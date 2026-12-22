cd /home/jinyu/eink-emulator/qemu
sed -n '40,100p' ui/input.c
echo "== send impl =="
sed -n '300,380p' ui/input.c