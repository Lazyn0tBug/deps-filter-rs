use tracing::{info, Level};
use tracing_subscriber;
use tracing_appender::{non_blocking, rolling};
use tracing_error::ErrorLayer;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Registry};

pub fn init() {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // 输出到控制台中
    let formatting_layer = fmt::layer().pretty().with_writer(std::io::stderr);

    let file_appender = rolling::daily(".", "filters.log");
    let (non_blocking_appender, _guard) = non_blocking(file_appender);
    let file_layer = fmt::layer().with_ansi(false).with_writer(non_blocking_appender);

    // 注册
    Registry::default()
        .with(env_filter)
        // ErrorLayer 可以让 color-eyre 获取到 span 的信息
        .with(ErrorLayer::default())
        .with(formatting_layer)
        .with(file_layer)
        .init();
}

pub fn logger() -> &'static tracing::Instrument<tracing_subscriber::fmt::Trace> {
    static LOGGER: once_cell::OnceCell<&'static tracing::Instrument<tracing_subscriber::fmt::Trace>> =
        once_cell::OnceCell::new();

    LOGGER.get_or_init(|| {
        let tracer = tracing::Instrument::new("my_app").with_sampler(tracing::Sampler::const_only());
        tracer
    })
}
