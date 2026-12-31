use crate::draw::Canvas;

/// 24×24 网格的单色笔画图标，不依赖任何图片或图标字体。
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub enum Icon {
    Back,
    ChevronLeft,
    ChevronRight,
    Search,
    Shelf,
    Discover,
    Sources,
    User,
    List,
    Bookmark,
    BookmarkFilled,
    Plus,
    Minus,
    Close,
    Check,
    Refresh,
    Download,
    Trash,
    Edit,
    Moon,
    Sun,
    Swap,
    BookOpen,
    Play,
    More,
    Menu,
    Info,
    Sliders,
    Battery,
    WifiOn,
    WifiOff,
    BluetoothOn,
    BluetoothOff,
    Terminal,
    Globe,
    Feedback,
    About,
    Font,
}

/// 以 (x, y) 为左上角、边长 size 的方框绘制图标，gray 为墨色（0 = 纯黑）。
pub fn draw(canvas: &mut Canvas, icon: Icon, x: i32, y: i32, size: i32, gray: u8) {
    let s = size as f32 / 24.0;
    let sw = (1.9 * s).max(1.2);
    let ox = x as f32;
    let oy = y as f32;
    let p = |vx: f32, vy: f32| (ox + vx * s, oy + vy * s);

    macro_rules! line {
        ($x0:expr, $y0:expr, $x1:expr, $y1:expr) => {{
            let a = p($x0, $y0); let b = p($x1, $y1);
            canvas.stroke_line(a.0, a.1, b.0, b.1, sw, gray);
        }};
    }
    macro_rules! poly {
        ([$(($px:expr, $py:expr)),+ $(,)?], $closed:expr) => {{
            let raw = [$(($px, $py)),+];
            let pts: Vec<(f32, f32)> = raw.iter().map(|&(a, b)| p(a, b)).collect();
            canvas.stroke_polyline(&pts, sw, gray, $closed);
        }};
    }
    macro_rules! circle {
        ($cx:expr, $cy:expr, $r:expr) => {{
            let c = p($cx, $cy);
            canvas.stroke_circle(c.0, c.1, $r * s, sw, gray);
        }};
    }
    macro_rules! disc {
        ($cx:expr, $cy:expr, $r:expr) => {{
            let c = p($cx, $cy);
            canvas.fill_circle(c.0, c.1, $r * s, gray);
        }};
    }
    macro_rules! frect {
        ($vx:expr, $vy:expr, $vw:expr, $vh:expr, $vr:expr) => {{
            let a = p($vx, $vy);
            canvas.fill_round_rect(
                a.0.round() as i32,
                a.1.round() as i32,
                ($vw * s).round() as i32,
                ($vh * s).round() as i32,
                ($vr * s).round() as i32,
                gray,
            );
        }};
    }
    macro_rules! rrect {
        ($vx:expr, $vy:expr, $vw:expr, $vh:expr, $vr:expr) => {{
            let a = p($vx, $vy);
            canvas.stroke_round_rect(
                a.0.round() as i32,
                a.1.round() as i32,
                ($vw * s).round() as i32,
                ($vh * s).round() as i32,
                ($vr * s).round() as i32,
                sw,
                gray,
            );
        }};
    }

    match icon {
        Icon::Back | Icon::ChevronLeft => {
            poly!([(15.0, 4.5), (7.5, 12.0), (15.0, 19.5)], false);
        }
        Icon::ChevronRight => {
            poly!([(9.0, 4.5), (16.5, 12.0), (9.0, 19.5)], false);
        }
        Icon::Search => {
            circle!(10.5, 10.5, 6.0);
            line!(15.0, 15.0, 20.0, 20.0);
        }
        Icon::Shelf => {
            frect!(4.0, 4.0, 4.0, 16.0, 0.8);
            frect!(10.0, 6.0, 4.0, 14.0, 0.8);
            frect!(16.0, 4.0, 4.0, 16.0, 0.8);
        }
        Icon::Discover => {
            circle!(12.0, 12.0, 8.5);
            poly!([(15.8, 8.2), (13.6, 13.6), (8.2, 15.8), (10.4, 10.4)], true);
        }
        Icon::Sources => {
            poly!([(12.0, 3.5), (20.0, 7.5), (12.0, 11.5), (4.0, 7.5)], true);
            poly!([(4.0, 12.0), (12.0, 16.0), (20.0, 12.0)], false);
            poly!([(4.0, 16.5), (12.0, 20.5), (20.0, 16.5)], false);
        }
        Icon::User => {
            circle!(12.0, 8.0, 3.6);
            let c = p(12.0, 20.5);
            canvas.stroke_arc(c.0, c.1, 6.5 * s, 190.0, 350.0, sw, gray);
        }
        Icon::List => {
            disc!(4.5, 6.5, 1.2);
            disc!(4.5, 12.0, 1.2);
            disc!(4.5, 17.5, 1.2);
            line!(9.0, 6.5, 20.0, 6.5);
            line!(9.0, 12.0, 20.0, 12.0);
            line!(9.0, 17.5, 20.0, 17.5);
        }
        Icon::Bookmark => {
            poly!([(6.0, 3.5), (18.0, 3.5), (18.0, 20.5), (12.0, 16.0), (6.0, 20.5)], true);
        }
        Icon::BookmarkFilled => {
            let raw = [(6.0, 3.5), (18.0, 3.5), (18.0, 20.5), (12.0, 16.0), (6.0, 20.5)];
            let pts: Vec<(f32, f32)> = raw.iter().map(|&(a, b)| p(a, b)).collect();
            canvas.fill_polygon(&pts, gray);
        }
        Icon::Plus => {
            line!(12.0, 5.0, 12.0, 19.0);
            line!(5.0, 12.0, 19.0, 12.0);
        }
        Icon::Minus => {
            line!(5.0, 12.0, 19.0, 12.0);
        }
        Icon::Close => {
            line!(6.0, 6.0, 18.0, 18.0);
            line!(18.0, 6.0, 6.0, 18.0);
        }
        Icon::Check => {
            poly!([(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)], false);
        }
        Icon::Refresh => {
            let c = p(12.0, 12.0);
            canvas.stroke_arc(c.0, c.1, 7.2 * s, 40.0, 320.0, sw, gray);
            poly!([(18.4, 4.4), (19.3, 9.8), (14.0, 8.2)], true);
        }
        Icon::Download => {
            line!(12.0, 3.5, 12.0, 14.5);
            poly!([(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)], false);
            poly!([(4.0, 15.5), (4.0, 20.0), (20.0, 20.0), (20.0, 15.5)], false);
        }
        Icon::Trash => {
            line!(4.0, 6.5, 20.0, 6.5);
            poly!([(9.0, 6.5), (9.0, 3.5), (15.0, 3.5), (15.0, 6.5)], false);
            rrect!(6.0, 6.5, 12.0, 14.0, 1.6);
            line!(10.0, 10.5, 10.0, 16.5);
            line!(14.0, 10.5, 14.0, 16.5);
        }
        Icon::Edit => {
            poly!([(4.0, 20.0), (5.5, 14.5), (16.0, 4.0), (20.0, 8.0), (9.5, 18.5)], true);
            line!(13.5, 6.5, 17.5, 10.5);
        }
        Icon::Moon => {
            let c = p(12.0, 12.0);
            canvas.fill_circle(c.0, c.1, 8.4 * s, gray);
            let c2 = p(15.6, 9.0);
            canvas.fill_circle(c2.0, c2.1, 7.4 * s, 255);
        }
        Icon::Sun => {
            circle!(12.0, 12.0, 4.2);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let (sn, cs) = (a.sin(), a.cos());
                line!(12.0 + 6.8 * cs, 12.0 + 6.8 * sn, 12.0 + 9.0 * cs, 12.0 + 9.0 * sn);
            }
        }
        Icon::Swap => {
            line!(4.0, 8.0, 19.0, 8.0);
            poly!([(15.0, 4.0), (19.0, 8.0), (15.0, 12.0)], false);
            line!(20.0, 16.0, 5.0, 16.0);
            poly!([(9.0, 12.0), (5.0, 16.0), (9.0, 20.0)], false);
        }
        Icon::BookOpen => {
            poly!([(12.0, 6.5), (4.0, 4.5), (4.0, 17.5), (12.0, 19.5), (20.0, 17.5), (20.0, 4.5)], true);
            line!(12.0, 6.5, 12.0, 19.5);
        }
        Icon::Play => {
            let raw = [(8.0, 4.5), (19.0, 12.0), (8.0, 19.5)];
            let pts: Vec<(f32, f32)> = raw.iter().map(|&(a, b)| p(a, b)).collect();
            canvas.fill_polygon(&pts, gray);
        }
        Icon::More => {
            disc!(5.0, 12.0, 1.6);
            disc!(12.0, 12.0, 1.6);
            disc!(19.0, 12.0, 1.6);
        }
        Icon::Menu => {
            line!(4.0, 6.5, 20.0, 6.5);
            line!(4.0, 12.0, 20.0, 12.0);
            line!(4.0, 17.5, 20.0, 17.5);
        }
        Icon::Info => {
            circle!(12.0, 12.0, 8.5);
            line!(12.0, 11.0, 12.0, 16.5);
            disc!(12.0, 7.8, 1.1);
        }
        Icon::Sliders => {
            line!(4.0, 7.0, 20.0, 7.0);
            line!(4.0, 17.0, 20.0, 17.0);
            let c1 = p(9.0, 7.0);
            canvas.fill_circle(c1.0, c1.1, 2.5 * s, 255);
            canvas.stroke_circle(c1.0, c1.1, 2.5 * s, sw, gray);
            let c2 = p(15.0, 17.0);
            canvas.fill_circle(c2.0, c2.1, 2.5 * s, 255);
            canvas.stroke_circle(c2.0, c2.1, 2.5 * s, sw, gray);
        }
        Icon::Battery => {
            let (bx, by) = p(2.0, 7.0);
            canvas.fill_round_rect(bx.round() as i32, by.round() as i32, (15.0 * s).round() as i32, (10.0 * s).round() as i32, (2.0 * s).round() as i32, gray);
            canvas.fill_round_rect(bx.round() as i32 + (1.6 * s) as i32, by.round() as i32 + (1.6 * s) as i32, (11.8 * s).round() as i32, (6.8 * s).round() as i32, (1.0 * s).round() as i32, 255);
            canvas.fill_round_rect(bx.round() as i32 + (3.2 * s) as i32, by.round() as i32 + (3.2 * s) as i32, (7.8 * s).round() as i32, (3.6 * s).round() as i32, (0.6 * s).round() as i32, gray);
            let (tx, ty) = p(19.0, 10.0);
            canvas.fill_round_rect(tx.round() as i32, ty.round() as i32, (2.2 * s).round() as i32, (4.0 * s).round() as i32, (1.0 * s).round() as i32, gray);
        }
        Icon::WifiOn | Icon::WifiOff => {
            disc!(12.0, 19.2, 1.7);
            poly!([(7.0, 14.8), (9.2, 12.2), (12.0, 11.2), (14.8, 12.2), (17.0, 14.8)], false);
            poly!([(3.8, 11.3), (7.0, 8.0), (12.0, 6.3), (17.0, 8.0), (20.2, 11.3)], false);
            if matches!(icon, Icon::WifiOff) {
                line!(4.0, 4.0, 20.0, 20.0);
            }
        }
        Icon::BluetoothOn | Icon::BluetoothOff => {
            poly!([(6.8, 7.4), (17.2, 16.6), (12.0, 21.4), (12.0, 2.6), (17.2, 7.4), (6.8, 16.6)], false);
            if matches!(icon, Icon::BluetoothOff) {
                line!(3.5, 3.5, 20.5, 20.5);
            }
        }
        Icon::Terminal => {
            rrect!(3.5, 4.5, 17.0, 15.0, 2.2);
            poly!([(7.0, 9.5), (10.0, 12.0), (7.0, 14.5)], false);
            line!(12.5, 14.5, 17.0, 14.5);
        }
        Icon::Globe => {
            circle!(12.0, 12.0, 8.2);
            line!(3.8, 12.0, 20.2, 12.0);
            poly!([(12.0, 3.8), (14.6, 6.4), (15.8, 12.0), (14.6, 17.6), (12.0, 20.2)], false);
            poly!([(12.0, 3.8), (9.4, 6.4), (8.2, 12.0), (9.4, 17.6), (12.0, 20.2)], false);
        }
        Icon::Feedback => {
            // 对话气泡 + 感叹号：问题反馈
            rrect!(3.5, 4.0, 17.0, 13.5, 3.0);
            poly!([(7.0, 17.5), (7.0, 21.5), (11.5, 17.5)], false);
            line!(12.0, 7.0, 12.0, 11.4);
            disc!(12.0, 14.0, 1.05);
        }
        Icon::About => {
            // 圆角应用徽章 + i：关于
            rrect!(4.0, 4.0, 16.0, 16.0, 4.0);
            disc!(12.0, 8.2, 1.15);
            line!(12.0, 11.0, 12.0, 16.4);
        }
        Icon::Font => {
            // 大小写 Aa：界面字号
            poly!([(3.6, 19.0), (9.0, 5.0), (14.4, 19.0)], false);
            line!(5.9, 14.2, 12.1, 14.2);
            circle!(18.5, 15.3, 2.7);
            line!(21.2, 12.6, 21.2, 18.0);
        }
    }
}

// ===== 右上角状态区专用图标（方案 D「原厂极简」）=====
// 按实际墨迹外轮廓等高绘制：蓝牙、WiFi、电池三者墨迹高度统一为 ink_h，
// 并已补偿描边圆头/半描边外扩，保证真机上视觉等高。

const STATUS_BT_GRID_H: f32 = 18.4;
const STATUS_BT_GRID_W: f32 = 10.0;
const STATUS_WIFI_HALF_DEG: f32 = 42.0;

/// 蓝牙墨迹宽度（含描边圆头外扩）
pub fn status_bt_width(ink_h: f32, stroke: f32) -> f32 {
    let s = (ink_h - stroke).max(1.0) / STATUS_BT_GRID_H;
    STATUS_BT_GRID_W * s + stroke
}

pub fn draw_status_bluetooth(canvas: &mut Canvas, x: f32, cy: f32, ink_h: f32, stroke: f32, gray: u8, on: bool) {
    let s = (ink_h - stroke).max(1.0) / STATUS_BT_GRID_H;
    // 以墨迹左沿 x 定位：圆头半径补偿半个线宽，保证 ink 范围正好是 [x, x+width]
    let x0 = x + stroke * 0.5;
    let p = |vx: f32, vy: f32| (x0 + (vx - 7.0) * s, cy + (vy - 12.0) * s);
    let pts = [p(7.0, 7.4), p(17.0, 16.6), p(12.0, 21.2), p(12.0, 2.8), p(17.0, 7.4), p(7.0, 16.6)];
    canvas.stroke_polyline(&pts, stroke, gray, false);
    if !on {
        let w = status_bt_width(ink_h, stroke);
        let h = stroke * 0.5;
        canvas.stroke_line(x + h, cy - ink_h * 0.5 + h, x + w - h, cy + ink_h * 0.5 - h, stroke, gray);
    }
}

/// 蓝牙（轮廓版，设备信息卡三格用）墨迹宽度：圆角方框 1:1，等于 ink_h。
pub fn status_bt_outline_width(ink_h: f32) -> f32 {
    ink_h.max(1.0)
}

/// 蓝牙（轮廓版）：28×28 圆角方框 + 内部符文，以 (cx, cy) 为中心，墨迹正好 ink_h × ink_h。
/// 方框圆角 7.5/28、描边 2.5/28；符文墨迹高 17/28、描边 2.4/28（按 28 网格等比缩放，不变形）。
/// 关闭态由调用方传入灰色，不再画斜杠。
pub fn draw_status_bluetooth_outline(canvas: &mut Canvas, cx: f32, cy: f32, ink_h: f32, gray: u8) {
    let s = ink_h.max(6.0) / 28.0;
    let stroke = 2.5 * s;
    // 方框描边中心线：外廓正好是 [cx - ink_h/2, cx + ink_h/2]
    let half = ink_h * 0.5 - stroke * 0.5;
    let r = (7.5 * s).min(half).max(0.0);
    let (x0, y0, x1, y1) = (cx - half, cy - half, cx + half, cy + half);
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(40);
    // 顺序：上边 → 右上角 → 右边 → 右下角 → 下边 → 左下角 → 左边 → 左上角
    let corners = [
        (x1 - r, y0 + r, -90.0f32),
        (x1 - r, y1 - r, 0.0),
        (x0 + r, y1 - r, 90.0),
        (x0 + r, y0 + r, 180.0),
    ];
    for &(ccx, ccy, start) in corners.iter() {
        for k in 0..=8 {
            let a = (start + 90.0 * k as f32 / 8.0).to_radians();
            pts.push((ccx + r * a.cos(), ccy + r * a.sin()));
        }
    }
    canvas.stroke_polyline(&pts, stroke, gray, true);
    // 内部符文（网格宽 10 / 高 18.4，墨迹高 17s，描边 2.4s）
    let rs = (17.0 - 2.4) / 18.4 * s;
    let rstroke = 2.4 * s;
    let p = |vx: f32, vy: f32| (cx + (vx - 12.0) * rs, cy + (vy - 12.0) * rs);
    let rune = [p(7.0, 7.4), p(17.0, 16.6), p(12.0, 21.2), p(12.0, 2.8), p(17.0, 7.4), p(7.0, 16.6)];
    canvas.stroke_polyline(&rune, rstroke, gray, false);
}

/// 电池状态图标墨迹宽度（56×28 等比，宽高比固定 2:1，不随电量变形）。
pub fn status_battery_width(ink_h: f32) -> f32 {
    ink_h.max(1.0) * 2.0
}

/// 电池状态图标（设备信息卡三格用）：按 56×28 网格等比缩放，墨迹 ink_h 高 × 2*ink_h 宽。
/// 外壳 50×28（描边 3，圆角 6.5）、内白 44×22；内腔填充 36×14，宽度 = 36 × 电量%（<5% 至少 3px）；
/// 正极 5×9 圆角帽紧贴外壳右侧。pct = None 时只画空壳。
pub fn draw_status_battery(canvas: &mut Canvas, x: f32, cy: f32, ink_h: f32, pct: Option<u32>, charging: bool, gray: u8) {
    let s = ink_h.max(6.0) / 28.0;
    let ox = x.round() as i32;
    let oy = (cy - ink_h * 0.5).round() as i32;
    let h = ink_h.round() as i32;
    let w = (50.0 * s).round() as i32;
    // 外壳
    canvas.fill_round_rect(ox, oy, w, h, (6.5 * s).round() as i32, gray);
    // 内白（描边 3）
    let inset = (3.0 * s).round() as i32;
    canvas.fill_round_rect(ox + inset, oy + inset, w - inset * 2, h - inset * 2, (3.5 * s).round() as i32, 255);
    // 正极
    let tx = ox + (50.5 * s).round() as i32;
    let ty = oy + (9.5 * s).round() as i32;
    let tw = ((5.0 * s).round() as i32).max(1);
    let th = ((9.0 * s).round() as i32).max(1);
    canvas.fill_round_rect(tx, ty, tw, th, (2.5 * s).round() as i32, gray);
    // 充电中：内腔改画闪电标识，不画电量填充
    if charging {
        let cx = (ox + w / 2) as f32;
        let cyf = oy as f32 + ink_h * 0.5;
        let pts = [
            (cx + 2.0 * s, cyf - 7.5 * s),
            (cx - 4.0 * s, cyf + 1.0 * s),
            (cx - 0.5 * s, cyf + 1.0 * s),
            (cx - 1.5 * s, cyf + 7.5 * s),
            (cx + 4.0 * s, cyf - 1.0 * s),
            (cx + 0.5 * s, cyf - 1.0 * s),
        ];
        canvas.fill_polygon(&pts, gray);
        return;
    }
    // 电量填充（内腔 36×14，内缩 7）
    if let Some(p) = pct {
        let p = p.min(100);
        if p > 0 {
            let pad = (7.0 * s).round() as i32;
            let fx = ox + pad;
            let fy = oy + pad;
            let fh = (14.0 * s).round() as i32;
            let max_w = (w - pad * 2).max(1);
            let mut fw = (36.0 * s * p as f32 / 100.0).round() as i32;
            fw = fw.max(((3.0 * s).round() as i32).max(1));
            canvas.fill_round_rect(fx, fy, fw.min(max_w), fh, (2.5 * s).round() as i32, gray);
        }
    }
}

/// WiFi 墨迹宽度（含圆弧端点描边外扩）
pub fn status_wifi_width(ink_h: f32, stroke: f32) -> f32 {
    let r_dot = 0.08 * ink_h;
    let r = (ink_h - r_dot - stroke * 0.5).max(1.0);
    let half = STATUS_WIFI_HALF_DEG.to_radians();
    2.0 * r * half.sin() + stroke
}

pub fn draw_status_wifi(canvas: &mut Canvas, x: f32, cy: f32, ink_h: f32, stroke: f32, gray: u8, on: bool) {
    let r_dot = 0.08 * ink_h;
    let r = (ink_h - r_dot - stroke * 0.5).max(1.0);
    let half_rad = STATUS_WIFI_HALF_DEG.to_radians();
    let w = 2.0 * r * half_rad.sin() + stroke;
    let cx = x + w * 0.5;
    let cy_dot = cy + ink_h * 0.5 - r_dot;
    canvas.fill_circle(cx, cy_dot, r_dot, gray);
    for k in [0.40f32, 0.70, 1.0] {
        canvas.stroke_arc(cx, cy_dot, r * k, 270.0 - STATUS_WIFI_HALF_DEG, 270.0 + STATUS_WIFI_HALF_DEG, stroke, gray);
    }
    if !on {
        let h = stroke * 0.5;
        canvas.stroke_line(x + h, cy - ink_h * 0.5 + h, x + w - h, cy + ink_h * 0.5 - h, stroke, gray);
    }
}
