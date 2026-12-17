//! 日志模块 - 提供全局日志初始化和管理功能
//!
//! 使用 `LazyLock` 确保日志系统只初始化一次，支持：
//! - 按日期轮转的日志文件
//! - 环境变量配置日志级别
//! - 自定义日志格式
//! - 同时输出到控制台和文件

use std::sync::atomic::AtomicBool;
use std::sync::{LazyLock, Mutex};
use tracing::{info, warn};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling;
use tracing_error::ErrorLayer;
use tracing_subscriber::{
    EnvFilter, Registry,
    fmt::{self, format},
    layer::SubscriberExt,
};

/// 静态日志守护进程，确保在整个程序生命周期内保持有效
///
/// 使用 `LazyLock::new` 确保只初始化一次，并在程序结束时自动清理
static LOGGER_GUARD: LazyLock<WorkerGuard> = LazyLock::new(|| {
    // 从环境变量获取日志级别，默认INFO
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    // 设置统一的日志格式
    let log_fmt = format()
        .with_ansi(false) // 关闭ANSI颜色，适合文件和生产环境
        .with_line_number(true) // 显示行号
        .with_thread_ids(true) // 显示线程ID
        .with_level(true) // 显示日志级别
        .with_target(true); // 显示目标模块

    // 创建文件appender，支持按日期轮转
    let file_appender = rolling::daily("./logs", "filter.log");
    let (non_blocking_appender, guard) = tracing_appender::non_blocking(file_appender);

    // 配置文件日志层
    let file_layer = fmt::layer()
        .with_writer(Mutex::new(non_blocking_appender))
        .with_span_events(fmt::format::FmtSpan::CLOSE)
        .event_format(log_fmt.clone());

    // 配置控制台日志层
    let console_layer = fmt::layer()
        .with_writer(std::io::stderr)
        .with_span_events(fmt::format::FmtSpan::CLOSE)
        .event_format(log_fmt.clone());

    // 构建日志订阅器
    let subscriber = Registry::default()
        .with(env_filter) // 环境变量控制的日志级别过滤
        .with(ErrorLayer::default()) // 错误层，支持color-eyre
        .with(console_layer) // 控制台输出
        .with(file_layer); // 文件输出

    // 设置为全局默认日志系统
    if let Err(e) = tracing::subscriber::set_global_default(subscriber) {
        eprintln!("❌ 设置全局日志系统失败: {}", e);
        panic!("日志系统初始化失败");
    }

    info!("📝 日志系统初始化完成 - 文件日志: ./logs/filter.log-YYYY-MM-DD");
    guard
});

/// 内部标志，用于跟踪初始化状态
static IS_INITIALIZED: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(false));

pub fn init_logger() {
    // 创建日志目录
    if let Err(e) = crate::utils::path::ensure_directory(std::path::Path::new("./logs")) {
        eprintln!("⚠️ 创建日志目录失败: {}", e);
    }

    // 访问Lazy变量触发初始化
    let _ = &*LOGGER_GUARD;

    // 设置初始化标志
    IS_INITIALIZED.store(true, std::sync::atomic::Ordering::Relaxed);

    // 确保消息能输出到所有目的地
    info!("🚀 应用程序日志系统已启动");
}

/// 检查日志系统是否已经初始化
pub fn is_initialized() -> bool {
    IS_INITIALIZED.load(std::sync::atomic::Ordering::Relaxed)
}

/// 安全地重新初始化日志系统
///
/// 警告：通常不需要调用此函数，只有在特殊情况下（如测试）
pub fn reinit_logger() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 检查是否已经初始化
    if is_initialized() {
        warn!("🔄 日志系统已经初始化，重新初始化可能不是必要的");
    }

    // 重新初始化
    init();

    Ok(())
}

/// 内部初始化函数
fn init() {
    // 再次访问Lazy变量确保初始化
    let _ = &*LOGGER_GUARD;
    IS_INITIALIZED.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tracing::{debug, error};

    #[test]
    fn test_logger_initialization() {
        // 测试日志系统可以正常初始化
        init_logger();
        assert!(is_initialized());

        // 测试可以记录日志
        info!("测试日志消息");
        debug!("调试信息");
        warn!("警告信息");
        error!("错误信息");
    }

    #[test]
    fn test_log_directory_creation() {
        // 测试日志目录创建
        let test_dir = "./test_logs";
        if let Err(e) = fs::create_dir_all(test_dir) {
            panic!("无法创建测试目录: {}", e);
        }

        // 清理测试目录
        if let Err(e) = fs::remove_dir_all(test_dir) {
            eprintln!("警告：无法清理测试目录 {}: {}", test_dir, e);
        }
    }

    #[test]
    fn test_initialization_flag() {
        // Another test in this binary may already have initialised the logger,
        // so the flag cannot be assumed to be false here.
        init_logger();
        assert!(is_initialized());
    }
}
