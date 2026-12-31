use crate::device::{Backend, DeviceProfile};
use std::ffi::c_void;
use std::os::raw::{c_int, c_ulong};
use std::ptr;

/// 逻辑设计基准分辨率（UI 与 Canvas 始终按此坐标绘制），物理分辨率不同时在 present 前缩放。
pub const SCREEN_W: usize = 1272;
pub const SCREEN_H: usize = 1696;
/// 阅读页屏幕方向：0 竖屏、1 左横、2 右横（横屏时逻辑画布 1696×1272，提交帧缓冲时旋转 90°）
pub const ORIENT_PORTRAIT: u8 = 0;
pub const ORIENT_LEFT: u8 = 1;
pub const ORIENT_RIGHT: u8 = 2;
static ORIENTATION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(ORIENT_PORTRAIT);
pub fn set_orientation(o: u8) {
    let v = if o == ORIENT_RIGHT { ORIENT_RIGHT } else if o == ORIENT_LEFT { ORIENT_LEFT } else { ORIENT_PORTRAIT };
    ORIENTATION.store(v, std::sync::atomic::Ordering::Relaxed);
}
pub fn orientation() -> u8 { ORIENTATION.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_landscape(on: bool) { set_orientation(if on { ORIENT_LEFT } else { ORIENT_PORTRAIT }); }
pub fn is_landscape() -> bool { orientation() != ORIENT_PORTRAIT }
/// 当前逻辑屏幕宽度（横屏时为 1696）
pub fn sw() -> i32 { if is_landscape() { SCREEN_H as i32 } else { SCREEN_W as i32 } }
/// 当前逻辑屏幕高度（横屏时为 1272）
pub fn sh() -> i32 { if is_landscape() { SCREEN_W as i32 } else { SCREEN_H as i32 } }
/// 逻辑画布以 300 PPI 为基准；不同 PPI 机型按比例换算固定像素尺寸，避免写死像素在其它屏上失真
static DEVICE_DPI: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(300);
pub fn set_device_dpi(dpi: u32) { if dpi > 0 { DEVICE_DPI.store(dpi, std::sync::atomic::Ordering::Relaxed); } }
pub fn ppi_scale() -> f32 { (DEVICE_DPI.load(std::sync::atomic::Ordering::Relaxed) as f32 / 300.0).clamp(0.5, 2.0) }
/// 把 300 PPI 基准像素换算为当前设备逻辑像素
pub fn ppi(px: i32) -> i32 { ((px as f32) * ppi_scale()).round() as i32 }
/// 旧版 KPW6 帧缓冲总长度（保留常量，供外部工具/测试引用）
pub const FB_TOTAL: usize = 1272 * 3392;

const FBIOGET_VSCREENINFO: c_ulong = 0x4600;
const FBIOPAN_DISPLAY: c_ulong = 0x4606;

const IOCTL_SEND_UPDATE_MTK: c_ulong = 0x4060462e;
const IOCTL_WAIT_COMPLETE: c_ulong = 0xc008462f;
const IOCTL_MXCFB_SEND_UPDATE: c_ulong = 0x4048462e;
const IOCTL_MXCFB_SEND_UPDATE_REX: c_ulong = 0x4050462e;
const IOCTL_MXCFB_SEND_UPDATE_ZELDA: c_ulong = 0x4058462e;
/// MTK hwtcon：设置驱动更新标志（KOReader _MTK_ToggleFastMode 同款，_IOW('F', 0x3b, u32)）。
const IOCTL_MXCFB_SET_UPDATE_FLAGS_MTK: c_ulong = 0x4004_463b;
const UPDATE_FLAGS_FAST_MODE: u32 = 0x8000_0000;
const UPDATE_FLAGS_MODE_FAST_FLAG: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect { top: u32, left: u32, width: u32, height: u32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AltBuffer { phys_addr: u32, width: u32, height: u32, top: u32, left: u32, w: u32, h: u32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SwipeData { direction: u32, steps: u32 }

#[repr(C)]
#[derive(Clone, Copy)]
struct UpdateMtk {
    top: u32, left: u32, width: u32, height: u32,
    waveform_mode: u32,
    update_mode: u32,
    update_marker: u32,
    temp: i32,
    flags: u32,
    dither_mode: i32,
    quant_bit: i32,
    alt: AltBuffer,
    swipe: SwipeData,
    hist_bw_waveform_mode: u32,
    hist_gray_waveform_mode: u32,
    ts_pxp: u32,
    ts_epdc: u32,
}

/// i.MX6SL（PW3/Voyage/Oasis 1）使用的 72 字节 mxcfb 更新结构。
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct UpdateMxcfb {
    top: u32, left: u32, width: u32, height: u32,
    waveform_mode: u32,
    update_mode: u32,
    update_marker: u32,
    hist_bw_waveform_mode: u32,
    hist_gray_waveform_mode: u32,
    temp: i32,
    flags: u32,
    alt: AltBuffer,
}

/// i.MX6SLL（PW4/KT4）的 80 字节 mxcfb 更新结构。
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct UpdateMxcfbRex {
    top: u32, left: u32, width: u32, height: u32,
    waveform_mode: u32,
    update_mode: u32,
    update_marker: u32,
    temp: i32,
    flags: u32,
    dither_mode: i32,
    quant_bit: i32,
    alt: AltBuffer,
    hist_bw_waveform_mode: u32,
    hist_gray_waveform_mode: u32,
}

/// i.MX7D（Oasis 2/3）的 88 字节 mxcfb 更新结构。
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct UpdateMxcfbZelda {
    top: u32, left: u32, width: u32, height: u32,
    waveform_mode: u32,
    update_mode: u32,
    update_marker: u32,
    temp: i32,
    flags: u32,
    dither_mode: i32,
    quant_bit: i32,
    alt: AltBuffer,
    hist_bw_waveform_mode: u32,
    hist_gray_waveform_mode: u32,
    ts_pxp: u32,
    ts_epdc: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MarkerData { update_marker: u32, collision_test: u32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FbBitfield { offset: u32, length: u32, msb_right: u32 }

#[repr(C)]
#[derive(Clone, Copy)]
struct FbVarScreenInfo {
    xres: u32, yres: u32, xres_virtual: u32, yres_virtual: u32,
    xoffset: u32, yoffset: u32,
    bits_per_pixel: u32, grayscale: u32,
    red: FbBitfield, green: FbBitfield, blue: FbBitfield, transp: FbBitfield,
    nonstd: u32, activate: u32,
    height: u32, width: u32,
    accel_flags: u32,
    pixclock: u32, left_margin: u32, right_margin: u32, upper_margin: u32, lower_margin: u32,
    hsync_len: u32, vsync_len: u32, sync: u32, vmode: u32, rotate: u32, colorspace: u32,
    reserved: [u32; 4],
}

impl Default for FbVarScreenInfo {
    fn default() -> Self { unsafe { std::mem::zeroed() } }
}

pub struct FbInfo {
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub virtual_height: usize,
    pub xoffset: usize,
    pub yoffset: usize,
    pub bpp: u32,
    pub name: String,
}

#[inline]
unsafe fn ioctl_send<T>(fd: c_int, req: c_ulong, arg: *const T) -> c_int {
    libc::ioctl(fd, req as _, arg)
}

#[inline]
unsafe fn ioctl_mut<T>(fd: c_int, req: c_ulong, arg: *mut T) -> c_int {
    libc::ioctl(fd, req as _, arg)
}

fn read_fb_name() -> String {
    std::fs::read_to_string("/sys/class/graphics/fb0/name").unwrap_or_default().trim().to_string()
}

/// 探测物理屏幕的等比缩放/居中变换（与 Framebuffer::open 使用同一套 LEGADO_SCREEN 规则），
/// 供 main 在创建 Canvas 之前确定物理绘制几何。
pub fn probe_view(path: &str) -> Option<ViewTransform> {
    let info = query_info(path)?;
    let mut w = info.width;
    let mut h = info.height;
    if let Ok(v) = std::env::var("LEGADO_SCREEN") {
        let low = v.trim().to_ascii_lowercase();
        if let Some((a, b)) = low.split_once('x') {
            if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) {
                if a >= 320 && b >= 320 && a <= info.stride && b <= info.virtual_height {
                    w = a; h = b;
                }
            }
        }
    }
    Some(uniform_view_transform(w, h))
}

/// 查询帧缓冲可见分辨率、虚拟宽度（行跨度）与色深，供设备探测/启动脚本使用。
pub fn query_info(path: &str) -> Option<FbInfo> {
    let cpath = std::ffi::CString::new(path).ok()?;
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY) };
    if fd < 0 { return None; }
    let mut vi = FbVarScreenInfo::default();
    let r = unsafe { ioctl_mut(fd, FBIOGET_VSCREENINFO, &mut vi) };
    unsafe { libc::close(fd); }
    if r < 0 || vi.xres == 0 || vi.yres == 0 { return None; }
    let width = vi.xres as usize;
    let height = vi.yres as usize;
    let stride = if vi.xres_virtual as usize >= width { vi.xres_virtual as usize } else { width };
    let virtual_height = if vi.yres_virtual as usize >= height { vi.yres_virtual as usize } else { height };
    let xoffset = (vi.xoffset as usize).min(stride.saturating_sub(width));
    let yoffset = (vi.yoffset as usize).min(virtual_height.saturating_sub(height));
    Some(FbInfo { width, height, stride, virtual_height, xoffset, yoffset, bpp: vi.bits_per_pixel, name: read_fb_name() })
}

/// 保存当前可见帧缓冲（尊重 xoffset/yoffset 与 stride），并在旁路 .off 文件记录偏移/尺寸。
pub fn save_visible(path: &str, out_path: &str) -> Result<(), String> {
    let cpath = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDWR) };
    if fd < 0 { return Err(format!("open {} failed: {}", path, std::io::Error::last_os_error())); }
    let mut vi = FbVarScreenInfo::default();
    let r = unsafe { ioctl_mut(fd, FBIOGET_VSCREENINFO, &mut vi) };
    if r < 0 || vi.xres == 0 || vi.yres == 0 {
        let e = std::io::Error::last_os_error();
        unsafe { libc::close(fd); }
        return Err(format!("FBIOGET_VSCREENINFO failed: {}", e));
    }
    let w = vi.xres as usize; let h = vi.yres as usize;
    let stride = (vi.xres_virtual as usize).max(w);
    let virt_h = (vi.yres_virtual as usize).max(h);
    let xoff = (vi.xoffset as usize).min(stride.saturating_sub(w));
    let yoff = (vi.yoffset as usize).min(virt_h.saturating_sub(h));
    let len = stride.saturating_mul(virt_h).max(w * h);
    let ptr = unsafe { libc::mmap(ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
    if ptr == libc::MAP_FAILED { unsafe { libc::close(fd); } return Err("mmap fb failed".to_string()); }
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let off = (y + yoff) * stride + xoff;
        let row = unsafe { std::slice::from_raw_parts((ptr as *const u8).add(off), w) };
        out.extend_from_slice(row);
    }
    unsafe { libc::munmap(ptr, len); libc::close(fd); }
    std::fs::write(out_path, &out).map_err(|e| format!("write {}: {}", out_path, e))?;
    let _ = std::fs::write(format!("{}.off", out_path), format!("{} {} {} {}\n", xoff, yoff, w, h));
    Ok(())
}

/// 恢复可见帧缓冲（按保存的 viewport 偏移/尺寸写入，必要时 FBIOPAN 恢复偏移）。
pub fn restore_visible(path: &str, in_path: &str) -> Result<(), String> {
    let data = std::fs::read(in_path).map_err(|e| format!("read {}: {}", in_path, e))?;
    let cpath = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDWR) };
    if fd < 0 { return Err(format!("open {} failed: {}", path, std::io::Error::last_os_error())); }
    let mut vi = FbVarScreenInfo::default();
    let r = unsafe { ioctl_mut(fd, FBIOGET_VSCREENINFO, &mut vi) };
    if r < 0 || vi.xres == 0 || vi.yres == 0 {
        let e = std::io::Error::last_os_error();
        unsafe { libc::close(fd); }
        return Err(format!("FBIOGET_VSCREENINFO failed: {}", e));
    }
    let w = vi.xres as usize; let h = vi.yres as usize;
    if data.len() < w * h {
        unsafe { libc::close(fd); }
        return Err(format!("fb dump too small: {} < {}", data.len(), w * h));
    }
    let stride = (vi.xres_virtual as usize).max(w);
    let virt_h = (vi.yres_virtual as usize).max(h);
    let mut xoff = (vi.xoffset as usize).min(stride.saturating_sub(w));
    let mut yoff = (vi.yoffset as usize).min(virt_h.saturating_sub(h));
    let mut pan_changed = false;
    if let Ok(meta) = std::fs::read_to_string(format!("{}.off", in_path)) {
        let vals: Vec<usize> = meta.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if vals.len() >= 4 {
            let (sx, sy, sw, sh) = (vals[0], vals[1], vals[2], vals[3]);
            if sw == w && sh == h && sx + w <= stride && sy + h <= virt_h {
                if sx != xoff || sy != yoff { pan_changed = true; }
                xoff = sx; yoff = sy;
            }
        }
    }
    let len = stride.saturating_mul(virt_h).max(w * h);
    let ptr = unsafe { libc::mmap(ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
    if ptr == libc::MAP_FAILED { unsafe { libc::close(fd); } return Err("mmap fb failed".to_string()); }
    for y in 0..h {
        let dst = (y + yoff) * stride + xoff;
        unsafe { ptr::copy_nonoverlapping(data.as_ptr().add(y * w), (ptr as *mut u8).add(dst), w); }
    }
    if pan_changed {
        vi.xoffset = xoff as u32;
        vi.yoffset = yoff as u32;
        let _ = unsafe { ioctl_mut(fd, FBIOPAN_DISPLAY, &mut vi) };
    }
    unsafe { libc::munmap(ptr, len); libc::close(fd); }
    Ok(())
}

/// 用 4×4 Bayer 有序抖动阈值：只按像素自身坐标量化，不做跨像素误差扩散，
/// 白色背景不会沾上文字抗锯齿扩散出来的灰点；局部刷新与整屏结果完全一致。
fn quant16(v: i32, x: usize, y: usize) -> u8 {
    const BAYER4: [[i32; 4]; 4] = [
        [0, 8, 2, 10],
        [12, 4, 14, 6],
        [3, 11, 1, 9],
        [15, 7, 13, 5],
    ];
    let v = v.clamp(0, 255);
    if v >= 248 { return 255; }
    if v <= 7 { return 0; }
    let d = (BAYER4[y & 3][x & 3] * 17) / 16 - 8;
    let q = ((v + d + 8) / 17).clamp(0, 15);
    (q * 17) as u8
}

/// 统计两帧之间变化的像素数：按 8 字节块跳过相同区域，只对差异块逐字节计数。
fn count_changed_pixels(a: &[u8], b: &[u8], w: usize, h: usize) -> u64 {
    let mut changed = 0u64;
    for y in 0..h {
        let off = y * w;
        let ra = &a[off..off + w];
        let rb = &b[off..off + w];
        if ra == rb { continue; }
        let mut x = 0usize;
        while x + 8 <= w {
            if ra[x..x + 8] != rb[x..x + 8] {
                for i in x..x + 8 { if ra[i] != rb[i] { changed += 1; } }
            }
            x += 8;
        }
        while x < w {
            if ra[x] != rb[x] { changed += 1; }
            x += 1;
        }
    }
    changed
}

/// 把逐行变化信息合并为若干条竖直分开的脏区域（y0, y1, x0, x1）。
/// 行间空白不超过 gap 行会合并；区域数超过 max_bands 时退回单个外包矩形，避免过多 ioctl。
fn dirty_bands(rows: &[Option<(usize, usize)>], gap: usize, max_bands: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut bands: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut cur: Option<(usize, usize, usize, usize)> = None;
    let mut gap_count = 0usize;
    for (y, row) in rows.iter().enumerate() {
        if let Some((fx, lx)) = row {
            match cur {
                Some((cy0, _, cx0, cx1)) => { cur = Some((cy0, y + 1, cx0.min(*fx), cx1.max(*lx))); }
                None => { cur = Some((y, y + 1, *fx, *lx)); }
            }
            gap_count = 0;
        } else if cur.is_some() {
            gap_count += 1;
            if gap_count > gap {
                if let Some(b) = cur.take() { bands.push(b); }
                gap_count = 0;
            }
        }
    }
    if let Some(b) = cur { bands.push(b); }
    if bands.len() > max_bands {
        let y0 = bands.first().map(|b| b.0).unwrap_or(0);
        let y1 = bands.iter().map(|b| b.1).max().unwrap_or(0);
        let x0 = bands.iter().map(|b| b.2).min().unwrap_or(0);
        let x1 = bands.iter().map(|b| b.3).max().unwrap_or(0);
        return vec![(y0, y1, x0, x1)];
    }
    bands
}

/// 仅对帧缓冲中的子矩形做 16 级有序量化；stride 为整屏宽度。
unsafe fn dither_16_region(base: *mut u8, stride: usize, x0: usize, y0: usize, w: usize, h: usize) {
    if w == 0 || h == 0 { return; }
    for yy in 0..h {
        let row = base.add((y0 + yy) * stride + x0);
        for xx in 0..w {
            let p = row.add(xx);
            *p = quant16(*p as i32, x0 + xx, y0 + yy);
        }
    }
}

/// 将 8 位灰度像素用 4×4 Bayer 有序抖动量化到 16 级（每级 17），
/// 输出只含 17 的倍数（近白/近黑收敛到 255/0）；误差不扩散，纯白底色保持干净。
pub fn dither_16(buf: &mut [u8], w: usize, h: usize) {
    if w == 0 || h == 0 || buf.len() < w * h { return; }
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            buf[idx] = quant16(buf[idx] as i32, x, y);
        }
    }
}

/// 逻辑画布（1272×1696）与物理屏幕之间的等比缩放/居中变换。
/// 统一用同一个 scale 缩放 X/Y，屏幕比例不完全等于 3:4 时居中留边（边缘像素延展，不拉伸变形）。
#[derive(Clone, Copy, Debug)]
pub struct ViewTransform {
    pub phys_w: f32,
    pub phys_h: f32,
    pub scale: f32,
    pub off_x: f32,
    pub off_y: f32,
}

impl ViewTransform {
    pub fn identity() -> Self {
        ViewTransform { phys_w: SCREEN_W as f32, phys_h: SCREEN_H as f32, scale: 1.0, off_x: 0.0, off_y: 0.0 }
    }
    /// 物理像素 -> 逻辑设计坐标（用于触摸事件反算；屏幕外/留边区域夹到边界）
    pub fn logical_from_phys(&self, px: f32, py: f32) -> (i32, i32) {
        self.logical_from_phys_sized(px, py, SCREEN_W as f32, SCREEN_H as f32)
    }
    /// 按给定逻辑尺寸（宽 lw、高 lh）反算逻辑坐标并夹到边界。
    pub fn logical_from_phys_sized(&self, px: f32, py: f32, lw: f32, lh: f32) -> (i32, i32) {
        let s = if self.scale > 0.0001 { self.scale } else { 1.0 };
        let lx = (px - self.off_x) / s;
        let ly = (py - self.off_y) / s;
        (
            lx.round().clamp(0.0, (lw - 1.0).max(0.0)) as i32,
            ly.round().clamp(0.0, (lh - 1.0).max(0.0)) as i32,
        )
    }
    /// 逻辑设计坐标 -> 物理像素（供调试/测试使用）
    pub fn phys_from_logical(&self, lx: f32, ly: f32) -> (f32, f32) {
        (self.off_x + lx * self.scale, self.off_y + ly * self.scale)
    }
    /// 横屏（逻辑 1696×1272、物理缓冲宽高互换）的对应变换：scale 不变，物理宽高与留边偏移互换。
    pub fn landscape(&self) -> ViewTransform {
        ViewTransform {
            phys_w: self.phys_h,
            phys_h: self.phys_w,
            scale: self.scale,
            off_x: self.off_y,
            off_y: self.off_x,
        }
    }
    /// 横屏触摸反算：竖屏物理像素 (px, py) -> 横屏逻辑坐标（1696×1272）。
    /// 与 transpose_landscape_to_portrait_dir 的旋转方向一致：
    /// 左横 x_land = phys_h - 1 - py、y_land = px；右横 x_land = py、y_land = phys_w - 1 - px。
    pub fn landscape_logical_for_dir(&self, dir: u8, px: f32, py: f32) -> (i32, i32) {
        let lv = self.landscape();
        let (x_land, y_land) = if dir == ORIENT_RIGHT {
            (py, self.phys_w - 1.0 - px)
        } else {
            (self.phys_h - 1.0 - py, px)
        };
        lv.logical_from_phys_sized(x_land, y_land, SCREEN_H as f32, SCREEN_W as f32)
    }
    /// 左横触摸反算（保留给旧调用与测试）。
    pub fn landscape_logical_from_portrait_phys(&self, px: f32, py: f32) -> (i32, i32) {
        self.landscape_logical_for_dir(ORIENT_LEFT, px, py)
    }
}

/// 计算等比缩放变换：scale = min(phys_w/1272, phys_h/1696)，内容居中。
pub fn uniform_view_transform(phys_w: usize, phys_h: usize) -> ViewTransform {
    let pw = phys_w.max(1) as f32;
    let ph = phys_h.max(1) as f32;
    let scale = (pw / SCREEN_W as f32).min(ph / SCREEN_H as f32);
    let off_x = (pw - SCREEN_W as f32 * scale) * 0.5;
    let off_y = (ph - SCREEN_H as f32 * scale) * 0.5;
    ViewTransform { phys_w: pw, phys_h: ph, scale, off_x, off_y }
}

/// 横屏物理缓冲 -> 竖屏物理缓冲的无损转置（旋转 90°），纯字节搬运，不做任何插值/缩放。
/// 竖屏物理尺寸 w×h（w=phys_w 短边，h=phys_h 长边），输入横屏布局宽 h、高 w，
/// 输出竖屏布局宽 w、高 h。与 Canvas::set_landscape 及横屏触摸映射使用同一旋转方向。
pub fn transpose_landscape_to_portrait(src: &[u8], dst: &mut [u8], w: usize, h: usize) {
    transpose_landscape_to_portrait_dir(src, dst, w, h, ORIENT_LEFT);
}

/// 按方向转置：左横 dst[(h-1-x)*w + y] = src[y*h + x]；右横 dst[x*w + (w-1-y)] = src[y*h + x]。
pub fn transpose_landscape_to_portrait_dir(src: &[u8], dst: &mut [u8], w: usize, h: usize, dir: u8) {
    let n = w * h;
    if w == 0 || h == 0 || src.len() < n || dst.len() < n { return; }
    let right = dir == ORIENT_RIGHT;
    // 32×32 分块，保证读写两侧都落在 L1 缓存行内
    const TILE: usize = 32;
    let mut y0 = 0;
    while y0 < w {
        let y1 = (y0 + TILE).min(w);
        let mut x0 = 0;
        while x0 < h {
            let x1 = (x0 + TILE).min(h);
            for y in y0..y1 {
                let row = y * h;
                for x in x0..x1 {
                    let v = src[row + x];
                    if right {
                        dst[x * w + (w - 1 - y)] = v;
                    } else {
                        dst[(h - 1 - x) * w + y] = v;
                    }
                }
            }
            x0 = x1;
        }
        y0 = y1;
    }
}

/// 预计算物理像素到逻辑像素的等比双线性采样映射：(i0, i1, 权重 0..256)。
/// 留边区域源坐标夹到 0/边缘，等价于边缘像素延展，不会出现白边或变形。
fn build_uniform_map(dst: usize, src: usize, scale: f32, offset: f32) -> Vec<(usize, usize, u32)> {
    let mut m = Vec::with_capacity(dst);
    if dst == 0 || src == 0 { return m; }
    if dst == src && (scale - 1.0).abs() < 1e-6 && offset.abs() < 1e-6 {
        for i in 0..dst { m.push((i, i, 0)); }
        return m;
    }
    let inv = 1.0 / scale.max(1e-6);
    for i in 0..dst {
        let s = ((i as f32 + 0.5 - offset) * inv - 0.5).clamp(0.0, (src - 1) as f32);
        let i0 = s.floor() as usize;
        let i1 = (i0 + 1).min(src - 1);
        let f = (((s - i0 as f32) * 256.0) + 0.5) as u32;
        m.push((i0, i1, f.min(256)));
    }
    m
}

const WAVEFORM_DU: u32 = 1;
const WAVEFORM_GC16: u32 = 2;
const WAVEFORM_GC16_FAST: u32 = 3;
const WAVEFORM_GL16_MTK: u32 = 3; // MTK_WAVEFORM_MODE_GL16
const WAVEFORM_GLR16: u32 = 4; // MTK_WAVEFORM_MODE_GLR16 / REAGL（也用于 Zelda/Rex 的 GLR16）
const WAVEFORM_REAGL_K51: u32 = 8; // i.MX6SL 的 WAVEFORM_MODE_REAGL
const WAVEFORM_AUTO: u32 = 257; // Zelda/Rex/MTK 驱动的 AUTO 波形
const EPDC_FLAG_FORCE_MONOCHROME: u32 = 2;
const UPDATE_MODE_PARTIAL: u32 = 0;
const UPDATE_MODE_FULL: u32 = 1;
const TEMP_USE_AMBIENT: i32 = 0x1000;
const MTK_EPDC_FLAG_ENABLE_SWIPE: u32 = 0x10000;
// MTK SwipeData 方向（FBInk MTK_SWIPE_DIRECTION_INDEX_E）：0 下 1 上 2 左 3 右
const SWIPE_DOWN: u32 = 0;
const SWIPE_UP: u32 = 1;
const SWIPE_LEFT: u32 = 2;
const SWIPE_RIGHT: u32 = 3;
const SWIPE_STEPS: u32 = 12;

/// 翻页方向映射到 MTK 原生 swipe 的物理方向。
/// 物理帧始终是竖屏布局；横屏时画布已被转置，视觉上的左右翻页对应物理上下。
fn mtk_swipe_dir(page_dir: i8, orient: u8) -> u32 {
    let forward = page_dir >= 0;
    match orient {
        ORIENT_LEFT => if forward { SWIPE_DOWN } else { SWIPE_UP },
        ORIENT_RIGHT => if forward { SWIPE_UP } else { SWIPE_DOWN },
        _ => if forward { SWIPE_LEFT } else { SWIPE_RIGHT },
    }
}

/// 是否允许发送 MTK 原生 swipe ioctl：
/// 仅 hwtcon_v2 驱动验证支持；新 MT8115 的 plain hwtcon（Scribe 3）发送 swipe 会导致
/// hwtcon_core_trigger_pipeline 等待 WB 超时并触发内核 panic，必须禁用并回退普通刷新。
fn fb_native_swipe_supported(backend: Backend, fb_name: &str) -> bool {
    backend.supports_swipe() && fb_name.contains("hwtcon_v2")
}

/// 翻页动画路径：MTK hwtcon_v2 原生支持 swipe 时走硬件 swipe，其余走软件模拟擦除渐显。
fn mtk_native_swipe_supported(backend: Backend, swipe_supported: bool) -> bool {
    backend == Backend::MtkEbc && swipe_supported
}

/// MTK 软件翻页动画条带波形：清晰/均衡用 GL16 局部保留灰阶，极速用 DU 局部 + 强制黑白。
fn mtk_wipe_waveform_for(refresh_mode: u8) -> (u32, u32, u32) {
    if refresh_mode == 2 {
        (WAVEFORM_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME)
    } else {
        (WAVEFORM_GL16_MTK, UPDATE_MODE_PARTIAL, 0)
    }
}

/// 软件翻页动画的竖向条带边界（参考 KOReader Swipe Animation 的 buildStripEdges）：
/// 内部切割点按 align 对齐（i.MX EPDC 局部更新按 8 像素对齐），最后一条保持真实宽度。
fn wipe_edges(width: usize, steps: usize, align: usize) -> Vec<usize> {
    let steps = steps.max(2);
    let mut edges = vec![0usize];
    let use_align = align >= 2;
    for i in 1..steps {
        let raw = width * i / steps;
        let cut = if use_align { ((raw + align / 2) / align) * align } else { raw };
        if cut > *edges.last().unwrap_or(&0) && cut < width {
            edges.push(cut);
        }
    }
    edges.push(width);
    edges
}

/// 无原生翻页动画的后端（i.MX）软件擦除渐显动画使用的局部波形：
/// 清晰/均衡用 GC16_FAST（k51）或 AUTO（Rex/Zelda），极速用 DU+FORCE_MONOCHROME。
fn mxcfb_wipe_waveform_for(backend: Backend, refresh_mode: u8) -> (u32, u32, u32, u32, u32) {
    let hist_gray = if backend == Backend::Mxcfb { WAVEFORM_GC16_FAST } else { WAVEFORM_GC16 };
    if refresh_mode == 2 {
        (WAVEFORM_DU, UPDATE_MODE_PARTIAL, WAVEFORM_DU, hist_gray, EPDC_FLAG_FORCE_MONOCHROME)
    } else {
        match backend {
            Backend::Mxcfb => (WAVEFORM_GC16_FAST, UPDATE_MODE_PARTIAL, WAVEFORM_DU, WAVEFORM_GC16_FAST, 0),
            _ => (WAVEFORM_AUTO, UPDATE_MODE_PARTIAL, WAVEFORM_DU, WAVEFORM_GC16, 0),
        }
    }
}

/// 按硬件后端/刷新档位选择 i.MX mxcfb 波形（参考 KOReader framebuffer_mxcfb.lua）。
fn mxcfb_waveform_for(backend: Backend, refresh_mode: u8, full: bool, allow_du: bool) -> (u32, u32, u32, u32, u32) {
    let reagl = if backend == Backend::Mxcfb { WAVEFORM_REAGL_K51 } else { WAVEFORM_GLR16 };
    if full {
        return (WAVEFORM_GC16, UPDATE_MODE_FULL, WAVEFORM_DU, WAVEFORM_GC16, 0);
    }
    match refresh_mode {
        // 极速档：仅阅读翻页（纯文字）用 DU；界面局部刷新改用均衡档波形保留灰阶，避免整块区域发糊
        2 if allow_du => {
            let hist_gray = if backend == Backend::Mxcfb { WAVEFORM_GC16_FAST } else { WAVEFORM_GC16 };
            (WAVEFORM_DU, UPDATE_MODE_PARTIAL, WAVEFORM_DU, hist_gray, EPDC_FLAG_FORCE_MONOCHROME)
        }
        1 | 2 => match backend {
            Backend::Mxcfb => (WAVEFORM_GC16_FAST, UPDATE_MODE_PARTIAL, WAVEFORM_DU, WAVEFORM_GC16_FAST, 0),
            _ => (WAVEFORM_AUTO, UPDATE_MODE_PARTIAL, WAVEFORM_DU, WAVEFORM_GC16, 0),
        },
        3 => (WAVEFORM_GC16, UPDATE_MODE_FULL, WAVEFORM_DU, WAVEFORM_GC16, 0),
        _ => (reagl, UPDATE_MODE_FULL, reagl, reagl, 0),
    }
}

/// 按刷新档位选择 MTK hwtcon 波形（参考 KOReader refresh_mtk）。
fn mtk_waveform_for(refresh_mode: u8, full: bool, allow_du: bool) -> (u32, u32, u32) {
    if full {
        return (WAVEFORM_GC16, UPDATE_MODE_FULL, 0);
    }
    match refresh_mode {
        // 极速档：仅阅读翻页（纯文字）用 DU；界面局部刷新改用 GL16 保留 16 级灰阶，避免竖条区域发糊
        2 if allow_du => (WAVEFORM_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME),
        1 | 2 => (3, UPDATE_MODE_PARTIAL, 0), // MTK_WAVEFORM_MODE_GL16
        3 => (WAVEFORM_GC16, UPDATE_MODE_FULL, 0),
        _ => (WAVEFORM_GLR16, UPDATE_MODE_FULL, 0),
    }
}

/// PW3（i.MX6SL classic EPDC）正文翻页可延迟等待波形完成：
/// 提交后先返回以响应输入/渲染，下一次覆盖显存前再统一等待 marker。
/// 与参考实现 Legado-plus-for-Kindle 的 defer_text 策略一致。
fn defer_text_wait_supported(profile_id: &str, backend: Backend) -> bool {
    backend == Backend::Mxcfb && profile_id == "pw3"
}

pub struct Framebuffer {
    fd: c_int,
    mem: *mut u8,
    len: usize,
    marker: u32,
    pub partial_count: u32,
    reader_page_count: u32,
    /// 自上次全刷以来累计变化的像素数（对应原厂 sensitivity accrue）
    accrued_changed: u64,
    /// 上一次整屏 GC16 的时间，用于定时全刷与防抖
    last_full: Option<std::time::Instant>,
    pub partial_refresh: bool,
    pub refresh_mode: u8,
    /// 本次局部刷新是否允许 DU 单色波形（仅阅读翻页为 true；界面局部刷新保留灰阶）
    allow_du_partial: bool,
    /// 下一次局部刷新提交后不等待完成（连续调亮度等交互保持跟手）
    pub skip_wait: bool,
    /// 环境变量 LEGADO_WAIT 的缓存值（避免每次局部刷新都读 env）
    wait_env: Option<bool>,
    /// 是否允许正文翻页延迟等待（仅 PW3）
    defer_text: bool,
    /// 本次呈现是否为可延迟等待的正文翻页
    defer_text_page: bool,
    /// 已提交但尚未等待完成的 update marker，覆盖显存/关屏/退出前统一 drain
    pending_markers: Vec<u32>,
    /// 16 级硬件灰阶上通过 4×4 Bayer 有序抖动模拟 256 级灰阶
    pub dither_256: bool,
    /// 上一次提交的原始画布，用于计算脏矩形
    prev: Vec<u8>,
    has_prev: bool,
    /// 翻页动画开关：MTK 原生 swipe / i.MX 软件擦除渐显；可由正文“更多”菜单运行时切换
    swipe_on: bool,
    /// 环境变量 LEGADO_SWIPE 是否允许动画（测试/排障可强制关闭）
    swipe_env: bool,
    /// 上一次提交是否处于菜单/弹窗/浮层（用于识别浮层关闭并整屏非闪恢复）
    prev_overlay: bool,
    /// 固件/驱动是否仍接受原生 swipe 标志（ioctl 拒绝后永久关闭）
    swipe_supported: bool,
    /// MTK fast mode 是否已开启（退出时需要恢复关闭，避免影响原厂 UI）
    mtk_fast_mode: bool,
    /// 物理屏幕与帧缓冲布局
    phys_w: usize,
    phys_h: usize,
    stride: usize,
    xoff: usize,
    yoff: usize,
    backend: Backend,
    /// 缩放后的物理帧（逻辑画布 -> 物理像素）
    frame: Vec<u8>,
    xmap: Vec<(usize, usize, u32)>,
    ymap: Vec<(usize, usize, u32)>,
    view: ViewTransform,
}

impl Framebuffer {
    pub fn open(path: &str, profile: &DeviceProfile) -> Result<Self, String> {
        let cpath = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDWR) };
        if fd < 0 { return Err(format!("open {} failed: {}", path, std::io::Error::last_os_error())); }
        let mut vi = FbVarScreenInfo::default();
        let r = unsafe { ioctl_mut(fd, FBIOGET_VSCREENINFO, &mut vi) };
        let (mut phys_w, mut phys_h, mut stride, mut virt_h, bpp) = if r == 0 && vi.xres > 0 && vi.yres > 0 {
            let xr = vi.xres as usize;
            let yr = vi.yres as usize;
            let xv = if vi.xres_virtual as usize >= xr { vi.xres_virtual as usize } else { xr };
            let yv = if vi.yres_virtual as usize >= yr { vi.yres_virtual as usize } else { yr };
            (xr, yr, xv, yv, vi.bits_per_pixel)
        } else {
            eprintln!("fb: FBIOGET_VSCREENINFO failed ({}), fallback {}x{}", std::io::Error::last_os_error(), profile.width, profile.height);
            (profile.width, profile.height, profile.width, profile.height, 8)
        };
        // 调试/模拟器缩放验证：LEGADO_SCREEN=WxH 可在不改驱动的情况下按指定物理分辨率渲染
        if let Ok(v) = std::env::var("LEGADO_SCREEN") {
            let low = v.trim().to_ascii_lowercase();
            if let Some((w, h)) = low.split_once('x') {
                if let (Ok(w), Ok(h)) = (w.parse::<usize>(), h.parse::<usize>()) {
                    if w >= 320 && h >= 320 && w <= stride && h <= virt_h {
                        phys_w = w; phys_h = h;
                        eprintln!("fb: LEGADO_SCREEN override {}x{}", phys_w, phys_h);
                    }
                }
            }
        }
        if bpp != 8 {
            unsafe { libc::close(fd); }
            return Err(format!("不支持的帧缓冲色深 {}bpp（仅支持 8bpp 灰度）", bpp));
        }
        let xoff = if r == 0 { vi.xoffset as usize } else { 0 };
        let yoff = if r == 0 { vi.yoffset as usize } else { 0 };
        let need_rows = yoff + phys_h;
        if virt_h < need_rows { virt_h = need_rows; }
        if stride < xoff + phys_w { stride = xoff + phys_w; }
        let len = stride.saturating_mul(virt_h).max(phys_w * phys_h);
        let ptr = unsafe { libc::mmap(ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if ptr == libc::MAP_FAILED { unsafe { libc::close(fd); } return Err("mmap fb0 failed".to_string()); }
        let swipe_env = std::env::var("LEGADO_SWIPE").map(|v| v != "0").unwrap_or(true);
        let swipe_on = swipe_env;
        let wait_env = std::env::var("LEGADO_WAIT").ok().map(|v| v != "0");
        let mut backend = profile.backend;
        if let Ok(v) = std::env::var("LEGADO_BACKEND") {
            let b = match v.trim().to_ascii_lowercase().as_str() {
                "mtk" | "mtk-ebc" | "ebc" => Some(Backend::MtkEbc),
                "mxcfb" | "k51" | "imx" => Some(Backend::Mxcfb),
                "rex" | "mxcfb-rex" => Some(Backend::MxcfbRex),
                "zelda" | "mxcfb-zelda" => Some(Backend::MxcfbZelda),
                "fb" | "fbonly" | "none" => Some(Backend::FbOnly),
                _ => None,
            };
            if let Some(b) = b { backend = b; }
        }
        let view = uniform_view_transform(phys_w, phys_h);
        let xmap = build_uniform_map(phys_w, SCREEN_W, view.scale, view.off_x);
        let ymap = build_uniform_map(phys_h, SCREEN_H, view.scale, view.off_y);
        let frame = vec![255u8; phys_w * phys_h];
        let prev = vec![0u8; phys_w * phys_h];
        let fb_name = read_fb_name();
        let supports_swipe = fb_native_swipe_supported(backend, &fb_name);
        eprintln!("fb: {} visible={}x{} stride={} virt_h={} bpp={} backend={} swipe={} auto_waveform={} model={} scale={:.4} offset=({:.1},{:.1})",
            fb_name, phys_w, phys_h, stride, virt_h, bpp, backend.label(), supports_swipe, backend.supports_auto_waveform(), profile.id, view.scale, view.off_x, view.off_y);
        let mut fb = Framebuffer {
            fd, mem: ptr as *mut u8, len, marker: 0, partial_count: 0, reader_page_count: 0,
            accrued_changed: 0, last_full: None, partial_refresh: false, refresh_mode: 0, allow_du_partial: false, skip_wait: false,
            wait_env, defer_text: defer_text_wait_supported(&profile.id, backend), defer_text_page: false, pending_markers: Vec::new(),
            dither_256: false, prev, has_prev: false, swipe_on, swipe_env, prev_overlay: false, swipe_supported: supports_swipe,
            mtk_fast_mode: false,
            phys_w, phys_h, stride, xoff, yoff, backend, frame, xmap, ymap, view,
        };
        if fb.backend == Backend::MtkEbc {
            fb.set_mtk_fast_mode(true);
        }
        Ok(fb)
    }

    /// MTK hwtcon：切换驱动 fast mode，防止驱动把局部刷新静默升级为 REAGL（参考 KOReader）。
    /// flags = UPDATE_FLAGS_FAST_MODE | (on ? UPDATE_FLAGS_MODE_FAST_FLAG : 0)。
    fn set_mtk_fast_mode(&mut self, on: bool) {
        if self.backend != Backend::MtkEbc { return; }
        let flags: u32 = UPDATE_FLAGS_FAST_MODE | if on { UPDATE_FLAGS_MODE_FAST_FLAG } else { 0 };
        let r = unsafe { libc::ioctl(self.fd, IOCTL_MXCFB_SET_UPDATE_FLAGS_MTK as _, &flags as *const u32) };
        if r < 0 {
            eprintln!("fb: MXCFB_SET_UPDATE_FLAGS_MTK({}) failed: {}", on, std::io::Error::last_os_error());
        } else {
            self.mtk_fast_mode = on;
            eprintln!("fb: mtk fast mode {}", if on { "enabled" } else { "disabled" });
        }
    }

    /// 运行时开关翻页动画（仍受 LEGADO_SWIPE=0 环境变量约束）
    pub fn set_page_animation(&mut self, enabled: bool) { self.swipe_on = self.swipe_env && enabled; }
    /// 逻辑画布 -> 物理屏幕的等比缩放/居中变换，触摸输入用其反算逻辑坐标。
    pub fn view_transform(&self) -> ViewTransform { self.view }

    /// 把逻辑 1272×1696 画布缩放到物理帧（双线性）；分辨率一致时直接拷贝。
    fn compose(&self, canvas: &[u8], out: &mut Vec<u8>) {
        let (pw, ph) = (self.phys_w, self.phys_h);
        out.resize(pw * ph, 255);
        if canvas.len() < SCREEN_W * SCREEN_H {
            out.fill(255);
            return;
        }
        if pw == SCREEN_W && ph == SCREEN_H {
            out[..SCREEN_W * SCREEN_H].copy_from_slice(&canvas[..SCREEN_W * SCREEN_H]);
            return;
        }
        let sw = SCREEN_W;
        for py in 0..ph {
            let (y0, y1, wy) = self.ymap[py];
            let row0 = y0 * sw;
            let row1 = y1 * sw;
            let dst_row = py * pw;
            if wy == 0 && y0 == y1 {
                for px in 0..pw {
                    let (x0, x1, wx) = self.xmap[px];
                    let v = if wx == 0 || x0 == x1 {
                        canvas[row0 + x0]
                    } else {
                        ((canvas[row0 + x0] as u32 * (256 - wx) + canvas[row0 + x1] as u32 * wx + 128) >> 8) as u8
                    };
                    out[dst_row + px] = v;
                }
            } else {
                for px in 0..pw {
                    let (x0, x1, wx) = self.xmap[px];
                    let p00 = canvas[row0 + x0] as u32;
                    let p01 = canvas[row0 + x1] as u32;
                    let p10 = canvas[row1 + x0] as u32;
                    let p11 = canvas[row1 + x1] as u32;
                    let top = p00 * (256 - wx) + p01 * wx;
                    let bot = p10 * (256 - wx) + p11 * wx;
                    let v = (top * (256 - wy) + bot * wy + 32768) >> 16;
                    out[dst_row + px] = v.min(255) as u8;
                }
            }
        }
    }

    /// 向帧缓冲提交一帧画布：
    /// - 横屏：Canvas 已是物理分辨率（宽=phys_h、高=phys_w），只做无损转置回竖屏物理布局，绝不缩放；
    /// - 竖屏：Canvas 已是物理分辨率时直接提交；
    /// - 传入逻辑 1272×1696 缓冲（如休眠屏保图）时等比缩放到物理帧。
    pub fn present(&mut self, canvas: &[u8], clean: bool, reader_page: bool, overlay: bool, page_dir: i8) {
        let n = self.phys_w * self.phys_h;
        let dir = orientation();
        if dir != ORIENT_PORTRAIT && canvas.len() == n {
            let mut frame = std::mem::take(&mut self.frame);
            if frame.len() != n { frame.resize(n, 255); }
            transpose_landscape_to_portrait_dir(canvas, &mut frame, self.phys_w, self.phys_h, dir);
            self.present_frame(&frame, clean, reader_page, overlay, page_dir);
            self.frame = frame;
            return;
        }
        if canvas.len() == n {
            self.present_frame(canvas, clean, reader_page, overlay, page_dir);
            return;
        }
        self.present_logical(canvas, clean, reader_page, overlay, page_dir);
    }

    /// 提交逻辑 1272×1696 竖屏缓冲（如休眠屏保图，与当前横竖屏状态无关）：等比缩放到物理帧后提交。
    pub fn present_logical(&mut self, canvas: &[u8], clean: bool, reader_page: bool, overlay: bool, page_dir: i8) {
        let mut frame = std::mem::take(&mut self.frame);
        self.compose(canvas, &mut frame);
        self.present_frame(&frame, clean, reader_page, overlay, page_dir);
        self.frame = frame;
    }

    /// 启动首帧（开屏图/首次 UI）：使用 GLR16/REAGL 整屏非黑闪刷新，避免 GC16 全刷造成白屏闪烁。
    pub fn present_boot(&mut self, canvas: &[u8]) {
        let now = std::time::Instant::now();
        if canvas.len() == self.phys_w * self.phys_h {
            self.restore_full(canvas, now);
        } else {
            let mut frame = std::mem::take(&mut self.frame);
            self.compose(canvas, &mut frame);
            self.restore_full(&frame, now);
            self.frame = frame;
        }
    }

    /// 当前局部刷新使用的波形（仅用于 256 级抖动判断/调试）。
    fn effective_partial_wfm(&self) -> u32 {
        match self.backend {
            Backend::MtkEbc => self.mtk_waveform(false).0,
            Backend::Mxcfb | Backend::MxcfbRex | Backend::MxcfbZelda => self.mxcfb_waveform(false).0,
            Backend::FbOnly => WAVEFORM_GC16,
        }
    }

    /// clean=整屏清理残影（切屏/开书/夜间模式/强制重绘）；reader_page=阅读翻页；
    /// overlay=当前处于菜单/弹窗/面板浮层；page_dir=翻页方向（>0 下一页，<0 上一页）。
    fn present_frame(&mut self, frame: &[u8], clean: bool, reader_page: bool, overlay: bool, page_dir: i8) {
        const FULL_DEBOUNCE_MS: u64 = 1200;
        let skip_wait = self.skip_wait;
        self.skip_wait = false;
        // 仅 PW3 正文翻页允许提交后先不等波形完成；整屏清理、浮层、动画仍同步等待
        self.defer_text_page = self.defer_text && reader_page && !clean && !overlay && !self.swipe_on;
        let was_overlay = self.prev_overlay;
        self.prev_overlay = overlay;
        let (w, h) = (self.phys_w, self.phys_h);
        let n = w * h;
        if frame.len() < n { return; }
        let canvas = &frame[..n];
        self.allow_du_partial = reader_page;
        if self.swipe_on {
            let now = std::time::Instant::now();
            if clean || !self.partial_refresh || !self.has_prev {
                self.force_gc16(canvas, now);
                return;
            }
            // 浮层关闭：仅当变化像素 ≥30% 屏或累计变化接近一屏时才整屏 GLR16/REAGL 清残影；
            // 变化小（如只关了亮度条/小面板）走下方普通脏区局部刷新，避免每次关浮层都全屏刷新耗电。
            if was_overlay && !overlay {
                let changed = count_changed_pixels(canvas, &self.prev[..n], w, h);
                let big = changed * 100 >= (n as u64) * 30
                    || self.accrued_changed.saturating_add(changed) >= n as u64;
                if big && changed > 0 {
                    self.restore_full(canvas, now);
                    return;
                }
            }
            if reader_page {
                // 两种路径：MTK hwtcon_v2 原生硬件 swipe；其余（i.MX / 无原生 swipe 的 MTK）走软件模拟
                self.swipe_update(canvas, page_dir, now);
                return;
            }
            if self.refresh_mode == 3 {
                self.force_gc16(canvas, now);
                return;
            }
            // 其余界面直接走下面的逐行脏区比较，不再先做一次全屏逐字节预检
            // 浮层内交互与其他界面（书架/发现/设置等）沿用下面的局部刷新逻辑
        }
        // 参考原厂灵敏度引擎的档位：清晰 6 页 / 均衡 12 页 / 极速 24 页；模式 3 每次全刷
        let every: u32 = match self.refresh_mode { 0 => 6, 1 => 12, 2 => 24, _ => 1 };
        // 累计变化像素达到全屏像素的 100% / 150% / 200% 时清一次残影
        let accrue_pct: u64 = match self.refresh_mode { 0 => 100, 1 => 150, 2 => 200, _ => 0 };
        // 阅读计时兜底：连续阅读 120 / 180 / 300 秒至少清一次
        let timer_secs: u64 = match self.refresh_mode { 0 => 120, 1 => 180, 2 => 300, _ => 0 };
        let screen_area = n as u64;
        let now = std::time::Instant::now();
        let since_full_ms = self.last_full.map(|t| now.duration_since(t).as_millis() as u64).unwrap_or(u64::MAX);
        let debounce_ok = since_full_ms >= FULL_DEBOUNCE_MS;

        let base_force = clean || self.refresh_mode == 3 || !self.partial_refresh || !self.has_prev;
        let mut x0 = w;
        let mut y0 = h;
        let mut x1 = 0usize;
        let mut y1 = 0usize;
        let mut changed_pixels: u64 = 0;
        let mut row_info: Vec<Option<(usize, usize)>> = Vec::new();
        if !base_force {
            // 逐行比较上一帧，记录每行实际变化的 x 范围（xmin, xmax+1）与变化像素数
            row_info.reserve(h);
            for y in 0..h {
                let off = y * w;
                let a = &canvas[off..off + w];
                let b = &self.prev[off..off + w];
                if a == b { row_info.push(None); continue; }
                let mut fx = w;
                let mut lx = 0usize;
                // 8 字节块快速跳过相同区域，只对差异块逐字节统计
                let mut x = 0usize;
                while x + 8 <= w {
                    if a[x..x + 8] != b[x..x + 8] {
                        for i in x..x + 8 {
                            if a[i] != b[i] {
                                changed_pixels += 1;
                                if fx == w { fx = i; }
                                lx = i + 1;
                            }
                        }
                    }
                    x += 8;
                }
                while x < w {
                    if a[x] != b[x] {
                        changed_pixels += 1;
                        if fx == w { fx = x; }
                        lx = x + 1;
                    }
                    x += 1;
                }
                if lx > 0 {
                    row_info.push(Some((fx, lx)));
                    if y < y0 { y0 = y; }
                    y1 = y + 1;
                    if fx < x0 { x0 = fx; }
                    if lx > x1 { x1 = lx; }
                } else {
                    row_info.push(None);
                }
            }
        }
        let page_due = reader_page && self.reader_page_count + 1 >= every;
        let timer_due = reader_page && timer_secs > 0 && since_full_ms >= timer_secs * 1000;
        let accrue_due = accrue_pct > 0 && (self.accrued_changed + changed_pixels) * 100 >= screen_area * accrue_pct;
        // 原厂分页计数只用于阅读翻页；界面小改动由累计变化像素/实际脏像素比例决定，
        // 避免切换几次菜单或筛选就周期性强制整屏 GC16。
        let auto_due = !overlay && (page_due || timer_due || accrue_due);
        let threshold_pct: u64 = match self.refresh_mode { 0 => 30, 1 => 45, 2 => 60, _ => 0 };
        // 用真实变化像素比例而非“脏外包矩形面积”判断大面积刷新：
        // 上下两处小改动不会因为外包矩形覆盖大半屏而被误判成全刷。
        // 浮层打开/交互不因面积大而整屏 GC16（保持非闪）；改为累计变化达到一屏后补一次清理。
        let area_full = threshold_pct > 0 && !reader_page && !overlay && debounce_ok
            && changed_pixels * 100 >= screen_area * threshold_pct;
        let overlay_due = overlay && debounce_ok
            && self.accrued_changed.saturating_add(changed_pixels) >= screen_area;
        let force = base_force || (auto_due && debounce_ok) || area_full || overlay_due;
        let dirty = force || changed_pixels > 0;
        if !dirty { return; }
        if force {
            self.force_gc16(canvas, now);
            return;
        }
        if reader_page { self.reader_page_count += 1; } else { self.partial_count += 1; }
        self.accrued_changed = self.accrued_changed.saturating_add(changed_pixels);
        let wfm = self.effective_partial_wfm();
        // 合并为单个局部区域提交：墨水屏每次局部刷新完成等待约 310-370ms，
        // 拆成多区域会串行累加等待时间（一次切筛选可达 1.6s）；大面积是否升级全刷仍由实际变化像素比例决定。
        let mut bands = dirty_bands(&row_info, 16, 1);
        if bands.is_empty() { bands.push((y0, y1, x0, x1)); }
        for (by0, by1, bx0, bx1) in bands {
            // 墨水屏控制器局部区域按 8 像素对齐
            let ax0 = bx0 & !7usize;
            let ay0 = by0 & !7usize;
            let ax1 = ((bx1 + 7) & !7usize).min(w);
            let ay1 = ((by1 + 7) & !7usize).min(h);
            if ax1 <= ax0 || ay1 <= ay0 { continue; }
            let rw = ax1 - ax0;
            let rh = ay1 - ay0;
            unsafe {
                self.copy_region_to_mem(canvas, ax0, ay0, rw, rh);
            }
            // DU 只有黑白两阶，不做 16 级抖动；GC16/GL16 下开启 256 灰阶抖动，只处理该区域
            if self.dither_256 && wfm != WAVEFORM_DU {
                unsafe { dither_16_region(self.mem, self.stride, ax0 + self.xoff, ay0 + self.yoff, rw, rh); }
            }
            self.msync_region(ax0, ay0, rw, rh);
            self.send_update(ax0 as u32, ay0 as u32, rw as u32, rh as u32, false, skip_wait);
        }
        self.has_prev = true;
    }

    /// 屏幕当前内容是否与画布一致（用于休眠唤醒：系统未覆盖屏幕时可跳过一次全刷）。
    #[allow(dead_code)]
    pub fn screen_matches(&self, canvas: &[u8]) -> bool {
        if self.mem.is_null() { return false; }
        let (w, h) = (self.phys_w, self.phys_h);
        let n = w * h;
        let mut tmp = Vec::new();
        let dir = orientation();
        let frame: &[u8] = if dir != ORIENT_PORTRAIT && canvas.len() == n {
            tmp.resize(n, 255);
            transpose_landscape_to_portrait_dir(canvas, &mut tmp, w, h, dir);
            &tmp
        } else if canvas.len() == n {
            canvas
        } else {
            if canvas.len() < SCREEN_W * SCREEN_H { return false; }
            self.compose(canvas, &mut tmp);
            &tmp
        };
        if self.stride == w && self.xoff == 0 && self.yoff == 0 {
            let cur = unsafe { std::slice::from_raw_parts(self.mem, n) };
            return cur == &frame[..n];
        }
        for y in 0..h {
            let row = unsafe { std::slice::from_raw_parts(self.mem.add((y + self.yoff) * self.stride + self.xoff), w) };
            if row != &frame[y * w..(y + 1) * w] { return false; }
        }
        true
    }

    /// 休眠唤醒后系统可能在屏幕底部显示“正在唤醒”横幅：对底部约 12% 区域做一次 GC16 全更新清除。
    /// 参考 KOReader Kindle outofScreenSaver 的休眠唤醒补刷逻辑。
    pub fn refresh_bottom_strip(&mut self, canvas: &[u8]) {
        let (w, h) = (self.phys_w, self.phys_h);
        let n = w * h;
        let mut frame = std::mem::take(&mut self.frame);
        let dir = orientation();
        let src: &[u8] = if dir != ORIENT_PORTRAIT && canvas.len() == n {
            if frame.len() != n { frame.resize(n, 255); }
            transpose_landscape_to_portrait_dir(canvas, &mut frame, w, h, dir);
            &frame
        } else if canvas.len() == n {
            canvas
        } else {
            self.compose(canvas, &mut frame);
            &frame
        };
        let strip_h = ((h as f32) * 0.12).ceil() as usize;
        let y0 = h.saturating_sub(strip_h);
        if self.mem.is_null() || src.len() < n || strip_h == 0 {
            self.frame = frame;
            return;
        }
        unsafe { self.copy_region_to_mem(src, 0, y0, w, strip_h); }
        self.msync_region(0, y0, w, strip_h);
        self.has_prev = true;
        self.frame = frame;
        self.send_update(0, y0 as u32, w as u32, strip_h as u32, true, false);
    }

    /// 整屏 GC16（带反相清除）：开书/切屏、菜单浮层、夜间模式切换时使用。
    fn force_gc16(&mut self, canvas: &[u8], now: std::time::Instant) {
        self.partial_count = 0;
        self.reader_page_count = 0;
        self.accrued_changed = 0;
        self.last_full = Some(now);
        let (w, h) = (self.phys_w, self.phys_h);
        unsafe { self.copy_full_to_mem(canvas); }
        self.has_prev = true;
        if self.dither_256 {
            unsafe { dither_16_region(self.mem, self.stride, self.xoff, self.yoff, w, h); }
        }
        self.msync_full();
        self.send_update(0, 0, w as u32, h as u32, true, false);
    }

    /// 阅读翻页两条路径：
    /// - MTK 原生支持：`mtk_native_swipe_update`（hwtcon_v2 硬件 swipe）；
    /// - 软件模拟：`wipe_animation_update`（i.MX 与无原生 swipe 的 MTK 等）。
    fn swipe_update(&mut self, canvas: &[u8], page_dir: i8, now: std::time::Instant) {
        if mtk_native_swipe_supported(self.backend, self.swipe_supported) {
            self.mtk_native_swipe_update(canvas, page_dir, now);
        } else {
            self.wipe_animation_update(canvas, page_dir, now);
        }
    }

    /// MTK 原生硬件翻页动画（hwtcon_v2）：整屏一次提交，由驱动完成 swipe 扫描。
    fn mtk_native_swipe_update(&mut self, canvas: &[u8], page_dir: i8, now: std::time::Instant) {
        self.partial_count = 0;
        self.reader_page_count = 0;
        self.accrued_changed = 0;
        self.last_full = Some(now);
        let (w, h) = (self.phys_w, self.phys_h);
        unsafe { self.copy_full_to_mem(canvas); }
        self.has_prev = true;
        if self.dither_256 {
            unsafe { dither_16_region(self.mem, self.stride, self.xoff, self.yoff, w, h); }
        }
        self.msync_full();
        let dir = mtk_swipe_dir(page_dir, orientation());
        self.send_update_swipe(0, 0, w as u32, h as u32, dir);
    }

    /// i.MX（Voyage/PW3/Oasis/PW4 等无原生翻页动画机型）软件翻页动画：
    /// 参考 KOReader Swipe Animation 的“擦除渐显”方案——旧页留在屏幕上，
    /// 按翻页方向把新页切成若干竖向条带逐条局部刷新揭示；每 N 页做一次整屏 GC16 清残影。
    fn wipe_animation_update(&mut self, canvas: &[u8], page_dir: i8, now: std::time::Instant) {
        let every: u32 = match self.refresh_mode { 0 => 6, 1 => 12, 2 => 24, _ => 1 };
        self.reader_page_count = self.reader_page_count.wrapping_add(1);
        if self.refresh_mode == 3 || self.reader_page_count >= every {
            self.force_gc16(canvas, now);
            eprintln!("fb wipe clearing refresh (mode={})", self.refresh_mode);
            return;
        }
        self.partial_count = 0;
        self.accrued_changed = 0;
        self.last_full = Some(now);
        let (w, h) = (self.phys_w, self.phys_h);
        unsafe { self.copy_full_to_mem(canvas); }
        self.has_prev = true;
        if self.dither_256 {
            unsafe { dither_16_region(self.mem, self.stride, self.xoff, self.yoff, w, h); }
        }
        self.msync_full();
        if self.backend == Backend::FbOnly { return; }
        // 横屏时帧已转置为竖屏物理布局：视觉上的横向翻页在物理帧里是纵向，条带改为上下分段
        let orient = orientation();
        let strips_along_y = orient != ORIENT_PORTRAIT;
        let span = if strips_along_y { h } else { w };
        let steps = if w > h { 6 } else { 8 };
        let edges = wipe_edges(span, steps, 8);
        let nslots = edges.len().saturating_sub(1);
        if nslots < 2 {
            if self.backend == Backend::MtkEbc {
                self.send_update_mtk_raw(0, 0, w as u32, h as u32, WAVEFORM_GC16, UPDATE_MODE_FULL, 0, true, false);
            } else {
                let wfm = match self.backend { Backend::Mxcfb => WAVEFORM_REAGL_K51, _ => WAVEFORM_GLR16 };
                self.send_update_mxcfb(0, 0, w as u32, h as u32, wfm, UPDATE_MODE_FULL, wfm, wfm, 0, true, true);
            }
            return;
        }
        let mtk = self.backend == Backend::MtkEbc;
        let (wfm, mode, hbw, hgray, flags) = if mtk {
            let (wfm, mode, flags) = mtk_wipe_waveform_for(self.refresh_mode);
            (wfm, mode, 0, 0, flags)
        } else {
            mxcfb_wipe_waveform_for(self.backend, self.refresh_mode)
        };
        let t0 = std::time::Instant::now();
        let mut ok = true;
        let forward = page_dir >= 0;
        // 新页揭示顺序按视觉翻页方向：下一页从视觉右侧向左侧擦除，上一页反之。
        // 物理条带序号沿视觉横轴递增；横屏转置后左横方向的视觉横轴与物理 y 轴反向。
        let reveal_high_first = match orient {
            ORIENT_LEFT => !forward,
            ORIENT_RIGHT => forward,
            _ => forward,
        };
        // 条带互不重叠，异步排队揭示，不再逐条同步等待波形完成；
        // 下一次覆盖显存前由 flush_pending_markers 统一等待（参考 Legado-plus 的动画提交方式）。
        for i in 1..=nslots {
            let idx = if reveal_high_first { nslots - i } else { i - 1 };
            let a = edges[idx];
            let b = edges[idx + 1];
            if b <= a { continue; }
            let (rx, ry, rw, rh) = if strips_along_y {
                (0usize, a, w, b - a)
            } else {
                (a, 0usize, b - a, h)
            };
            self.msync_region(rx, ry, rw, rh);
            let sent = if mtk {
                self.send_update_mtk_raw(rx as u32, ry as u32, rw as u32, rh as u32, wfm, mode, flags, false, true)
            } else {
                self.send_update_mxcfb(rx as u32, ry as u32, rw as u32, rh as u32, wfm, mode, hbw, hgray, flags, false, true)
            };
            if !sent { ok = false; break; }
            if i < nslots { std::thread::sleep(std::time::Duration::from_millis(20)); }
        }
        crate::trace_log!("fb wipe dir={} steps={} strips={} orient={} axis={} wfm={} mode={} time={}ms ok={} pending={}",
            if forward { 1 } else { -1 }, steps, nslots, orient, if strips_along_y { "y" } else { "x" }, wfm, mode, t0.elapsed().as_millis(), ok, self.pending_markers.len());
        if !ok && self.backend != Backend::FbOnly {
            self.restore_full(canvas, now);
        }
    }

    /// 浮层关闭恢复：整屏 GLR16/REAGL + FULL，不带 swipe 动画，非黑闪且能盖掉浮层残影。
    fn restore_full(&mut self, canvas: &[u8], now: std::time::Instant) {
        self.partial_count = 0;
        self.reader_page_count = 0;
        self.accrued_changed = 0;
        self.last_full = Some(now);
        let (w, h) = (self.phys_w, self.phys_h);
        unsafe { self.copy_full_to_mem(canvas); }
        self.has_prev = true;
        if self.dither_256 {
            unsafe { dither_16_region(self.mem, self.stride, self.xoff, self.yoff, w, h); }
        }
        self.msync_full();
        match self.backend {
            Backend::MtkEbc => {
                self.marker = self.marker.wrapping_add(1).max(1);
                let update = UpdateMtk {
                    top: 0, left: 0, width: w as u32, height: h as u32,
                    waveform_mode: WAVEFORM_GLR16,
                    update_mode: UPDATE_MODE_FULL,
                    update_marker: self.marker,
                    temp: TEMP_USE_AMBIENT,
                    flags: 0,
                    dither_mode: 0,
                    quant_bit: 0,
                    alt: AltBuffer::default(),
                    swipe: SwipeData::default(),
                    hist_bw_waveform_mode: WAVEFORM_GLR16,
                    hist_gray_waveform_mode: WAVEFORM_GLR16,
                    ts_pxp: 0,
                    ts_epdc: 0,
                };
                let t0 = std::time::Instant::now();
                let r = unsafe { ioctl_send(self.fd, IOCTL_SEND_UPDATE_MTK, &update as *const UpdateMtk) };
                let send_us = t0.elapsed().as_micros();
                if r < 0 {
                    let e = std::io::Error::last_os_error();
                    eprintln!("SEND_UPDATE_MTK restore failed: {}, fallback GC16 full", e);
                    if e.raw_os_error() == Some(libc::ENOTTY) || e.raw_os_error() == Some(libc::ENOSYS) {
                        self.backend = Backend::FbOnly;
                        eprintln!("fb: refresh ioctl unavailable, fallback to fb-only");
                        return;
                    }
                    self.send_update(0, 0, w as u32, h as u32, true, false);
                    return;
                }
                let t1 = std::time::Instant::now();
                let mut md = MarkerData { update_marker: self.marker, collision_test: 0 };
                let rv = unsafe { ioctl_mut(self.fd, IOCTL_WAIT_COMPLETE, &mut md as *mut MarkerData) };
                let err = if rv < 0 { format!(" err={}", std::io::Error::last_os_error()) } else { String::new() };
                crate::trace_log!("fb restore wfm={} mode={} flags=0x{:x} send={}us wait={}ms rv={}{}",
                    WAVEFORM_GLR16, UPDATE_MODE_FULL, 0u32, send_us, t1.elapsed().as_millis(), rv, err);
            }
            Backend::FbOnly => {}
            _ => {
                let wfm = match self.backend {
                    Backend::Mxcfb => WAVEFORM_REAGL_K51,
                    _ => WAVEFORM_GLR16,
                };
                self.send_update_mxcfb(0, 0, w as u32, h as u32, wfm, UPDATE_MODE_FULL, wfm, wfm, 0, true, false);
            }
        }
    }

    fn send_update_swipe(&mut self, left: u32, top: u32, w: u32, h: u32, direction: u32) {
        self.marker = self.marker.wrapping_add(1).max(1);
        let update = UpdateMtk {
            top, left, width: w, height: h,
            waveform_mode: WAVEFORM_GLR16,
            // REAGL 更新按 KOReader/驱动要求使用 FULL（区域全更新，不是 GC16 反相全刷）
            update_mode: UPDATE_MODE_FULL,
            update_marker: self.marker,
            temp: TEMP_USE_AMBIENT,
            flags: MTK_EPDC_FLAG_ENABLE_SWIPE,
            dither_mode: 0,
            quant_bit: 0,
            alt: AltBuffer::default(),
            swipe: SwipeData { direction, steps: SWIPE_STEPS },
            // 历史波形用 GC16：每次 swipe 同时清掉上一页残留，无需额外整屏 GC16
            hist_bw_waveform_mode: WAVEFORM_GC16,
            hist_gray_waveform_mode: WAVEFORM_GC16,
            ts_pxp: 0,
            ts_epdc: 0,
        };
        let t0 = std::time::Instant::now();
        let r = unsafe { ioctl_send(self.fd, IOCTL_SEND_UPDATE_MTK, &update as *const UpdateMtk) };
        let send_us = t0.elapsed().as_micros();
        if r < 0 {
            let e = std::io::Error::last_os_error();
            let errno = e.raw_os_error();
            if errno == Some(libc::ENOTTY) || errno == Some(libc::ENOSYS) {
                self.backend = Backend::FbOnly;
                eprintln!("fb: refresh ioctl unavailable, fallback to fb-only");
                return;
            }
            eprintln!("SEND_UPDATE_MTK swipe failed: {} (errno={:?})", e, errno);
            self.swipe_supported = false;
            eprintln!("fb: native swipe disabled after ioctl rejection, fallback to normal refresh");
            self.send_update(0, 0, w, h, false, false);
            return;
        }
        let t1 = std::time::Instant::now();
        if self.wait_env == Some(true) {
            let mut md = MarkerData { update_marker: self.marker, collision_test: 0 };
            let rv = unsafe { ioctl_mut(self.fd, IOCTL_WAIT_COMPLETE, &mut md as *mut MarkerData) };
            let err = if rv < 0 { format!(" err={}", std::io::Error::last_os_error()) } else { String::new() };
            crate::trace_log!("fb swipe dir={} steps={} rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us wait={}ms rv={}{}",
                direction, SWIPE_STEPS, left, top, w, h, update.waveform_mode, update.update_mode, update.flags, send_us, t1.elapsed().as_millis(), rv, err);
        } else {
            self.pending_markers.push(self.marker);
            crate::trace_log!("fb swipe dir={} steps={} rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us deferred pending={}",
                direction, SWIPE_STEPS, left, top, w, h, update.waveform_mode, update.update_mode, update.flags, send_us, self.pending_markers.len());
        }
    }

    fn send_update(&mut self, left: u32, top: u32, w: u32, h: u32, full: bool, skip_wait: bool) {
        match self.backend {
            Backend::MtkEbc => self.send_update_mtk(left, top, w, h, full, skip_wait),
            Backend::Mxcfb | Backend::MxcfbRex | Backend::MxcfbZelda => {
                let (wfm, mode, hbw, hgray, flags) = self.mxcfb_waveform(full);
                self.send_update_mxcfb(left, top, w, h, wfm, mode, hbw, hgray, flags, full, false);
            }
            Backend::FbOnly => {}
        }
    }

    fn mxcfb_waveform(&self, full: bool) -> (u32, u32, u32, u32, u32) {
        mxcfb_waveform_for(self.backend, self.refresh_mode, full, self.allow_du_partial)
    }

    fn mtk_waveform(&self, full: bool) -> (u32, u32, u32) {
        mtk_waveform_for(self.refresh_mode, full, self.allow_du_partial)
    }

    fn send_update_mtk(&mut self, left: u32, top: u32, w: u32, h: u32, full: bool, skip_wait: bool) {
        let (wfm, update_mode, flags) = self.mtk_waveform(full);
        let _ = self.send_update_mtk_raw(left, top, w, h, wfm, update_mode, flags, full, skip_wait);
    }

    /// MTK 底层更新提交：可指定波形/模式/标志（供普通刷新与软件翻页动画条带复用）。
    #[allow(clippy::too_many_arguments)]
    fn send_update_mtk_raw(&mut self, left: u32, top: u32, w: u32, h: u32, mut wfm: u32, mut update_mode: u32, mut flags: u32, full: bool, skip_wait: bool) -> bool {
        let mut hist_bw = if wfm == WAVEFORM_GLR16 || wfm == 5 { wfm } else { WAVEFORM_DU };
        let mut hist_gray = if wfm == WAVEFORM_GLR16 || wfm == 5 { wfm } else { WAVEFORM_GC16 };
        let default_wait = self.refresh_mode != 2 || !self.allow_du_partial;
        let wait_partial = self.wait_env.unwrap_or(default_wait) && !skip_wait;
        let mut fallback_tried = false;
        loop {
            self.marker = self.marker.wrapping_add(1).max(1);
            let update = UpdateMtk {
                top, left, width: w, height: h,
                waveform_mode: wfm,
                update_mode,
                update_marker: self.marker,
                temp: TEMP_USE_AMBIENT,
                flags,
                dither_mode: 0,
                quant_bit: 0,
                alt: AltBuffer::default(),
                swipe: SwipeData { direction: 0, steps: 0 },
                hist_bw_waveform_mode: hist_bw,
                hist_gray_waveform_mode: hist_gray,
                ts_pxp: 0,
                ts_epdc: 0,
            };
            let t0 = std::time::Instant::now();
            let r = unsafe { ioctl_send(self.fd, IOCTL_SEND_UPDATE_MTK, &update as *const UpdateMtk) };
            let send_us = t0.elapsed().as_micros();
            if r < 0 {
                let e = std::io::Error::last_os_error();
                let errno = e.raw_os_error();
                if errno == Some(libc::ENOTTY) || errno == Some(libc::ENOSYS) {
                    self.backend = Backend::FbOnly;
                    eprintln!("fb: refresh ioctl unavailable, fallback to fb-only");
                    return false;
                }
                if !fallback_tried && (wfm != WAVEFORM_GC16 || flags != 0)
                    && (errno == Some(libc::EINVAL) || errno == Some(libc::EOPNOTSUPP)) {
                    eprintln!("SEND_UPDATE_MTK rejected (wfm={} mode={} flags=0x{:x} errno={:?}), fallback GC16",
                        wfm, update_mode, flags, errno);
                    fallback_tried = true;
                    wfm = WAVEFORM_GC16;
                    flags = 0;
                    hist_bw = WAVEFORM_DU;
                    hist_gray = WAVEFORM_GC16;
                    continue;
                }
                if fallback_tried && update_mode != UPDATE_MODE_FULL
                    && (errno == Some(libc::EINVAL) || errno == Some(libc::EOPNOTSUPP)) {
                    eprintln!("SEND_UPDATE_MTK GC16 partial rejected, retry GC16 FULL");
                    update_mode = UPDATE_MODE_FULL;
                    continue;
                }
                eprintln!("SEND_UPDATE_MTK failed: {}", e);
                return false;
            }
            let t1 = std::time::Instant::now();
            let force_wait = self.wait_env == Some(true);
            let should_wait = update_mode == UPDATE_MODE_FULL || wait_partial || force_wait;
            let defer = !full && !force_wait
                && (skip_wait || self.wait_env == Some(false) || !should_wait);
            if defer {
                self.pending_markers.push(self.marker);
                crate::trace_log!("fb mtk partial deferred rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us pending={}",
                    left, top, w, h, wfm, update_mode, flags, send_us, self.pending_markers.len());
                return true;
            }
            if should_wait {
                let mut md = MarkerData { update_marker: self.marker, collision_test: 0 };
                let rv = unsafe { ioctl_mut(self.fd, IOCTL_WAIT_COMPLETE, &mut md as *mut MarkerData) };
                let err = if rv < 0 { format!(" err={}", std::io::Error::last_os_error()) } else { String::new() };
                crate::trace_log!("fb update full={} mode={} rect={},{} {}x{} wfm={} flags=0x{:x} send={}us wait={}ms rv={}{}",
                    full, update_mode, left, top, w, h, wfm, flags, send_us, t1.elapsed().as_millis(), rv, err);
            } else {
                self.pending_markers.push(self.marker);
                crate::trace_log!("fb partial async rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us pending={}",
                    left, top, w, h, wfm, update_mode, flags, send_us, self.pending_markers.len());
            }
            return true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn mxcfb_send_raw(&mut self, left: u32, top: u32, w: u32, h: u32, waveform: u32, update_mode: u32, hist_bw: u32, hist_gray: u32, flags: u32, marker: u32) -> c_int {
        match self.backend {
            Backend::MxcfbRex => {
                let update = UpdateMxcfbRex {
                    top, left, width: w, height: h,
                    waveform_mode: waveform, update_mode, update_marker: marker,
                    temp: TEMP_USE_AMBIENT, flags, dither_mode: 0, quant_bit: 0,
                    alt: AltBuffer::default(), hist_bw_waveform_mode: hist_bw, hist_gray_waveform_mode: hist_gray,
                };
                unsafe { ioctl_send(self.fd, IOCTL_MXCFB_SEND_UPDATE_REX, &update as *const UpdateMxcfbRex) }
            }
            Backend::MxcfbZelda => {
                let update = UpdateMxcfbZelda {
                    top, left, width: w, height: h,
                    waveform_mode: waveform, update_mode, update_marker: marker,
                    temp: TEMP_USE_AMBIENT, flags, dither_mode: 0, quant_bit: 0,
                    alt: AltBuffer::default(), hist_bw_waveform_mode: hist_bw, hist_gray_waveform_mode: hist_gray,
                    ts_pxp: 0, ts_epdc: 0,
                };
                unsafe { ioctl_send(self.fd, IOCTL_MXCFB_SEND_UPDATE_ZELDA, &update as *const UpdateMxcfbZelda) }
            }
            _ => {
                let update = UpdateMxcfb {
                    top, left, width: w, height: h,
                    waveform_mode: waveform, update_mode, update_marker: marker,
                    hist_bw_waveform_mode: hist_bw, hist_gray_waveform_mode: hist_gray,
                    temp: TEMP_USE_AMBIENT, flags, alt: AltBuffer::default(),
                };
                unsafe { ioctl_send(self.fd, IOCTL_MXCFB_SEND_UPDATE, &update as *const UpdateMxcfb) }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn send_update_mxcfb(&mut self, left: u32, top: u32, w: u32, h: u32, waveform: u32, update_mode: u32, hist_bw: u32, hist_gray: u32, flags: u32, full: bool, skip_wait: bool) -> bool {
        let default_wait = self.refresh_mode != 2 || !self.allow_du_partial;
        let wait_partial = self.wait_env.unwrap_or(default_wait) && !skip_wait;
        let mut wfm = waveform;
        let mut mode = update_mode;
        let mut hbw = hist_bw;
        let mut hgray = hist_gray;
        let mut fl = flags;
        let mut fallback_tried = false;
        loop {
            self.marker = self.marker.wrapping_add(1).max(1);
            let marker = self.marker;
            let t0 = std::time::Instant::now();
            let r = self.mxcfb_send_raw(left, top, w, h, wfm, mode, hbw, hgray, fl, marker);
            let send_us = t0.elapsed().as_micros();
            if r < 0 {
                let e = std::io::Error::last_os_error();
                let errno = e.raw_os_error();
                if errno == Some(libc::ENOTTY) || errno == Some(libc::ENOSYS) {
                    self.backend = Backend::FbOnly;
                    eprintln!("fb: refresh ioctl unavailable, fallback to fb-only");
                    return false;
                }
                if !fallback_tried && (wfm != WAVEFORM_GC16 || fl != 0)
                    && (errno == Some(libc::EINVAL) || errno == Some(libc::EOPNOTSUPP)) {
                    eprintln!("MXCFB_SEND_UPDATE rejected (wfm={} mode={} flags=0x{:x} errno={:?}), fallback GC16",
                        wfm, mode, fl, errno);
                    fallback_tried = true;
                    wfm = WAVEFORM_GC16;
                    fl = 0;
                    hbw = WAVEFORM_DU;
                    hgray = WAVEFORM_GC16;
                    continue;
                }
                if fallback_tried && mode != UPDATE_MODE_FULL
                    && (errno == Some(libc::EINVAL) || errno == Some(libc::EOPNOTSUPP)) {
                    eprintln!("MXCFB_SEND_UPDATE GC16 partial rejected, retry GC16 FULL");
                    mode = UPDATE_MODE_FULL;
                    continue;
                }
                eprintln!("MXCFB_SEND_UPDATE failed: {}", e);
                return false;
            }
            let t1 = std::time::Instant::now();
            let force_wait = self.wait_env == Some(true);
            let should_wait = mode == UPDATE_MODE_FULL || wait_partial || force_wait;
            // 延迟等待：PW3 正文翻页 / 显式 skip_wait / LEGADO_WAIT=0；非 FULL 的自动异步也纳入栅栏
            let defer = !full && !force_wait
                && (skip_wait || self.defer_text_page || self.wait_env == Some(false) || !should_wait);
            if defer {
                self.pending_markers.push(marker);
                crate::trace_log!("fb partial deferred rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us pending={}",
                    left, top, w, h, wfm, mode, fl, send_us, self.pending_markers.len());
                return true;
            }
            if should_wait {
                let mut md = MarkerData { update_marker: marker, collision_test: 0 };
                let rv = unsafe { ioctl_mut(self.fd, IOCTL_WAIT_COMPLETE, &mut md as *mut MarkerData) };
                let err = if rv < 0 { format!(" err={}", std::io::Error::last_os_error()) } else { String::new() };
                crate::trace_log!("fb update full={} rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us wait={}ms rv={}{}",
                    full, left, top, w, h, wfm, mode, fl, send_us, t1.elapsed().as_millis(), rv, err);
            } else {
                self.pending_markers.push(marker);
                crate::trace_log!("fb partial async rect={},{} {}x{} wfm={} mode={} flags=0x{:x} send={}us pending={}",
                    left, top, w, h, wfm, mode, fl, send_us, self.pending_markers.len());
            }
            return true;
        }
    }

    /// 等待所有延迟提交的 EPDC 更新完成；覆盖显存、重新提交或退出前调用。
    fn flush_pending_markers(&mut self) {
        if self.pending_markers.is_empty() { return; }
        let markers = std::mem::take(&mut self.pending_markers);
        let t0 = std::time::Instant::now();
        let mut failed = 0usize;
        for marker in &markers {
            let mut md = MarkerData { update_marker: *marker, collision_test: 0 };
            let rv = unsafe { ioctl_mut(self.fd, IOCTL_WAIT_COMPLETE, &mut md as *mut MarkerData) };
            if rv < 0 {
                failed += 1;
                eprintln!("fb deferred wait failed marker={} err={}", marker, std::io::Error::last_os_error());
            }
        }
        crate::trace_log!("fb deferred drain markers={} wait={}ms failed={}", markers.len(), t0.elapsed().as_millis(), failed);
    }

    unsafe fn copy_full_to_mem(&mut self, frame: &[u8]) {
        self.flush_pending_markers();
        let (w, h) = (self.phys_w, self.phys_h);
        for y in 0..h {
            let src = y * w;
            let dst = (y + self.yoff) * self.stride + self.xoff;
            ptr::copy_nonoverlapping(frame.as_ptr().add(src), self.mem.add(dst), w);
        }
        self.prev[..w * h].copy_from_slice(&frame[..w * h]);
    }

    unsafe fn copy_region_to_mem(&mut self, frame: &[u8], x0: usize, y0: usize, w: usize, h: usize) {
        self.flush_pending_markers();
        let fw = self.phys_w;
        for y in 0..h {
            let src = (y0 + y) * fw + x0;
            let dst = (y0 + y + self.yoff) * self.stride + x0 + self.xoff;
            ptr::copy_nonoverlapping(frame.as_ptr().add(src), self.mem.add(dst), w);
            self.prev[src..src + w].copy_from_slice(&frame[src..src + w]);
        }
    }

    fn msync_full(&self) {
        // i.MX EPDC 驱动使用 fb_deferred_io，msync 会走 fb_deferred_io_fsync（PW3 内核在此崩溃）；
        // 直接写 mmap 显存后由驱动在更新 ioctl 时读取即可，无需 msync。
        if self.backend != Backend::MtkEbc { return; }
        if self.mem.is_null() { return; }
        let start = (self.yoff * self.stride + self.xoff) & !4095usize;
        let end = (((self.yoff + self.phys_h - 1) * self.stride + self.xoff + self.phys_w) + 4095) & !4095usize;
        let end = end.min(self.len);
        if end > start {
            unsafe { libc::msync(self.mem.add(start) as *mut c_void, end - start, libc::MS_SYNC); }
        }
    }

    fn msync_region(&self, x0: usize, y0: usize, w: usize, h: usize) {
        if self.backend != Backend::MtkEbc { return; }
        if self.mem.is_null() || w == 0 || h == 0 { return; }
        let start = ((y0 + self.yoff) * self.stride + x0 + self.xoff) & !4095usize;
        let end = ((((y0 + h - 1) + self.yoff) * self.stride + x0 + w + self.xoff) + 4095) & !4095usize;
        let end = end.min(self.len);
        if end > start {
            unsafe { libc::msync(self.mem.add(start) as *mut c_void, end - start, libc::MS_SYNC); }
        }
    }

}

impl Drop for Framebuffer {
    fn drop(&mut self) {
        self.flush_pending_markers();
        if self.mtk_fast_mode { self.set_mtk_fast_mode(false); }
        unsafe { let _ = libc::munmap(self.mem as *mut c_void, self.len); libc::close(self.fd); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_bands_split_far_changes_and_merge_close_rows() {
        // 顶部 2 行与底部 2 行相隔很远 → 拆成两个局部区域
        let mut rows: Vec<Option<(usize, usize)>> = vec![None; 100];
        rows[5] = Some((10, 40));
        rows[6] = Some((12, 35));
        rows[80] = Some((300, 420));
        rows[81] = Some((300, 420));
        let b = dirty_bands(&rows, 16, 6);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].0, 5); assert_eq!(b[0].1, 7); assert_eq!((b[0].2, b[0].3), (10, 40));
        assert_eq!(b[1].0, 80); assert_eq!(b[1].1, 82); assert_eq!((b[1].2, b[1].3), (300, 420));
        // 相邻两行空白（<= gap）合并成一个区域
        let mut rows2: Vec<Option<(usize, usize)>> = vec![None; 40];
        rows2[3] = Some((5, 20));
        rows2[8] = Some((7, 30));
        let b2 = dirty_bands(&rows2, 16, 6);
        assert_eq!(b2, vec![(3, 9, 5, 30)]);
        // 区域过多时退回单个外包矩形
        let mut rows3: Vec<Option<(usize, usize)>> = vec![None; 200];
        for i in 0..8 { rows3[i * 20] = Some((i, i + 5)); }
        let b3 = dirty_bands(&rows3, 2, 6);
        assert_eq!(b3.len(), 1);
        assert_eq!(b3[0], (0, 141, 0, 12));
        // 线上采用 max_bands=1：远距离改动合并成一个外包矩形，单次 ioctl 提交以降低延迟
        let single = dirty_bands(&rows, 16, 1);
        assert_eq!(single, vec![(5, 82, 10, 420)]);
    }

    #[test]
    fn ordered_dither_keeps_flat_background_clean() {
        let (w, h) = (64usize, 48usize);
        let mut buf = vec![255u8; w * h];
        // 在中间区域放一块黑色文字和抗锯齿灰边
        for y in 10..20 {
            for x in 10..50 {
                buf[y * w + x] = if x % 3 == 0 { 255 } else if x % 3 == 1 { 0 } else { 237 };
            }
        }
        dither_16(&mut buf, w, h);
        for y in 0..h {
            for x in 0..w {
                let v = buf[y * w + x];
                assert!(v % 17 == 0, "value {} not 17*k at {},{}", v, x, y);
                if !(10..20).contains(&y) {
                    assert_eq!(v, 255, "背景被污染 at {},{}", x, y);
                }
            }
        }
    }

    #[test]
    fn ordered_dither_keeps_exact_levels() {
        let mut buf = vec![238u8; 32 * 32];
        dither_16(&mut buf, 32, 32);
        assert!(buf.iter().all(|&v| v == 238));
        let mut buf = vec![255u8; 32 * 32];
        dither_16(&mut buf, 32, 32);
        assert!(buf.iter().all(|&v| v == 255));
    }

    #[test]
    fn ordered_dither_is_region_consistent() {
        let (w, h) = (40usize, 40usize);
        let src: Vec<u8> = (0..w * h).map(|i| ((i * 37) % 256) as u8).collect();
        let mut a = src.clone();
        dither_16(&mut a, w, h);
        let mut b = src.clone();
        unsafe { dither_16_region(b.as_mut_ptr(), w, 0, 0, w, h); }
        assert_eq!(a, b);
        let mut c = src.clone();
        unsafe { dither_16_region(c.as_mut_ptr(), w, 7, 5, 13, 11); }
        for y in 5..16 {
            for x in 7..20 { assert_eq!(c[y * w + x], a[y * w + x]); }
        }
    }

    #[test]
    fn changed_pixel_counter_matches_byte_diff() {
        let (w, h) = (37usize, 11usize);
        let a: Vec<u8> = (0..w * h).map(|i| (i % 251) as u8).collect();
        let mut b = a.clone();
        assert_eq!(count_changed_pixels(&a, &b, w, h), 0);
        b[0] = 255;
        b[8 * w + 35] = a[8 * w + 35] ^ 1;
        b[10 * w + 36] = a[10 * w + 36] ^ 1;
        assert_eq!(count_changed_pixels(&a, &b, w, h), 3);
    }

    #[test]
    fn uniform_transform_keeps_aspect_and_centers() {
        // PW3/PW4：1072x1448 比 3:4 略窄，等比缩放后上下各留约 9px（边缘延展）
        let v = uniform_view_transform(1072, 1448);
        assert!((v.scale - 1072.0 / 1272.0).abs() < 1e-4);
        assert!(v.off_x.abs() < 1e-3);
        assert!((v.off_y - (1448.0 - 1696.0 * v.scale) * 0.5).abs() < 1e-3);
        assert!(v.off_y > 8.0 && v.off_y < 10.0);
        // 物理中心对应逻辑中心
        let (cx, cy) = v.logical_from_phys(536.0, 724.0);
        assert!((cx - 636).abs() <= 1 && (cy - 848).abs() <= 1);
        // 屏幕外的点夹到逻辑边界
        let (bx, by) = v.logical_from_phys(0.0, 1447.0);
        assert_eq!(bx, 0);
        assert_eq!(by, 1695);
        // PW5：1236x1648 正好 3:4，无留边
        let v5 = uniform_view_transform(1236, 1648);
        assert!(v5.off_x.abs() < 1e-3 && v5.off_y.abs() < 1e-3);
        assert!((v5.scale - 1236.0 / 1272.0).abs() < 1e-4);
        // Scribe：1860x2480 也是 3:4，放大 1.462 倍
        let vs = uniform_view_transform(1860, 2480);
        assert!(vs.off_x.abs() < 1e-3 && vs.off_y.abs() < 1e-3);
        assert!((vs.scale - 1860.0 / 1272.0).abs() < 1e-4);
        // Oasis 1264x1680 略宽，左右各留约 2px
        let vo = uniform_view_transform(1264, 1680);
        assert!(vo.off_y.abs() < 1e-3);
        assert!(vo.off_x > 1.0 && vo.off_x < 3.0);
        // 恒等变换
        let id = uniform_view_transform(SCREEN_W, SCREEN_H);
        assert_eq!(id.logical_from_phys(100.0, 200.0), (100, 200));
    }

    #[test]
    fn landscape_view_swaps_axes_and_offsets() {
        let v = uniform_view_transform(1072, 1448);
        let lv = v.landscape();
        assert_eq!((lv.phys_w, lv.phys_h), (1448.0, 1072.0));
        assert!((lv.scale - v.scale).abs() < 1e-6);
        assert!((lv.off_x - v.off_y).abs() < 1e-6);
        assert!((lv.off_y - v.off_x).abs() < 1e-6);
        // 竖屏物理像素中心 -> 横屏逻辑中心
        let (lx, ly) = v.landscape_logical_from_portrait_phys(536.0, 723.0);
        assert!((lx - 848).abs() <= 1 && (ly - 636).abs() <= 1, "got ({}, {})", lx, ly);
        // 横屏留边区域夹到逻辑边界
        let (el, _) = v.landscape_logical_from_portrait_phys(0.0, 1447.0);
        assert_eq!(el, 0);
    }

    #[test]
    fn landscape_transpose_is_lossless() {
        let (w, h) = (4usize, 6usize);
        let mut landscape = vec![0u8; w * h];
        for y in 0..w {
            for x in 0..h { landscape[y * h + x] = (y * 16 + x) as u8; }
        }
        let mut portrait = vec![0u8; w * h];
        transpose_landscape_to_portrait(&landscape, &mut portrait, w, h);
        for y in 0..w {
            for x in 0..h {
                // 横屏 (X=x, Y=y) -> 竖屏 (px=y, py=h-1-x)
                assert_eq!(portrait[(h - 1 - x) * w + y], landscape[y * h + x]);
            }
        }
        // 横屏左上角落到竖屏左下角，横屏右上角落到竖屏左上角
        assert_eq!(portrait[(h - 1) * w], landscape[0]);
        assert_eq!(portrait[0], landscape[h - 1]);
        // 反向搬运还原
        let mut back = vec![0u8; w * h];
        for y in 0..w {
            for x in 0..h { back[y * h + x] = portrait[(h - 1 - x) * w + y]; }
        }
        assert_eq!(back, landscape);
        // 尺寸不足时不做越界写入
        let mut short = vec![1u8; 3];
        transpose_landscape_to_portrait(&landscape, &mut short, w, h);
        assert_eq!(short, vec![1u8; 3]);
    }

    #[test]
    fn landscape_right_transpose_is_left_rotated_180() {
        let (w, h) = (4usize, 6usize);
        let mut landscape = vec![0u8; w * h];
        for y in 0..w {
            for x in 0..h { landscape[y * h + x] = (y * 16 + x) as u8; }
        }
        let mut left = vec![0u8; w * h];
        let mut right = vec![0u8; w * h];
        transpose_landscape_to_portrait(&landscape, &mut left, w, h);
        transpose_landscape_to_portrait_dir(&landscape, &mut right, w, h, ORIENT_RIGHT);
        for y in 0..w {
            for x in 0..h {
                assert_eq!(right[x * w + (w - 1 - y)], landscape[y * h + x]);
            }
        }
        for i in 0..w * h { assert_eq!(right[i], left[w * h - 1 - i]); }
        // 尺寸不足时同样不做越界写入
        let mut short = vec![1u8; 3];
        transpose_landscape_to_portrait_dir(&landscape, &mut short, w, h, ORIENT_RIGHT);
        assert_eq!(short, vec![1u8; 3]);
    }

    #[test]
    fn uniform_map_clamps_letterbox_and_keeps_proportions() {
        let v = uniform_view_transform(1072, 1448);
        let xm = build_uniform_map(1072, 1272, v.scale, v.off_x);
        let ym = build_uniform_map(1448, 1696, v.scale, v.off_y);
        assert_eq!(xm.len(), 1072);
        assert_eq!(ym.len(), 1448);
        // 上下留边行夹到逻辑边缘
        assert_eq!(ym[0].0, 0);
        assert_eq!(ym[1447].1, 1695);
        for (i0, i1, w) in xm.iter().chain(ym.iter()) {
            assert!(*i0 < 1696 && *i1 < 1696 && *w <= 256);
        }
        // 横向内容占满宽度，纵向只占 1429 行（不拉伸）
        let content_rows = 1448 - 2 * (v.off_y.round() as usize);
        assert!(content_rows >= 1428 && content_rows <= 1430);
        let same = build_uniform_map(1272, 1272, 1.0, 0.0);
        assert_eq!(same[100], (100, 100, 0));
        let up = build_uniform_map(1860, 1272, 1860.0 / 1272.0, 0.0);
        assert_eq!(up.len(), 1860);
        assert_eq!(up[0].0, 0);
        assert_eq!(up[1859].1, 1271);
    }

    #[test]
    fn waveform_tables_differ_by_backend() {
        // MTK：清晰=GLR16 FULL；均衡=GL16 PARTIAL；极速默认保留灰阶，仅阅读翻页(allow_du)用 DU；全刷=GC16 FULL
        assert_eq!(mtk_waveform_for(0, false, false), (WAVEFORM_GLR16, UPDATE_MODE_FULL, 0));
        assert_eq!(mtk_waveform_for(1, false, false), (3, UPDATE_MODE_PARTIAL, 0));
        assert_eq!(mtk_waveform_for(2, false, false), (3, UPDATE_MODE_PARTIAL, 0));
        assert_eq!(mtk_waveform_for(2, false, true), (WAVEFORM_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME));
        assert_eq!(mtk_waveform_for(0, true, false), (WAVEFORM_GC16, UPDATE_MODE_FULL, 0));
        // i.MX6SL（k51）：清晰=REAGL(8)；均衡=GC16_FAST(3)
        assert_eq!(mxcfb_waveform_for(Backend::Mxcfb, 0, false, false).0, WAVEFORM_REAGL_K51);
        assert_eq!(mxcfb_waveform_for(Backend::Mxcfb, 1, false, false).0, WAVEFORM_GC16_FAST);
        // Rex/Zelda：清晰=GLR16(4)；均衡=AUTO(257)
        for b in [Backend::MxcfbRex, Backend::MxcfbZelda] {
            assert_eq!(mxcfb_waveform_for(b, 0, false, false).0, WAVEFORM_GLR16);
            assert_eq!(mxcfb_waveform_for(b, 1, false, false).0, WAVEFORM_AUTO);
        }
        // 极速：界面局部保留灰阶；阅读翻页(allow_du) DU + FORCE_MONOCHROME；整屏 GC16 FULL
        for b in [Backend::Mxcfb, Backend::MxcfbRex, Backend::MxcfbZelda] {
            let w = mxcfb_waveform_for(b, 2, false, true);
            assert_eq!((w.0, w.1, w.4), (WAVEFORM_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME));
            let ui = mxcfb_waveform_for(b, 2, false, false);
            let expect_ui = if b == Backend::Mxcfb { WAVEFORM_GC16_FAST } else { WAVEFORM_AUTO };
            assert_eq!((ui.0, ui.1), (expect_ui, UPDATE_MODE_PARTIAL));
            let f = mxcfb_waveform_for(b, 0, true, false);
            assert_eq!((f.0, f.1), (WAVEFORM_GC16, UPDATE_MODE_FULL));
        }
    }

    #[test]
    fn native_swipe_only_on_hwtcon_v2() {
        assert!(fb_native_swipe_supported(Backend::MtkEbc, "hwtcon_v2"));
        assert!(!fb_native_swipe_supported(Backend::MtkEbc, "hwtcon"));
        assert!(!fb_native_swipe_supported(Backend::Mxcfb, "mxc_epdc_fb"));
        assert!(!fb_native_swipe_supported(Backend::FbOnly, "hwtcon_v2"));
    }

    #[test]
    fn mtk_swipe_direction_follows_orientation() {
        // 竖屏：下一页向左、上一页向右
        assert_eq!(mtk_swipe_dir(1, ORIENT_PORTRAIT), SWIPE_LEFT);
        assert_eq!(mtk_swipe_dir(-1, ORIENT_PORTRAIT), SWIPE_RIGHT);
        // 左横：视觉左右对应物理上下
        assert_eq!(mtk_swipe_dir(1, ORIENT_LEFT), SWIPE_DOWN);
        assert_eq!(mtk_swipe_dir(-1, ORIENT_LEFT), SWIPE_UP);
        // 右横：与左横相反
        assert_eq!(mtk_swipe_dir(1, ORIENT_RIGHT), SWIPE_UP);
        assert_eq!(mtk_swipe_dir(-1, ORIENT_RIGHT), SWIPE_DOWN);
    }

    #[test]
    fn wipe_edges_are_aligned_and_monotonic() {
        let e = wipe_edges(1072, 8, 8);
        assert_eq!(e[0], 0);
        assert_eq!(*e.last().unwrap(), 1072);
        assert_eq!(e.len(), 9);
        assert!(e.windows(2).all(|w| w[0] < w[1]));
        assert!(e[1..e.len() - 1].iter().all(|x| x % 8 == 0));
        let e2 = wipe_edges(1264, 6, 8);
        assert_eq!(e2[0], 0);
        assert_eq!(*e2.last().unwrap(), 1264);
        assert_eq!(e2.len(), 7);
        assert!(e2.windows(2).all(|w| w[0] < w[1]));
        // 屏幕很窄时仍保证首尾完整
        let e3 = wipe_edges(10, 8, 8);
        assert_eq!(e3.first(), Some(&0));
        assert_eq!(e3.last(), Some(&10));
    }

    #[test]
    fn wipe_waveform_uses_fast_partial_per_backend() {
        // i.MX6SL：清晰/均衡使用 GC16_FAST 局部更新
        let k = mxcfb_wipe_waveform_for(Backend::Mxcfb, 0);
        assert_eq!((k.0, k.1, k.4), (WAVEFORM_GC16_FAST, UPDATE_MODE_PARTIAL, 0));
        // Rex/Zelda：清晰/均衡使用 AUTO 局部更新
        for b in [Backend::MxcfbRex, Backend::MxcfbZelda] {
            let w = mxcfb_wipe_waveform_for(b, 1);
            assert_eq!((w.0, w.1), (WAVEFORM_AUTO, UPDATE_MODE_PARTIAL));
        }
        // 极速：DU 局部更新 + 强制黑白
        for b in [Backend::Mxcfb, Backend::MxcfbRex, Backend::MxcfbZelda] {
            let w = mxcfb_wipe_waveform_for(b, 2);
            assert_eq!((w.0, w.1, w.4), (WAVEFORM_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME));
        }
    }

    #[test]
    fn animation_paths_split_mtk_native_and_software() {
        // MTK hwtcon_v2 原生 swipe
        assert!(mtk_native_swipe_supported(Backend::MtkEbc, true));
        // 无原生 swipe 的 MTK（plain hwtcon 等）走软件模拟
        assert!(!mtk_native_swipe_supported(Backend::MtkEbc, false));
        // i.MX 系列一律软件模拟
        assert!(!mtk_native_swipe_supported(Backend::Mxcfb, true));
        assert!(!mtk_native_swipe_supported(Backend::MxcfbRex, true));
        assert!(!mtk_native_swipe_supported(Backend::MxcfbZelda, false));
    }

    #[test]
    fn mtk_wipe_waveform_uses_partial_gl16_or_du() {
        for mode in [0u8, 1] {
            let w = mtk_wipe_waveform_for(mode);
            assert_eq!((w.0, w.1, w.2), (WAVEFORM_GL16_MTK, UPDATE_MODE_PARTIAL, 0));
        }
        let fast = mtk_wipe_waveform_for(2);
        assert_eq!((fast.0, fast.1, fast.2), (WAVEFORM_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME));
    }

    #[test]
    fn defer_text_wait_only_enabled_for_pw3_classic() {
        assert!(defer_text_wait_supported("pw3", Backend::Mxcfb));
        assert!(!defer_text_wait_supported("voyage", Backend::Mxcfb));
        assert!(!defer_text_wait_supported("oasis1", Backend::Mxcfb));
        assert!(!defer_text_wait_supported("pw4", Backend::MxcfbRex));
        assert!(!defer_text_wait_supported("pw3", Backend::MtkEbc));
        assert!(!defer_text_wait_supported("pw3", Backend::FbOnly));
    }
}
