#!/bin/sh
export DISPLAY=:0
export HOME=/tmp/framework
export XDG_CONFIG_HOME=/mnt/us/kb/wvcfg
export LD_LIBRARY_PATH=/usr/bin/chromium/:/usr/lib/
export LD_LIBRARY_PATH=/usr/bin/chromium/lib:/usr/bin/chromium/usr/lib:/usr/lib/
exec /usr/bin/chromium/kindle_browser --skia-resource-cache-limit-mb=64 --disable-gpu --in-process-gpu --disable-gpu-sandbox --disable-gpu-compositing --disable-seccomp-filter-sandbox --enable-dom-distiller --enable-distillability-service --force-device-scale-factor=2 --js-flags="jitless" --content-shell-hide-toolbar --content-shell-host-window-cord=0,215 --force-gpu-mem-available-mb=64 --enable-low-end-device-mode --enable-low-res-tiling --disable-site-isolation-trials --user-agent="Mozilla/5.0 (X11; U; Linux armv7l like Android; en-us) AppleWebKit/531.2+ (KHTML, like Gecko) Version/5.0 Safari/533.2+ Kindle/3.0+" --enable-grayscale-mode $EXTRA about:blank

