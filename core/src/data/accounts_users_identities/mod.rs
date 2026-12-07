//! Identity records: the `Identity` schema, its baseline validation,
//! and the reads and writes of `accounts_users_identities`, the accounts
//! of other services a person logs in with, see `accounts::identities`.
//! Only the server holds it. Callers own and commit the transaction.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::database::Transaction;
use crate::deployment::now;

/// Sign in with Apple.
pub const PROVIDER_APPLE: &str = "apple";
/// Google's sign-in.
pub const PROVIDER_GOOGLE: &str = "google";
/// GitHub's sign-in.
pub const PROVIDER_GITHUB: &str = "github";
/// The providers an identity may be of, in the order the pages show them.
pub const PROVIDERS: &[&str] = &[PROVIDER_APPLE, PROVIDER_GOOGLE, PROVIDER_GITHUB];

/// The longest subject kept: Apple's and Google's are well under it.
const SUBJECT_LENGTH_MAX: usize = 255;
/// The longest refresh token kept.
const REFRESH_TOKEN_LENGTH_MAX: usize = 4096;

/// One account of another service, connected to a person's account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub id: Uuid,
    pub user_id: Uuid,
    pub provider: String,
    /// The provider's stable id for the person.
    pub subject: String,
    /// The provider's email when the identity was connected.
    pub email: String,
    /// Apple's, to revoke the sign-in; none for the others.
    #[serde(skip_serializing)]
    pub refresh_token: Option<String>,
    pub inserted_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_signed_in_at: DateTime<Utc>,
}

impl Identity {
    /// A new identity of the user, signed in with now.
    pub fn new(
        user_id: Uuid,
        provider: &str,
        subject: &str,
        email: &str,
        refresh_token: Option<&str>,
    ) -> Identity {
        let now = now();
        Identity {
            id: Uuid::now_v7(),
            user_id,
            provider: provider.to_string(),
            subject: subject.to_string(),
            email: email.to_string(),
            refresh_token: refresh_token.map(str::to_string),
            inserted_at: now,
            updated_at: now,
            last_signed_in_at: now,
        }
    }
}

/// Why an identity may not be kept.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum IdentityInvalid {
    #[error("not a sign-in provider: {0}")]
    Provider(String),
    #[error("not a provider's id for a person")]
    Subject,
    #[error("not a refresh token")]
    RefreshToken,
}

/// An identity that passed validation, which every write requires.
pub struct AcceptedIdentity(Identity);

impl AcceptedIdentity {
    /// Checks the provider, the subject's shape and the token's length.
    /// The email is checked by `accounts_users::checked_email` first.
    pub fn new(identity: Identity) -> Result<AcceptedIdentity, IdentityInvalid> {
        if !PROVIDERS.contains(&identity.provider.as_str()) {
            return Err(IdentityInvalid::Provider(identity.provider));
        }
        let subject = identity.subject.as_str();
        if subject.is_empty()
            || subject.len() > SUBJECT_LENGTH_MAX
            || subject.chars().any(char::is_control)
        {
            return Err(IdentityInvalid::Subject);
        }
        if identity
            .refresh_token
            .as_ref()
            .is_some_and(|token| token.is_empty() || token.len() > REFRESH_TOKEN_LENGTH_MAX)
        {
            return Err(IdentityInvalid::RefreshToken);
        }
        Ok(AcceptedIdentity(identity))
    }
}

#[cfg(feature = "postgres")]
mod postgres;
mod sqlite;

macro_rules! query {
    ($tx:expr, $function:ident($($argument:expr),* $(,)?)) => {
        match $tx {
            Transaction::Sqlite(tx) => sqlite::$function(&mut **tx, $($argument),*).await,
            #[cfg(feature = "postgres")]
            Transaction::Postgres(tx) => postgres::$function(&mut **tx, $($argument),*).await,
        }
    };
}

/// Keeps the identity.
pub async fn create(tx: &mut Transaction, identity: AcceptedIdentity) -> Result<(), sqlx::Error> {
    query!(tx, insert(&identity.0))
}

/// The identity by its id.
pub async fn get(tx: &mut Transaction, id: Uuid) -> Result<Option<Identity>, sqlx::Error> {
    query!(tx, get(id))
}

/// The identity of the provider's account.
pub async fn get_by_subject(
    tx: &mut Transaction,
    provider: &str,
    subject: &str,
) -> Result<Option<Identity>, sqlx::Error> {
    query!(tx, get_by_subject(provider, subject))
}

/// The user's identities, oldest first.
pub async fn list_of_user(
    tx: &mut Transaction,
    user_id: Uuid,
) -> Result<Vec<Identity>, sqlx::Error> {
    query!(tx, list_of_user(user_id))
}

/// Records a sign-in with the identity, now, and the refresh token it
/// gave, when it gave one.
pub async fn update_signed_in(
    tx: &mut Transaction,
    id: Uuid,
    refresh_token: Option<&str>,
) -> Result<(), sqlx::Error> {
    query!(tx, update_signed_in(id, refresh_token, now()))
}

/// Forgets the identity.
pub async fn delete(tx: &mut Transaction, id: Uuid) -> Result<(), sqlx::Error> {
    query!(tx, delete(id))
}

/// Forgets every identity of the user, as their account is deleted.
pub async fn delete_of_user(tx: &mut Transaction, user_id: Uuid) -> Result<(), sqlx::Error> {
    query!(tx, delete_of_user(user_id))
}
