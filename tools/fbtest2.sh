cat > /home/jinyu/fbtest2.c <<'EOF'
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <linux/fb.h>
#include <errno.h>

int main(void) {
    int fd = open("/dev/fb0", O_RDWR);
    struct fb_var_screeninfo var; struct fb_fix_screeninfo fix;
    ioctl(fd, FBIOGET_VSCREENINFO, &var); ioctl(fd, FBIOGET_FSCREENINFO, &fix);
    size_t len = fix.smem_len;
    unsigned char *mem = mmap(NULL, len, PROT_READ|PROT_WRITE, MAP_SHARED, fd, 0);
    printf("yoffset=%u yres=%u vsize=%u,%u len=%zu\n", var.yoffset, var.yres, var.xres_virtual, var.yres_virtual, len);
    for (int i=0;i<2;i++) {
        unsigned char *b = mem + (size_t)i * var.yres * fix.line_length;
        long sum=0; for (int k=0;k<10000;k++) sum += b[k*137 % (var.yres*fix.line_length)];
        printf("buffer%d sample_avg=%ld\n", i, sum/10000);
    }
    int yoff = var.yoffset ? 0 : var.yres;
    printf("target yoff=%d\n", yoff);
    for (int i=0;i<2;i++) {
        unsigned char *b = mem + (size_t)i * var.yres * fix.line_length;
        memset(b, 0xff, (size_t)var.yres * fix.line_length);
        for (int y=200;y<500;y++) memset(b + (size_t)y*fix.line_length + 200, 0x00, 500);
    }
    msync(mem, len, MS_SYNC);
    var.yoffset = yoff; var.activate = FB_ACTIVATE_NOW;
    errno=0; int r = ioctl(fd, FBIOPAN_DISPLAY, &var); printf("pan->%d r=%d errno=%d\n", yoff, r, errno);
    errno=0; r = ioctl(fd, FBIOPUT_VSCREENINFO, &var); printf("putvar r=%d errno=%d\n", r, errno);
    errno=0; int pfd = open("/sys/class/graphics/fb0/pan", O_WRONLY); if (pfd>=0) { char s[32]; int n=sprintf(s,"0,%d",yoff); r=write(pfd,s,n); printf("sysfs pan write r=%d errno=%d\n", r, errno); close(pfd);} else perror("open pan");
    munmap(mem,len); close(fd); return 0;
}

EOF
arm-linux-gnueabihf-gcc -O2 -o /home/jinyu/fbtest2 /home/jinyu/fbtest2.c && echo COMPILED
cd /home/jinyu/eink-emulator
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/fb2-before.ppm >/dev/null 2>&1
scp -O -q -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -i build/ssh/id_ed25519 -P 2222 /home/jinyu/fbtest2 root@127.0.0.1:/tmp/fbtest2
timeout 12 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'chmod +x /tmp/fbtest2; /tmp/fbtest2; echo rc=$?; echo PAN_NOW:; cat /sys/class/graphics/fb0/pan' 2>&1 | tail -12
sleep 1
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/fb2-after.ppm >/dev/null 2>&1
python3 - <<'PY'
def read_ppm(p):
    d=open(p,'rb').read(); i=0; tok=[]
    while len(tok)<4:
        while d[i:i+1].isspace(): i+=1
        if d[i:i+1]==b'#': i=d.index(b'\n',i)+1; continue
        j=i
        while not d[j:j+1].isspace(): j+=1
        tok.append(d[i:j]); i=j
    i+=1; w,h=int(tok[1]),int(tok[2]); return w,h,d[i:i+w*h*3]
def stats(p):
    w,h,b=read_ppm(p)
    def avg(x0,y0,x1,y1):
        s=0;n=0
        for y in range(y0,y1,5):
            for x in range(x0,x1,5):
                k=(y*w+x)*3; s+=b[k]; n+=1
        return round(s/n,1)
    return {'all':avg(0,0,w,h),'rect':avg(220,220,680,480)}
print('before', stats('/home/jinyu/fb2-before.ppm'))
print('after ', stats('/home/jinyu/fb2-after.ppm'))
PY