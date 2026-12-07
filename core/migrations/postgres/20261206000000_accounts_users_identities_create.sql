-- The accounts of other services a person logs in with, such as Apple,
-- Google or GitHub, see src/accounts/identities.rs and
-- docs/design/accounts-sign-in-providers.md: one row per provider's
-- account, found by the provider and its stable id for the person,
-- `subject`, never by the email. `email` is the provider's when the row
-- was made, shown on the account page. `refresh_token` is Apple's, kept
-- to revoke the sign-in when the account or the row is deleted; null
-- for the others. Only the server uses it.
CREATE TABLE accounts_users_identities (
  id uuid PRIMARY KEY,
  user_id uuid NOT NULL REFERENCES accounts_users (id) ON DELETE CASCADE,
  provider text NOT NULL,
  subject text NOT NULL,
  email text NOT NULL,
  refresh_token text,
  inserted_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  last_signed_in_at timestamptz NOT NULL
);

CREATE UNIQUE INDEX accounts_users_identities_provider_subject ON accounts_users_identities (provider, subject);
CREATE INDEX accounts_users_identities_user_id ON accounts_users_identities (user_id);
