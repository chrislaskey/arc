//! Logging in with another service's account, such as Apple's, Google's
//! or GitHub's, see `docs/design/accounts-sign-in-providers.md`. The web
//! server talks to the provider and hands over what it proved, a
//! `ProviderIdentity`; here it becomes an account, and the sign-in ends
//! in `finish_proven_in` as a code's or a password's does.
//!
//! An identity is found by its provider and the provider's id for the
//! person, never by the email. An unknown one with a verified email is
//! connected to the confirmed account that has it, which is mailed so;
//! else it signs up, its account confirmed at once. Signed in, a person
//! lists, connects and disconnects their identities on the account page.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    AccountError, DeviceCode, Finish, FromFinish, SIGN_UP_COMMUNITY_NAME, Session,
    finish_proven_in, live_account_in, live_user_in, preferences, sign_up_trial_in, suspensions,
};
use crate::app::communities;
use crate::app::users;
use crate::data::accounts_credentials;
use crate::data::accounts_users::{self, AccountUser};
use crate::data::accounts_users_identities::{self, AcceptedIdentity, Identity};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role};
use crate::notifications::{self, Cause};
use crate::services::mailer::{Mail, Mailer, mails};

/// What a provider proved about a person, as the web server read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderIdentity {
    /// One of `accounts_users_identities::PROVIDERS`.
    pub provider: String,
    /// The provider's stable id for the person.
    pub subject: String,
    pub email: String,
    /// Whether the provider verified the email; an unverified one never
    /// finds or makes an account.
    pub email_verified: bool,
    /// The person's name, when the provider gave one.
    pub name: Option<String>,
    /// Apple's, to revoke the sign-in later; none for the others.
    pub refresh_token: Option<String>,
}

/// Whether a person with no account may make one with the sign-in.
#[derive(Clone, Copy, Debug)]
pub enum SignUp<'a> {
    Enabled,
    Disabled,
    /// A trial user's browser: an identity that finds no account makes
    /// the trial the person's own.
    FromTrial(&'a User),
}

/// The provider's name as people read it.
pub fn provider_name(provider: &str) -> &str {
    match provider {
        accounts_users_identities::PROVIDER_APPLE => "Apple",
        accounts_users_identities::PROVIDER_GOOGLE => "Google",
        accounts_users_identities::PROVIDER_GITHUB => "GitHub",
        other => other,
    }
}

/// Signs the browser in with the identity, on the server: a session
/// token for its cookie. The mail is in the account's language, else
/// `requested`, the request's.
pub async fn sign_in(
    deployment: &Deployment,
    mailer: &Mailer,
    identity: &ProviderIdentity,
    sign_up: SignUp<'_>,
    requested: &str,
) -> Result<Session, AccountError> {
    sign_in_finished(
        deployment,
        mailer,
        identity,
        sign_up,
        requested,
        Finish::Session,
    )
    .await
}

/// `sign_in` for a device that started the sign-in in the browser: the
/// code it exchanges, with its verifier, for its session.
pub async fn sign_in_for_device(
    deployment: &Deployment,
    mailer: &Mailer,
    identity: &ProviderIdentity,
    sign_up_enabled: bool,
    challenge: &str,
    requested: &str,
) -> Result<DeviceCode, AccountError> {
    let sign_up = if sign_up_enabled {
        SignUp::Enabled
    } else {
        SignUp::Disabled
    };
    sign_in_finished(
        deployment,
        mailer,
        identity,
        sign_up,
        requested,
        Finish::Device { challenge },
    )
    .await
}

/// The signed-in user's identities, oldest first.
pub async fn list(deployment: &Deployment, user: &User) -> Result<Vec<Identity>, AccountError> {
    if deployment.role != Role::Server {
        return Err(AccountError::ServerOnly);
    }
    #[cfg(feature = "remote-backend")]
    if let Some(backend) = &deployment.remote_backend {
        return from_backend::list(backend, user).await;
    }
    let mut tx = deployment.begin().await?;
    let identities = accounts_users_identities::list_of_user(&mut tx, user.id).await?;
    tx.commit().await?;
    Ok(identities)
}

/// Connects the identity to the signed-in user's account, from the
/// account page: refused when it is another account's, kept as it is
/// when it is theirs already. The account is mailed that it was
/// connected.
pub async fn connect(
    deployment: &Deployment,
    mailer: &Mailer,
    user: &User,
    identity: &ProviderIdentity,
    requested: &str,
) -> Result<Identity, AccountError> {
    if deployment.role != Role::Server {
        return Err(AccountError::ServerOnly);
    }
    let email = accounts_users::checked_email(&identity.email)?;
    #[cfg(feature = "remote-backend")]
    if let Some(backend) = &deployment.remote_backend {
        return from_backend::connect(backend, mailer, user, identity, &email, requested).await;
    }
    let mut tx = deployment.begin().await?;
    let account = live_account_in(&mut tx, user.id).await?;
    if account.trial_expires_at.is_some() || account.confirmed_at.is_none() {
        return Err(AccountError::IdentityNeedsAccount);
    }
    if let Some(known) =
        accounts_users_identities::get_by_subject(&mut tx, &identity.provider, &identity.subject)
            .await?
    {
        if known.user_id != user.id {
            return Err(AccountError::IdentityTaken);
        }
        return Ok(known);
    }
    let (connected, mail) = connect_in(&mut tx, &account, identity, &email, requested).await?;
    let mail = notifications::create_in(&mut tx, mail, Cause::actor(user.id)).await?;
    tx.commit().await?;
    send_after_commit(mailer, mail).await;
    Ok(connected)
}

/// Disconnects one of the signed-in user's identities, answering it so
/// the caller can revoke it at its provider. On a server that takes no
/// codes, `sign_in_code_enabled` false, an account keeps a way in: its
/// password or another identity.
pub async fn delete(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    sign_in_code_enabled: bool,
) -> Result<Identity, AccountError> {
    if deployment.role != Role::Server {
        return Err(AccountError::ServerOnly);
    }
    #[cfg(feature = "remote-backend")]
    if let Some(backend) = &deployment.remote_backend {
        return from_backend::delete(backend, user, id, sign_in_code_enabled).await;
    }
    let mut tx = deployment.begin().await?;
    let identity = accounts_users_identities::get(&mut tx, id)
        .await?
        .filter(|identity| identity.user_id == user.id)
        .ok_or(AccountError::IdentityNotFound)?;
    if !sign_in_code_enabled {
        let others = accounts_users_identities::list_of_user(&mut tx, user.id)
            .await?
            .len()
            - 1;
        if others == 0 && !accounts_credentials::is_set(&mut tx, user.id).await? {
            return Err(AccountError::IdentityLastWayIn);
        }
    }
    accounts_users_identities::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(identity)
}

/// `list` asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn list_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
) -> Result<Vec<Identity>, AccountError> {
    let (_user, token) = users::signed_in_with_token(deployment).await?;
    Ok(server.accounts_identities_list(&token).await?)
}

/// `delete` asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn delete_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    id: Uuid,
) -> Result<Identity, AccountError> {
    let (_user, token) = users::signed_in_with_token(deployment).await?;
    Ok(server.accounts_identities_delete(&token, id).await?)
}

/// Every identity of the user, forgotten as their account is deleted;
/// answered, so the caller can revoke them at their providers.
pub(crate) async fn delete_of_user_in(
    tx: &mut Transaction,
    user_id: Uuid,
) -> Result<Vec<Identity>, sqlx::Error> {
    let identities = accounts_users_identities::list_of_user(tx, user_id).await?;
    accounts_users_identities::delete_of_user(tx, user_id).await?;
    Ok(identities)
}

async fn sign_in_finished<Finished: FromFinish>(
    deployment: &Deployment,
    mailer: &Mailer,
    identity: &ProviderIdentity,
    sign_up: SignUp<'_>,
    requested: &str,
    finish: Finish<'_>,
) -> Result<Finished, AccountError> {
    if deployment.role != Role::Server {
        return Err(AccountError::ServerOnly);
    }
    let email = accounts_users::checked_email(&identity.email)?;
    #[cfg(feature = "remote-backend")]
    if let Some(backend) = &deployment.remote_backend {
        return from_backend::sign_in(
            backend, mailer, identity, &email, sign_up, requested, finish,
        )
        .await;
    }
    let mut tx = deployment.begin().await?;
    // A sign-up writes a synced row: its user
    crate::data::app_sync_versions::lock(&mut tx).await?;
    let (account, mail) = account_of_in(&mut tx, identity, &email, sign_up, requested).await?;
    let finished = finish_proven_in(&mut tx, &account, finish).await?;
    let mail = match mail {
        Some(mail) => notifications::create_in(&mut tx, mail, Cause::actor(account.id)).await?,
        None => None,
    };
    tx.commit().await?;
    send_after_commit(mailer, mail).await;
    Ok(finished)
}

/// The account the identity signs in to, and the mail to send when it
/// was connected to one that has its email.
async fn account_of_in(
    tx: &mut Transaction,
    identity: &ProviderIdentity,
    email: &str,
    sign_up: SignUp<'_>,
    requested: &str,
) -> Result<(AccountUser, Option<Mail>), AccountError> {
    if let Some(known) =
        accounts_users_identities::get_by_subject(tx, &identity.provider, &identity.subject).await?
    {
        accounts_users_identities::update_signed_in(
            tx,
            known.id,
            identity.refresh_token.as_deref(),
        )
        .await?;
        return Ok((live_account_in(tx, known.user_id).await?, None));
    }
    if !identity.email_verified {
        return Err(AccountError::ProviderEmailNotVerified {
            provider: provider_name(&identity.provider).to_string(),
        });
    }
    match accounts_users::get_by_email(tx, email).await? {
        Some(account) if account.confirmed_at.is_some() && account.trial_expires_at.is_none() => {
            let (_, mail) = connect_in(tx, &account, identity, email, requested).await?;
            Ok((account, Some(mail)))
        }
        // A trial's address is made up, and nobody proves it
        Some(account) if account.trial_expires_at.is_some() => Err(AccountError::AccountUser(
            accounts_users::AccountUserError::EmailTaken,
        )),
        _ => Ok((sign_up_in(tx, identity, email, sign_up).await?, None)),
    }
}

/// A new account for the identity, confirmed, since the provider proved
/// the email; or a trial's made the person's own. An unconfirmed
/// sign-up with the same email gives way.
async fn sign_up_in(
    tx: &mut Transaction,
    identity: &ProviderIdentity,
    email: &str,
    sign_up: SignUp<'_>,
) -> Result<AccountUser, AccountError> {
    // A blocked email is answered as when the server takes no sign-ups
    if suspensions::email_blocked_in(tx, email).await? {
        return Err(AccountError::SignUpsClosed);
    }
    let name = identity.name.as_deref().unwrap_or_default();
    let account = match sign_up {
        SignUp::Disabled => return Err(AccountError::SignUpsClosed),
        SignUp::FromTrial(trial) => {
            let account = live_account_in(tx, trial.id).await?;
            if account.trial_expires_at.is_none() {
                return Err(AccountError::NotATrial);
            }
            let name = users::name_given_in(tx, name, email, trial.id).await?;
            users::update_name_in(tx, trial.id, &name).await?;
            sign_up_trial_in(tx, account, email).await?
        }
        SignUp::Enabled => {
            if let Some(unconfirmed) = accounts_users::get_by_email(tx, email).await? {
                accounts_users::delete_unconfirmed(tx, unconfirmed.id).await?;
            }
            let account = accounts_users::create(tx, Uuid::now_v7(), email, true).await?;
            let name = users::name_given_in(tx, name, email, account.id).await?;
            let user = users::create_in(tx, account.id, &name).await?;
            communities::create_in(
                tx,
                Role::Server,
                &user,
                &communities::CommunityNew::private_invite(SIGN_UP_COMMUNITY_NAME),
            )
            .await?;
            account
        }
    };
    create_identity_in(tx, account.id, identity, email).await?;
    live_user_in(tx, account.id)
        .await?
        .ok_or(AccountError::SignInExpired)?;
    Ok(account)
}

/// The identity connected to the account, and the mail that tells it.
async fn connect_in(
    tx: &mut Transaction,
    account: &AccountUser,
    identity: &ProviderIdentity,
    email: &str,
    requested: &str,
) -> Result<(Identity, Mail), AccountError> {
    let connected = create_identity_in(tx, account.id, identity, email).await?;
    let locale = preferences::mail_locale_in(tx, Some(account.id), requested).await?;
    let mail = mails::identity_connected(locale, &account.email, provider_name(&identity.provider));
    Ok((connected, mail))
}

async fn create_identity_in(
    tx: &mut Transaction,
    user_id: Uuid,
    identity: &ProviderIdentity,
    email: &str,
) -> Result<Identity, AccountError> {
    let connected = Identity::new(
        user_id,
        &identity.provider,
        &identity.subject,
        email,
        identity.refresh_token.as_deref(),
    );
    accounts_users_identities::create(tx, AcceptedIdentity::new(connected.clone())?).await?;
    Ok(connected)
}

/// Sends a mail once the sign-in it tells of is committed; a failure is
/// logged, since the sign-in stands.
async fn send_after_commit(mailer: &Mailer, mail: Option<Mail>) {
    if let Some(mail) = mail
        && let Err(error) = mailer.send(mail).await
    {
        tracing::warn!("could not mail a connected sign-in: {error}");
    }
}

/// The identities' operations answered by the remote backend, see
/// `docs/design/backend-protocol.md`. Rust talks to the provider; the
/// backend finds or makes the account and keeps the identity.
#[cfg(feature = "remote-backend")]
mod from_backend {
    use serde::de::DeserializeOwned;
    use serde_json::json;

    use super::*;
    use crate::accounts::TERMS_VERSION;
    use crate::accounts::from_backend::{MailToSend, account_error, send_logged};
    use crate::services::backend::RemoteBackend;

    #[derive(Deserialize)]
    struct SignedIn<Finished> {
        finished: Finished,
        mail: Option<MailToSend>,
    }

    #[derive(Deserialize)]
    struct Connected {
        identity: Identity,
        mail: Option<MailToSend>,
    }

    pub(super) async fn sign_in<Finished: FromFinish + DeserializeOwned>(
        backend: &RemoteBackend,
        mailer: &Mailer,
        identity: &ProviderIdentity,
        email: &str,
        sign_up: SignUp<'_>,
        requested: &str,
        finish: Finish<'_>,
    ) -> Result<Finished, AccountError> {
        let (sign_up_enabled, trial_user_id) = match sign_up {
            SignUp::Enabled => (true, None),
            SignUp::Disabled => (false, None),
            SignUp::FromTrial(trial) => (true, Some(trial.id)),
        };
        let challenge = match finish {
            Finish::Session => None,
            Finish::Device { challenge } => Some(challenge),
        };
        let request = json!({
            "provider": identity.provider,
            "subject": identity.subject,
            "email": email,
            "email_verified": identity.email_verified,
            "name": identity.name,
            "refresh_token": identity.refresh_token,
            "sign_up_enabled": sign_up_enabled,
            "trial_user_id": trial_user_id,
            "challenge": challenge,
            "terms_version": TERMS_VERSION,
            "locale": requested,
        });
        let signed_in: SignedIn<Finished> = backend
            .call("accounts/identities/sign_in", &request)
            .await
            .map_err(|error| match account_error(error) {
                AccountError::ProviderEmailNotVerified { .. } => {
                    AccountError::ProviderEmailNotVerified {
                        provider: provider_name(&identity.provider).to_string(),
                    }
                }
                other => other,
            })?;
        if let Some(mail) = signed_in.mail {
            send_logged(backend, mailer, mail, Cause::default()).await?;
        }
        Ok(signed_in.finished)
    }

    pub(super) async fn list(
        backend: &RemoteBackend,
        user: &User,
    ) -> Result<Vec<Identity>, AccountError> {
        backend
            .call("accounts/identities/list", &json!({ "user_id": user.id }))
            .await
            .map_err(account_error)
    }

    pub(super) async fn connect(
        backend: &RemoteBackend,
        mailer: &Mailer,
        user: &User,
        identity: &ProviderIdentity,
        email: &str,
        requested: &str,
    ) -> Result<Identity, AccountError> {
        let request = json!({
            "user_id": user.id,
            "provider": identity.provider,
            "subject": identity.subject,
            "email": email,
            "refresh_token": identity.refresh_token,
            "locale": requested,
        });
        let connected: Connected = backend
            .call("accounts/identities/connect", &request)
            .await
            .map_err(account_error)?;
        if let Some(mail) = connected.mail {
            send_logged(backend, mailer, mail, Cause::actor(user.id)).await?;
        }
        Ok(connected.identity)
    }

    pub(super) async fn delete(
        backend: &RemoteBackend,
        user: &User,
        id: Uuid,
        sign_in_code_enabled: bool,
    ) -> Result<Identity, AccountError> {
        let request = json!({
            "user_id": user.id,
            "id": id,
            "sign_in_code_enabled": sign_in_code_enabled,
        });
        backend
            .call("accounts/identities/delete", &request)
            .await
            .map_err(account_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::tests::signed_up_for_a_device;
    use crate::accounts::{self, deletions, password, trial_users};
    use crate::data::accounts_users_identities::{
        PROVIDER_APPLE, PROVIDER_GITHUB, PROVIDER_GOOGLE,
    };
    use crate::database::with_each_database;
    use crate::helpers::locales::DEFAULT;

    fn google(subject: &str, email: &str) -> ProviderIdentity {
        ProviderIdentity {
            provider: PROVIDER_GOOGLE.to_string(),
            subject: subject.to_string(),
            email: email.to_string(),
            email_verified: true,
            name: Some("Alice Smith".to_string()),
            refresh_token: None,
        }
    }

    async fn identities_of(server: &Deployment, user: &User) -> Vec<Identity> {
        list(server, user).await.expect("listed")
    }

    #[tokio::test]
    async fn identities_sign_up_a_new_person_confirmed_and_sign_them_in_again_by_subject() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let alice = google("g-1", " Alice@Example.com ");
            let signed_up = sign_in(&server, &mailer, &alice, SignUp::Enabled, DEFAULT)
                .await
                .expect("signed up");
            assert_eq!(signed_up.email, "alice@example.com");
            assert_eq!(signed_up.user.name, "Alice Smith", "the provider's name");
            let account = accounts::users::get(&server, signed_up.user.id)
                .await
                .expect("their account");
            assert!(account.confirmed_at.is_some(), "the provider proved it");
            let communities = communities::list(&server, &signed_up.user, &Default::default())
                .await
                .expect("listed");
            assert_eq!(communities.total, 1, "their first community");
            assert!(mailer.sent().is_empty(), "nothing to tell a new account");

            let changed_email = ProviderIdentity {
                email: "alice@elsewhere.com".to_string(),
                name: None,
                ..alice.clone()
            };
            let signed_in = sign_in(&server, &mailer, &changed_email, SignUp::Disabled, DEFAULT)
                .await
                .expect("signed in by its subject");
            assert_eq!(signed_in.user.id, signed_up.user.id);
            assert_eq!(signed_in.email, "alice@example.com", "the email stays");
            let identities = identities_of(&server, &signed_in.user).await;
            assert_eq!(identities.len(), 1);
            assert_eq!(identities[0].provider, PROVIDER_GOOGLE);
            assert_eq!(identities[0].email, "alice@example.com");

            let bob = ProviderIdentity {
                name: Some("Alice Smith".to_string()),
                ..google("g-2", "bob@example.com")
            };
            let numbered = sign_in(&server, &mailer, &bob, SignUp::Enabled, DEFAULT)
                .await
                .expect("signed up");
            assert_eq!(numbered.user.name, "Alice Smith1", "numbered when taken");
            let nameless = ProviderIdentity {
                provider: PROVIDER_GITHUB.to_string(),
                name: None,
                ..google("gh-3", "carol@example.com")
            };
            let carol = sign_in(&server, &mailer, &nameless, SignUp::Enabled, DEFAULT)
                .await
                .expect("signed up");
            assert_eq!(carol.user.name, "carol", "from the email without one");
        })
        .await;
    }

    #[tokio::test]
    async fn identities_refuse_an_unverified_email_and_a_sign_up_where_closed() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let unverified = ProviderIdentity {
                email_verified: false,
                ..google("g-1", "alice@example.com")
            };
            assert!(matches!(
                sign_in(&server, &mailer, &unverified, SignUp::Enabled, DEFAULT).await,
                Err(AccountError::ProviderEmailNotVerified { provider }) if provider == "Google"
            ));
            assert!(matches!(
                sign_in(
                    &server,
                    &mailer,
                    &google("g-1", "alice@example.com"),
                    SignUp::Disabled,
                    DEFAULT
                )
                .await,
                Err(AccountError::SignUpsClosed)
            ));
            let invalid = ProviderIdentity {
                provider: "myspace".to_string(),
                ..google("g-1", "alice@example.com")
            };
            assert!(matches!(
                sign_in(&server, &mailer, &invalid, SignUp::Enabled, DEFAULT).await,
                Err(AccountError::IdentityInvalid(_))
            ));
        })
        .await;
    }

    #[tokio::test]
    async fn identities_connect_to_the_confirmed_account_with_the_email_and_mail_it() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            let signed_in = sign_in(
                &server,
                &mailer,
                &google("g-1", "Alice@example.com"),
                SignUp::Disabled,
                DEFAULT,
            )
            .await
            .expect("signed in to her account");
            assert_eq!(signed_in.user.id, alice.user.id);
            assert_eq!(signed_in.user.name, "alice", "her name stays");
            let mail = mailer
                .last_sent_to("alice@example.com")
                .expect("told of it");
            assert_eq!(mail.kind, mails::IDENTITY_CONNECTED);
            assert!(mail.subject.contains("Google"));
            assert_eq!(identities_of(&server, &alice.user).await.len(), 1);
        })
        .await;
    }

    #[tokio::test]
    async fn identities_an_unconfirmed_sign_up_gives_way() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            accounts::sign_in(&server, &mailer, "alice@example.com", true, DEFAULT)
                .await
                .expect("a code mailed, the account unconfirmed");
            let signed_up = sign_in(
                &server,
                &mailer,
                &google("g-1", "alice@example.com"),
                SignUp::Enabled,
                DEFAULT,
            )
            .await
            .expect("signed up");
            let account = accounts::users::get(&server, signed_up.user.id)
                .await
                .expect("their account");
            assert!(account.confirmed_at.is_some());
        })
        .await;
    }

    #[tokio::test]
    async fn identities_sign_in_a_device_with_its_code() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let (verifier, challenge) = accounts::verifier_and_challenge();
            let apple = ProviderIdentity {
                provider: PROVIDER_APPLE.to_string(),
                refresh_token: Some("r-1".to_string()),
                ..google("a-1", "abc123@privaterelay.appleid.com")
            };
            let device_code =
                sign_in_for_device(&server, &mailer, &apple, true, &challenge, DEFAULT)
                    .await
                    .expect("a device code");
            let session = accounts::sign_in_with_device_code(&server, &device_code.code, &verifier)
                .await
                .expect("exchanged");
            assert_eq!(session.email, "abc123@privaterelay.appleid.com");
            let mut tx = server.begin().await.expect("a transaction");
            let kept = accounts_users_identities::get_by_subject(&mut tx, PROVIDER_APPLE, "a-1")
                .await
                .expect("looked")
                .expect("kept");
            tx.commit().await.expect("committed");
            assert_eq!(kept.refresh_token.as_deref(), Some("r-1"));
        })
        .await;
    }

    #[tokio::test]
    async fn identities_from_a_trial_make_it_an_account_or_leave_it_for_one_they_have() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            let trial = trial_users::create(&server, 10).await.expect("a trial");
            let signed_in = sign_in(
                &server,
                &mailer,
                &google("g-1", "alice@example.com"),
                SignUp::FromTrial(&trial.user),
                DEFAULT,
            )
            .await
            .expect("signed in to her account");
            assert_eq!(signed_in.user.id, alice.user.id);
            let trial_account = accounts::users::get(&server, trial.user.id)
                .await
                .expect("kept");
            assert!(trial_account.trial_expires_at.is_some(), "still a trial");

            let signed_up = sign_in(
                &server,
                &mailer,
                &google("g-2", "bob@example.com"),
                SignUp::FromTrial(&trial.user),
                DEFAULT,
            )
            .await
            .expect("the trial signed up");
            assert_eq!(signed_up.user.id, trial.user.id, "the same user");
            assert_eq!(signed_up.user.name, "Alice Smith");
            let account = accounts::users::get(&server, trial.user.id)
                .await
                .expect("theirs");
            assert!(account.trial_expires_at.is_none());
            assert_eq!(account.email, "bob@example.com");
        })
        .await;
    }

    #[tokio::test]
    async fn identities_connect_and_delete_from_the_account_page() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            let bob = signed_up_for_a_device(&server, "bob@example.com").await;
            let github = ProviderIdentity {
                provider: PROVIDER_GITHUB.to_string(),
                email_verified: false,
                ..google("gh-1", "alice@work.example.com")
            };
            let connected = connect(&server, &mailer, &alice.user, &github, DEFAULT)
                .await
                .expect("connected, verified or not");
            assert_eq!(connected.email, "alice@work.example.com");
            assert_eq!(
                mailer.last_sent_to("alice@example.com").expect("told").kind,
                mails::IDENTITY_CONNECTED
            );
            assert_eq!(
                connect(&server, &mailer, &alice.user, &github, DEFAULT)
                    .await
                    .expect("already hers")
                    .id,
                connected.id
            );
            assert!(matches!(
                connect(&server, &mailer, &bob.user, &github, DEFAULT).await,
                Err(AccountError::IdentityTaken)
            ));

            assert!(matches!(
                delete(&server, &bob.user, connected.id, true).await,
                Err(AccountError::IdentityNotFound)
            ));
            assert!(matches!(
                delete(&server, &alice.user, connected.id, false).await,
                Err(AccountError::IdentityLastWayIn)
            ));
            password::update(
                &server,
                &mailer,
                &alice.user,
                &password::PasswordUpdate {
                    password: accounts::tests::PASSWORD.to_string(),
                },
                DEFAULT,
            )
            .await
            .expect("a password");
            let deleted = delete(&server, &alice.user, connected.id, false)
                .await
                .expect("the password stays a way in");
            assert_eq!(deleted.id, connected.id);
            assert!(identities_of(&server, &alice.user).await.is_empty());
        })
        .await;
    }

    #[tokio::test]
    async fn identities_go_with_the_account_and_may_sign_up_again() {
        with_each_database(|database| async move {
            let server = Deployment::new(database, Role::Server);
            let mailer = Mailer::memory();
            let alice = google("g-1", "alice@example.com");
            let first = sign_in(&server, &mailer, &alice, SignUp::Enabled, DEFAULT)
                .await
                .expect("signed up");
            deletions::create_from_command_line(&server, "alice@example.com")
                .await
                .expect("deleted");
            let again = sign_in(&server, &mailer, &alice, SignUp::Enabled, DEFAULT)
                .await
                .expect("a new account");
            assert_ne!(again.user.id, first.user.id);
        })
        .await;
    }
}
