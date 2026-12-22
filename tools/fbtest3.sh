cat > /home/jinyu/fbtest3.c <<'EOF'
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <string.h>
#include <errno.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <linux/fb.h>
#include "mtk-kindle.h"

int main(void) {
    printf("sizeof update_mtk=%zu rect=%zu alt=%zu swipe=%zu ioctl=%#lx\n",
        sizeof(struct mxcfb_update_data_mtk), sizeof(struct mxcfb_rect),
        sizeof(struct mxcfb_alt_buffer_data), sizeof(struct mxcfb_swipe_data),
        (unsigned long)MXCFB_SEND_UPDATE_MTK);
    int fd = open("/dev/fb0", O_RDWR);
    if (fd < 0) { perror("open"); return 1; }
    struct fb_var_screeninfo var; struct fb_fix_screeninfo fix;
    ioctl(fd, FBIOGET_VSCREENINFO, &var); ioctl(fd, FBIOGET_FSCREENINFO, &fix);
    size_t len = fix.smem_len;
    unsigned char *mem = mmap(NULL, len, PROT_READ|PROT_WRITE, MAP_SHARED, fd, 0);
    if (mem == MAP_FAILED) { perror("mmap"); return 1; }
    memset(mem, 0xff, (size_t)var.yres * fix.line_length);
    for (int y=300;y<700;y++) memset(mem + (size_t)y*fix.line_length + 300, 0x00, 600);
    msync(mem, len, MS_SYNC);
    struct mxcfb_update_data_mtk u;
    memset(&u, 0, sizeof(u));
    u.update_region.top = 0; u.update_region.left = 0;
    u.update_region.width = var.xres; u.update_region.height = var.yres;
    u.waveform_mode = MTK_WAVEFORM_MODE_GC16;
    u.update_mode = UPDATE_MODE_FULL;
    u.update_marker = 42;
    u.temp = 0x1000;
    u.flags = 0;
    u.dither_mode = 0; u.quant_bit = 0;
    u.hist_bw_waveform_mode = MTK_WAVEFORM_MODE_DU;
    u.hist_gray_waveform_mode = MTK_WAVEFORM_MODE_GC16;
    errno=0; int r = ioctl(fd, MXCFB_SEND_UPDATE_MTK, &u);
    printf("SEND_UPDATE_MTK r=%d errno=%d\n", r, errno);
    struct mxcfb_update_marker_data md = { .update_marker = 42, .collision_test = 0 };
    errno=0; r = ioctl(fd, MXCFB_WAIT_FOR_UPDATE_COMPLETE, &md);
    printf("WAIT_COMPLETE r=%d errno=%d collision=%u\n", r, errno, md.collision_test);
    munmap(mem, len); close(fd);
    return 0;
}

EOF
arm-linux-gnueabihf-gcc -O2 -I/home/jinyu/fbink-src/eink -o /home/jinyu/fbtest3 /home/jinyu/fbtest3.c && echo COMPILED
cd /home/jinyu/eink-emulator
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/fb3-before.ppm >/dev/null 2>&1
scp -O -q -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -i build/ssh/id_ed25519 -P 2222 /home/jinyu/fbtest3 root@127.0.0.1:/tmp/fbtest3
timeout 15 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'chmod +x /tmp/fbtest3; /tmp/fbtest3; echo rc=$?' 2>&1 | tail -12
sleep 1
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/fb3-after.ppm >/dev/null 2>&1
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
    return {'all':avg(0,0,w,h),'rect':avg(320,320,880,680)}
print('before', stats('/home/jinyu/fb3-before.ppm'))
print('after ', stats('/home/jinyu/fb3-after.ppm'))
PY