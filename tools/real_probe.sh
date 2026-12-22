ps -ef | grep -i -E 'pillow|awesome|appmgrd|run.sh' | grep -v grep | head -8; echo ---FB_PREV---; lipc-get-prop com.lab126.powerd preventScreenSaver 2>/dev/null
