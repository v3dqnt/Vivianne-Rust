//! The service over HTTP. No redirect is followed (a token must go only where the person said), and a reply is
//! read only up to a limit.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use crate::{Request, Transport, config};

const TIMEOUT: Duration = Duration::from_secs(15);
/// The largest thing kept there is a memory, 3 MiB, which comes as text a third longer.
const MAX_REPLY: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Http {
    address: String,
    client: reqwest::Client,
}

impl Http {
    /// # Errors
    /// The address is not one a token may be sent to.
    pub fn new(address: &str) -> Result<Self, String> {
        let address = config::check_address(address)?;
        config::may_reach(&address)?;
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { address, client })
    }
}

#[async_trait]
impl Transport for Http {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        let mut url = format!("{}{}", self.address, request.path);
        if !request.query.is_empty() {
            url.push('?');
            url.push_str(&request.query);
        }
        let method =
            reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|e| e.to_string())?;
        let mut call = self.client.request(method, url);
        if let Some(token) = bearer {
            call = call.bearer_auth(token);
        }
        if let Some(key) = &request.idempotency_key {
            call = call.header("Idempotency-Key", key);
        }
        if let Some(body) = &request.body {
            call = call.json(body);
        }
        // `without_url`: an address may be private, and the error is shown.
        let mut reply = call.send().await.map_err(|e| e.without_url().to_string())?;
        let status = reply.status().as_u16();
        let mut bytes = Vec::new();
        while let Some(chunk) = reply
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len() + chunk.len() > MAX_REPLY {
                return Err("the reply was too large".to_owned());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }
}
