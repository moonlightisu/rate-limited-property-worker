use reqwest::{header, Method, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{env, time::Duration};
use thiserror::Error;

const BASE_URL: &str = "https://api.infrai.cc";
const MAX_ATTEMPTS: u32 = 5;

#[derive(Debug, Error)]
pub enum QueueError {
    #[error("INFRAI_API_KEY is not set")]
    MissingApiKey,
    #[error("queue transport error: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("queue response could not be decoded: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("queue request rejected with HTTP {status}: {error}")]
    Api { status: u16, error: Value },
    #[error("queue service returned HTTP {0}")]
    Service(u16),
    #[error("queue response did not contain data")]
    MissingData,
}

#[derive(Debug, Deserialize)]
struct Envelope {
    ok: bool,
    data: Option<Value>,
    error: Option<Value>,
    #[allow(dead_code)]
    metadata: Option<Value>,
}

#[derive(Clone)]
pub struct InfraiQueue {
    http: reqwest::Client,
    api_key: String,
}

impl InfraiQueue {
    pub fn from_env() -> Result<Self, QueueError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| QueueError::MissingApiKey)?;
        Ok(Self {
            http: reqwest::Client::new(),
            api_key,
        })
    }

    pub async fn create(&self, name: &str) -> Result<Value, QueueError> {
        self.post(
            "/v1/queue/create",
            json!({ "name": name }),
            Some(operation_id("create")),
        )
        .await
    }

    pub async fn publish<T: Serialize>(
        &self,
        queue: &str,
        payload: &T,
    ) -> Result<Value, QueueError> {
        self.post(
            "/v1/queue/publish",
            json!({ "queue": queue, "payload": payload }),
            Some(operation_id("publish")),
        )
        .await
    }

    pub async fn consume<T: DeserializeOwned>(
        &self,
        queue: &str,
        max_messages: u16,
        visibility_timeout: u32,
    ) -> Result<T, QueueError> {
        let value = self
            .post(
                "/v1/queue/consume",
                json!({
                    "queue": queue,
                    "max_messages": max_messages,
                    "visibility_timeout": visibility_timeout
                }),
                None,
            )
            .await?;
        Ok(serde_json::from_value(value)?)
    }

    pub async fn ack(&self, queue: &str, message_id: &str) -> Result<Value, QueueError> {
        self.post(
            "/v1/queue/ack",
            json!({ "queue": queue, "message_id": message_id }),
            Some(operation_id("ack")),
        )
        .await
    }

    async fn post(
        &self,
        path: &'static str,
        body: Value,
        idempotency_key: Option<String>,
    ) -> Result<Value, QueueError> {
        let mut delay = Duration::from_millis(250);
        for attempt in 1..=MAX_ATTEMPTS {
            let mut request = self
                .http
                .request(Method::POST, format!("{BASE_URL}{path}"))
                .header(header::AUTHORIZATION, format!("Bearer {}", self.api_key))
                .json(&body);
            if let Some(key) = &idempotency_key {
                request = request.header("Idempotency-Key", key);
            }

            let response = request.send().await?;
            let status = response.status();
            let retry_after = response
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .map(Duration::from_secs);
            let bytes = response.bytes().await?;
            let envelope: Envelope = serde_json::from_slice(&bytes)?;

            if status == StatusCode::TOO_MANY_REQUESTS && attempt < MAX_ATTEMPTS {
                tokio::time::sleep(retry_after.unwrap_or(delay)).await;
                delay = delay.saturating_mul(2);
                continue;
            }
            if !envelope.ok {
                return Err(QueueError::Api {
                    status: status.as_u16(),
                    error: envelope.error.unwrap_or(Value::Null),
                });
            }
            if status.is_server_error() {
                return Err(QueueError::Service(status.as_u16()));
            }
            return envelope.data.ok_or(QueueError::MissingData);
        }
        unreachable!("the retry loop always returns on its final attempt")
    }
}

fn operation_id(operation: &str) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("property-worker-{operation}-{}-{nanos}", std::process::id())
}
