//! Deleting an account, by the person whose it is, see
//! `docs/design/accounts-delete.md`. A full user asks for a code,
//! `code::create`, which is mailed as a sign-in's is, and gives it back
//! to `create`, which deletes everything of theirs in one transaction:
//! their rows of each synced table, by the table's own rule
//! (`SyncedTable::delete_of_user`), their memberships, and a community
//! nobody else is in, each soft-deleted as an event in their name, so
//! every device that pulled a row sees it go; their user, named "Deleted
//! user"; their user roles; and their account, so sign-in finds it no
//! longer and a token of theirs is answered `410`. A table's rows that
//! belong to a community rather than their maker go with the community,
//! or stay. Then, outside the transaction, a Stripe plan
//! is ended at once and the customer deleted, their pictures are
//! deleted, and they are mailed; a failure there is logged and left to
//! the daily jobs. The purge removes the rows 90 days later, and the
//! sweep the bytes of the files deleted.
//!
//! A trial user needs no code, having no real email, and goes outright,
//! as their trial would. A local user has no account on the server.
//!
//! A community keeps an admin: `create` refuses while the person is the
//! last admin of a community others are still in, and `preview` names
//! those communities, and the ones nobody else is in, which go with the
//! account, for the page to show first.
//!
//! The server's command line deletes an account by its email with
//! `create_from_command_line`: no code, nothing mailed, and nobody to ask,
//! so the oldest other member of each such community becomes its admin;
//! the rest the same.

pub mod code;

#[cfg(feature = "stripe")]
use crate::data::accounts_subscriptions;
use crate::data::app_communities::Community;
use crate::data::app_users_communities;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::accounts::identities;
use crate::accounts::preferences;
use crate::accounts::suspensions;
use crate::accounts::trial_users;
use crate::accounts::user_content::{self, UserContentError};
use crate::accounts::user_product_grants;
use crate::accounts::user_roles;
use crate::accounts::{AccountError, MAX_CODE_ATTEMPTS};
use crate::app::communities::{self, CommunityError};
use crate::app::feeds_viewed;
use crate::app::memberships::{self, MembershipError};
use crate::app::users::{self, UserError};
use crate::data::accounts_tokens;
use crate::data::accounts_users::{self, AccountUser, AccountUserError};
use crate::data::accounts_users_identities::Identity;
use crate::data::app_events::{EventSource, SOURCE_REASON_ACCOUNT_DELETE};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role, now};
use crate::limits::LimitReached;
use crate::notifications::{self, Cause, NotificationError};
use crate::services::mailer::mails;
use crate::services::mailer::{MailError, Mailer};
use crate::sync::synced_table::TableError;

#[derive(Debug, Error)]
pub enum DeletionError {
    #[error("only the server deletes accounts")]
    ServerOnly,
    #[error("That code is wrong or has expired; send a new one")]
    CodeDoesNotMatch,
    #[error("A trial is deleted without a code")]
    TrialHasNoCode,
    #[error("no account has the email {email}")]
    NoAccount { email: String },
    #[error("Make someone else an admin of each community you are the last admin of first")]
    LastAdmin,
    #[error("the delete was refused: {0}")]
    Refused(String),
    #[error(
        "This account is suspended: delete it with `accounts users delete_and_block`, or lift the suspension first"
    )]
    Suspended,
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    AccountUser(#[from] AccountUserError),
    /// A synced table's own module failed.
    #[error(transparent)]
    Table(#[from] TableError),
    #[error(transparent)]
    Membership(#[from] MembershipError),
    #[error(transparent)]
    Community(#[from] CommunityError),
    #[error("Could not send the email; try again")]
    Mail(#[from] MailError),
    #[error(transparent)]
    LimitReached(#[from] LimitReached),
    /// The remote backend failed, or answered what this error has no
    /// variant for.
    #[cfg(feature = "remote-backend")]
    #[error(transparent)]
    Backend(#[from] crate::services::backend::BackendError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

impl From<NotificationError> for DeletionError {
    fn from(error: NotificationError) -> DeletionError {
        match error {
            NotificationError::LimitReached(error) => error.into(),
            #[cfg(feature = "remote-backend")]
            NotificationError::Backend(error) => error.into(),
            NotificationError::Database(error) => error.into(),
        }
    }
}

impl From<AccountError> for DeletionError {
    fn from(error: AccountError) -> DeletionError {
        match error {
            AccountError::User(error) => error.into(),
            AccountError::AccountUser(error) => error.into(),
            AccountError::Database(error) => error.into(),
            error => DeletionError::Refused(error.to_string()),
        }
    }
}

/// What deleting the user's account would do to their communities, for
/// the page to show before it: those they are the last admin of with
/// others still in, which need another admin first, and those nobody
/// else is in, which are deleted with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletionPreview {
    pub needing_an_admin: Vec<Community>,
    pub deleted_with_account: Vec<Community>,
}

/// The preview of deleting the signed-in user's account.
pub async fn preview(
    deployment: &Deployment,
    user: &User,
) -> Result<DeletionPreview, DeletionError> {
    if deployment.role != Role::Server {
        return Err(DeletionError::ServerOnly);
    }
    #[cfg(feature = "remote-backend")]
    if let Some(backend) = &deployment.remote_backend {
        let request = serde_json::json!({ "user_id": user.id });
        return Ok(backend.call("accounts/deletions/preview", &request).await?);
    }
    let mut tx = deployment.begin().await?;
    let preview = preview_in(&mut tx, user).await?;
    tx.commit().await?;
    Ok(preview)
}

async fn preview_in(tx: &mut Transaction, user: &User) -> Result<DeletionPreview, DeletionError> {
    let mut preview = DeletionPreview {
        needing_an_admin: Vec::new(),
        deleted_with_account: Vec::new(),
    };
    for membership in
        app_users_communities::list(&mut *tx, app_users_communities::Filter::User(user.id)).await?
    {
        let members = app_users_communities::list(
            &mut *tx,
            app_users_communities::Filter::Community(membership.community_id),
        )
        .await?;
        let Some(community) = communities::get_in(tx, membership.community_id).await? else {
            continue;
        };
        if members.iter().all(|member| member.user_id == user.id) {
            preview.deleted_with_account.push(community);
        } else if memberships::is_last_admin(tx, &membership).await? {
            preview.needing_an_admin.push(community);
        }
    }
    Ok(preview)
}

/// Deletes the signed-in user's account, with the code `code::create`
/// mailed them, or none for a trial. A wrong code counts, as a
/// sign-in's does, and is committed so it stays counted.
pub async fn create(
    deployment: &Deployment,
    mailer: &Mailer,
    user: &User,
    code: Option<&str>,
    requested: &str,
) -> Result<(), DeletionError> {
    if deployment.role != Role::Server {
        return Err(DeletionError::ServerOnly);
    }
    #[cfg(feature = "remote-backend")]
    if let Some(backend) = &deployment.remote_backend {
        return from_backend::create(deployment, backend, mailer, user, code, requested).await;
    }
    let mut tx = deployment.begin().await?;
    crate::data::app_sync_versions::lock(&mut tx).await?;
    let account = live_account_in(&mut tx, user.id).await?;
    // Their language, read before their preferences go with the account
    let locale = preferences::mail_locale_in(&mut tx, Some(user.id), requested).await?;
    if account.trial_expires_at.is_some() {
        trial_users::delete_in(&mut tx, user.id).await?;
        tx.commit().await?;
        return Ok(());
    }
    // Refused before the code is used, so the person can come back
    if !preview_in(&mut tx, user).await?.needing_an_admin.is_empty() {
        return Err(DeletionError::LastAdmin);
    }
    if let Err(error) = match_code_in(&mut tx, user.id, code.unwrap_or_default()).await {
        tx.commit().await?;
        return Err(error);
    }
    let source = EventSource::user(SOURCE_REASON_ACCOUNT_DELETE);
    delete_and_commit(deployment, tx, user, &source).await?;
    let mail = mails::account_deleted(locale, &account.email);
    if let Err(error) = send_deleted(deployment, mailer, mail, user).await {
        tracing::warn!("could not mail {} that it was deleted: {error}", user.id);
    }
    Ok(())
}

/// Logs and sends the mail that the account was deleted, once it is.
async fn send_deleted(
    deployment: &Deployment,
    mailer: &Mailer,
    mail: crate::services::mailer::Mail,
    user: &User,
) -> Result<(), DeletionError> {
    if let Some(mail) = notifications::create(deployment, mail, Cause::actor(user.id)).await? {
        mailer.send(mail).await?;
    }
    Ok(())
}

/// Deletes the account with the email, on the server, as `create` does
/// once the code matched, from the server's command line: no code asked
/// and nothing mailed. A trial goes outright, as in `create`.
pub async fn create_from_command_line(
    deployment: &Deployment,
    email: &str,
) -> Result<(), DeletionError> {
    if deployment.role != Role::Server {
        return Err(DeletionError::ServerOnly);
    }
    let no_account = || DeletionError::NoAccount {
        email: email.to_string(),
    };
    let mut tx = deployment.begin().await?;
    crate::data::app_sync_versions::lock(&mut tx).await?;
    let account = accounts_users::get_by_email(&mut tx, email)
        .await?
        .ok_or_else(no_account)?;
    if account.trial_expires_at.is_some() {
        trial_users::delete_in(&mut tx, account.id).await?;
        tx.commit().await?;
        return Ok(());
    }
    let user = users::get_in(&mut tx, account.id)
        .await?
        .filter(|user| user.deleted_at.is_none())
        .ok_or_else(no_account)?;
    // A suspended account goes only with its email blocked, on purpose
    if suspensions::get_live_in(&mut tx, user.id).await?.is_some() {
        return Err(DeletionError::Suspended);
    }
    let source = EventSource::staff(None, SOURCE_REASON_ACCOUNT_DELETE);
    memberships::promote_successors_in(&mut tx, Role::Server, &user, &source).await?;
    delete_and_commit(deployment, tx, &user, &source).await
}

/// Deletes the suspended user's account as staff, by the actor's id, or
/// none from the command line, in the caller's transaction, which it
/// commits: `suspensions::delete_account_and_block_email`. Their content
/// went with the suspension, and they are in no community.
pub(crate) async fn delete_suspended_and_commit(
    deployment: &Deployment,
    tx: Transaction,
    user: &User,
    actor_id: Option<Uuid>,
) -> Result<(), DeletionError> {
    let source = EventSource::staff(actor_id, SOURCE_REASON_ACCOUNT_DELETE);
    delete_and_commit(deployment, tx, user, &source).await
}

/// The delete of a full user once it is meant: the rows in the
/// transaction, committed, then Apple's sign-ins revoked, Stripe and the pictures.
async fn delete_and_commit(
    deployment: &Deployment,
    mut tx: Transaction,
    user: &User,
    source: &EventSource,
) -> Result<(), DeletionError> {
    #[cfg(feature = "stripe")]
    let stripe_left = stripe_left_in(&mut tx, user.id).await?;
    let identities = delete_in(&mut tx, user, source).await?;
    tx.commit().await?;

    #[cfg(feature = "sign-in-providers")]
    for identity in &identities {
        deployment.sign_in_providers.revoke(identity).await;
    }
    #[cfg(not(feature = "sign-in-providers"))]
    let _ = identities;

    #[cfg(feature = "stripe")]
    stripe_end(deployment, stripe_left).await;
    #[cfg(feature = "object-storage")]
    bucket_empty(deployment, user.id).await;
    #[cfg(not(any(feature = "stripe", feature = "object-storage")))]
    let _ = deployment;
    Ok(())
}

/// Steps 1 to 5 of the design's "What the delete does": everything of
/// the user's soft-deleted, `user_content::delete_in`, then the user,
/// the user roles, the identities and the account. Answers the
/// identities, to revoke at their providers once committed.
async fn delete_in(
    tx: &mut Transaction,
    user: &User,
    source: &EventSource,
) -> Result<Vec<Identity>, DeletionError> {
    user_content::delete_in(tx, user, now(), source).await?;
    users::delete_in(tx, user.id).await?;
    preferences::delete_of_user_in(tx, user.id).await?;
    feeds_viewed::delete_of_user_in(tx, user.id).await?;
    user_roles::delete_of_user_in(tx, user.id).await?;
    user_product_grants::delete_of_user_in(tx, user.id).await?;
    let identities = identities::delete_of_user_in(tx, user.id).await?;
    accounts_users::delete(tx, user.id).await?;
    Ok(identities)
}

impl From<UserContentError> for DeletionError {
    fn from(error: UserContentError) -> DeletionError {
        match error {
            UserContentError::Community(error) => error.into(),
            UserContentError::Membership(error) => error.into(),
            UserContentError::Table(error) => error.into(),
            UserContentError::Database(error) => error.into(),
        }
    }
}

/// Checks the code against the user's delete code, which then goes; a
/// wrong one counts, and the one that reaches `MAX_CODE_ATTEMPTS`
/// deletes the code.
async fn match_code_in(
    tx: &mut Transaction,
    user_id: Uuid,
    code: &str,
) -> Result<(), DeletionError> {
    let row = accounts_tokens::get_valid(
        tx,
        &accounts_tokens::delete_code_hash(user_id),
        accounts_tokens::Context::DeleteCode,
        now(),
    )
    .await?
    .ok_or(DeletionError::CodeDoesNotMatch)?;
    if row.code_hash.as_deref() != Some(accounts_tokens::hash(code.trim()).as_str()) {
        if accounts_tokens::count_attempt(tx, row.id).await? >= MAX_CODE_ATTEMPTS {
            accounts_tokens::delete_by_id(tx, row.id).await?;
        }
        return Err(DeletionError::CodeDoesNotMatch);
    }
    accounts_tokens::delete_by_id(tx, row.id).await?;
    Ok(())
}

async fn live_account_in(tx: &mut Transaction, id: Uuid) -> Result<AccountUser, DeletionError> {
    accounts_users::get(tx, id)
        .await?
        .ok_or_else(|| AccountUserError::NotFound { id }.into())
}

/// The delete answered by the remote backend, see
/// `docs/design/backend-protocol.md`: it deletes the rows and answers the
/// mail, which Rust sends, as the Rust server does after its
/// transaction; a failure to send is logged. Rust deletes the pictures.
/// A remote backend keeps no Stripe plans yet, so none is ended.
#[cfg(feature = "remote-backend")]
pub(super) mod from_backend {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;
    use crate::services::backend::{BackendError, RemoteBackend};
    use crate::services::mailer::Mail;

    /// The mail a step answers for Rust to send.
    #[derive(Deserialize)]
    struct MailToSend {
        kind: String,
        to: String,
        locale: String,
        code: Option<String>,
    }

    #[derive(Deserialize)]
    struct Answered {
        mail: Option<MailToSend>,
    }

    pub(in crate::accounts::deletions) async fn code_create(
        backend: &RemoteBackend,
        mailer: &Mailer,
        user: &User,
        requested: &str,
    ) -> Result<(), DeletionError> {
        let request = json!({ "user_id": user.id, "locale": requested });
        let answered: Answered = backend
            .call("accounts/deletions/code/create", &request)
            .await
            .map_err(|error| deletion_error(error, user))?;
        if let Some(mail) = answered.mail {
            let cause = Cause::actor(user.id);
            if let Some(mail) =
                notifications::create_on_backend(backend, mail_of(mail)?, cause).await?
            {
                mailer.send(mail).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn create(
        deployment: &Deployment,
        backend: &RemoteBackend,
        mailer: &Mailer,
        user: &User,
        code: Option<&str>,
        requested: &str,
    ) -> Result<(), DeletionError> {
        let request = json!({ "user_id": user.id, "code": code, "locale": requested });
        let answered: Answered = backend
            .call("accounts/deletions/create", &request)
            .await
            .map_err(|error| deletion_error(error, user))?;
        let Some(mail) = answered.mail else {
            return Ok(());
        };
        #[cfg(feature = "object-storage")]
        bucket_empty(deployment, user.id).await;
        #[cfg(not(feature = "object-storage"))]
        let _ = deployment;
        if let Err(error) = super::send_deleted(deployment, mailer, mail_of(mail)?, user).await {
            tracing::warn!("could not mail {} that it was deleted: {error}", user.id);
        }
        Ok(())
    }

    /// The mail in the language the backend chose, if core has it.
    fn mail_of(mail: MailToSend) -> Result<Mail, DeletionError> {
        let locale = preferences::supported_locale(&mail.locale);
        match (mail.kind.as_str(), mail.code) {
            (mails::DELETE_CODE, Some(code)) => Ok(mails::delete_code(locale, &mail.to, &code)),
            (mails::ACCOUNT_DELETED, _) => Ok(mails::account_deleted(locale, &mail.to)),
            (kind, _) => Err(BackendError::Malformed(format!("a mail of kind {kind}")).into()),
        }
    }

    /// The delete's error for each code the protocol gives it.
    fn deletion_error(error: BackendError, user: &User) -> DeletionError {
        match error.code() {
            Some("wrong_code") => DeletionError::CodeDoesNotMatch,
            Some("trial_has_no_code") => DeletionError::TrialHasNoCode,
            Some("last_admin") => DeletionError::LastAdmin,
            Some("not_found") => AccountUserError::NotFound { id: user.id }.into(),
            _ => error.into(),
        }
    }
}

/// What is left at Stripe once the rows are deleted: the live
/// subscriptions to end, and the customer to delete.
#[cfg(feature = "stripe")]
struct StripeLeft {
    subscription_ids: Vec<String>,
    customer_id: Option<String>,
}

#[cfg(feature = "stripe")]
async fn stripe_left_in(tx: &mut Transaction, user_id: Uuid) -> Result<StripeLeft, DeletionError> {
    use crate::data::accounts_purchases::Store;
    use crate::data::accounts_subscriptions::SubscriptionStatus;

    let subscription_ids = accounts_subscriptions::list(&mut *tx, user_id)
        .await?
        .into_iter()
        .map(|(subscription, _product_name)| subscription)
        .filter(|subscription| {
            subscription.store == Store::Stripe
                && subscription.ended_at.is_none()
                && !matches!(
                    subscription.status,
                    SubscriptionStatus::Canceled | SubscriptionStatus::IncompleteExpired
                )
        })
        .map(|subscription| subscription.store_id)
        .collect();
    let customer_id = accounts_users::billing::get_stripe_customer_id(&mut *tx, user_id).await?;
    Ok(StripeLeft {
        subscription_ids,
        customer_id,
    })
}

/// Step 7: the Stripe plan ended now with no refund, then the customer
/// deleted; a failure is logged, and `stripe_reconcile` ends a plan
/// left live.
#[cfg(feature = "stripe")]
async fn stripe_end(deployment: &Deployment, left: StripeLeft) {
    let Some(stripe) = &deployment.stripe else {
        return;
    };
    for id in &left.subscription_ids {
        if let Err(error) = stripe.subscription_cancel(id).await {
            tracing::warn!("could not end {id} of a deleted account: {error}");
        }
    }
    if let Some(customer_id) = &left.customer_id
        && let Err(error) = stripe.customer_delete(customer_id).await
    {
        tracing::warn!("could not delete the customer {customer_id}: {error}");
    }
}

/// Step 8: their pictures deleted now; a failure is logged, and the
/// sweep takes what no live row points at.
#[cfg(feature = "object-storage")]
async fn bucket_empty(deployment: &Deployment, user_id: Uuid) {
    if let Err(error) = crate::app::avatars::delete_of_user(deployment, user_id).await {
        tracing::warn!("could not delete the pictures of {user_id}: {error}");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use chrono::Duration;

    use super::*;
    use crate::accounts::tests::{code_sent_to, signed_up_for_a_device};
    use crate::accounts::{self, Session};
    use crate::app::users;
    use crate::app::users::tests::device_of;
    use crate::data::app_events::{self, Source};
    use crate::database::with_each_database;
    use crate::services::web_server::InProcess;
    use crate::sync;
    use crate::sync::purge;
    use crate::sync::test_notes;

    fn server(database: crate::database::Database) -> Deployment {
        Deployment::new(database, Role::Server)
    }

    /// The code mailed to the address for deleting its account.
    pub(crate) async fn code_mailed(
        server: &Deployment,
        mailer: &Mailer,
        session: &Session,
    ) -> String {
        code::create(
            server,
            mailer,
            &session.user,
            crate::helpers::locales::DEFAULT,
        )
        .await
        .expect("a code mailed");
        code_sent_to(mailer, &session.email)
    }

    /// A code that is not the one given.
    fn other_than(code: &str) -> &'static str {
        if code == "000000" { "111111" } else { "000000" }
    }

    async fn bodies(deployment: &Deployment, user: &User) -> Vec<String> {
        let mut bodies: Vec<String> = test_notes::list(deployment, user)
            .await
            .expect("the notes")
            .into_iter()
            .map(|listed| listed.body)
            .collect();
        bodies.sort();
        bodies
    }

    /// The sources of the user's events made for an account delete.
    async fn account_delete_sources(server: &Deployment, user_id: Uuid) -> Vec<Source> {
        let mut tx = server.begin().await.expect("a transaction");
        let mut sources = Vec::new();
        for table in [
            test_notes::TABLE,
            "app_communities",
            "app_users_communities",
        ] {
            sources.extend(
                app_events::list_of_table(&mut tx, table)
                    .await
                    .expect("listed")
                    .into_iter()
                    .filter(|stored| {
                        stored.user_id == user_id
                            && stored.event.source.reason.as_deref()
                                == Some(SOURCE_REASON_ACCOUNT_DELETE)
                    })
                    .map(|stored| stored.event.source.source),
            );
        }
        tx.commit().await.expect("committed");
        sources
    }

    #[tokio::test]
    async fn deletions_create_deletes_everything_of_the_user_everywhere() {
        with_each_database(|database| async move {
            let server = server(database);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            let bob = signed_up_for_a_device(&server, "bob@example.com").await;
            let shared = communities::create(
                &server,
                &alice.user,
                &communities::CommunityNew::public_open("Shared"),
            )
            .await
            .expect("a community");
            let bobs = memberships::create(&server, &bob.user, shared.id)
                .await
                .expect("joined");
            // Alice is its admin, and the community keeps one
            memberships::update(&server, &alice.user, bobs.id, "admin")
                .await
                .expect("bob is an admin");
            test_notes::create(&server, &alice.user, "alice's", Some(shared.id))
                .await
                .expect("a note");
            test_notes::create(&server, &bob.user, "bob's", Some(shared.id))
                .await
                .expect("a note");
            preferences::update(
                &server,
                &alice.user,
                crate::data::accounts_preferences::LOCALE,
                serde_json::json!("en"),
            )
            .await
            .expect("a preference");
            let personal = memberships::list_mine(&server, &alice.user)
                .await
                .expect("the memberships")
                .into_iter()
                .map(|membership| membership.community_id)
                .find(|id| *id != shared.id)
                .expect("alice's own community");

            let bobs_device = device_of(&bob.user, &bob.token).await;
            sync::run(&bobs_device, &InProcess { server: &server })
                .await
                .expect("a sync");
            assert_eq!(bodies(&bobs_device, &bob.user).await, ["alice's", "bob's"]);

            let code = code_mailed(&server, &mailer, &alice).await;
            create(
                &server,
                &mailer,
                &alice.user,
                Some(&code),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect("deleted");

            assert_eq!(bodies(&server, &bob.user).await, ["bob's"]);
            communities::get(&server, &bob.user, shared.id)
                .await
                .expect("a shared community stays");
            let mut tx = server.begin().await.expect("a transaction");
            let personal = communities::get_in(&mut tx, personal)
                .await
                .expect("read")
                .expect("kept until the purge");
            let deleted_user = users::get_in(&mut tx, alice.user.id)
                .await
                .expect("read")
                .expect("kept until the purge");
            let preferences_left = crate::data::accounts_preferences::list(&mut tx, alice.user.id)
                .await
                .expect("read");
            tx.commit().await.expect("committed");
            assert!(preferences_left.is_empty(), "her preferences go at once");
            assert!(personal.deleted_at.is_some(), "her own community goes");
            assert!(deleted_user.deleted_at.is_some());
            assert_eq!(deleted_user.name, users::DELETED_NAME);
            assert_eq!(
                account_delete_sources(&server, alice.user.id).await,
                [Source::User; 3],
                "her note, her Personal community and her leave, as hers"
            );

            assert!(matches!(
                users::get_by_token(&server, &alice.token).await,
                Err(UserError::AccountDeleted)
            ));
            let mail = mailer
                .last_sent_to("alice@example.com")
                .expect("a mail after");
            assert!(mail.subject.contains("deleted"));

            sync::run(&bobs_device, &InProcess { server: &server })
                .await
                .expect("a sync");
            assert_eq!(bodies(&bobs_device, &bob.user).await, ["bob's"]);

            let alices_device = device_of(&alice.user, &alice.token).await;
            let error = sync::run(&alices_device, &InProcess { server: &server })
                .await
                .expect_err("refused");
            assert!(matches!(error, sync::SyncError::AccountDeleted));

            accounts::sign_in(
                &server,
                &mailer,
                "alice@example.com",
                false,
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect("answered");
            let mail = mailer.last_sent_to("alice@example.com").expect("a mail");
            assert!(mail.subject.contains("No "), "no account to sign in to");
            let again = signed_up_for_a_device(&server, "alice@example.com").await;
            assert_ne!(again.user.id, alice.user.id, "a new account");
        })
        .await;
    }

    #[tokio::test]
    async fn deletions_create_from_command_line_deletes_the_account_with_no_code_and_no_mail() {
        with_each_database(|database| async move {
            let server = server(database);
            let mailer = Mailer::memory();
            let password = crate::accounts::tests::PASSWORD;
            crate::accounts::users::create(&server, "dana@example.com", password)
                .await
                .expect("created");
            let dana = accounts::sign_in_with_password(&server, "dana@example.com", password)
                .await
                .expect("signed in");

            create_from_command_line(&server, "Dana@Example.com")
                .await
                .expect("deleted");

            assert!(mailer.last_sent_to("dana@example.com").is_none());
            assert!(matches!(
                users::get_by_token(&server, &dana.token).await,
                Err(UserError::AccountDeleted)
            ));
            let mut tx = server.begin().await.expect("a transaction");
            let deleted_user = users::get_in(&mut tx, dana.user.id)
                .await
                .expect("read")
                .expect("kept until the purge");
            tx.commit().await.expect("committed");
            assert!(deleted_user.deleted_at.is_some());
            assert_eq!(
                account_delete_sources(&server, dana.user.id).await,
                [Source::Staff],
                "her Personal community, by staff"
            );
            assert!(matches!(
                accounts::sign_in_with_password(&server, "dana@example.com", password).await,
                Err(AccountError::EmailOrPasswordDoesNotMatch)
            ));
            assert!(matches!(
                create_from_command_line(&server, "dana@example.com").await,
                Err(DeletionError::NoAccount { .. })
            ));
            crate::accounts::users::create(&server, "dana@example.com", password)
                .await
                .expect("the email is free again");
        })
        .await;
    }

    #[tokio::test]
    async fn deletions_create_waits_for_another_admin_and_preview_says_why() {
        with_each_database(|database| async move {
            let server = server(database);
            let mailer = Mailer::memory();
            let password = crate::accounts::tests::PASSWORD;
            let mut people = Vec::new();
            for email in ["dana@example.com", "erin@example.com"] {
                crate::accounts::users::create(&server, email, password)
                    .await
                    .expect("created");
                people.push(
                    accounts::sign_in_with_password(&server, email, password)
                        .await
                        .expect("signed in")
                        .user,
                );
            }
            let [dana, erin] = [&people[0], &people[1]];
            let gardening = communities::create(
                &server,
                dana,
                &communities::CommunityNew::public_open("Gardening"),
            )
            .await
            .expect("a community");
            let cooking = communities::create(
                &server,
                dana,
                &communities::CommunityNew::public_open("Cooking"),
            )
            .await
            .expect("a community");
            memberships::create(&server, erin, gardening.id)
                .await
                .expect("joined");

            let shown = preview(&server, dana).await.expect("the preview");
            let ids = |communities: &[Community]| -> Vec<Uuid> {
                communities.iter().map(|community| community.id).collect()
            };
            assert_eq!(ids(&shown.needing_an_admin), [gardening.id]);
            assert!(ids(&shown.deleted_with_account).contains(&cooking.id));
            code::create(&server, &mailer, dana, "en")
                .await
                .expect("a code");
            let code = code_sent_to(&mailer, "dana@example.com");
            let error = create(&server, &mailer, dana, Some(&code), "en")
                .await
                .expect_err("gardening needs another admin");
            assert!(matches!(error, DeletionError::LastAdmin));

            let mut tx = server.begin().await.expect("a transaction");
            let erins = app_users_communities::get(&mut tx, erin.id, gardening.id)
                .await
                .expect("read")
                .expect("a member");
            tx.commit().await.expect("committed");
            memberships::update(&server, dana, erins.id, app_users_communities::ROLE_ADMIN)
                .await
                .expect("erin is an admin");
            create(&server, &mailer, dana, Some(&code), "en")
                .await
                .expect("deleted with the same code");
        })
        .await;
    }

    #[tokio::test]
    async fn deletions_create_from_command_line_makes_the_oldest_member_an_admin_where_the_user_was_the_last()
     {
        with_each_database(|database| async move {
            let server = server(database);
            let password = crate::accounts::tests::PASSWORD;
            let mut people = Vec::new();
            for email in ["dana@example.com", "erin@example.com", "finn@example.com"] {
                crate::accounts::users::create(&server, email, password)
                    .await
                    .expect("created");
                people.push(
                    accounts::sign_in_with_password(&server, email, password)
                        .await
                        .expect("signed in")
                        .user,
                );
            }
            let [dana, erin, finn] = [&people[0], &people[1], &people[2]];
            let gardening = communities::create(
                &server,
                dana,
                &communities::CommunityNew::public_open("Gardening"),
            )
            .await
            .expect("a community");
            for member in [erin, finn] {
                memberships::create(&server, member, gardening.id)
                    .await
                    .expect("joined");
            }

            create_from_command_line(&server, "dana@example.com")
                .await
                .expect("deleted");

            let mut tx = server.begin().await.expect("a transaction");
            let role_of = |membership: Option<app_users_communities::Membership>| {
                membership.expect("a member").role
            };
            let erins = app_users_communities::get(&mut tx, erin.id, gardening.id)
                .await
                .expect("read");
            let finns = app_users_communities::get(&mut tx, finn.id, gardening.id)
                .await
                .expect("read");
            tx.commit().await.expect("committed");
            assert_eq!(
                role_of(erins),
                app_users_communities::ROLE_ADMIN,
                "the oldest"
            );
            assert_eq!(role_of(finns), app_users_communities::ROLE_MEMBER);
        })
        .await;
    }

    #[tokio::test]
    async fn deletions_create_refuses_a_wrong_or_used_code() {
        with_each_database(|database| async move {
            let server = server(database);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;

            let error = create(
                &server,
                &mailer,
                &alice.user,
                Some("123456"),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect_err("no code asked for");
            assert!(matches!(error, DeletionError::CodeDoesNotMatch));

            let first = code_mailed(&server, &mailer, &alice).await;
            let second = code_mailed(&server, &mailer, &alice).await;
            if first != second {
                let error = create(
                    &server,
                    &mailer,
                    &alice.user,
                    Some(&first),
                    crate::helpers::locales::DEFAULT,
                )
                .await
                .expect_err("replaced by the second");
                assert!(matches!(error, DeletionError::CodeDoesNotMatch));
            }
            let error = create(
                &server,
                &mailer,
                &alice.user,
                Some(other_than(&second)),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect_err("wrong");
            assert!(matches!(error, DeletionError::CodeDoesNotMatch));
            users::get_by_token(&server, &alice.token)
                .await
                .expect("still there");

            for _ in 1..MAX_CODE_ATTEMPTS {
                let _ = create(
                    &server,
                    &mailer,
                    &alice.user,
                    Some(other_than(&second)),
                    crate::helpers::locales::DEFAULT,
                )
                .await;
            }
            let error = create(
                &server,
                &mailer,
                &alice.user,
                Some(&second),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect_err("gone after too many wrong ones");
            assert!(matches!(error, DeletionError::CodeDoesNotMatch));
            users::get_by_token(&server, &alice.token)
                .await
                .expect("still there");
        })
        .await;
    }

    #[tokio::test]
    async fn deletions_create_of_a_trial_removes_it_outright_without_a_code() {
        with_each_database(|database| async move {
            let server = server(database);
            let mailer = Mailer::memory();
            let trial = trial_users::create(&server, 10).await.expect("a trial");
            let error = code::create(
                &server,
                &mailer,
                &trial.user,
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect_err("no code for a trial");
            assert!(matches!(error, DeletionError::TrialHasNoCode));

            create(
                &server,
                &mailer,
                &trial.user,
                None,
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect("deleted");
            assert!(matches!(
                users::get_by_token(&server, &trial.token).await,
                Err(UserError::UnknownToken)
            ));
            assert_eq!(trial_users::count(&server).await.expect("counted"), 0);
            assert!(mailer.sent().is_empty());
        })
        .await;
    }

    #[tokio::test]
    async fn deletions_create_then_the_purge_removes_the_user_and_account_after_90_days() {
        with_each_database(|database| async move {
            let server = server(database);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            test_notes::create(&server, &alice.user, "alice's", None)
                .await
                .expect("a note");
            let code = code_mailed(&server, &mailer, &alice).await;
            create(
                &server,
                &mailer,
                &alice.user,
                Some(&code),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect("deleted");

            purge::run(&server, now() + Duration::days(89))
                .await
                .expect("purged");
            let mut tx = server.begin().await.expect("a transaction");
            assert!(
                users::get_in(&mut tx, alice.user.id)
                    .await
                    .expect("read")
                    .is_some()
            );
            tx.commit().await.expect("committed");

            purge::run(&server, now() + Duration::days(91))
                .await
                .expect("purged");
            let mut tx = server.begin().await.expect("a transaction");
            assert!(
                users::get_in(&mut tx, alice.user.id)
                    .await
                    .expect("read")
                    .is_none()
            );
            assert!(
                accounts_users::lifecycle::get(&mut tx, alice.user.id)
                    .await
                    .expect("read")
                    .is_none(),
                "the account goes with the user"
            );
            tx.commit().await.expect("committed");
        })
        .await;
    }

    /// Alice on a monthly Stripe plan bought through a checkout, as
    /// `stripe_reconcile`'s test does: her Stripe customer's id.
    #[cfg(feature = "stripe")]
    async fn on_a_stripe_plan(
        server: &Deployment,
        stripe: &crate::services::stripe::Stripe,
        alice: &User,
    ) -> String {
        use crate::accounts::{checkouts, online, plans, products, stripe_reconcile};
        use crate::services::stripe::{
            Stripe, StripeCheckoutSession, StripeCheckoutSessionStatus, StripePaymentStatus,
            StripePrice, StripeProduct, StripeSubscription,
        };

        stripe.memory_product_put(StripeProduct {
            id: "prod_single".to_string(),
            name: "Single user subscription".to_string(),
            description: None,
            active: true,
        });
        stripe.memory_price_put(StripePrice {
            id: "price_monthly".to_string(),
            product_id: "prod_single".to_string(),
            lookup_key: Some("single_user_monthly".to_string()),
            amount: Some(900),
            currency: "usd".to_string(),
            interval: Some("month".to_string()),
            active: true,
        });
        products::sync(server, stripe).await.expect("the catalog");
        let monthly = products::list(server).await.expect("the catalog")[0].prices[0].id;
        let created = checkouts::create(
            server,
            stripe,
            alice,
            monthly,
            "http://server.test",
            online::ReturnTo::Web,
        )
        .await
        .expect("a checkout");
        let customer_id = match stripe {
            Stripe::Memory(memory) => memory.lock().expect("the memory").checkout_sessions_asked[0]
                .customer_id
                .clone(),
            Stripe::Api(_) => unreachable!("tests use memory"),
        };
        stripe.memory_subscription_put(StripeSubscription {
            id: "sub_1".to_string(),
            customer_id: customer_id.clone(),
            item_id: "si_1".to_string(),
            price_id: "price_monthly".to_string(),
            status: "active".to_string(),
            current_period_end: Some(now().timestamp() + 30 * 24 * 60 * 60),
            cancel_at_period_end: false,
            ended_at: None,
            schedule_id: None,
            scheduled_price_id: None,
            scheduled_at: None,
        });
        stripe.memory_checkout_session_put(StripeCheckoutSession {
            id: created.checkout.stripe_session_id.clone(),
            url: None,
            client_reference_id: Some(created.checkout.id.to_string()),
            status: StripeCheckoutSessionStatus::Complete,
            payment_status: StripePaymentStatus::Paid,
            payment_intent_id: None,
            subscription_id: Some("sub_1".to_string()),
            amount_total: Some(900),
            currency: Some("usd".to_string()),
        });
        stripe_reconcile::run(server, stripe)
            .await
            .expect("reconciled");
        assert!(plans::current(server, alice).await.expect("read").is_some());
        customer_id
    }

    #[cfg(feature = "stripe")]
    fn stripe_state(stripe: &crate::services::stripe::Stripe) -> (String, usize) {
        match stripe {
            crate::services::stripe::Stripe::Memory(memory) => {
                let memory = memory.lock().expect("the memory");
                (
                    memory.subscriptions["sub_1"].status.clone(),
                    memory.customers.len(),
                )
            }
            crate::services::stripe::Stripe::Api(_) => unreachable!("tests use memory"),
        }
    }

    #[cfg(feature = "stripe")]
    #[tokio::test]
    async fn deletions_create_ends_a_stripe_plan_and_deletes_the_customer() {
        with_each_database(|database| async move {
            let stripe = crate::services::stripe::Stripe::memory();
            let server = server(database).with_stripe(stripe.clone());
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            on_a_stripe_plan(&server, &stripe, &alice.user).await;
            assert_eq!(stripe_state(&stripe), ("active".to_string(), 1));

            let code = code_mailed(&server, &mailer, &alice).await;
            create(
                &server,
                &mailer,
                &alice.user,
                Some(&code),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect("deleted");
            assert_eq!(stripe_state(&stripe), ("canceled".to_string(), 0));
        })
        .await;
    }

    #[cfg(feature = "stripe")]
    #[tokio::test]
    async fn deletions_create_leaves_a_plan_stripe_missed_to_the_reconcile() {
        with_each_database(|database| async move {
            let stripe = crate::services::stripe::Stripe::memory();
            // No Stripe on the deployment: as if the call after the commit failed
            let server = server(database);
            let mailer = Mailer::memory();
            let alice = signed_up_for_a_device(&server, "alice@example.com").await;
            on_a_stripe_plan(&server, &stripe, &alice.user).await;

            let code = code_mailed(&server, &mailer, &alice).await;
            create(
                &server,
                &mailer,
                &alice.user,
                Some(&code),
                crate::helpers::locales::DEFAULT,
            )
            .await
            .expect("deleted");
            assert_eq!(stripe_state(&stripe).0, "active");

            crate::accounts::stripe_reconcile::run(&server, &stripe)
                .await
                .expect("reconciled");
            assert_eq!(stripe_state(&stripe).0, "canceled");
        })
        .await;
    }
}
