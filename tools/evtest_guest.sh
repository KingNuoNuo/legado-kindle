cat > /home/jinyu/evtest.c <<'EOF'
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <linux/input.h>
int main(int argc, char**argv){
  const char* path = argc>1?argv[1]:"/dev/input/event1";
  int fd=open(path,O_RDONLY); if(fd<0){perror("open");return 1;}
  struct input_event ev;
  for(int i=0;i<80;i++){
    int n=read(fd,&ev,sizeof(ev)); if(n!=sizeof(ev)){perror("read");break;}
    printf("t=%u c=%u v=%d sz=%zu\n", ev.type, ev.code, ev.value, sizeof(ev)); fflush(stdout);
  }
  return 0;
}

EOF
arm-linux-gnueabihf-gcc -O2 -o /home/jinyu/evtest /home/jinyu/evtest.c
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
scp -O -q $KEY -P 2222 /home/jinyu/evtest root@127.0.0.1:/tmp/evtest
# stop app so it isn't competing for input
timeout 6 ssh $KEY -p 2222 root@127.0.0.1 'pkill -f legado-kindle || true; chmod +x /tmp/evtest; (timeout 6 /tmp/evtest /dev/input/event1 > /tmp/evout.txt 2>&1 &) ; echo EVTEST_STARTED' 2>&1 | tail -2
sleep 1
python3 scripts/eink-qmp.py --machine pw186 tap 250 300 2>&1 | tail -1
sleep 3
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'cat /tmp/evout.txt' 2>&1 | tail -30