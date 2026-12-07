-- The accounts of other services a person logs in with, such as Apple,
-- Google or GitHub, see src/accounts/identities.rs and
-- docs/design/accounts-sign-in-providers.md: one row per provider's
-- account, found by the provider and its stable id for the person,
-- `subject`, never by the email. `email` is the provider's when the row
-- was made, shown on the account page. `refresh_token` is Apple's, kept
-- to revoke the sign-in when the account or the row is deleted; null
-- for the others. Only the server uses it.
CREATE TABLE accounts_users_identities (
  id TEXT PRIMARY KEY NOT NULL,
  user_id TEXT NOT NULL REFERENCES accounts_users (id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  subject TEXT NOT NULL,
  email TEXT NOT NULL,
  refresh_token TEXT,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  last_signed_in_at TEXT NOT NULL
);

CREATE UNIQUE INDEX accounts_users_identities_provider_subject ON accounts_users_identities (provider, subject);
CREATE INDEX accounts_users_identities_user_id ON accounts_users_identities (user_id);
