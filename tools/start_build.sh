#!/bin/bash
cd /home/jinyu/eink-emulator
nohup bash -c 'date; ./eink build; echo BUILD_RC=$?; date' > /home/jinyu/eink-build.log 2>&1 < /dev/null &
echo "build_pid=$!"
sleep 3
tail -10 /home/jinyu/eink-build.log
echo "== kindletool clone =="
mkdir -p /home/jinyu/.local/src
cd /home/jinyu/.local/src
if [ ! -d KindleTool/.git ]; then
  git clone --depth 1 --branch v1.6.6 https://github.com/NiLuJe/KindleTool.git KindleTool 2>&1 | tail -5
fi
cd KindleTool
ls
echo "== README build hints =="
grep -n -i -E "make|install|depend|build" README.md | head -30