//! 高频诊断日志开关：默认关闭逐事件/逐帧日志，避免 e-ink 设备持续写日志造成唤醒与存储开销。
//! 设置 LEGADO_TRACE=1（或 --script 测试脚本模式）恢复输出；错误与关键生命周期日志仍直接 eprintln!。

use std::sync::OnceLock;

static ENABLED: OnceLock<bool> = OnceLock::new();

fn env_trace() -> bool {
    match std::env::var("LEGADO_TRACE").ok() {
        Some(v) => matches!(v.trim(), "1" | "true" | "TRUE" | "yes" | "on"),
        None => false,
    }
}

/// 初始化日志开关；script_mode 为 true（测试脚本）时默认开启，便于脚本核对刷新日志。
pub fn init(script_mode: bool) {
    let _ = ENABLED.get_or_init(|| script_mode || env_trace());
}

pub(crate) fn enabled() -> bool {
    *ENABLED.get_or_init(env_trace)
}

#[macro_export]
macro_rules! trace_log {
    ($($arg:tt)*) => {
        if $crate::trace::enabled() { eprintln!($($arg)*); }
    };
}
