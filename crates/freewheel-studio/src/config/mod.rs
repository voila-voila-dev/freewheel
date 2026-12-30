//! Where everything is: one JSON file, read as strictly as a show. It holds no secret, only the
//! files where they are.

mod config_file;
mod input_config;
mod output_config;
mod platform_config;
mod secret_file;

pub use config_file::{Config, ConfigError};
pub use input_config::InputConfig;
pub use output_config::OutputConfig;
pub use platform_config::PlatformConfig;
