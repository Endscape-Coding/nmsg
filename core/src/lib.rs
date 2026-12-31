pub mod client;
pub mod models;
pub mod storage;

pub use client::{Client, Result};
pub use models::{
    AuthResponse, DeleteChatRes, LatestSeq, Me, Message, PubKey, ReadRes, SecretStatus, SendResult,
    UserExists,
};
pub use storage::{ChatSummary, Storage};

/// Вызывает логгер если есть конфиг
pub fn init_logging() -> Result<()> {
    let config = serde_yaml::from_str(include_str!("../log4rs.yaml"))?;
    log4rs::init_raw_config(config).map_err(|_| "Не удалось включить логирование core")?;
    log::info!("Nmsg core v{}", env!("CARGO_PKG_VERSION"));
    Ok(())
}
