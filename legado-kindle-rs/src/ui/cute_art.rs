//! 可爱风在读版式的矢量小插画与图标：与设计包 SVG 同构，纯灰度、抗锯齿；
//! 主题插画（小熊 / 小猫）使用 v4 设计包 256px 灰度素材内嵌，按屏幕缩放双线性采样绘制。
use crate::draw::Canvas;

/// v4 设计包 256×256 灰度位图（白底，裁掉空白边）
const BEAR_MORNING_256: &[u8; 65536] = include_bytes!("../../assets/cute_bear_morning_256.gray");
const BEAR_NOON_256: &[u8; 65536] = include_bytes!("../../assets/cute_bear_noon_256.gray");
const BEAR_AFTERNOON_256: &[u8; 65536] = include_bytes!("../../assets/cute_bear_afternoon_256.gray");
const BEAR_NIGHT_256: &[u8; 65536] = include_bytes!("../../assets/cute_bear_night_256.gray");
const CAT_MORNING_256: &[u8; 65536] = include_bytes!("../../assets/cute_cat_morning_256.gray");
const CAT_NOON_256: &[u8; 65536] = include_bytes!("../../assets/cute_cat_noon_256.gray");
const CAT_AFTERNOON_256: &[u8; 65536] = include_bytes!("../../assets/cute_cat_afternoon_256.gray");
const CAT_NIGHT_256: &[u8; 65536] = include_bytes!("../../assets/cute_cat_night_256.gray");

const INK: u8 = 0;
const P255: u8 = 255;
const P221: u8 = 221;
const P238: u8 = 238;
const P229: u8 = 229;
const P242: u8 = 242;
const P204: u8 = 204;
const P187: u8 = 187;
const P153: u8 = 153;

struct Art { ox: f32, oy: f32, k: f32 }

impl Art {
    fn fit(x: i32, y: i32, w: i32, h: i32, vw: f32, vh: f32) -> Self {
        let k = (w as f32 / vw).min(h as f32 / vh).max(0.01);
        let ox = x as f32 + (w as f32 - vw * k) * 0.5;
        let oy = y as f32 + (h as f32 - vh * k) * 0.5;
        Art { ox, oy, k }
    }
    fn p(&self, x: f32, y: f32) -> (f32, f32) { (self.ox + x * self.k, self.oy + y * self.k) }
    fn sw(&self, v: f32) -> f32 { (v * self.k).clamp(1.4, 5.0) }
}

fn q_points(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), n: usize) -> Vec<(f32, f32)> {
    (1..=n).map(|i| {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        (u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
         u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1)
    }).collect()
}

fn c_points(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), n: usize) -> Vec<(f32, f32)> {
    (1..=n).map(|i| {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let a = u * u * u; let b = 3.0 * u * u * t; let c = 3.0 * u * t * t; let d = t * t * t;
        (a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
         a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1)
    }).collect()
}

fn map(a: &Art, pts: &[(f32, f32)]) -> Vec<(f32, f32)> { pts.iter().map(|&(x, y)| a.p(x, y)).collect() }

fn fill_path(canvas: &mut Canvas, a: &Art, pts: &[(f32, f32)], gray: u8) {
    let p = map(a, pts);
    canvas.fill_polygon(&p, gray);
}

fn stroke_path(canvas: &mut Canvas, a: &Art, pts: &[(f32, f32)], width: f32, gray: u8, closed: bool) {
    let p = map(a, pts);
    canvas.stroke_polyline(&p, a.sw(width), gray, closed);
}

fn fill_stroke_path(canvas: &mut Canvas, a: &Art, pts: &[(f32, f32)], width: f32, gray: u8, fill: u8) {
    fill_path(canvas, a, pts, fill);
    stroke_path(canvas, a, pts, width, gray, true);
}

fn ellipse_pts(a: &Art, cx: f32, cy: f32, rx: f32, ry: f32, n: usize) -> Vec<(f32, f32)> {
    (0..n).map(|i| {
        let t = std::f32::consts::TAU * i as f32 / n as f32;
        a.p(cx + rx * t.cos(), cy + ry * t.sin())
    }).collect()
}

fn fill_ellipse(canvas: &mut Canvas, a: &Art, cx: f32, cy: f32, rx: f32, ry: f32, gray: u8) {
    let pts = ellipse_pts(a, cx, cy, rx, ry, 44);
    canvas.fill_polygon(&pts, gray);
}

fn stroke_ellipse(canvas: &mut Canvas, a: &Art, cx: f32, cy: f32, rx: f32, ry: f32, width: f32, gray: u8) {
    let pts = ellipse_pts(a, cx, cy, rx, ry, 44);
    canvas.stroke_polyline(&pts, a.sw(width), gray, true);
}

fn circle_fill(canvas: &mut Canvas, a: &Art, cx: f32, cy: f32, r: f32, gray: u8) {
    let (x, y) = a.p(cx, cy);
    canvas.fill_circle(x, y, r * a.k, gray);
}

fn circle_stroke(canvas: &mut Canvas, a: &Art, cx: f32, cy: f32, r: f32, width: f32, gray: u8) {
    let (x, y) = a.p(cx, cy);
    canvas.stroke_circle(x, y, r * a.k, a.sw(width), gray);
}

fn art_rect(canvas: &mut Canvas, a: &Art, x: f32, y: f32, w: f32, h: f32, r: f32, fill: u8, stroke: Option<(f32, u8)>) {
    let (px, py) = a.p(x, y);
    let (pw, ph) = ((w * a.k).round() as i32, (h * a.k).round() as i32);
    let rr = (r * a.k).round() as i32;
    let (ix, iy) = (px.round() as i32, py.round() as i32);
    canvas.fill_round_rect(ix, iy, pw, ph, rr, fill);
    if let Some((sw, g)) = stroke {
        canvas.stroke_round_rect(ix, iy, pw, ph, rr, a.sw(sw), g);
    }
}

fn art_line(canvas: &mut Canvas, a: &Art, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, gray: u8) {
    let (ax, ay) = a.p(x0, y0);
    let (bx, by) = a.p(x1, y1);
    canvas.stroke_line(ax, ay, bx, by, a.sw(width), gray);
}

/// 将 src_w×src_h 灰度位图按逻辑矩形 (x,y,w,h) 双线性缩放绘制到当前画布。
fn draw_gray_scaled(canvas: &mut Canvas, src: &[u8], src_w: usize, src_h: usize, x: i32, y: i32, w: i32, h: i32) {
    if w <= 0 || h <= 0 || src.len() < src_w * src_h { return; }
    let px0 = canvas.px(x as f32).round() as i32;
    let py0 = canvas.py(y as f32).round() as i32;
    let px1 = canvas.px((x + w) as f32).round() as i32;
    let py1 = canvas.py((y + h) as f32).round() as i32;
    let dw = (px1 - px0).max(1);
    let dh = (py1 - py0).max(1);
    let sw = src_w as f32;
    let sh = src_h as f32;
    let max_x = src_w as i32 - 1;
    let max_y = src_h as i32 - 1;
    for yy in 0..dh {
        let py = py0 + yy;
        if py < 0 || py as usize >= canvas.phys_h { continue; }
        let v = (yy as f32 + 0.5) / dh as f32 * sh - 0.5;
        let y0 = v.floor() as i32;
        let fy = v - y0 as f32;
        let ya = y0.clamp(0, max_y) as usize;
        let yb = (y0 + 1).clamp(0, max_y) as usize;
        for xx in 0..dw {
            let px = px0 + xx;
            if px < 0 || px as usize >= canvas.phys_w { continue; }
            let u = (xx as f32 + 0.5) / dw as f32 * sw - 0.5;
            let x0 = u.floor() as i32;
            let fx = u - x0 as f32;
            let xa = x0.clamp(0, max_x) as usize;
            let xb = (x0 + 1).clamp(0, max_x) as usize;
            let g00 = src[ya * src_w + xa] as f32;
            let g10 = src[ya * src_w + xb] as f32;
            let g01 = src[yb * src_w + xa] as f32;
            let g11 = src[yb * src_w + xb] as f32;
            let g = (g00 * (1.0 - fx) + g10 * fx) * (1.0 - fy) + (g01 * (1.0 - fx) + g11 * fx) * fy;
            canvas.buf[py as usize * canvas.phys_w + px as usize] = g.round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// 分时槽位：5–10 点 0 早晨、11–13 点 1 中午、14–17 点 2 下午、其余 3 夜间（与分时问候一致）
fn cute_time_slot(hour: u32) -> usize {
    if (5..=10).contains(&hour) { 0 }
    else if (11..=13).contains(&hour) { 1 }
    else if (14..=17).contains(&hour) { 2 }
    else { 3 }
}

/// 分时睡衣小熊（256px 灰度素材）
pub(super) fn draw_bear_time_of_day(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, hour: u32) {
    let src: &[u8; 65536] = match cute_time_slot(hour) {
        0 => BEAR_MORNING_256,
        1 => BEAR_NOON_256,
        2 => BEAR_AFTERNOON_256,
        _ => BEAR_NIGHT_256,
    };
    draw_gray_scaled(canvas, src, 256, 256, x, y, w, h);
}

/// 分时主题插画：伴读小猫趴在书堆上（256px 灰度素材）
pub(super) fn draw_cat_time_of_day(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, hour: u32) {
    let src: &[u8; 65536] = match cute_time_slot(hour) {
        0 => CAT_MORNING_256,
        1 => CAT_NOON_256,
        2 => CAT_AFTERNOON_256,
        _ => CAT_NIGHT_256,
    };
    draw_gray_scaled(canvas, src, 256, 256, x, y, w, h);
}

/// 睡衣小熊读书插画（viewBox 120×120）
pub(super) fn draw_bear_reading(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    let a = Art::fit(x, y, w, h, 120.0, 120.0);
    // 耳朵
    for cx in [38.0f32, 82.0] {
        circle_fill(canvas, &a, cx, 36.0, 10.0, P238);
        circle_stroke(canvas, &a, cx, 36.0, 10.0, 2.5, INK);
    }
    for cx in [38.0f32, 82.0] { circle_fill(canvas, &a, cx, 36.0, 5.0, P204); }
    // 头
    fill_ellipse(canvas, &a, 60.0, 54.0, 28.0, 23.0, P255);
    stroke_ellipse(canvas, &a, 60.0, 54.0, 28.0, 23.0, 2.5, INK);
    // 睡帽
    let mut cap = vec![(40.0, 38.0)];
    cap.extend(q_points((40.0, 38.0), (60.0, 12.0), (85.0, 28.0), 12));
    cap.extend(q_points((85.0, 28.0), (75.0, 40.0), (40.0, 38.0), 10));
    fill_stroke_path(canvas, &a, &cap, 2.5, INK, P221);
    circle_fill(canvas, &a, 88.0, 28.0, 5.0, P255);
    circle_stroke(canvas, &a, 88.0, 28.0, 5.0, 2.5, INK);
    // 眼睛
    for (x0, x1) in [(48.0f32, 54.0f32), (66.0, 72.0)] {
        let mut p = vec![(x0, 52.0)];
        p.extend(q_points((x0, 52.0), ((x0 + x1) * 0.5, 48.5), (x1, 52.0), 6));
        stroke_path(canvas, &a, &p, 2.5, INK, false);
    }
    // 鼻子 + 嘴
    fill_ellipse(canvas, &a, 60.0, 60.0, 8.0, 6.0, P242);
    fill_ellipse(canvas, &a, 60.0, 58.0, 3.0, 2.0, INK);
    let mut mouth = vec![(57.0, 62.0)];
    mouth.extend(q_points((57.0, 62.0), (60.0, 65.0), (63.0, 62.0), 6));
    stroke_path(canvas, &a, &mouth, 2.0, INK, false);
    // 身体
    let mut body = vec![(36.0, 78.0)];
    body.extend(c_points((36.0, 78.0), (36.0, 68.0), (84.0, 68.0), (84.0, 78.0), 10));
    body.push((88.0, 102.0));
    body.extend(c_points((88.0, 102.0), (88.0, 108.0), (32.0, 108.0), (32.0, 102.0), 10));
    fill_stroke_path(canvas, &a, &body, 2.5, INK, P229);
    // 书本
    let mut bk = vec![(30.0, 82.0)];
    bk.extend(q_points((30.0, 82.0), (45.0, 78.0), (60.0, 85.0), 8));
    bk.extend(q_points((60.0, 85.0), (75.0, 78.0), (90.0, 82.0), 8));
    bk.push((88.0, 106.0));
    bk.extend(q_points((88.0, 106.0), (75.0, 102.0), (60.0, 109.0), 8));
    bk.extend(q_points((60.0, 109.0), (45.0, 102.0), (32.0, 106.0), 8));
    fill_stroke_path(canvas, &a, &bk, 2.5, INK, P255);
    art_line(canvas, &a, 60.0, 85.0, 60.0, 109.0, 2.5, INK);
    // 爪子
    for cx in [32.0f32, 88.0] {
        circle_fill(canvas, &a, cx, 92.0, 7.0, P255);
        circle_stroke(canvas, &a, cx, 92.0, 7.0, 2.5, INK);
    }
    // 星星
    fill_path(canvas, &a, &[(98.0, 46.0), (100.0, 50.0), (104.0, 52.0), (100.0, 54.0), (98.0, 58.0), (96.0, 54.0), (92.0, 52.0), (96.0, 50.0)], INK);
}

/// 伴读小猫（viewBox 120×120）
pub(super) fn draw_cat_on_books(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    let a = Art::fit(x, y, w, h, 120.0, 120.0);
    // 两本书
    art_rect(canvas, &a, 20.0, 92.0, 80.0, 14.0, 3.0, P221, Some((2.5, INK)));
    art_line(canvas, &a, 28.0, 99.0, 92.0, 99.0, 1.5, INK);
    art_rect(canvas, &a, 28.0, 78.0, 64.0, 14.0, 3.0, P242, Some((2.5, INK)));
    art_line(canvas, &a, 36.0, 85.0, 84.0, 85.0, 1.5, INK);
    // 尾巴
    let mut tail = vec![(78.0, 74.0)];
    tail.extend(q_points((78.0, 74.0), (96.0, 72.0), (94.0, 60.0), 10));
    tail.extend(q_points((94.0, 60.0), (92.0, 52.0), (86.0, 58.0), 8));
    stroke_path(canvas, &a, &tail, 4.0, INK, false);
    // 身体
    let mut body = vec![(36.0, 78.0)];
    body.extend(c_points((36.0, 78.0), (34.0, 62.0), (84.0, 62.0), (82.0, 78.0), 10));
    fill_stroke_path(canvas, &a, &body, 2.5, INK, P255);
    // 头
    let mut head = vec![(38.0, 64.0), (34.0, 44.0), (48.0, 52.0)];
    head.extend(q_points((48.0, 52.0), (60.0, 48.0), (72.0, 52.0), 8));
    head.push((86.0, 44.0));
    head.push((82.0, 64.0));
    head.extend(c_points((82.0, 64.0), (80.0, 76.0), (40.0, 76.0), (38.0, 64.0), 10));
    fill_stroke_path(canvas, &a, &head, 2.5, INK, P255);
    // 耳朵内线
    stroke_path(canvas, &a, &[(38.0, 50.0), (37.0, 47.0), (43.0, 51.0)], 1.5, INK, false);
    stroke_path(canvas, &a, &[(82.0, 50.0), (83.0, 47.0), (77.0, 51.0)], 1.5, INK, false);
    // 眼睛
    let mut e1 = vec![(48.0, 61.0)];
    e1.extend(q_points((48.0, 61.0), (51.0, 58.0), (54.0, 61.0), 6));
    stroke_path(canvas, &a, &e1, 2.0, INK, false);
    let mut e2 = vec![(66.0, 61.0)];
    e2.extend(q_points((66.0, 61.0), (69.0, 58.0), (72.0, 61.0), 6));
    stroke_path(canvas, &a, &e2, 2.0, INK, false);
    // 鼻子嘴
    circle_fill(canvas, &a, 60.0, 64.0, 2.2, INK);
    let mut mo = vec![(56.0, 67.0)];
    mo.extend(q_points((56.0, 67.0), (60.0, 69.0), (64.0, 67.0), 6));
    stroke_path(canvas, &a, &mo, 1.8, INK, false);
    // 胡须
    for (x0, y0, x1, y1) in [(32.0f32, 62.0f32, 40.0f32, 63.0f32), (32.0, 67.0, 40.0, 66.0), (88.0, 62.0, 80.0, 63.0), (88.0, 67.0, 80.0, 66.0)] {
        art_line(canvas, &a, x0, y0, x1, y1, 1.5, INK);
    }
}

fn draw_sticker_leaf(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    let a = Art::fit(x, y, w, h, 48.0, 48.0);
    let mut p = vec![(10.0, 38.0)];
    p.extend(c_points((10.0, 38.0), (10.0, 18.0), (22.0, 10.0), (38.0, 10.0), 12));
    p.extend(c_points((38.0, 10.0), (38.0, 26.0), (30.0, 38.0), (10.0, 38.0), 12));
    fill_stroke_path(canvas, &a, &p, 2.4, INK, P238);
    art_line(canvas, &a, 10.0, 38.0, 28.0, 20.0, 2.4, INK);
}

fn draw_sticker_moon(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, bg: u8) {
    let a = Art::fit(x, y, w, h, 56.0, 48.0);
    // 月亮：大圆 + 抠掉一块（用底色填充）形成弯月
    circle_fill(canvas, &a, 28.0, 24.0, 14.0, P238);
    circle_stroke(canvas, &a, 28.0, 24.0, 14.0, 2.4, INK);
    // 裁切前先画星星，再覆盖底色圆
    fill_path(canvas, &a, &[(42.0, 12.0), (44.0, 16.0), (48.0, 18.0), (44.0, 20.0), (42.0, 24.0), (40.0, 20.0), (36.0, 18.0), (40.0, 16.0)], INK);
    circle_fill(canvas, &a, 40.0, 20.0, 11.5, bg);
}

fn draw_sticker_flower(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    let a = Art::fit(x, y, w, h, 48.0, 48.0);
    for (cx, cy) in [(24.0f32, 14.0f32), (15.0, 21.0), (33.0, 21.0), (18.0, 31.0), (30.0, 31.0)] {
        circle_fill(canvas, &a, cx, cy, 6.0, P255);
        circle_stroke(canvas, &a, cx, cy, 6.0, 2.2, INK);
    }
    circle_fill(canvas, &a, 24.0, 23.0, 5.0, P204);
    circle_stroke(canvas, &a, 24.0, 23.0, 5.0, 2.2, INK);
}

fn draw_sticker_teapot(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    let a = Art::fit(x, y, w, h, 64.0, 48.0);
    // 壶嘴
    fill_stroke_path(canvas, &a, &[(16.0, 26.0), (8.0, 20.0), (10.0, 31.0)], 2.5, INK, P255);
    // 壶把
    let mut hd = vec![(48.0, 24.0)];
    hd.extend(q_points((48.0, 24.0), (56.0, 22.0), (56.0, 28.0), 8));
    hd.extend(q_points((56.0, 28.0), (56.0, 34.0), (47.0, 32.0), 8));
    stroke_path(canvas, &a, &hd, 2.5, INK, false);
    // 壶身
    fill_ellipse(canvas, &a, 32.0, 28.0, 16.0, 12.0, P242);
    stroke_ellipse(canvas, &a, 32.0, 28.0, 16.0, 12.0, 2.5, INK);
    // 壶盖
    let mut lid = vec![(25.0, 16.0)];
    lid.extend(q_points((25.0, 16.0), (32.0, 9.0), (39.0, 16.0), 8));
    stroke_path(canvas, &a, &lid, 2.5, INK, false);
    circle_fill(canvas, &a, 32.0, 10.0, 2.4, INK);
}

fn draw_sticker_cloud(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    let a = Art::fit(x, y, w, h, 64.0, 40.0);
    let mut p = vec![(16.0, 32.0), (48.0, 32.0)];
    p.extend(c_points((48.0, 32.0), (54.0, 32.0), (58.0, 28.0), (58.0, 23.0), 6));
    p.extend(c_points((58.0, 23.0), (58.0, 18.0), (54.0, 14.0), (49.0, 14.0), 6));
    p.extend(c_points((49.0, 14.0), (48.0, 8.0), (42.0, 4.0), (36.0, 4.0), 8));
    p.extend(c_points((36.0, 4.0), (30.0, 4.0), (25.0, 8.0), (24.0, 13.0), 8));
    p.extend(c_points((24.0, 13.0), (18.0, 13.0), (12.0, 17.0), (12.0, 23.0), 6));
    p.extend(c_points((12.0, 23.0), (12.0, 28.0), (14.0, 32.0), (16.0, 32.0), 6));
    fill_stroke_path(canvas, &a, &p, 2.5, INK, P255);
}

/// 动态封面装饰贴纸：0 叶子 / 1 星月 / 2 花朵 / 3 茶壶 / 4 云朵
pub(super) fn draw_sticker(canvas: &mut Canvas, idx: usize, x: i32, y: i32, w: i32, h: i32, bg: u8) {
    match idx % 5 {
        0 => draw_sticker_leaf(canvas, x, y, w, h),
        1 => draw_sticker_moon(canvas, x, y, w, h, bg),
        2 => draw_sticker_flower(canvas, x, y, w, h),
        3 => draw_sticker_teapot(canvas, x, y, w, h),
        _ => draw_sticker_cloud(canvas, x, y, w, h),
    }
}

/// 小书本图标：正在阅读中标签（viewBox 24×24）
pub(super) fn draw_icon_book_open(canvas: &mut Canvas, cx: i32, cy: i32, size: i32, color: u8) {
    let a = Art::fit(cx - size / 2, cy - size / 2, size, size, 24.0, 24.0);
    let left = vec![(12.0, 7.0), (6.0, 5.0), (2.5, 6.0), (2.5, 17.5), (6.0, 16.5), (12.0, 19.0)];
    let right = vec![(12.0, 7.0), (18.0, 5.0), (21.5, 6.0), (21.5, 17.5), (18.0, 16.5), (12.0, 19.0)];
    fill_stroke_path(canvas, &a, &left, 1.8, color, P255);
    fill_stroke_path(canvas, &a, &right, 1.8, color, P255);
    stroke_path(canvas, &a, &[(12.0, 7.0), (12.0, 19.0)], 1.8, color, false);
    // 页内两条短横线
    art_line(canvas, &a, 5.0, 10.0, 9.5, 9.6, 1.2, 150);
    art_line(canvas, &a, 5.0, 13.0, 9.5, 12.6, 1.2, 150);
    art_line(canvas, &a, 14.5, 9.6, 19.0, 10.0, 1.2, 150);
    art_line(canvas, &a, 14.5, 12.6, 19.0, 13.0, 1.2, 150);
}

/// 四角星光图标（viewBox 24×24）
pub(super) fn draw_icon_sparkle(canvas: &mut Canvas, cx: i32, cy: i32, size: i32, color: u8) {
    let a = Art::fit(cx - size / 2, cy - size / 2, size, size, 24.0, 24.0);
    let pts = vec![(12.0, 2.0), (13.8, 10.2), (22.0, 12.0), (13.8, 13.8), (12.0, 22.0), (10.2, 13.8), (2.0, 12.0), (10.2, 10.2)];
    fill_path(canvas, &a, &pts, color);
}

/// 右箭头图标（viewBox 24×24）
pub(super) fn draw_icon_arrow_right(canvas: &mut Canvas, cx: i32, cy: i32, size: i32, color: u8) {
    let a = Art::fit(cx - size / 2, cy - size / 2, size, size, 24.0, 24.0);
    stroke_path(canvas, &a, &[(3.0, 12.0), (21.0, 12.0)], 2.2, color, false);
    stroke_path(canvas, &a, &[(14.0, 6.0), (20.0, 12.0), (14.0, 18.0)], 2.2, color, false);
}

/// 实心播放三角（viewBox 24×24）
pub(super) fn draw_icon_play(canvas: &mut Canvas, cx: i32, cy: i32, size: i32, color: u8) {
    let a = Art::fit(cx - size / 2, cy - size / 2, size, size, 24.0, 24.0);
    fill_path(canvas, &a, &[(8.0, 4.0), (20.0, 12.0), (8.0, 20.0)], color);
}

/// 今日阅读小卡图标：茶杯（viewBox 48×48）
pub(super) fn draw_icon_teacup(canvas: &mut Canvas, x: i32, y: i32, size: i32) {
    let a = Art::fit(x, y, size, size, 48.0, 48.0);
    // v4：三道弯曲蒸汽（细线）
    for (sx, cx1, cx2) in [(17.0f32, 15.0f32, 19.0f32), (23.0, 21.0, 25.0), (29.0, 27.0, 31.0)] {
        let mut p = vec![(sx, 15.0)];
        p.extend(c_points((sx, 15.0), (cx1, 11.0), (cx2, 9.0), (sx, 6.0), 8));
        stroke_path(canvas, &a, &p, 1.8, INK, false);
    }
    // 杯身
    let mut cup = vec![(11.0, 19.0), (33.0, 19.0), (33.0, 30.0)];
    cup.extend(c_points((33.0, 30.0), (33.0, 36.5), (28.0, 40.0), (22.0, 40.0), 8));
    cup.extend(c_points((22.0, 40.0), (16.0, 40.0), (11.0, 36.5), (11.0, 30.0), 8));
    fill_stroke_path(canvas, &a, &cup, 2.2, INK, P242);
    // 杯口
    fill_ellipse(canvas, &a, 22.0, 19.0, 11.0, 2.5, P221);
    stroke_ellipse(canvas, &a, 22.0, 19.0, 11.0, 2.5, 2.2, INK);
    // 杯把
    let mut hd = vec![(33.0, 22.0), (36.5, 22.0)];
    hd.extend(c_points((36.5, 22.0), (39.5, 22.0), (41.5, 24.0), (41.5, 27.0), 6));
    hd.extend(c_points((41.5, 27.0), (41.5, 30.0), (39.5, 32.0), (36.5, 32.0), 6));
    hd.push((33.0, 32.0));
    stroke_path(canvas, &a, &hd, 2.2, INK, false);
}

/// 连续打卡小卡图标：嫩芽（viewBox 48×48）
pub(super) fn draw_icon_sprout(canvas: &mut Canvas, x: i32, y: i32, size: i32) {
    let a = Art::fit(x, y, size, size, 48.0, 48.0);
    art_line(canvas, &a, 24.0, 40.0, 24.0, 22.0, 2.5, INK);
    let mut lf = vec![(24.0, 26.0)];
    lf.extend(c_points((24.0, 26.0), (24.0, 16.0), (14.0, 12.0), (8.0, 14.0), 10));
    lf.extend(c_points((8.0, 14.0), (8.0, 22.0), (14.0, 28.0), (24.0, 26.0), 10));
    fill_stroke_path(canvas, &a, &lf, 2.5, INK, P221);
    let mut rf = vec![(24.0, 22.0)];
    rf.extend(c_points((24.0, 22.0), (24.0, 12.0), (34.0, 8.0), (40.0, 10.0), 10));
    rf.extend(c_points((40.0, 10.0), (40.0, 18.0), (34.0, 24.0), (24.0, 22.0), 10));
    fill_stroke_path(canvas, &a, &rf, 2.5, INK, P242);
    art_line(canvas, &a, 14.0, 40.0, 34.0, 40.0, 2.5, INK);
}

/// 本周进度小卡图标：书堆（viewBox 48×48）
pub(super) fn draw_icon_bookstack(canvas: &mut Canvas, x: i32, y: i32, size: i32) {
    let a = Art::fit(x, y, size, size, 48.0, 48.0);
    art_rect(canvas, &a, 8.0, 30.0, 32.0, 9.0, 2.0, P221, Some((2.5, INK)));
    art_rect(canvas, &a, 11.0, 21.0, 26.0, 9.0, 2.0, P255, Some((2.5, INK)));
    art_rect(canvas, &a, 9.0, 12.0, 30.0, 9.0, 2.0, P238, Some((2.5, INK)));
}

/// 小铅笔图标（viewBox 32×32）
pub(super) fn draw_icon_pencil(canvas: &mut Canvas, x: i32, y: i32, size: i32) {
    let a = Art::fit(x, y, size, size, 32.0, 32.0);
    fill_stroke_path(canvas, &a, &[(18.0, 6.0), (26.0, 14.0), (12.0, 28.0), (4.0, 28.0), (4.0, 20.0)], 2.5, INK, P242);
    art_line(canvas, &a, 15.0, 9.0, 23.0, 17.0, 2.5, INK);
}

/// 书签丝带图标（viewBox 32×48），x/y 为左上角，h 为高度
pub(super) fn draw_icon_bookmark(canvas: &mut Canvas, x: i32, y: i32, h: i32, fill: u8) {
    let w = (h as f32 * 32.0 / 48.0).round() as i32;
    let a = Art::fit(x, y, w, h, 32.0, 48.0);
    fill_stroke_path(canvas, &a, &[(6.0, 4.0), (26.0, 4.0), (26.0, 44.0), (16.0, 35.0), (6.0, 44.0)], 2.5, INK, fill);
}

/// 换一句图标：刷新箭头（viewBox 32×32）
pub(super) fn draw_icon_refresh(canvas: &mut Canvas, x: i32, y: i32, size: i32) {
    let a = Art::fit(x, y, size, size, 32.0, 32.0);
    let mut arc: Vec<(f32, f32)> = Vec::new();
    for i in 0..=28 {
        let deg = -13.0 - 315.0 * i as f32 / 28.0;
        let rad = deg.to_radians();
        arc.push(a.p(16.0 + 9.0 * rad.cos(), 16.0 + 9.0 * rad.sin()));
    }
    canvas.stroke_polyline(&arc, a.sw(2.5), INK, false);
    stroke_path(canvas, &a, &[(20.0, 14.0), (25.0, 14.0), (25.0, 9.0)], 2.5, INK, false);
}

/// 收藏爱心（viewBox 32×32）；filled=true 表示已收藏
pub(super) fn draw_icon_heart(canvas: &mut Canvas, x: i32, y: i32, size: i32, filled: bool) {
    let a = Art::fit(x, y, size, size, 32.0, 32.0);
    let mut p = vec![(16.0, 27.0)];
    p.extend(c_points((16.0, 27.0), (16.0, 27.0), (5.0, 19.5), (5.0, 12.0), 10));
    p.extend(c_points((5.0, 12.0), (5.0, 8.0), (8.0, 5.0), (12.0, 5.0), 8));
    p.extend(c_points((12.0, 5.0), (14.5, 5.0), (16.0, 7.0), (16.0, 7.0), 6));
    p.extend(c_points((16.0, 7.0), (17.5, 5.0), (20.0, 5.0), (20.0, 5.0), 6));
    p.extend(c_points((20.0, 5.0), (24.0, 5.0), (27.0, 8.0), (27.0, 12.0), 8));
    p.extend(c_points((27.0, 12.0), (27.0, 19.5), (16.0, 27.0), (16.0, 27.0), 10));
    fill_stroke_path(canvas, &a, &p, 2.5, INK, if filled { 68 } else { P221 });
}

/// 进度条节点小豆芽（viewBox 28×28）：白底圆徽章 + 嫩芽
pub(super) fn draw_progress_sprout(canvas: &mut Canvas, cx: i32, cy: i32, size: i32) {
    let r = size / 2;
    canvas.fill_circle(cx as f32, cy as f32, r as f32, P255);
    canvas.stroke_circle(cx as f32, cy as f32, r as f32, 2.0, INK);
    let inner = (size as f32 * 0.72) as i32;
    let a = Art::fit(cx - inner / 2, cy - inner / 2, inner, inner, 28.0, 28.0);
    art_line(canvas, &a, 14.0, 24.0, 14.0, 12.0, 2.2, INK);
    let mut lf = vec![(14.0, 14.0)];
    lf.extend(c_points((14.0, 14.0), (14.0, 8.0), (8.0, 6.0), (5.0, 8.0), 8));
    lf.extend(c_points((5.0, 8.0), (5.0, 13.0), (9.0, 16.0), (14.0, 14.0), 8));
    fill_stroke_path(canvas, &a, &lf, 2.2, INK, P204);
    let mut rf = vec![(14.0, 12.0)];
    rf.extend(c_points((14.0, 12.0), (14.0, 6.0), (20.0, 4.0), (23.0, 6.0), 8));
    rf.extend(c_points((23.0, 6.0), (23.0, 11.0), (19.0, 14.0), (14.0, 12.0), 8));
    fill_stroke_path(canvas, &a, &rf, 2.2, INK, P255);
}
