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
