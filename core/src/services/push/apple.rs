//! Apple's push service, APNs: one HTTP/2 POST per push, signed with an
//! ES256 token made from the app's push key and made again every 50
//! minutes, as Apple asks. The connection is kept open between pushes,
//! since Apple treats a new one for each as an attack. A token of a
//! development build goes to the sandbox host. See
//! `docs/design/notifications.md`; set up as the README says.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use jsonwebtoken::{Algorithm, EncodingKey, Header};
use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use serde_json::{Value, json};

use super::{Push, PushError};
use crate::data::accounts_push_tokens::ENVIRONMENT_SANDBOX;

const PRODUCTION_URL: &str = "https://api.push.apple.com";
const SANDBOX_URL: &str = "https://api.sandbox.push.apple.com";
/// Apple refuses a signed token over an hour old, and one made more
/// often than every 20 minutes.
const SIGNED_TOKEN_LIFETIME: Duration = Duration::from_secs(50 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// The key in a push's data holding the page to open.
const PATH_KEY: &str = "path";

/// Signs and sends pushes with the app's push key; a clone shares its
/// connection and its signed token.
#[derive(Clone)]
pub struct ApplePush {
    client: reqwest::Client,
    key: EncodingKey,
    key_id: String,
    team_id: String,
    /// The app's bundle id.
    topic: String,
    signed_token: Arc<Mutex<Option<SignedToken>>>,
}

/// Which key, and never the key.
impl std::fmt::Debug for ApplePush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ApplePush({}, {})", self.key_id, self.topic)
    }
}

#[derive(Clone)]
struct SignedToken {
    token: String,
    made_at: Instant,
}

#[derive(Serialize)]
struct SignedTokenClaims<'a> {
    iss: &'a str,
    iat: u64,
}

impl ApplePush {
    /// With the push key, its `.p8` file's text, its id, the team's id
    /// and the app's bundle id.
    pub fn new(
        key: &SecretString,
        key_id: String,
        team_id: String,
        topic: String,
    ) -> Result<ApplePush, PushError> {
        let key = EncodingKey::from_ec_pem(key.expose_secret().as_bytes())
            .map_err(|error| PushError::Failed(format!("the push key: {error}")))?;
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|error| PushError::Failed(error.to_string()))?;
        Ok(ApplePush {
            client,
            key,
            key_id,
            team_id,
            topic,
            signed_token: Arc::new(Mutex::new(None)),
        })
    }

    /// Sends the push to the phone with `device_token`, on the host of the
    /// environment the app said its build uses. A token that host calls
    /// `BadDeviceToken` is tried once on the other, since the app only
    /// guesses its environment from how it was built.
    pub async fn send(
        &self,
        device_token: &str,
        environment: &str,
        push: &Push,
    ) -> Result<(), PushError> {
        let (host, other) = if environment == ENVIRONMENT_SANDBOX {
            (SANDBOX_URL, PRODUCTION_URL)
        } else {
            (PRODUCTION_URL, SANDBOX_URL)
        };
        match self.send_to(host, device_token, push).await {
            Err(PushError::TokenNotValid(reason)) if reason == "BadDeviceToken" => {
                self.send_to(other, device_token, push).await
            }
            sent => sent,
        }
    }

    async fn send_to(&self, host: &str, device_token: &str, push: &Push) -> Result<(), PushError> {
        let response = self
            .client
            .post(format!("{host}/3/device/{device_token}"))
            .bearer_auth(self.signed_token()?)
            .header("apns-topic", &self.topic)
            .header("apns-push-type", "alert")
            .header("apns-priority", "10")
            .json(&payload_of(push))
            .send()
            .await
            .map_err(|error| PushError::Failed(error.to_string()))?;
        let status = response.status().as_u16();
        if status == 200 {
            return Ok(());
        }
        let reason = response
            .json::<Value>()
            .await
            .ok()
            .and_then(|body| body["reason"].as_str().map(str::to_string))
            .unwrap_or_else(|| format!("status {status}"));
        Err(error_of(status, reason))
    }

    /// The signed token Apple checks each push with, made again when old.
    fn signed_token(&self) -> Result<String, PushError> {
        let mut signed_token = self
            .signed_token
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(signed) = signed_token.as_ref()
            && signed.made_at.elapsed() < SIGNED_TOKEN_LIFETIME
        {
            return Ok(signed.token.clone());
        }
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(self.key_id.clone());
        let claims = SignedTokenClaims {
            iss: &self.team_id,
            iat: chrono::Utc::now().timestamp().unsigned_abs(),
        };
        let token = jsonwebtoken::encode(&header, &claims, &self.key)
            .map_err(|error| PushError::Failed(format!("signing the request: {error}")))?;
        *signed_token = Some(SignedToken {
            token: token.clone(),
            made_at: Instant::now(),
        });
        Ok(token)
    }
}

fn payload_of(push: &Push) -> Value {
    let mut aps = json!({
        "alert": { "title": push.title, "body": push.body },
        "sound": "default",
        "thread-id": push.thread,
    });
    if let Some(badge) = push.badge {
        aps["badge"] = json!(badge);
    }
    json!({ "aps": aps, PATH_KEY: push.path })
}

/// A device token is no longer valid when the app was removed
/// (`Unregistered`) or it was made for the other host (`BadDeviceToken`).
fn error_of(status: u16, reason: String) -> PushError {
    match (status, reason.as_str()) {
        (410, _) | (400, "BadDeviceToken") => PushError::TokenNotValid(reason),
        _ => PushError::Failed(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A P-256 key made for this test alone, with `openssl ecparam`, as
    /// Apple's `.p8` holds one; it signs nothing anywhere else.
    const TEST_KEY: &str = "-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/Yomr77cZ2C4OgB1
Z4tW8ztR1rfWwa0gWJ2UAuymRZ6hRANCAATTDQdgS3RaO/IpIgqzOhtnIKg91Kx8
+n6lwJxl+YXSuNVUO2NpRPpMYYPCvM8uvwtrhoTflBzV1cm1kEFSSZui
-----END PRIVATE KEY-----";

    #[test]
    fn apple_push_carries_the_text_badge_thread_and_page() {
        let push = Push {
            title: "Arc".to_string(),
            body: "Ana reacted to your post".to_string(),
            badge: Some(3),
            thread: "post_reaction".to_string(),
            path: "/users/current/feed".to_string(),
        };
        assert_eq!(
            payload_of(&push),
            json!({
                "aps": {
                    "alert": { "title": "Arc", "body": "Ana reacted to your post" },
                    "sound": "default",
                    "thread-id": "post_reaction",
                    "badge": 3,
                },
                "path": "/users/current/feed",
            })
        );
    }

    #[test]
    fn apple_push_forgets_only_an_unregistered_or_bad_device_token() {
        assert!(matches!(
            error_of(410, "Unregistered".into()),
            PushError::TokenNotValid(_)
        ));
        assert!(matches!(
            error_of(400, "BadDeviceToken".into()),
            PushError::TokenNotValid(_)
        ));
        assert!(matches!(
            error_of(403, "InvalidProviderToken".into()),
            PushError::Failed(_)
        ));
    }

    #[test]
    fn apple_push_signs_its_requests_with_the_key_and_keeps_the_token() {
        let apple = ApplePush::new(
            &SecretString::from(TEST_KEY.to_string()),
            "KEY123".to_string(),
            "TEAM456".to_string(),
            "com.example.app".to_string(),
        )
        .expect("a sender");
        let token = apple.signed_token().expect("signed");
        let header = jsonwebtoken::decode_header(&token).expect("a JWT");
        assert_eq!(header.alg, Algorithm::ES256);
        assert_eq!(header.kid.as_deref(), Some("KEY123"));
        assert_eq!(apple.signed_token().expect("signed"), token, "kept");
    }
}
