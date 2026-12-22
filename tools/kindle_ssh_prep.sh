mkdir -p /mnt/us/legado-kindle/ssh/libs /mnt/us/legado-kindle/ssh/settings/SSH
cp -f /mnt/us/koreader/dropbear /mnt/us/legado-kindle/ssh/dropbear
cp -f /mnt/us/koreader/libs/libz.so.1 /mnt/us/koreader/libs/libstdc++.so.6 /mnt/us/legado-kindle/ssh/libs/
cp -f /mnt/us/koreader/settings/SSH/dropbear_ed25519_host_key /mnt/us/legado-kindle/ssh/settings/SSH/ 2>/dev/null || true
chmod +x /mnt/us/legado-kindle/ssh/dropbear
ls -la /mnt/us/legado-kindle/ssh /mnt/us/legado-kindle/ssh/libs /mnt/us/legado-kindle/ssh/settings/SSH
