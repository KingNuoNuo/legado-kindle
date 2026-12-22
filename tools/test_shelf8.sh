#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
python3 - <<'PY'
import json, copy
src=json.load(open('/home/jinyu/library_src.json'))
titles=['测试小说 EPUB','sample','在线测试书 一','很长的书名用来验证四列网格自动省略号显示效果','三体','凡人修仙传','The Great Gatsby','短名']
authors=['测试作者','','作者甲','一个名字特别长的作者','刘慈欣','忘语','F. Scott Fitzgerald','']
out=[]
for i in range(8):
    b=copy.deepcopy(src[i % len(src)])
    b['id']=f'book{i:02d}abcdef0123'
    b['title']=titles[i]
    b['author']=authors[i]
    b['chapter_count']=100+i*37
    b['last_read']=1797592700-i*10
    if 'progress' in b and isinstance(b['progress'], dict):
        b['progress']['chapter']=(i*11) % max(1, b['chapter_count'])
    out.append(b)
json.dump(out, open('/home/jinyu/library8.json','w'), ensure_ascii=False)
print('wrote library8', len(out))
PY
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -rf /mnt/us/y024; mkdir -p /mnt/us/y024/data' </dev/null 2>&1 | tail -2
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y024/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y024/data/ui-font.ttf </dev/null
scp -O -q $KEY -P 2222 /home/jinyu/library8.json root@127.0.0.1:/mnt/us/y024/data/library.json </dev/null
cat > /home/jinyu/shot8.txt <<'EOF'
wait 400
dump /mnt/us/y024/shelf8.pgm
tap 160 1600
wait 300
dump /mnt/us/y024/shelf8b.pgm
EOF
scp -O -q $KEY -P 2222 /home/jinyu/shot8.txt root@127.0.0.1:/mnt/us/y024/shot8.txt </dev/null
timeout 60 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y024/legado-kindle; cd /mnt/us/y024; ./legado-kindle --data /mnt/us/y024/data --script /mnt/us/y024/shot8.txt > /mnt/us/y024/run.log 2>&1; echo rc=$?; grep -a -i -E "panic|error|failed" /mnt/us/y024/run.log | head -5; ls -l /mnt/us/y024/*.pgm' </dev/null 2>&1 | tail -12
scp -O -q $KEY -P 2222 root@127.0.0.1:/mnt/us/y024/shelf8.pgm /home/jinyu/shelf8.pgm </dev/null
ls -l /home/jinyu/shelf8.pgm
