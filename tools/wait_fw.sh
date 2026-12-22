for i in $(seq 1 110); do
  if grep -q -E 'SCRIPT_RC=|Traceback|MD5_MISMATCH' /home/jinyu/firmware-download.log 2>/dev/null; then break; fi
  sleep 3
done
echo "== log tail =="
tail -15 /home/jinyu/firmware-download.log
echo "== files =="
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -4
ls -lh /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.17.1.0.4/ 2>/dev/null | head -12
df -h / | tail -1