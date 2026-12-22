cd /home/jinyu/eink-emulator/qemu
echo "== files matching bellatrix/mt8113 =="
grep -rl -E 'mt8113|bellatrix4' hw include target 2>/dev/null | head -20
echo "== EL3/secure refs in these files =="
grep -rn -i -E 'el3|secure|arm_load_kernel|kvm|tcg' $(grep -rl -E 'mt8113-bellatrix4|bellatrix4' hw/arm 2>/dev/null | head -5) 2>/dev/null | head -60