#!/bin/bash
export DEBIAN_FRONTEND=noninteractive
apt-get install -y --no-install-recommends tesseract-ocr > /tmp/tess-install.log 2>&1
r=$?
echo "tess_install_rc=$r"
tail -3 /tmp/tess-install.log
if [ $r -eq 0 ]; then
  cd /home/jinyu
  tesseract pw186-shot6.ppm stdout 2>/dev/null | head -40
fi