use tl_core::ports::{PortError, PortResult};

use tl_integrations::secrets::keychain_service as service;

pub fn read(name: &str) -> Option<String> {
    tl_keychain::get(&service(name), "threadline").filter(|s| !s.is_empty())
}

pub fn write(name: &str, value: &str) -> PortResult<()> {
    tl_keychain::set(&service(name), "threadline", value).map_err(PortError)
}

pub fn remove(name: &str) {
    tl_keychain::delete(&service(name), "threadline");
}
