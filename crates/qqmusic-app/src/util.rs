//! 通用小工具。

/// 毫秒转 `mm:ss`。
pub fn format_ms(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60_000, (ms / 1000) % 60)
}
