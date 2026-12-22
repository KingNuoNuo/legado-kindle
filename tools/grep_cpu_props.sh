cd /home/jinyu/eink-emulator/qemu
grep -n -E '"has_el2"|"has_el3"|"rvbar"|"mtk-sip-vcorefs"|"mtk-optee-fbe"|"mp-affinity"|"start-powered-off"|"psci-conduit"|has_el2|has_el3' target/arm/cpu.c | head -30
sed -n '1535,1640p' target/arm/cpu.c