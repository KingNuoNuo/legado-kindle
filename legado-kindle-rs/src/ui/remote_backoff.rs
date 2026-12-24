//! 远程书库网络退避（省电）：服务连不上/鉴权失败时暂停后台进度回传、拉取与封面抓取，
//! 指数退避 15s → 30s → 60s → 180s → 600s；成功一次即清零；手动测试/同步不受此限制。

use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

const DELAYS: [i64; 5] = [15, 30, 60, 180, 600];

pub struct Backoff {
    fail_until: AtomicI64,
    step: AtomicU32,
}

impl Backoff {
    pub const fn new() -> Self {
        Self { fail_until: AtomicI64::new(0), step: AtomicU32::new(0) }
    }

    /// now 秒时是否仍处于退避期（期间不再发起后台网络请求）。
    pub fn blocked(&self, now: i64) -> bool {
        now < self.fail_until.load(Ordering::Relaxed)
    }

    /// 记录一次失败并返回本次退避秒数（指数增长，10 分钟封顶）。
    pub fn on_failure(&self, now: i64) -> i64 {
        let s = self.step.load(Ordering::Relaxed).min((DELAYS.len() - 1) as u32) as usize;
        let delay = DELAYS[s];
        self.fail_until.store(now + delay, Ordering::Relaxed);
        self.step.store((s as u32 + 1).min((DELAYS.len() - 1) as u32), Ordering::Relaxed);
        delay
    }

    pub fn on_success(&self) {
        self.step.store(0, Ordering::Relaxed);
        self.fail_until.store(0, Ordering::Relaxed);
    }
}

pub static FNREADER_NET: Backoff = Backoff::new();
pub static BOOKORBIT_NET: Backoff = Backoff::new();

/// 是否属于值得熔断退避的失败（网络连不上/超时/请求失败/鉴权/限流/5xx）。
/// 资源 404（如某本书无封面）等单资源错误不触发全局退避。
pub fn is_network_failure(msg: &str) -> bool {
    if msg.contains("404") || msg.contains("资源不存在") || msg.contains("格式") || msg.contains("不支持") {
        return false;
    }
    msg.contains("连不上") || msg.contains("超时") || msg.contains("请求失败") || msg.contains("后台处理超时")
        || msg.contains("401") || msg.contains("403") || msg.contains("429") || msg.contains("无效")
        || msg.contains("HTTP 5") || msg.contains("HTTP 502") || msg.contains("HTTP 503")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_resets() {
        let b = Backoff::new();
        assert!(!b.blocked(100));
        assert_eq!(b.on_failure(100), 15);
        assert!(b.blocked(110));
        assert!(!b.blocked(115));
        assert_eq!(b.on_failure(200), 30);
        assert_eq!(b.on_failure(300), 60);
        assert_eq!(b.on_failure(400), 180);
        assert_eq!(b.on_failure(500), 600);
        assert_eq!(b.on_failure(600), 600);
        b.on_success();
        assert!(!b.blocked(601));
        assert_eq!(b.on_failure(700), 15);
    }

    #[test]
    fn network_classification_ignores_404() {
        assert!(is_network_failure("连不上 BookOrbit 服务器"));
        assert!(is_network_failure("BookOrbit 请求超时（6 秒）"));
        assert!(!is_network_failure("BookOrbit 封面失败：资源不存在（404）：Not Found"));
    }
}
