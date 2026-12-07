//! Sign in with Apple, for the web: OpenID Connect with PKCE, through a
//! Services ID. Apple's client secret is a JWT the server signs with its
//! Sign in with Apple key. Asking for the name and email makes Apple
//! post the browser back, `response_mode=form_post`. The name comes only
//! the first time, in the `user` field beside the code. The refresh
//! token is kept, to revoke the sign-in when the account is deleted, as
//! the App Store asks.

use jsonwebtoken::{Algorithm, EncodingKey, Header};
use oauth2::TokenResponse;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

use super::{
    Authorize, Callback, ClientSettings, IdTokenCheck, ProviderError, authorize_url_of,
    checked_claims, code_client, exchange, http_client,
};
use crate::accounts::identities::ProviderIdentity;
use crate::data::accounts_users_identities::PROVIDER_APPLE;
use crate::deployment::now;

/// The issuer of Apple's tokens, and the audience of its client secret.
const ISSUER: &str = "https://appleid.apple.com";
/// How long a client secret lasts; one is made for each request.
const CLIENT_SECRET_SECONDS: i64 = 5 * 60;

/// Where Apple is reached; tests point them at a server of their own.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
    /// Apple's published keys, a JWK set.
    pub keys: String,
    pub revoke: String,
}

impl Default for Endpoints {
    fn default() -> Endpoints {
        Endpoints {
            authorize: "https://appleid.apple.com/auth/authorize".to_string(),
            token: "https://appleid.apple.com/auth/token".to_string(),
            keys: "https://appleid.apple.com/auth/keys".to_string(),
            revoke: "https://appleid.apple.com/auth/revoke".to_string(),
        }
    }
}

/// A Services ID with its team and key.
#[derive(Clone)]
pub struct Apple {
    /// The Services ID.
    client_id: String,
    team_id: String,
    key_id: String,
    key: EncodingKey,
    endpoints: Endpoints,
    http: reqwest::Client,
}

impl std::fmt::Debug for Apple {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Apple({}, team {})", self.client_id, self.team_id)
    }
}

#[derive(Serialize)]
struct ClientSecretClaims<'a> {
    iss: &'a str,
    iat: i64,
    exp: i64,
    aud: &'a str,
    sub: &'a str,
}

/// Apple's `user` field, the first time.
#[derive(Deserialize)]
struct AppleUser {
    name: Option<AppleName>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppleName {
    first_name: Option<String>,
    last_name: Option<String>,
}

impl Apple {
    /// `key` is the Sign in with Apple key's `.p8`.
    pub fn new(
        client_id: String,
        team_id: String,
        key_id: String,
        key: &SecretString,
    ) -> Result<Apple, ProviderError> {
        let key = EncodingKey::from_ec_pem(key.expose_secret().as_bytes())
            .map_err(|error| ProviderError::Configuration(format!("the Apple key: {error}")))?;
        Ok(Apple {
            client_id,
            team_id,
            key_id,
            key,
            endpoints: Endpoints::default(),
            http: http_client(),
        })
    }

    /// The same, reached at other addresses.
    pub fn with_endpoints(self, endpoints: Endpoints) -> Apple {
        Apple { endpoints, ..self }
    }

    pub(super) fn authorize_url(&self, authorize: &Authorize<'_>) -> Result<String, ProviderError> {
        let secret = self.client_secret()?;
        let client = code_client(&self.settings(authorize.redirect_url, &secret))?;
        Ok(authorize_url_of(
            &client,
            authorize,
            &["name", "email"],
            &[("nonce", authorize.nonce), ("response_mode", "form_post")],
        ))
    }

    pub(super) async fn identity_of(
        &self,
        callback: &Callback<'_>,
    ) -> Result<ProviderIdentity, ProviderError> {
        let secret = self.client_secret()?;
        let client = code_client(&self.settings(callback.redirect_url, &secret))?;
        let tokens = exchange(&client, &self.http, callback).await?;
        let check = IdTokenCheck {
            keys_url: &self.endpoints.keys,
            issuers: &[ISSUER],
            audience: &self.client_id,
            nonce: callback.nonce,
        };
        let claims = checked_claims(&self.http, &tokens, &check).await?;
        let email = claims
            .email
            .ok_or_else(|| ProviderError::Malformed("no email in the id_token".to_string()))?;
        Ok(ProviderIdentity {
            provider: PROVIDER_APPLE.to_string(),
            subject: claims.sub,
            email,
            email_verified: claims.email_verified,
            name: callback.apple_user.and_then(name_of),
            refresh_token: tokens
                .refresh_token()
                .map(|token| token.secret().to_string()),
        })
    }

    /// Ends the app's sign-in for the person, with the refresh token
    /// their first sign-in gave.
    pub(super) async fn revoke(&self, refresh_token: &str) -> Result<(), ProviderError> {
        let secret = self.client_secret()?;
        let form = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", secret.as_str()),
            ("token", refresh_token),
            ("token_type_hint", "refresh_token"),
        ];
        self.http
            .post(&self.endpoints.revoke)
            .form(&form)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    /// The client secret: a JWT signed with the key, for a few minutes.
    fn client_secret(&self) -> Result<String, ProviderError> {
        let issued = now().timestamp();
        let claims = ClientSecretClaims {
            iss: &self.team_id,
            iat: issued,
            exp: issued + CLIENT_SECRET_SECONDS,
            aud: ISSUER,
            sub: &self.client_id,
        };
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(self.key_id.clone());
        jsonwebtoken::encode(&header, &claims, &self.key)
            .map_err(|error| ProviderError::Configuration(format!("the Apple key: {error}")))
    }

    fn settings<'a>(&'a self, redirect_url: &'a str, secret: &'a str) -> ClientSettings<'a> {
        ClientSettings {
            client_id: &self.client_id,
            client_secret: secret,
            authorize_url: &self.endpoints.authorize,
            token_url: &self.endpoints.token,
            redirect_url,
            secret_in_body: true,
        }
    }
}

/// The name in Apple's `user` field, first and last, when it has one.
fn name_of(user: &str) -> Option<String> {
    let name = serde_json::from_str::<AppleUser>(user).ok()?.name?;
    let full = [name.first_name, name.last_name]
        .into_iter()
        .flatten()
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!full.is_empty()).then_some(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_reads_the_name_of_its_first_sign_in() {
        assert_eq!(
            name_of(r#"{"name":{"firstName":"Alice","lastName":"Smith"},"email":"a@b.c"}"#),
            Some("Alice Smith".to_string())
        );
        assert_eq!(name_of(r#"{"name":{"firstName":" "}}"#), None);
        assert_eq!(name_of("not json"), None);
    }
}
