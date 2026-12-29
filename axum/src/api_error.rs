//! An error as the API answers it: a status and `{"error": "..."}`, from
//! the error of whichever core module the handler called; a form's
//! fields that were wrong also as `"errors": {"field": ["message"]}`;
//! a token of a deleted account as 410 with `"code": "account_deleted"`;
//! a refusal for want of an entitlement as 403 with `"code":
//! "needs_entitlement"` and `"entitlement"`, the feature or the limit.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use app_core::accounts::AccountError;
use app_core::accounts::app_store_notifications::AppStoreNotificationError;
use app_core::accounts::checkouts::CheckoutError;
use app_core::accounts::deletions::DeletionError;
use app_core::accounts::plans::PlanError;
use app_core::accounts::preferences::PreferenceError;
use app_core::accounts::products::ProductError;
use app_core::accounts::purchases::PurchaseError;
use app_core::accounts::push_tokens::PushTokenError;
use app_core::accounts::store_transactions::StoreTransactionError;
use app_core::accounts::stripe_events::StripeEventError;
use app_core::accounts::subscriptions::SubscriptionError;
use app_core::accounts::suspensions::SuspensionError;
use app_core::accounts::unsubscribes::UnsubscribeError;
use app_core::accounts::user_product_grants::UserProductGrantError;
use app_core::accounts::user_roles::UserRoleError;
use app_core::app::agents::AgentError;
use app_core::app::artifacts::ArtifactError;
use app_core::app::avatars::AvatarError;
use app_core::app::code_changes::CodeChangesError;
use app_core::app::comments::CommentError;
use app_core::app::communities::CommunityError;
use app_core::app::current_community::CurrentCommunityError;
use app_core::app::feeds::FeedError;
use app_core::app::feeds_viewed::FeedViewedError;
use app_core::app::files::FileError;
use app_core::app::files_communities::FileCommunityError;
use app_core::app::files_reactions::FileReactionError;
use app_core::app::invites::InviteError;
use app_core::app::join_requests::JoinRequestError;
use app_core::app::memberships::MembershipError;
use app_core::app::plans::PlanError as ProjectPlanError;
use app_core::app::posts::PostError;
use app_core::app::posts_communities::PostCommunityError;
use app_core::app::posts_reactions::PostReactionError;
use app_core::app::projects::ProjectError;
use app_core::app::pull_requests::PullRequestError;
use app_core::app::repositories::RepositoryError;
use app_core::app::reviews::ReviewError;
use app_core::app::users::UserError;
use app_core::data::accounts_credentials::CredentialError;
use app_core::data::accounts_users::AccountUserError;
use app_core::entitlements::{self, NeedsEntitlement};
use app_core::helpers::field_errors::FieldErrors;
use app_core::notifications::NotificationListError;
use app_core::services::app_store::AppStoreError;
use app_core::services::backend::BackendError;
use app_core::services::git_diffs::GitDiffError;
use app_core::services::stripe::StripeError;
use app_core::setup_guide::SetupGuideError;
use app_core::sync::SyncError;
use app_core::sync::bytes::BytesError;
use app_core::sync::events::RecordError;

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
    field_errors: Option<FieldErrors>,
    /// A word the apps act on, beside the message for the person.
    code: Option<&'static str>,
    /// The feature or the limit a `needs_entitlement` refusal wants.
    entitlement: Option<&'static str>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> ApiError {
        ApiError {
            status,
            message: message.into(),
            field_errors: None,
            code: None,
            entitlement: None,
        }
    }

    /// 410: the token's account was deleted.
    pub fn account_deleted() -> ApiError {
        ApiError {
            code: Some("account_deleted"),
            ..ApiError::new(StatusCode::GONE, "This account was deleted")
        }
    }

    /// The remote backend's error: its status and message when it
    /// answered one, else 502, see `app_core::services::backend`.
    pub fn from_backend(error: &BackendError) -> ApiError {
        match error {
            BackendError::Answered {
                status,
                message,
                fields,
                ..
            } => ApiError {
                status: StatusCode::from_u16(*status).unwrap_or(StatusCode::BAD_GATEWAY),
                message: message.clone(),
                field_errors: fields.clone(),
                code: None,
                entitlement: None,
            },
            BackendError::Unreachable(_) | BackendError::Malformed(_) => {
                tracing::warn!("backend: {error}");
                ApiError::new(StatusCode::BAD_GATEWAY, error.to_string())
            }
        }
    }

    /// 422, with the fields that were wrong.
    pub fn from_field_errors(field_errors: FieldErrors) -> ApiError {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            message: "Some fields need another look".to_string(),
            field_errors: Some(field_errors),
            code: None,
            entitlement: None,
        }
    }
}

impl From<PostError> for ApiError {
    fn from(error: PostError) -> Self {
        let status = match &error {
            PostError::NotFound { .. } => StatusCode::NOT_FOUND,
            PostError::NotOwner | PostError::PermissionMissing => StatusCode::FORBIDDEN,
            PostError::Validation(_)
            | PostError::NoCommunity
            | PostError::Invalid(_)
            | PostError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
            PostError::Community(error) => return ApiError::from_post_community(error),
            PostError::Record(error) => return ApiError::from_record(error),
            // An online write is a device's; the server applies its own
            PostError::OnlineWrite(_) | PostError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<CommentError> for ApiError {
    fn from(error: CommentError) -> Self {
        let status = match &error {
            CommentError::NotFound { .. } | CommentError::PostNotFound { .. } => {
                StatusCode::NOT_FOUND
            }
            CommentError::NotOwner | CommentError::PermissionMissing => StatusCode::FORBIDDEN,
            CommentError::Conflict(_) => StatusCode::CONFLICT,
            CommentError::Validation(_) | CommentError::Invalid(_) | CommentError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            CommentError::Record(error) => return ApiError::from_record(error),
            // Online reads and writes are a device's; the server answers its own
            CommentError::User(_)
            | CommentError::OnlineRead(_)
            | CommentError::OnlineWrite(_)
            | CommentError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<RepositoryError> for ApiError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Community(error) => ApiError::from(error),
            // Online reads are a device's; the server answers its own
            error => ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        }
    }
}

impl From<ArtifactError> for ApiError {
    fn from(error: ArtifactError) -> Self {
        let status = match &error {
            ArtifactError::NotFound { .. } => StatusCode::NOT_FOUND,
            ArtifactError::PathRefused { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            // Online reads are a device's; the server answers its own
            ArtifactError::Project(_)
            | ArtifactError::OnlineRead(_)
            | ArtifactError::User(_)
            | ArtifactError::Read(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        match error {
            ArtifactError::Project(error) => ApiError::from(error),
            error => ApiError::new(status, error.to_string()),
        }
    }
}

impl From<ProjectPlanError> for ApiError {
    fn from(error: ProjectPlanError) -> Self {
        let status = match &error {
            ProjectPlanError::NotFound { .. } => StatusCode::NOT_FOUND,
            ProjectPlanError::PathRefused { .. }
            | ProjectPlanError::TooLarge { .. }
            | ProjectPlanError::NotText { .. }
            | ProjectPlanError::Editor(_)
            | ProjectPlanError::NameBlank
            | ProjectPlanError::NameTooLong
            | ProjectPlanError::NameReserved { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            ProjectPlanError::Exists { .. } => StatusCode::CONFLICT,
            ProjectPlanError::Write(_) => StatusCode::INTERNAL_SERVER_ERROR,
            // Online reads are a device's; the server answers its own
            ProjectPlanError::Project(_)
            | ProjectPlanError::Agent(_)
            | ProjectPlanError::OnlineRead(_)
            | ProjectPlanError::User(_)
            | ProjectPlanError::Read(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        match error {
            ProjectPlanError::Project(error) => ApiError::from(error),
            ProjectPlanError::Agent(error) => ApiError::from(error),
            error => ApiError::new(status, error.to_string()),
        }
    }
}

impl From<ProjectError> for ApiError {
    fn from(error: ProjectError) -> Self {
        let status = match &error {
            ProjectError::NotFound { .. } => StatusCode::NOT_FOUND,
            ProjectError::NotAMember => StatusCode::FORBIDDEN,
            ProjectError::Validation(_)
            | ProjectError::RepositoryUnknown
            | ProjectError::Worktree(_)
            | ProjectError::Invalid(_)
            | ProjectError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ProjectError::Record(error) => return ApiError::from_record(error),
            // Online reads and writes are a device's; the server answers its own
            ProjectError::User(_)
            | ProjectError::OnlineRead(_)
            | ProjectError::OnlineWrite(_)
            | ProjectError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<PullRequestError> for ApiError {
    fn from(error: PullRequestError) -> Self {
        let error = match error {
            PullRequestError::Repository(error) => return ApiError::from(error),
            PullRequestError::Project(error) => return ApiError::from(error),
            error => error,
        };
        let status = match &error {
            PullRequestError::LinkInvalid(_)
            | PullRequestError::RepositoryUnknown
            | PullRequestError::RemoteMissing { .. }
            | PullRequestError::NotOpen(..)
            | PullRequestError::FromFork(_)
            | PullRequestError::Github(_)
            | PullRequestError::GitRemote(_)
            | PullRequestError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
            // Online reads are a device's; the server answers its own
            PullRequestError::Repository(_)
            | PullRequestError::Project(_)
            | PullRequestError::User(_)
            | PullRequestError::OnlineRead(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<ReviewError> for ApiError {
    fn from(error: ReviewError) -> Self {
        let error = match error {
            ReviewError::Project(error) => return ApiError::from(error),
            ReviewError::Agent(error) => return ApiError::from(error),
            error => error,
        };
        let status = match &error {
            ReviewError::NotFound { .. }
            | ReviewError::CommentNotFound { .. }
            | ReviewError::ProjectNotFound => StatusCode::NOT_FOUND,
            ReviewError::NotOwner => StatusCode::FORBIDDEN,
            ReviewError::ProjectNotActive
            | ReviewError::ReviewSubmitted
            | ReviewError::ReviewNotSubmitted
            | ReviewError::ReviewEmpty => StatusCode::CONFLICT,
            ReviewError::PathNotChanged
            | ReviewError::PlanFileMissing
            | ReviewError::LineMissing(_)
            | ReviewError::Validation(_)
            | ReviewError::CommentValidation(_)
            | ReviewError::Git(_)
            | ReviewError::Terminal(_)
            | ReviewError::Invalid(_)
            | ReviewError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ReviewError::Record(error) => return ApiError::from_record(error),
            // Online reads and writes are a device's; the server answers its own
            ReviewError::Project(_)
            | ReviewError::Agent(_)
            | ReviewError::User(_)
            | ReviewError::OnlineRead(_)
            | ReviewError::OnlineWrite(_)
            | ReviewError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<CodeChangesError> for ApiError {
    fn from(error: CodeChangesError) -> Self {
        match error {
            CodeChangesError::Project(error) => ApiError::from(error),
            CodeChangesError::Git(GitDiffError::BaseMissing(_)) => {
                ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, error.to_string())
            }
            CodeChangesError::NotActive(_) => {
                ApiError::new(StatusCode::CONFLICT, error.to_string())
            }
            CodeChangesError::FileNotChanged(_) => {
                ApiError::new(StatusCode::NOT_FOUND, error.to_string())
            }
            // Online reads are a device's; the server answers its own
            error => ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        }
    }
}

impl From<AgentError> for ApiError {
    fn from(error: AgentError) -> Self {
        let status = match &error {
            AgentError::NotFound { .. } | AgentError::ProjectNotFound => StatusCode::NOT_FOUND,
            AgentError::Validation(_)
            | AgentError::WorktreeMissing
            | AgentError::Terminal(_)
            | AgentError::Invalid(_)
            | AgentError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AgentError::Transcript(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AgentError::PromptEmpty
            | AgentError::NotRunning
            | AgentError::TerminalGone
            | AgentError::TerminalRunning
            | AgentError::PromptFile(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AgentError::Record(error) => return ApiError::from_record(error),
            // Online reads and writes are a device's; the server answers its own
            AgentError::User(_)
            | AgentError::OnlineRead(_)
            | AgentError::OnlineWrite(_)
            | AgentError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl ApiError {
    fn from_post_community(error: &PostCommunityError) -> ApiError {
        let status = match error {
            PostCommunityError::UnknownPost { .. } | PostCommunityError::NotFound { .. } => {
                StatusCode::NOT_FOUND
            }
            PostCommunityError::NotOwner
            | PostCommunityError::NotAMember { .. }
            | PostCommunityError::PermissionMissing => StatusCode::FORBIDDEN,
            PostCommunityError::Invalid(_) | PostCommunityError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            PostCommunityError::Record(error) => return ApiError::from_record(error),
            // An online write is a device's; the server applies its own
            PostCommunityError::OnlineWrite(_) | PostCommunityError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl ApiError {
    fn from_file_community(error: &FileCommunityError) -> ApiError {
        let status = match error {
            FileCommunityError::UnknownFile { .. } | FileCommunityError::NotFound { .. } => {
                StatusCode::NOT_FOUND
            }
            FileCommunityError::NotAMember { .. } => StatusCode::FORBIDDEN,
            FileCommunityError::Invalid(_) | FileCommunityError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            FileCommunityError::Record(error) => return ApiError::from_record(error),
            FileCommunityError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<FileCommunityError> for ApiError {
    fn from(error: FileCommunityError) -> Self {
        ApiError::from_file_community(&error)
    }
}

impl ApiError {
    /// A write the server did not record: 403 for a trial user who has
    /// made all the writes a trial may.
    fn from_record(error: &RecordError) -> ApiError {
        let status = match error {
            RecordError::TrialWritesFull => StatusCode::FORBIDDEN,
            RecordError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<PostCommunityError> for ApiError {
    fn from(error: PostCommunityError) -> Self {
        ApiError::from_post_community(&error)
    }
}

impl From<PostReactionError> for ApiError {
    fn from(error: PostReactionError) -> Self {
        let status = match &error {
            PostReactionError::UnknownPost { .. } | PostReactionError::NotFound { .. } => {
                StatusCode::NOT_FOUND
            }
            PostReactionError::NotOwner
            | PostReactionError::NotAMember { .. }
            | PostReactionError::PermissionMissing => StatusCode::FORBIDDEN,
            PostReactionError::Invalid(_) | PostReactionError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            PostReactionError::Record(error) => return ApiError::from_record(error),
            // An online write is a device's; the server applies its own
            PostReactionError::OnlineWrite(_) | PostReactionError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<FileReactionError> for ApiError {
    fn from(error: FileReactionError) -> Self {
        let status = match &error {
            FileReactionError::UnknownFile { .. } | FileReactionError::NotFound { .. } => {
                StatusCode::NOT_FOUND
            }
            FileReactionError::NotOwner
            | FileReactionError::NotAMember { .. }
            | FileReactionError::PermissionMissing => StatusCode::FORBIDDEN,
            FileReactionError::Invalid(_) | FileReactionError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            FileReactionError::Record(error) => return ApiError::from_record(error),
            FileReactionError::Backend(error) => return ApiError::from_backend(error),
            // An online write is a device's; the server applies its own
            FileReactionError::OnlineWrite(_) | FileReactionError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<FeedError> for ApiError {
    fn from(error: FeedError) -> Self {
        let status = match error {
            FeedError::Invalid(field_errors) => return ApiError::from_field_errors(field_errors),
            FeedError::NotAMember { .. } => StatusCode::FORBIDDEN,
            FeedError::User(error) => return error.into(),
            FeedError::Backend(error) => return ApiError::from_backend(&error),
            // An online read is a device's; the server reads its own
            FeedError::Kind(_) | FeedError::OnlineRead(_) | FeedError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<FeedViewedError> for ApiError {
    fn from(error: FeedViewedError) -> Self {
        let status = match &error {
            FeedViewedError::Invalid(_) | FeedViewedError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            FeedViewedError::Record(error) => return ApiError::from_record(error),
            FeedViewedError::Backend(error) => return ApiError::from_backend(error),
            FeedViewedError::Json(_) | FeedViewedError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<CommunityError> for ApiError {
    fn from(error: CommunityError) -> Self {
        let status = match &error {
            CommunityError::NotFound { .. } => StatusCode::NOT_FOUND,
            CommunityError::NotAMember | CommunityError::PermissionMissing => StatusCode::FORBIDDEN,
            CommunityError::Invalid(field_errors) => {
                return ApiError::from_field_errors(field_errors.clone());
            }
            CommunityError::Malformed(_) | CommunityError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            CommunityError::Membership(error) => return ApiError::from_membership(error),
            CommunityError::Record(error) => return ApiError::from_record(error),
            CommunityError::Backend(error) => return ApiError::from_backend(error),
            // An online write is a device's; the server applies its own
            CommunityError::OnlineWrite(_)
            | CommunityError::Table(_)
            | CommunityError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl ApiError {
    fn from_membership(error: &MembershipError) -> ApiError {
        let status = match error {
            MembershipError::NotFound { .. } => StatusCode::NOT_FOUND,
            MembershipError::PermissionMissing => StatusCode::FORBIDDEN,
            MembershipError::LastAdmin => StatusCode::CONFLICT,
            MembershipError::JoinNotOpen => StatusCode::FORBIDDEN,
            MembershipError::Invalid(_) | MembershipError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            MembershipError::Record(error) => return ApiError::from_record(error),
            MembershipError::Backend(error) => return ApiError::from_backend(error),
            // An online write is a device's; the server applies its own
            MembershipError::OnlineWrite(_)
            | MembershipError::User(_)
            | MembershipError::Table(_)
            | MembershipError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<MembershipError> for ApiError {
    fn from(error: MembershipError) -> Self {
        ApiError::from_membership(&error)
    }
}

impl From<CurrentCommunityError> for ApiError {
    fn from(error: CurrentCommunityError) -> Self {
        let status = match error {
            CurrentCommunityError::Community(error) => return error.into(),
            CurrentCommunityError::NotAMember => StatusCode::FORBIDDEN,
            CurrentCommunityError::DeviceOnly
            | CurrentCommunityError::DeviceSettings(_)
            | CurrentCommunityError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<UserError> for ApiError {
    fn from(error: UserError) -> Self {
        let status = match error {
            UserError::NotFound { .. } => StatusCode::NOT_FOUND,
            UserError::UnknownToken | UserError::NotSignedIn | UserError::LocalUser => {
                StatusCode::UNAUTHORIZED
            }
            UserError::AccountDeleted => return ApiError::account_deleted(),
            UserError::Validation(_) | UserError::Invalid(_) | UserError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            UserError::AccountUser(error) => return error.into(),
            UserError::Record(error) => return ApiError::from_record(&error),
            UserError::Backend(error) => return ApiError::from_backend(&error),
            UserError::ServerOnly | UserError::DeviceSettings(_) | UserError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<PushTokenError> for ApiError {
    fn from(error: PushTokenError) -> Self {
        let status = match error {
            PushTokenError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            PushTokenError::NotTheApp => StatusCode::FORBIDDEN,
            PushTokenError::Backend(error) => return ApiError::from_backend(&error),
            PushTokenError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<UnsubscribeError> for ApiError {
    fn from(error: UnsubscribeError) -> Self {
        let status = match error {
            UnsubscribeError::UnknownToken => StatusCode::NOT_FOUND,
            UnsubscribeError::Preference(error) => return error.into(),
            UnsubscribeError::Backend(error) => return ApiError::from_backend(&error),
            UnsubscribeError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<PreferenceError> for ApiError {
    fn from(error: PreferenceError) -> Self {
        let status = match error {
            PreferenceError::Invalid(_) | PreferenceError::Rejected(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            PreferenceError::Record(error) => return ApiError::from_record(&error),
            PreferenceError::Backend(error) => return ApiError::from_backend(&error),
            PreferenceError::Json(_) | PreferenceError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<InviteError> for ApiError {
    fn from(error: InviteError) -> Self {
        let status = match error {
            InviteError::NotFound | InviteError::CommunityNotFound { .. } => StatusCode::NOT_FOUND,
            InviteError::PermissionMissing => StatusCode::FORBIDDEN,
            InviteError::AlreadyAMember => StatusCode::CONFLICT,
            InviteError::LimitReached(_) => StatusCode::TOO_MANY_REQUESTS,
            InviteError::Account(error) => return error.into(),
            InviteError::Membership(error) => return error.into(),
            InviteError::Backend(error) => return ApiError::from_backend(&error),
            // A device asks the server; the server answers its own
            InviteError::User(_)
            | InviteError::Mail(_)
            | InviteError::Server(_)
            | InviteError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<JoinRequestError> for ApiError {
    fn from(error: JoinRequestError) -> Self {
        let status = match error {
            JoinRequestError::NotFound | JoinRequestError::CommunityNotFound { .. } => {
                StatusCode::NOT_FOUND
            }
            JoinRequestError::PermissionMissing | JoinRequestError::NotByRequest => {
                StatusCode::FORBIDDEN
            }
            JoinRequestError::AlreadyAMember => StatusCode::CONFLICT,
            JoinRequestError::LimitReached(_) => StatusCode::TOO_MANY_REQUESTS,
            JoinRequestError::Membership(error) => return error.into(),
            JoinRequestError::Backend(error) => return ApiError::from_backend(&error),
            // A device asks the server; the server answers its own
            JoinRequestError::User(_)
            | JoinRequestError::Server(_)
            | JoinRequestError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<AccountUserError> for ApiError {
    fn from(error: AccountUserError) -> Self {
        let status = match error {
            AccountUserError::NotFound { .. } => StatusCode::NOT_FOUND,
            AccountUserError::InvalidEmail | AccountUserError::EmailTaken => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            AccountUserError::Backend(error) => return ApiError::from_backend(&error),
            AccountUserError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<AvatarError> for ApiError {
    fn from(error: AvatarError) -> Self {
        let status = match error {
            AvatarError::Invalid(field_errors) => return ApiError::from_field_errors(field_errors),
            AvatarError::User(error) => return error.into(),
            AvatarError::Sync(error) => return error.into(),
            AvatarError::NotYours | AvatarError::TrialUser => StatusCode::FORBIDDEN,
            AvatarError::NoAvatarBucket => StatusCode::SERVICE_UNAVAILABLE,
            AvatarError::UploadMissing
            | AvatarError::UploadExpired
            | AvatarError::NotTheImageType
            | AvatarError::TooLarge => StatusCode::UNPROCESSABLE_ENTITY,
            AvatarError::ServerOnly | AvatarError::Storage(_) | AvatarError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<FileError> for ApiError {
    fn from(error: FileError) -> Self {
        let status = match error {
            FileError::Invalid(field_errors) => return ApiError::from_field_errors(field_errors),
            FileError::NotFound { .. } => StatusCode::NOT_FOUND,
            FileError::Record(error) => return ApiError::from_record(&error),
            FileError::Community(error) => return ApiError::from_file_community(&error),
            FileError::NotUploaded | FileError::Rejected(_) | FileError::Malformed(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            FileError::Bytes(error) => return error.into(),
            FileError::Backend(error) => return ApiError::from_backend(&error),
            FileError::DeviceOnly | FileError::Table(_) | FileError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<BytesError> for ApiError {
    fn from(error: BytesError) -> Self {
        let status = match error {
            BytesError::Invalid(field_errors) => return ApiError::from_field_errors(field_errors),
            BytesError::NotFound { .. } | BytesError::UnknownTable(_) | BytesError::NotOnDevice => {
                StatusCode::NOT_FOUND
            }
            BytesError::Rejected(_) | BytesError::Malformed(_) => StatusCode::UNPROCESSABLE_ENTITY,
            BytesError::NoFileStore => StatusCode::SERVICE_UNAVAILABLE,
            BytesError::Storage(_) => StatusCode::BAD_GATEWAY,
            BytesError::User(error) => return error.into(),
            BytesError::Backend(error) => return ApiError::from_backend(&error),
            BytesError::Io(_) | BytesError::Table(_) | BytesError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<AccountError> for ApiError {
    fn from(error: AccountError) -> Self {
        let status = match error {
            AccountError::User(error) => return error.into(),
            AccountError::AccountUser(error) => return error.into(),
            AccountError::Community(error) => return error.into(),
            AccountError::Sync(error) => return error.into(),
            AccountError::Backend(error) => return ApiError::from_backend(&error),
            AccountError::SignInExpired
            | AccountError::CodeDoesNotMatch
            | AccountError::EmailOrPasswordDoesNotMatch
            | AccountError::UnknownDeviceCode => StatusCode::UNAUTHORIZED,
            AccountError::NotATrial
            | AccountError::ProviderEmailNotVerified { .. }
            | AccountError::IdentityNeedsAccount
            | AccountError::IdentityInvalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AccountError::SignUpsClosed => StatusCode::FORBIDDEN,
            AccountError::IdentityTaken | AccountError::IdentityLastWayIn => StatusCode::CONFLICT,
            AccountError::IdentityNotFound => StatusCode::NOT_FOUND,
            AccountError::NoAccount { .. } => StatusCode::NOT_FOUND,
            AccountError::EmailBlocked { .. } => StatusCode::FORBIDDEN,
            AccountError::TrialsFull => StatusCode::SERVICE_UNAVAILABLE,
            AccountError::LimitReached(_) => StatusCode::TOO_MANY_REQUESTS,
            AccountError::Suspended => {
                return ApiError {
                    code: Some("account_suspended"),
                    ..ApiError::new(StatusCode::FORBIDDEN, error.to_string())
                };
            }
            AccountError::Credential(
                CredentialError::PasswordTooShort | CredentialError::PasswordTooLong,
            ) => StatusCode::UNPROCESSABLE_ENTITY,
            AccountError::Mail(_) => StatusCode::SERVICE_UNAVAILABLE,
            AccountError::ServerOnly
            | AccountError::DeviceOnly
            | AccountError::Credential(_)
            | AccountError::DeviceSettings(_)
            | AccountError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<DeletionError> for ApiError {
    fn from(error: DeletionError) -> Self {
        let status = match error {
            DeletionError::User(error) => return error.into(),
            DeletionError::AccountUser(error) => return error.into(),
            DeletionError::Membership(error) => return error.into(),
            DeletionError::Community(error) => return error.into(),
            // Never 401, which a device takes for a sign-out
            DeletionError::CodeDoesNotMatch | DeletionError::TrialHasNoCode => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            DeletionError::Mail(_) => StatusCode::SERVICE_UNAVAILABLE,
            DeletionError::LastAdmin | DeletionError::Suspended => StatusCode::CONFLICT,
            DeletionError::LimitReached(_) => StatusCode::TOO_MANY_REQUESTS,
            DeletionError::Backend(error) => return ApiError::from_backend(&error),
            DeletionError::NoAccount { .. } => StatusCode::NOT_FOUND,
            DeletionError::ServerOnly
            | DeletionError::Refused(_)
            | DeletionError::Table(_)
            | DeletionError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<StoreTransactionError> for ApiError {
    fn from(error: StoreTransactionError) -> Self {
        let status = match &error {
            StoreTransactionError::AppStore(error) => return ApiError::from_app_store(error),
            StoreTransactionError::StoreNotSetUp => StatusCode::NOT_FOUND,
            StoreTransactionError::SomeoneElses | StoreTransactionError::NoAccount => {
                StatusCode::FORBIDDEN
            }
            StoreTransactionError::NeedsAccount
            | StoreTransactionError::PriceNotForSale
            | StoreTransactionError::AlreadyOwned
            | StoreTransactionError::AlreadySubscribed => StatusCode::UNPROCESSABLE_ENTITY,
            StoreTransactionError::ServerOnly | StoreTransactionError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<AppStoreNotificationError> for ApiError {
    fn from(error: AppStoreNotificationError) -> Self {
        match &error {
            AppStoreNotificationError::AppStore(error) => ApiError::from_app_store(error),
            AppStoreNotificationError::ServerOnly | AppStoreNotificationError::Database(_) => {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
            }
        }
    }
}

impl ApiError {
    fn from_app_store(error: &AppStoreError) -> ApiError {
        let status = match error {
            AppStoreError::NotVerified(_) | AppStoreError::NotFound(_) => StatusCode::BAD_REQUEST,
            AppStoreError::Incomplete(_) | AppStoreError::Transport(_) => StatusCode::BAD_GATEWAY,
            AppStoreError::Settings(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<SyncError> for ApiError {
    fn from(error: SyncError) -> Self {
        match error {
            SyncError::Bytes(error) => error.into(),
            SyncError::Membership(error) => error.into(),
            SyncError::User(error) => error.into(),
            SyncError::Unauthorized => ApiError::new(StatusCode::UNAUTHORIZED, error.to_string()),
            SyncError::AccountDeleted => ApiError::account_deleted(),
            SyncError::Backend(error) => ApiError::from_backend(&error),
            SyncError::GrantMissing { .. } => {
                ApiError::new(StatusCode::FORBIDDEN, error.to_string())
            }
            SyncError::ProtocolVersion(_) => {
                ApiError::new(StatusCode::UPGRADE_REQUIRED, error.to_string())
            }
            SyncError::InvalidContinuation
            | SyncError::Transport(_)
            | SyncError::Refused(_)
            | SyncError::Malformed(_) => ApiError::new(StatusCode::BAD_REQUEST, error.to_string()),
            SyncError::Database(_)
            | SyncError::NotServed(_)
            | SyncError::Table(_)
            | SyncError::DeviceSettings(_)
            | SyncError::Purge(_) => {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
            }
        }
    }
}

impl From<StripeEventError> for ApiError {
    fn from(error: StripeEventError) -> Self {
        let status = match error {
            StripeEventError::BadSignature(_) | StripeEventError::Unreadable(_) => {
                StatusCode::BAD_REQUEST
            }
            StripeEventError::Stripe(error) => return ApiError::from_stripe(&error),
            StripeEventError::ServerOnly | StripeEventError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl ApiError {
    /// A call to Stripe that failed: 502, as the fault is past the server.
    fn from_stripe(error: &StripeError) -> ApiError {
        ApiError::new(StatusCode::BAD_GATEWAY, error.to_string())
    }
}

impl From<CheckoutError> for ApiError {
    fn from(error: CheckoutError) -> Self {
        let status = match &error {
            CheckoutError::NotFound { .. } => StatusCode::NOT_FOUND,
            CheckoutError::NeedsAccount => StatusCode::FORBIDDEN,
            CheckoutError::PriceNotForSale
            | CheckoutError::AlreadyOwned
            | CheckoutError::AlreadySubscribed => StatusCode::UNPROCESSABLE_ENTITY,
            CheckoutError::Stripe(error) => return ApiError::from_stripe(error),
            CheckoutError::ServerOnly | CheckoutError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<PlanError> for ApiError {
    fn from(error: PlanError) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

impl From<SubscriptionError> for ApiError {
    fn from(error: SubscriptionError) -> Self {
        let status = match &error {
            SubscriptionError::NotFound { .. } => StatusCode::NOT_FOUND,
            SubscriptionError::Ended
            | SubscriptionError::OtherStore
            | SubscriptionError::PaymentFailed
            | SubscriptionError::Canceling
            | SubscriptionError::PriceNotForSale
            | SubscriptionError::SamePrice => StatusCode::UNPROCESSABLE_ENTITY,
            SubscriptionError::Stripe(error) => return ApiError::from_stripe(error),
            SubscriptionError::ServerOnly | SubscriptionError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<PurchaseError> for ApiError {
    fn from(error: PurchaseError) -> Self {
        let status = match &error {
            PurchaseError::NotFound { .. } => StatusCode::NOT_FOUND,
            PurchaseError::ServerOnly | PurchaseError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<ProductError> for ApiError {
    fn from(error: ProductError) -> Self {
        let status = match &error {
            ProductError::NotFound { .. } => StatusCode::NOT_FOUND,
            ProductError::Stripe(error) => return ApiError::from_stripe(error),
            ProductError::ServerOnly | ProductError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<UserRoleError> for ApiError {
    fn from(error: UserRoleError) -> Self {
        let status = match &error {
            UserRoleError::NoAccount { .. } | UserRoleError::NotHeld { .. } => {
                StatusCode::NOT_FOUND
            }
            UserRoleError::UnknownRole { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            UserRoleError::AccountUser(_)
            | UserRoleError::ServerOnly
            | UserRoleError::Json(_)
            | UserRoleError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<SuspensionError> for ApiError {
    fn from(error: SuspensionError) -> Self {
        let status = match error {
            SuspensionError::PermissionMissing => StatusCode::FORBIDDEN,
            SuspensionError::NoAccount { .. } => StatusCode::NOT_FOUND,
            SuspensionError::AlreadySuspended | SuspensionError::NotSuspended => {
                StatusCode::CONFLICT
            }
            SuspensionError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            SuspensionError::AccountUser(error) => return error.into(),
            SuspensionError::Backend(error) => return ApiError::from_backend(&error),
            SuspensionError::Deletion(error) => return error.into(),
            SuspensionError::ServerOnly
            | SuspensionError::User(_)
            | SuspensionError::UserContent(_)
            | SuspensionError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<NotificationListError> for ApiError {
    fn from(error: NotificationListError) -> Self {
        let status = match error {
            NotificationListError::PermissionMissing => StatusCode::FORBIDDEN,
            NotificationListError::Backend(error) => return ApiError::from_backend(&error),
            NotificationListError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(status, error.to_string())
    }
}

impl From<SetupGuideError> for ApiError {
    fn from(error: SetupGuideError) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

impl From<NeedsEntitlement> for ApiError {
    fn from(error: NeedsEntitlement) -> Self {
        ApiError {
            code: Some(entitlements::NEEDS_ENTITLEMENT),
            entitlement: Some(error.entitlement),
            ..ApiError::new(StatusCode::FORBIDDEN, error.to_string())
        }
    }
}

impl From<UserProductGrantError> for ApiError {
    fn from(error: UserProductGrantError) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if self.status.is_server_error() {
            tracing::error!("{}", self.message);
        }
        let mut body = match self.field_errors {
            Some(field_errors) => json!({ "error": self.message, "errors": field_errors }),
            None => json!({ "error": self.message }),
        };
        if let Some(code) = self.code {
            body["code"] = json!(code);
        }
        if let Some(entitlement) = self.entitlement {
            body["entitlement"] = json!(entitlement);
        }
        (self.status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn api_error_a_needs_entitlement_names_it() {
        let response = ApiError::from(NeedsEntitlement {
            entitlement: "example:communities:max",
        })
        .into_response();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("the body");
        let body: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
        assert_eq!(body["code"], json!("needs_entitlement"));
        assert_eq!(body["entitlement"], json!("example:communities:max"));
    }
}
