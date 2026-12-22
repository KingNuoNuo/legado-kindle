cd /home/jinyu/fbink-src
sed -n '300,410p' eink/mtk-kindle.h
echo "== compile-size probe =="
cat > /tmp/sz.c <<'EOF'
#include <stdio.h>
#include "eink/mtk-kindle.h"
int main(){
 printf("rect=%zu alt=%zu swipe=%zu marker=%zu\n", sizeof(struct mxcfb_rect), sizeof(struct mxcfb_alt_buffer_data), sizeof(struct mxcfb_swipe_data), sizeof(struct mxcfb_update_marker_data));
 printf("update=%zu ioctl_send=%#lx ioctl_wait=%#lx\n", sizeof(struct mxcfb_update_data_mtk), (unsigned long)MXCFB_SEND_UPDATE_MTK, (unsigned long)MXCFB_WAIT_FOR_UPDATE_COMPLETE);
 return 0;
}
EOF
gcc -I. -o /tmp/sz /tmp/sz.c && /tmp/sz