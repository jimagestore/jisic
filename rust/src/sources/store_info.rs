//! Store-info bulk API of our own apps: the email of each shop.

use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Limiters, SourceError, raw_answer, read_raw, send};
use crate::apps::AppConfig;
use crate::state::AppState;

pub const MAX_SHOPS: usize = 50;
const PATH: &str = "/api/partner/store-info/bulk";

/// One item of `stores`, kept as the API sent it.
#[derive(Debug, Clone, Deserialize)]
pub struct StoreInfo {
    pub shop_domain: Option<String>,
    pub email: Option<String>,
    pub error: Option<String>,
    #[serde(skip)]
    pub raw_json: String,
}

pub struct Client<'a> {
    http: &'a reqwest::Client,
    limiters: &'a Limiters,
    url: String,
    secret: &'a str,
}

fn sign(secret: &str, path: &str, timestamp: &str, body: &str) -> String {
    let body_hash = hex::encode(Sha256::digest(body));
    let text = format!("POST\n{path}\n{timestamp}\n{body_hash}");
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes keys of any size");
    mac.update(text.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

impl<'a> Client<'a> {
    pub fn new(state: &'a AppState, config: &AppConfig, secret: &'a str) -> Self {
        Self {
            http: &state.http,
            limiters: &state.limiters,
            url: format!("{}{PATH}", config.store_info_base_url),
            secret,
        }
    }

    async fn post(&self, attempts: u32, domains: &[String]) -> Result<reqwest::Response, SourceError> {
        // The signature covers the exact body that is sent.
        let body = json!({ "shop_domains": domains }).to_string();
        let response = send(&self.limiters.store_info, attempts, || {
            let timestamp = chrono::Utc::now().timestamp().to_string();
            self.http
                .post(&self.url)
                .header("content-type", "application/json")
                .header("x-signature", sign(self.secret, PATH, &timestamp, &body))
                .header("x-timestamp", timestamp)
                .body(body.clone())
        })
        .await?;
        if response.status() == 401 {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            let raw = raw_answer(status, &text);
            let answer: Value = serde_json::from_str(&text).unwrap_or_default();
            return Err(if answer["error"] == "request_expired" {
                SourceError::Refused {
                    message: "the clock of this machine is wrong".into(),
                    raw,
                }
            } else {
                SourceError::Unauthorized(raw)
            });
        }
        Ok(response)
    }

    /// The signature is checked before the content, so 200 and 400 both mean
    /// that the key is right.
    pub async fn check(&self) -> Result<(), SourceError> {
        let response = self.post(1, &["example.myshopify.com".into()]).await?;
        match response.status().as_u16() {
            200 | 400 => Ok(()),
            _ => Err(SourceError::Refused {
                message: format!(
                    "the API answered {}, check the store-info URL",
                    response.status()
                ),
                raw: read_raw(response).await,
            }),
        }
    }

    /// Up to `MAX_SHOPS` domains per call.
    pub async fn fetch_bulk(&self, domains: &[String]) -> Result<Vec<StoreInfo>, SourceError> {
        let response = self.post(4, domains).await?;
        if !response.status().is_success() {
            return Err(SourceError::Refused {
                message: format!("store-info answered {}", response.status()),
                raw: read_raw(response).await,
            });
        }
        let answer: Value = response.json().await?;
        let stores = answer["stores"]
            .as_array()
            .ok_or_else(|| SourceError::Other("store-info answer has no stores".into()))?;
        stores
            .iter()
            .map(|item| {
                let mut info = StoreInfo::deserialize(item)
                    .map_err(|e| SourceError::Other(format!("unexpected store-info item: {e}")))?;
                info.raw_json = item.to_string();
                Ok(info)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_reference() {
        // Computed with Python hmac / hashlib from the documented text.
        assert_eq!(
            sign("secret", PATH, "1700000000", r#"{"shop_domains":["a.myshopify.com"]}"#),
            "6c7e6e72b8233c0706819b0c8ad9cf00b7a92d782b02194f30d6f4d8bf4dbe38"
        );
    }
}
