cat > /home/jinyu/fbtest.c <<'EOF'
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
    if (fd < 0) { perror("open fb0"); return 1; }
    struct fb_var_screeninfo var; struct fb_fix_screeninfo fix;
    memset(&var, 0, sizeof(var)); memset(&fix, 0, sizeof(fix));
    if (ioctl(fd, FBIOGET_VSCREENINFO, &var) < 0) perror("FBIOGET_VSCREENINFO");
    if (ioctl(fd, FBIOGET_FSCREENINFO, &fix) < 0) perror("FBIOGET_FSCREENINFO");
    printf("var: %ux%u bpp=%u stride=%u virtual=%ux%u xoffset=%u yoffset=%u\n", var.xres, var.yres, var.bits_per_pixel, fix.line_length, var.xres_virtual, var.yres_virtual, var.xoffset, var.yoffset);
    printf("fix: id=%s smem_len=%u accel=%u\n", fix.id, fix.smem_len, fix.accel);
    size_t len = fix.smem_len ? fix.smem_len : (size_t)fix.line_length * var.yres_virtual;
    unsigned char *mem = mmap(NULL, len, PROT_READ|PROT_WRITE, MAP_SHARED, fd, 0);
    if (mem == MAP_FAILED) { perror("mmap"); return 1; }
    unsigned char old[16];
    memcpy(old, mem + 100*fix.line_length + 100, 16);
    memset(mem, 0xff, (size_t)fix.line_length * var.yres);
    for (int y = 100; y < 300; y++) memset(mem + (size_t)y*fix.line_length + 100, 0x00, 300);
    msync(mem, len, MS_SYNC);
    int r = ioctl(fd, FBIOPAN_DISPLAY, &var);
    printf("FBIOPAN_DISPLAY=%d errno=%d\n", r, errno);
    r = ioctl(fd, FBIOPUT_VSCREENINFO, &var);
    printf("FBIOPUT_VSCREENINFO=%d errno=%d\n", r, errno);
    printf("old bytes: %02x %02x %02x %02x\n", old[0], old[1], old[2], old[3]);
    munmap(mem, len); close(fd);
    return 0;
}

EOF
arm-linux-gnueabihf-gcc -O2 -o /home/jinyu/fbtest /home/jinyu/fbtest.c && echo COMPILED
cd /home/jinyu/eink-emulator
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/fb-before.ppm >/dev/null 2>&1
scp -O -q -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -i build/ssh/id_ed25519 -P 2222 /home/jinyu/fbtest root@127.0.0.1:/tmp/fbtest
timeout 12 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'chmod +x /tmp/fbtest; /tmp/fbtest; echo fbtest_rc=$?; dmesg | tail -4' 2>&1 | tail -15
sleep 1
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/fb-after.ppm >/dev/null 2>&1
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
        for y in range(y0,y1,4):
            for x in range(x0,x1,4):
                k=(y*w+x)*3; s+=b[k]; n+=1
        return round(s/n,1)
    return {'all':avg(0,0,w,h),'rect':avg(120,120,380,280),'topstrip':avg(0,0,w,40)}
print('before', stats('/home/jinyu/fb-before.ppm'))
print('after ', stats('/home/jinyu/fb-after.ppm'))
PY