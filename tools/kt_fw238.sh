export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
mkdir -p /home/jinyu/.local/src /home/jinyu/.local/bin
cd /home/jinyu/.local/src
if [ ! -d KindleTool/.git ]; then
  git clone --depth 1 --branch v1.6.6 https://github.com/NiLuJe/KindleTool.git KindleTool 2>&1 | tail -2
fi
cd KindleTool
make -j4 > /home/jinyu/kindletool-build.log 2>&1
r=$?
echo "kindletool_build_rc=$r"
tail -8 /home/jinyu/kindletool-build.log
if [ $r -eq 0 ] && [ -f KindleTool/Release/kindletool ]; then
  cp KindleTool/Release/kindletool /home/jinyu/.local/bin/kindletool
  chmod +x /home/jinyu/.local/bin/kindletool
  ls -lh /home/jinyu/.local/bin/kindletool
  file /home/jinyu/.local/bin/kindletool | cut -c1-120
  echo "== start firmware download =="
  cd /home/jinyu/eink-emulator
  if [ ! -e /home/jinyu/fw5186.log ]; then
    nohup bash -c 'export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink download --model kindle-paperwhite-6 5.18.6; echo DL_RC=$?; date' > /home/jinyu/fw5186.log 2>&1 < /dev/null &
    echo "fw_pid=$!"
  fi
  sleep 8
  tail -4 /home/jinyu/fw5186.log
  ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -2
fi
echo "== qemu build log tail =="
tail -4 /home/jinyu/eink-build.log