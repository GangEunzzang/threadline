use tl_core::ports::PortResult;
use tl_integrations::http::{call, Curl, Request};

/// One JSON request through the shared curl client, which keeps tokens out of the process list.
pub fn request(url: &str, headers: &[(&str, &str)], body: Option<&serde_json::Value>) -> PortResult<serde_json::Value> {
    let method = if body.is_none() && url.contains('?') { "GET" } else { "POST" };
    let mut req = Request::new(method, url);
    for (k, v) in headers {
        req = req.header(k, *v);
    }
    if let Some(b) = body {
        req = req.json(b.clone());
    }
    call(&Curl, req)
}
