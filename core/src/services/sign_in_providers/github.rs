//! Logging in with GitHub, through an OAuth App: OAuth with PKCE, then
//! GitHub's API for the person's id, name and verified email, since
//! GitHub answers no `id_token`. The access token is used for those two
//! calls and kept nowhere.

use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;

use super::{
    Authorize, Callback, ClientSettings, ProviderError, authorize_url_of, code_client, exchange,
    http_client,
};
use crate::accounts::identities::ProviderIdentity;
use crate::app::identity::APP_NAME;
use crate::data::accounts_users_identities::PROVIDER_GITHUB;
use oauth2::TokenResponse;

/// Where GitHub is reached; tests point them at a server of their own.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
    /// GitHub's API, with no slash at its end.
    pub api: String,
}

impl Default for Endpoints {
    fn default() -> Endpoints {
        Endpoints {
            authorize: "https://github.com/login/oauth/authorize".to_string(),
            token: "https://github.com/login/oauth/access_token".to_string(),
            api: "https://api.github.com".to_string(),
        }
    }
}

/// An OAuth App's credentials.
#[derive(Clone)]
pub struct GitHub {
    client_id: String,
    client_secret: SecretString,
    endpoints: Endpoints,
    http: reqwest::Client,
}

impl std::fmt::Debug for GitHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GitHub({})", self.client_id)
    }
}

#[derive(Deserialize)]
struct User {
    id: u64,
    login: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Email {
    email: String,
    primary: bool,
    verified: bool,
}

impl GitHub {
    pub fn new(client_id: String, client_secret: SecretString) -> GitHub {
        GitHub {
            client_id,
            client_secret,
            endpoints: Endpoints::default(),
            http: http_client(),
        }
    }

    /// The same, reached at other addresses.
    pub fn with_endpoints(self, endpoints: Endpoints) -> GitHub {
        GitHub { endpoints, ..self }
    }

    pub(super) fn authorize_url(&self, authorize: &Authorize<'_>) -> Result<String, ProviderError> {
        let client = code_client(&self.settings(authorize.redirect_url))?;
        Ok(authorize_url_of(
            &client,
            authorize,
            &["read:user", "user:email"],
            &[],
        ))
    }

    pub(super) async fn identity_of(
        &self,
        callback: &Callback<'_>,
    ) -> Result<ProviderIdentity, ProviderError> {
        let client = code_client(&self.settings(callback.redirect_url))?;
        let tokens = exchange(&client, &self.http, callback).await?;
        let access_token = tokens.access_token().secret();
        let user: User = self.api_get("/user", access_token).await?;
        let emails: Vec<Email> = self.api_get("/user/emails", access_token).await?;
        let primary = emails
            .iter()
            .find(|email| email.primary)
            .or_else(|| emails.first())
            .ok_or_else(|| ProviderError::Malformed("no email on the account".to_string()))?;
        let name = user
            .name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(user.login);
        Ok(ProviderIdentity {
            provider: PROVIDER_GITHUB.to_string(),
            subject: user.id.to_string(),
            email: primary.email.clone(),
            email_verified: primary.verified,
            name: Some(name),
            refresh_token: None,
        })
    }

    async fn api_get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        access_token: &str,
    ) -> Result<T, ProviderError> {
        Ok(self
            .http
            .get(format!("{}{path}", self.endpoints.api))
            .bearer_auth(access_token)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", APP_NAME)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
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
