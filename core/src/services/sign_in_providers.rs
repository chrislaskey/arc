//! The services a person may log in with, Apple, Google and GitHub, see
//! `docs/design/accounts-sign-in-providers.md`. Each is the server's
//! side of OAuth's authorization code flow with PKCE: the URL that
//! sends the browser to the provider, and, when it comes back with a
//! code, the exchange that proves who the person is, answered as a
//! `ProviderIdentity` for `accounts::identities`. Apple and Google also
//! answer an OpenID Connect `id_token`, checked here against the
//! provider's published keys and the sign-in's `nonce`. Each provider's
//! addresses may be changed, so tests point them at a server of their
//! own.

pub mod apple;
pub mod github;
pub mod google;

use std::time::Duration;

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use oauth2::basic::{
    BasicErrorResponse, BasicRevocationErrorResponse, BasicTokenIntrospectionResponse,
    BasicTokenType,
};
use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet,
    EndpointSet, ExtraTokenFields, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    StandardRevocableToken, StandardTokenResponse, TokenUrl,
};
use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::accounts::identities::ProviderIdentity;
use crate::data::accounts_users_identities::{
    Identity, PROVIDER_APPLE, PROVIDER_GITHUB, PROVIDER_GOOGLE,
};

/// How long a provider has to answer.
const TIMEOUT: Duration = Duration::from_secs(15);

/// The providers the server has credentials for; one left out is not
/// offered.
#[derive(Clone, Debug, Default)]
pub struct SignInProviders {
    pub apple: Option<apple::Apple>,
    pub google: Option<google::Google>,
    pub github: Option<github::GitHub>,
}

/// What sends the browser to the provider.
#[derive(Clone, Copy, Debug)]
pub struct Authorize<'a> {
    /// Where the provider sends the browser back, as registered with it.
    pub redirect_url: &'a str,
    /// The value the provider hands back, matched with the browser's.
    pub state: &'a str,
    /// The PKCE verifier; the URL carries its challenge.
    pub pkce_verifier: &'a str,
    /// The value the `id_token` must carry, for Apple and Google.
    pub nonce: &'a str,
}

/// What the provider sent the browser back with, and what the sign-in
/// kept for it.
#[derive(Clone, Copy, Debug)]
pub struct Callback<'a> {
    pub code: &'a str,
    pub redirect_url: &'a str,
    pub pkce_verifier: &'a str,
    pub nonce: &'a str,
    /// Apple's `user` field, its JSON with the person's name, sent the
    /// first time they sign in to the app and never again.
    pub apple_user: Option<&'a str>,
}

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("{0} sign-in is not set up on this server")]
    NotSetUp(String),
    #[error("the sign-in provider's settings are wrong: {0}")]
    Configuration(String),
    #[error("the sign-in provider refused the code: {0}")]
    Exchange(String),
    #[error("the sign-in provider's id_token is not valid: {0}")]
    IdToken(String),
    #[error("the sign-in provider answered what it should not: {0}")]
    Malformed(String),
    #[error("could not reach the sign-in provider: {0}")]
    Transport(#[from] reqwest::Error),
}

impl SignInProviders {
    /// Whether the server has the provider's credentials.
    pub fn has(&self, provider: &str) -> bool {
        match provider {
            PROVIDER_APPLE => self.apple.is_some(),
            PROVIDER_GOOGLE => self.google.is_some(),
            PROVIDER_GITHUB => self.github.is_some(),
            _ => false,
        }
    }

    /// The provider's page the browser goes to.
    pub fn authorize_url(
        &self,
        provider: &str,
        authorize: &Authorize<'_>,
    ) -> Result<String, ProviderError> {
        match provider {
            PROVIDER_APPLE => set_up(&self.apple, provider)?.authorize_url(authorize),
            PROVIDER_GOOGLE => set_up(&self.google, provider)?.authorize_url(authorize),
            PROVIDER_GITHUB => set_up(&self.github, provider)?.authorize_url(authorize),
            _ => Err(ProviderError::NotSetUp(provider.to_string())),
        }
    }

    /// Who the person is, from the code the provider sent back.
    pub async fn identity_of(
        &self,
        provider: &str,
        callback: &Callback<'_>,
    ) -> Result<ProviderIdentity, ProviderError> {
        match provider {
            PROVIDER_APPLE => set_up(&self.apple, provider)?.identity_of(callback).await,
            PROVIDER_GOOGLE => set_up(&self.google, provider)?.identity_of(callback).await,
            PROVIDER_GITHUB => set_up(&self.github, provider)?.identity_of(callback).await,
            _ => Err(ProviderError::NotSetUp(provider.to_string())),
        }
    }

    /// Ends the app's sign-in at the provider, as an identity or its
    /// account is deleted: Apple's, with its refresh token. A failure is
    /// logged; the delete stands.
    pub async fn revoke(&self, identity: &Identity) {
        if identity.provider != PROVIDER_APPLE {
            return;
        }
        let (Some(apple), Some(refresh_token)) = (&self.apple, &identity.refresh_token) else {
            return;
        };
        if let Err(error) = apple.revoke(refresh_token).await {
            tracing::warn!("could not revoke Apple's sign-in {}: {error}", identity.id);
        }
    }
}

fn set_up<'a, Provider>(
    provider: &'a Option<Provider>,
    name: &str,
) -> Result<&'a Provider, ProviderError> {
    provider
        .as_ref()
        .ok_or_else(|| ProviderError::NotSetUp(name.to_string()))
}

/// The HTTP client every provider is asked through: no redirects
/// followed, as OAuth asks, and a timeout.
fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
        .unwrap_or_default()
}

/// The `id_token` an OpenID Connect provider answers beside its access
/// token; GitHub answers none.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct IdTokenFields {
    #[serde(default)]
    id_token: Option<String>,
}

impl ExtraTokenFields for IdTokenFields {}

type TokenResponse = StandardTokenResponse<IdTokenFields, BasicTokenType>;

type CodeClient = oauth2::Client<
    BasicErrorResponse,
    TokenResponse,
    BasicTokenIntrospectionResponse,
    StandardRevocableToken,
    BasicRevocationErrorResponse,
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointSet,
>;

/// A provider's client for one sign-in.
struct ClientSettings<'a> {
    client_id: &'a str,
    client_secret: &'a str,
    authorize_url: &'a str,
    token_url: &'a str,
    redirect_url: &'a str,
    /// Whether the secret goes in the form, as Apple wants, rather than
    /// in the `Authorization` header.
    secret_in_body: bool,
}

fn code_client(settings: &ClientSettings<'_>) -> Result<CodeClient, ProviderError> {
    let configuration = |error: url::ParseError| ProviderError::Configuration(error.to_string());
    let client = oauth2::Client::new(ClientId::new(settings.client_id.to_string()))
        .set_client_secret(ClientSecret::new(settings.client_secret.to_string()))
        .set_auth_uri(AuthUrl::new(settings.authorize_url.to_string()).map_err(configuration)?)
        .set_token_uri(TokenUrl::new(settings.token_url.to_string()).map_err(configuration)?)
        .set_redirect_uri(
            RedirectUrl::new(settings.redirect_url.to_string()).map_err(configuration)?,
        );
    Ok(if settings.secret_in_body {
        client.set_auth_type(AuthType::RequestBody)
    } else {
        client
    })
}

/// The authorize URL with the state, the PKCE challenge, the scopes and
/// the provider's own parameters.
fn authorize_url_of(
    client: &CodeClient,
    authorize: &Authorize<'_>,
    scopes: &[&str],
    parameters: &[(&str, &str)],
) -> String {
    let verifier = PkceCodeVerifier::new(authorize.pkce_verifier.to_string());
    let state = authorize.state.to_string();
    let mut request = client
        .authorize_url(move || CsrfToken::new(state))
        .set_pkce_challenge(PkceCodeChallenge::from_code_verifier_sha256(&verifier))
        .add_scopes(scopes.iter().map(|scope| Scope::new(scope.to_string())));
    for (name, value) in parameters {
        request = request.add_extra_param(*name, *value);
    }
    request.url().0.to_string()
}

/// The code exchanged, with the PKCE verifier, for the provider's tokens.
async fn exchange(
    client: &CodeClient,
    http: &reqwest::Client,
    callback: &Callback<'_>,
) -> Result<TokenResponse, ProviderError> {
    client
        .exchange_code(AuthorizationCode::new(callback.code.to_string()))
        .set_pkce_verifier(PkceCodeVerifier::new(callback.pkce_verifier.to_string()))
        .request_async(http)
        .await
        .map_err(|error| ProviderError::Exchange(exchange_error_of(&error)))
}

fn exchange_error_of<E: std::error::Error>(
    error: &oauth2::RequestTokenError<E, BasicErrorResponse>,
) -> String {
    match error {
        oauth2::RequestTokenError::ServerResponse(response) => response.to_string(),
        oauth2::RequestTokenError::Parse(error, _) => error.to_string(),
        other => other.to_string(),
    }
}

/// What this server reads of an `id_token`.
#[derive(Debug, Deserialize)]
struct IdClaims {
    sub: String,
    #[serde(default)]
    email: Option<String>,
    /// Apple sends it as a string, `"true"`, Google as a boolean.
    #[serde(default, deserialize_with = "true_or_string")]
    email_verified: bool,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    nonce: Option<String>,
}

fn true_or_string<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Verified {
        Bool(bool),
        Text(String),
    }
    Ok(match Verified::deserialize(deserializer)? {
        Verified::Bool(verified) => verified,
        Verified::Text(text) => text == "true",
    })
}

/// Who an OpenID Connect provider's token was made for.
struct IdTokenCheck<'a> {
    keys_url: &'a str,
    issuers: &'a [&'a str],
    audience: &'a str,
    nonce: &'a str,
}

/// The claims of the `id_token`, once its signature matches one of the
/// provider's published keys and it is the provider's, for this server,
/// unexpired, and for this sign-in, its `nonce`.
async fn checked_claims(
    http: &reqwest::Client,
    response: &TokenResponse,
    check: &IdTokenCheck<'_>,
) -> Result<IdClaims, ProviderError> {
    let id_token = response
        .extra_fields()
        .id_token
        .as_deref()
        .ok_or_else(|| ProviderError::IdToken("none in the answer".to_string()))?;
    let invalid = |error: jsonwebtoken::errors::Error| ProviderError::IdToken(error.to_string());
    let header = jsonwebtoken::decode_header(id_token).map_err(invalid)?;
    if !matches!(header.alg, Algorithm::RS256 | Algorithm::ES256) {
        return Err(ProviderError::IdToken(format!(
            "signed with {:?}",
            header.alg
        )));
    }
    let kid = header
        .kid
        .ok_or_else(|| ProviderError::IdToken("no key id".to_string()))?;
    let keys: JwkSet = http
        .get(check.keys_url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let key = keys
        .find(&kid)
        .ok_or_else(|| ProviderError::IdToken(format!("no published key {kid}")))?;
    let key = DecodingKey::from_jwk(key).map_err(invalid)?;
    let mut validation = Validation::new(header.alg);
    validation.set_audience(&[check.audience]);
    validation.set_issuer(check.issuers);
    let claims: IdClaims = jsonwebtoken::decode(id_token, &key, &validation)
        .map_err(invalid)?
        .claims;
    if claims.nonce.as_deref() != Some(check.nonce) {
        return Err(ProviderError::IdToken(
            "not this sign-in's nonce".to_string(),
        ));
    }
    Ok(claims)
}

#[cfg(any(test, feature = "test-tables"))]
pub mod test_keys {
    //! A key pair the tests sign `id_token`s with, as a provider would,
    //! and its public half as a provider publishes it. Made for the tests
    //! alone; it signs nothing else.

    use jsonwebtoken::{Algorithm, EncodingKey, Header};
    use serde_json::{Value, json};

    pub const KEY_ID: &str = "test-key";

    /// The private half's PEM, as Apple's `.p8` is.
    pub const PRIVATE_KEY: &str = "-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg5xo1WwyvfQPfzE6f
1QPDpt7M0ICWqVk/L1wpahs+VaOhRANCAASxzmwg3aSjgCBdbQGtlBYmPqAiTERY
+2COxUA5Vrg218DmV/msbWmErFadG4cpi8sgo5RqKEmToWwnv0JuqaY7
-----END PRIVATE KEY-----";

    /// The public half, as a JWK set.
    pub fn published() -> Value {
        json!({"keys": [{
            "kty": "EC",
            "crv": "P-256",
            "kid": KEY_ID,
            "alg": "ES256",
            "use": "sig",
            "x": "sc5sIN2ko4AgXW0BrZQWJj6gIkxEWPtgjsVAOVa4Ntc",
            "y": "wOZX-axtaYSsVp0bhymLyyCjlGooSZOhbCe_Qm6ppjs"
        }]})
    }

    /// The claims as an `id_token` signed with the test key.
    pub fn signed(claims: &Value) -> String {
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(KEY_ID.to_string());
        let key = EncodingKey::from_ec_pem(PRIVATE_KEY.as_bytes()).expect("the test key");
        jsonwebtoken::encode(&header, claims, &key).expect("signed")
    }
}
