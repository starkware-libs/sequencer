use validator::Validate;

use crate::config::ContextConfig;

#[test]
fn default_config_is_valid() {
    ContextConfig::default().validate().unwrap();
}
