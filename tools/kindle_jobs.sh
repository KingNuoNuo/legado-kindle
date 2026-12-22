echo "== upstart files =="
ls /etc/upstart | grep -E "pillow|gui|framework|xorg|^x" | head -20
echo "== lab126_gui.conf =="
head -60 /etc/upstart/lab126_gui.conf 2>/dev/null
echo "== pillow.conf =="
head -40 /etc/upstart/pillow.conf 2>/dev/null
echo "== tools =="
which eips lipc-set-prop 2>&1
