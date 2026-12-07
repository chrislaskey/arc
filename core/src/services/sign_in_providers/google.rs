//! Logging in with Google: OpenID Connect, the authorization code flow
//! with PKCE, the person's id, email and name read from the `id_token`.

use secrecy::{ExposeSecret, SecretString};

use super::{
    Authorize, Callback, ClientSettings, IdTokenCheck, ProviderError, authorize_url_of,
    checked_claims, code_client, exchange, http_client,
};
use crate::accounts::identities::ProviderIdentity;
use crate::data::accounts_users_identities::PROVIDER_GOOGLE;

/// The issuers Google's tokens name.
const ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];

/// Where Google is reached; tests point them at a server of their own.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
    /// Google's published keys, a JWK set.
    pub keys: String,
}

impl Default for Endpoints {
    fn default() -> Endpoints {
        Endpoints {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token: "https://oauth2.googleapis.com/token".to_string(),
            keys: "https://www.googleapis.com/oauth2/v3/certs".to_string(),
        }
    }
}

/// A web application's OAuth client.
#[derive(Clone)]
pub struct Google {
    client_id: String,
    client_secret: SecretString,
    endpoints: Endpoints,
    http: reqwest::Client,
}

impl std::fmt::Debug for Google {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Google({})", self.client_id)
    }
}

impl Google {
    pub fn new(client_id: String, client_secret: SecretString) -> Google {
        Google {
            client_id,
            client_secret,
            endpoints: Endpoints::default(),
            http: http_client(),
        }
    }

    /// The same, reached at other addresses.
    pub fn with_endpoints(self, endpoints: Endpoints) -> Google {
        Google { endpoints, ..self }
    }

    pub(super) fn authorize_url(&self, authorize: &Authorize<'_>) -> Result<String, ProviderError> {
        let client = code_client(&self.settings(authorize.redirect_url))?;
        Ok(authorize_url_of(
            &client,
            authorize,
            &["openid", "email", "profile"],
            &[("nonce", authorize.nonce), ("prompt", "select_account")],
        ))
    }

    pub(super) async fn identity_of(
        &self,
        callback: &Callback<'_>,
    ) -> Result<ProviderIdentity, ProviderError> {
        let client = code_client(&self.settings(callback.redirect_url))?;
        let tokens = exchange(&client, &self.http, callback).await?;
        let check = IdTokenCheck {
            keys_url: &self.endpoints.keys,
            issuers: &ISSUERS,
            audience: &self.client_id,
            nonce: callback.nonce,
        };
        let claims = checked_claims(&self.http, &tokens, &check).await?;
        let email = claims
            .email
            .ok_or_else(|| ProviderError::Malformed("no email in the id_token".to_string()))?;
        Ok(ProviderIdentity {
            provider: PROVIDER_GOOGLE.to_string(),
            subject: claims.sub,
            email,
            email_verified: claims.email_verified,
            name: claims.name,
            refresh_token: None,
        })
    }

    fn settings<'a>(&'a self, redirect_url: &'a str) -> ClientSettings<'a> {
        ClientSettings {
            client_id: &self.client_id,
            client_secret: self.client_secret.expose_secret(),
            authorize_url: &self.endpoints.authorize,
            token_url: &self.endpoints.token,
            redirect_url,
            secret_in_body: false,
        }
    }
}
