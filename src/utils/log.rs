use tracing::{dispatcher::set_global_default, error, info, instrument, Level, Subscriber};
use tracing_appender::{non_blocking, rolling};
use tracing_error::ErrorLayer;
use tracing_subscriber::{
    fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, FmtSubscriber, Registry,
};

pub fn init_logger() {
    // tracing_subscriber::fmt().with_max_level(Level::INFO).init();
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // 设置日志输出格式
    let fmt_layer = fmt::format()
        .with_ansi(false)
        .with_line_number(true)
        .with_thread_ids(true)
        .with_level(true)
        .pretty()
        .compact();
    // 输出到控制台中
    let console_layer = fmt::layer()
        .with_writer(std::io::stderr)
        .event_format(fmt_layer.clone());
    // let console_layer = fmt::layer().pretty().with_writer(std::io::stderr);
    // 输出到文件中
    let file_appender = rolling::daily(".", "filters.log");

    let (non_blocking_appender, _guard) = non_blocking(file_appender);
    let file_layer = fmt::layer()
        .with_writer(non_blocking_appender)
        .event_format(fmt_layer.clone());

    // 注册
    let subscriber = Registry::default()
        .with(env_filter)
        // ErrorLayer 可以让 color-eyre 获取到 span 的信息
        .with(ErrorLayer::default())
        .with(console_layer)
        .with(file_layer);

    // 将自定义的Subscriber设置为全局默认的Subscriber
    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");
}
