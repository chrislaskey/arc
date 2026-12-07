# Backend protocol

**Status: draft, 2026-11-27.** These are the operations a remote backend
answers for Axum, see [the backend seam](backend-seam.md). The sample
backend, `core_elixir/`, implements the operations marked **sample**.
Axum calls them with `BACKEND=remote`.
The rest are named here, so the protocol is complete. The sample answers
them `501 not_implemented`.

## Transport

- Axum calls the backend over HTTP, on a private network. Every request
  is a `POST` with a JSON body, to `/backend/<resource>/<action>`.
- Every request carries `authorization: Bearer <service token>`. The
  token is a secret Axum and the backend share (`BACKEND_SERVICE_TOKEN`).
  The backend refuses any other request with `401`.
- An operation done for a person carries `"actor_id"`: the id of the
  user Axum resolved from their token, by `users/get_by_token`. The
  backend trusts it, since only Axum can reach the backend. It
  authorizes every read and write for that user, as the Rust server does.
- An answer is `200` with the operation's JSON, or an error:

  ```json
  {"error": {"code": "not_a_member", "message": "…", "fields": {"name": ["…"]}}}
  ```

  `code` is stable, and Axum maps it to the person's words and to an
  HTTP status. `fields` is present for a validation error, as
  `FieldErrors` in core.

| Status | Codes |
| --- | --- |
| 400 | `invalid` (with `fields`), `invalid_continuation` |
| 401 | `unauthorized` (a wrong service token), `unknown_token` |
| 403 | `not_a_member`, `grant_missing`, `permission_missing`, `account_suspended`, `sign_ups_closed` |
| 404 | `not_found` |
| 409 | `exists`, `full`, `last_admin`, `identity_taken`, `identity_last_way_in` |
| 410 | `account_deleted` |
| 422 | `sign_in_expired`, `wrong_code`, `unknown_device_code`, `identity_needs_account`, `provider_email_not_verified` |
| 429 | `limit_reached` (a limit of `core/limits.toml`, see `limits.md`) |
| 501 | `not_implemented` |

## Shared shapes

The rows are the Rust structs as `serde` writes them. The device stores
them as they arrive, so the backend must write exactly these fields.

- **Times** are RFC 3339 in UTC, with microseconds
  (`2026-11-27T10:00:00.123456Z`). **Ids** are UUIDs in hyphenated
  lower case. The backend makes new ids as UUIDv7.
- **`global_sync_version`** is a decimal string on a row, or `null` on a
  row a device made that the server has not yet accepted. So is the
  cursor's version. The backend never sends it as a JSON number.
- **Every synced row** has `id`, `inserted_at`, `updated_at`, `version`,
  `global_sync_version`, `deleted_at` and `deleted_by_id`. `version` is
  1 for a new row, and goes up by one on every server write that changes
  the row. The time of that write is in the change log, not on the row.
- A row on the wire is a `TableRow`: `{"table": "app_files", "row": {…}}`.

| Table | Fields beside the sync columns |
| --- | --- |
| `app_users` | `name`, `avatar_url` |
| `app_communities` | `name`, `settings`, `visibility` (`"public"`), `join_policy` (`"open"`), `made_private_global_sync_version` (`null`) |
| `app_users_communities` | `user_id`, `community_id`, `role` (`"member"`) |
| `app_files` | `created_by_id`, `name`, `content_type`, `size`, `sha256`, `content` |
| `app_files_communities` | `file_id`, `community_id`, `created_by_id` |

### Publishing a change

The backend owns the feed. It must keep the same promise the Rust server
keeps, see [offline sync](offline-sync.md):

- Every write that changes a synced row gives the row the next
  `global_sync_version`, and records `(version, table, row id, time)` in
  its change log, **in the same transaction as the row**.
- Versions commit in the order they were given out. A reader must
  never see version N+1 committed while N is not. One locked counter
  row, as the Rust server has, does that. So does one ordered projector.
- The feed has an id, a UUID made when its database is made. A restored
  backup gets a new one, so every device resyncs: in the sample,
  `mix core.feed_id_renew`; on the Rust server, `app_web sync feed renew`.
- The floor is the lowest cursor a pull still answers. Purging the
  change log moves it.

## Operations

### Auth and accounts

**`users/get_by_token`** (sample). The user a token stands for, on
every signed-in request.

```json
{"token": "…"}
→ {"user": User, "email": "…", "kind": "account" | "trial"}
```

Errors: `unknown_token`, `account_deleted`. The backend keeps only
SHA-256 hashes of tokens, as hex. It matches them exactly.

**`users/update`** (sample). A person renames themselves, as
`users::update` does.

```json
{"actor_id": "…", "name": "Alice"}
→ User
```

- An event like any change a person makes, recorded in `app_events`.
  The same name writes nothing.
- The name is trimmed, 1 to 80 characters. Rust checks it first.
- A deleted or unknown user is `not_found`.

**`users/avatar_update`** (sample). `{"actor_id", "avatar_url"} → User`:
sets the user's picture, an event in their name. Rust signed the upload,
checked the file in its bucket, and sends its public URL.
**`users/avatar_urls_list`** (sample). `{} → {"avatar_urls": ["…"]}`:
every user's picture, deleted users' too, for Rust's daily sweep of the
bucket.

**`accounts/users/get`** (sample). The account of a user, for the
current user's page: its email and whether it is a trial.

```json
{"user_id": "…"}
→ AccountUser
```

`AccountUser` is the Rust struct: `id`, `email`, `confirmed_at`,
`trial_expires_at`, `terms_version`, `terms_accepted_at`, `inserted_at`,
`updated_at`, `deleted_at`. An unknown id is `not_found`.

**`accounts/sign_in`** (sample). Starts a sign-in for an address.

```json
{"email": "…", "sign_up_enabled": true, "locale": "en"}
→ {"pending": "…", "mail": {"kind": "sign_in_code" | "no_account", "to": "…", "locale": "en", "code": "123456" | null} | null}
```

- An address with an account gets a six-digit code.
- An unknown address with `sign_up_enabled` gets an account, a user and
  a code. That's a sign-up. The user's first community and membership
  come at `sign_in_confirm`.
- `pending` identifies the sign-in for `sign_in_with_code`.
- An unknown address without sign-up gets the `no_account` mail.
- Rust sends the mail after the answer. The backend never sends mail
  itself. Before it sends one, Rust asks `notifications/create`.

**`accounts/sign_in_with_code`** (sample). Takes the code that was
mailed, as `accounts::sign_in_with_code` does.

```json
{"pending": "…", "code": "123456"}
→ {"pending": "…", "new_account": true}
```

- The code is good for ten minutes and five wrong attempts. A wrong
  code is `wrong_code`, with `fields.code`.
- The answer's `pending` is for the last step. `new_account` says
  whether finishing makes the account, so the page says "Create
  account" rather than "Log in".
- Nobody is signed in yet.

**`accounts/sign_in_confirm`** (sample). Finishes the sign-in, as
`accounts::sign_in_confirm` does.

```json
{"pending": "…", "terms_version": "2026-11-22"}
→ {"user": User, "email": "…", "token": "…"}
```

- A first sign-in confirms the account. It creates the user's personal
  community, `"Personal"`, and their membership of it. Both are
  published.
- Every sign-in records `terms_version`, the terms Rust shows, and the
  time, on the account: `terms_version` and `terms_accepted_at`.
- `token` is new, and is returned this once. An expired or used
  `pending` is `sign_in_expired`.

**`accounts/sign_in_confirm_for_device`** (sample). The same last step,
for the desktop or phone app that started the sign-in in a browser.

```json
{"pending": "…", "challenge": "…", "terms_version": "2026-11-22"}
→ {"code": "…"}
```

- It records the terms as `sign_in_confirm` does, and answers a code
  for the device to collect, not a token.
- The code is good for five minutes, once, with the challenge it was
  made for. Keep it hashed with the challenge.

**`accounts/sign_in_with_device_code`** (sample). The device collects its
token.

```json
{"code": "…", "challenge": "…"}
→ {"user": User, "email": "…", "token": "…"}
```

- Rust turns the device's verifier into its challenge, so the backend
  only matches the code and the challenge together. A wrong, used or
  expired code is `unknown_device_code`.

**`accounts/resend_code`** (sample). `{"pending", "locale"} → {"mail": Mail}`:
a new code for the pending sign-in, which starts its ten minutes and
its five attempts again. The old code no longer matches. Rust sends the
mail.

**`accounts/sign_out`** (sample). `{"token": "…"} → {}`. Forgets the token.

**`accounts/suspensions/create`**, **`accounts/suspensions/end`**,
**`accounts/suspensions/list`**,
**`accounts/suspensions/delete_account_and_block_email`**. As
`accounts::suspensions` does, see
`suspensions.md`, with `"actor_id"` null from the command line. While a
suspension is live, each sign-in step that finishes one answers `403
account_suspended`. Not in the sample.

**`notifications/list`**. `{"actor_id", "recipient": "…" | null} →
[Notification]`: the log, newest first, as `notifications::list`, for
staff holding `ops:notifications:list:all`. A row's `recipient` and
`user_id` may each be null: a push has no address. Not in the sample.

**`notifications/create`** (sample).
`{"kind": "sign_in_code", "channel": "email", "recipient": "…", "actor_id": "…" | null, "subject_id": "…" | null}
→ {"sent": true | false}`: logs a mail Rust is about to send, as
`notifications::create` does, see `limits.md`. The backend writes it to
`app_notifications` and checks the `[[notifications]]` limits of
`core/limits.toml`, which count that table. `"sent": false` is a mail a
limit suppressed: it is logged, and Rust does not send it. A limit that
refuses is `429 limit_reached`, and Rust refuses the action. The backend
also deletes the rows older than 90 days, daily.

**`trial_users/count`** (sample). `{} → {"count": 3}`: how many trial
users there are, for the cap.

**`trial_users/create`** (sample). A trial user and their token, as
`accounts::trial_users::create` makes them.

```json
{"max": 100}
→ {"user": User, "email": "guest_…@example.com", "token": "…"}
```

- The account has a made-up email and `trial_expires_at`, a day on.
  The user has a community of their own, `"Guest"`, and their
  membership of it. Both are published, and recorded as the trial's
  events.
- `full` (503) when `max` trial users are there already. Rust checks a
  cap of 0 itself.
- Nobody else sees a trial's communities or joins them, and a trial
  joins nobody else's: `memberships/create` answers `not_found`.
- A trial makes 500 writes, its community and membership included.
  The next write is `trial_writes_full` (403), and writes nothing.
  The writes counted are the trial's rows of `app_events`.
- The backend removes a trial outright, with everything of theirs, a
  day after it ends. Trials are web-only, so no device holds their rows.

**`accounts/sign_in_from_trial`** (sample). A trial user's browser
signs up, as `accounts::sign_in_from_trial` does.

```json
{"trial_id": "…", "email": "…", "locale": "en"}
→ {"pending": "…", "mail": Mail | null}
```

- An address with a confirmed account gets that account's code. The
  trial is left as it is.
- Any other address is the trial signing up. The code goes to that
  address, and the pending sign-in keeps it. The trial's made-up name
  gives way to one from the address. `sign_in_with_code` answers
  `new_account: true`, and `sign_in_confirm` gives the account the
  address, confirms it, and ends the trial. It shows the trial's
  communities to everyone, and forgets the trial's tokens. An
  unconfirmed sign-up with the same address is deleted. A confirmed
  one makes the last step `wrong_code`.
- The address of another trial gets a pending that matches nothing.
- `not_a_trial` (422) when the user is not a trial.

**`accounts/identities/sign_in`**. Logs in with another service's
account, Apple's, Google's or GitHub's, as `accounts::identities::sign_in`
does, see `accounts-sign-in-providers.md`. Rust has talked to the
provider; what it proved arrives here.

```json
{"provider": "google", "subject": "…", "email": "…", "email_verified": true,
 "name": "…" | null, "refresh_token": "…" | null, "sign_up_enabled": true,
 "trial_user_id": "…" | null, "challenge": "…" | null,
 "terms_version": "…", "locale": "en"}
→ {"finished": Session | {"code": "…"}, "mail": Mail | null}
```

- The identity is found by `provider` and `subject`, never the email.
  A known one signs its account in and records the time and any new
  `refresh_token`.
- An unknown one with `email_verified` false:
  `provider_email_not_verified` (422).
- An unknown one whose email a confirmed account has is connected to
  it, and `mail` is `identity_connected` to that account, with
  `"provider"` beside its other keys.
- Otherwise a sign-up: `sign_ups_closed` (403) when `sign_up_enabled`
  is false or a suspension blocks the email. With `trial_user_id`, the
  trial becomes the account, as `sign_in_confirm` does for a trial.
  Otherwise a new account, confirmed at once, its user named from
  `name` (numbered when taken) or the email, and its first community.
  An unconfirmed account with the email is deleted first.
- Then as `sign_in_confirm`: the terms recorded, a suspended user
  refused, a session or, with `challenge`, a device code.

**`accounts/identities/list`**. `{"user_id"} → [Identity]`, oldest
first: `{"id", "user_id", "provider", "subject", "email",
"inserted_at", "updated_at", "last_signed_in_at"}`. Never the refresh
token.

**`accounts/identities/connect`**. From the account page.

```json
{"user_id": "…", "provider": "…", "subject": "…", "email": "…",
 "refresh_token": "…" | null, "locale": "en"}
→ {"identity": Identity, "mail": Mail | null}
```

- `identity_taken` (409) when another account has it; the identity as
  it is when this account has it, with no mail.
- `identity_needs_account` (422) from a trial or an unconfirmed account.
- Otherwise connected, and `mail` is `identity_connected`.

**`accounts/identities/delete`**.
`{"user_id", "id", "sign_in_code_enabled"} → Identity`, the one deleted,
so Rust can revoke it at the provider. `not_found` when it isn't the
user's. With `sign_in_code_enabled` false, `identity_last_way_in` (409)
when the account has no password and no other identity.

An account's delete deletes its identities too. Rust does not revoke
Apple's sign-in then, as it does over its own database, since the
backend keeps the refresh token and answers none; see "Progress" in
`accounts-sign-in-providers.md`.

**`accounts/preferences/get`** (sample). `{"user_id"} → Preferences`:
`{"locale": "es" | null, "theme": "dark" | null}`. A row whose value no
longer applies, a language since dropped say, reads as null.

**`accounts/preferences/update`** (sample). Sets one key, as
`accounts::preferences::update` does.

```json
{"user_id": "…", "key": "locale", "value": "es"}
→ Preferences
```

- An event like any change a person makes, recorded in `app_events`.
  The row is published to the user's devices, and nobody else's.
- `value` is null, to follow the device, or one the key takes: a
  language of `app::locales::SUPPORTED`, or a theme of
  `helpers::themes::SUPPORTED`. Rust checks it first. Any other is
  `invalid`, with the reason as the message.
- A code's mail is in the language the account chose, else the one
  asked for.

**`accounts/password/get`** (sample). `{"user_id"} → {"is_set": true}`:
whether the user has a password.

**`accounts/password/update`** (sample). Keeps a password's hash as
the user's, their first or in place of the one they had.

```json
{"user_id": "…", "password_hash": "$argon2id$…", "locale": "en"}
→ {"mail": {"kind": "password_changed", "to": "…", "locale": "en", "code": null}}
```

- Rust checks the password's length and hashes it. The backend keeps
  the hash as it is, in `accounts_credentials`, and never sees the
  password.
- The mail tells the account's email, in the language it chose. Rust
  sends it.

**`accounts/password/get_hash`** (sample). The account a password signs
in, and its hash, for Rust to check.

```json
{"email": "…"}
→ {"user_id": "…" | null, "password_hash": "$argon2id$…" | null}
```

- Only a confirmed account, not a trial, has a `user_id` here. Its
  `password_hash` is null when it has no password.
- Rust checks the password against the hash, or against a hash nobody
  has when there is none, so every refusal takes the same work. Then it
  calls one of the two below.

**`accounts/sign_in_with_password`** (sample).
`{"user_id", "terms_version"} → {"user", "email", "token"}`: finishes a
sign-in whose password Rust checked. It records the terms, as the last
step of a code's sign-in does. **`accounts/sign_in_with_password_for_device`**
(sample). `{"user_id", "challenge", "terms_version"} → {"code"}`: the
same for a device, with a code it collects as after
`sign_in_confirm_for_device`. An account that is no longer confirmed
and full is `sign_in_expired`.

**`accounts/deletions/code/create`** (sample).
`{"user_id", "locale"} → {"mail": Mail}`: a code that confirms deleting
the account, ten minutes, in place of any earlier one. Rust mails it,
kind `delete_code`. A trial is `trial_has_no_code` (422).

**`accounts/deletions/preview`** (sample). `{"user_id"} →
{"needing_an_admin": [Community], "deleted_with_account": [Community]}`:
what deleting the account would do to the user's communities, as
`accounts::deletions::preview` does: those they are the last admin of
with others still in, and those nobody else is in.

**`accounts/deletions/create`** (sample). Deletes the account, as
`accounts::deletions::create` does.

```json
{"user_id": "…", "code": "123456" | null, "locale": "en"}
→ {"mail": {"kind": "account_deleted", …} | null}
```

- A full user needs the code. A wrong one is `wrong_code`, and counts:
  the fifth deletes the code.
- A trial needs none, and goes outright, as its expiry would remove it.
  The answer has no mail.
- Everything of the user's is soft-deleted as an event in their name,
  so every device that pulled a row sees it go: each community nobody
  else is in, with its memberships and the files' links in it, a file
  with no link left deleted; their membership of every other one; and
  their user, named `"Deleted user"`, with no picture.
- A community keeps an admin: while the user is the last admin of one
  others are still in, the delete is `409 last_admin`, before the code
  is checked, so it is not used up.
- Their preferences go outright, and their staff row. The account gets
  `deleted_at`, so its tokens are answered `account_deleted`.
- The mail is in the language the account chose, read before the
  preferences go. Rust sends it, and deletes the pictures.

Specified, not in the sample: and the commerce and ops operations of
`backend-seam.md` §2.

### Sync

The bodies are core's `PushRequest`, `PullRequest`, `BackfillRequest`,
`PushResponse` and `Page`, with `actor_id` added. Their rules are in
[offline sync](offline-sync.md). Here is what the backend must do.

**`sync/push`** (sample).

```json
{"actor_id": "…", "events": [Event], "uploaded": ["<event id>", …]}
→ {"events": [Answer]}
```

- It applies the events in order, each in its own transaction, and
  answers every one.
- `uploaded` lists the file creates whose bytes Rust found in the
  bucket. A file create not in it, with no `content`, is rejected
  `file_not_uploaded` and writes nothing.
- A retried event, by its `id`, gets the answer it got the first time,
  with the row as it is now.
- An update merges field by field against `base_version` and `base`,
  as `sync::events::merge` does. A field someone else changed is a
  conflict, `{"yours": …, "server": …}`. The fields that merge apply.
- An event of a table the backend does not serve is rejected
  `unknown_table`.
- The sample serves `app_users`, `app_files`, `app_files_communities`
  and `accounts_preferences` here. Joining and leaving go through
  `memberships/*`.
- A user's own row takes an update of its `name`, merged as any
  update is. A create is `server_only`, a change to someone else's
  row `not_yours`.
- A preference follows `accounts::preferences::apply_in`: the last
  write wins, with no conflicts. A create of a key the user already
  has writes over that row, and the answer carries it, so the device
  drops its own.
- A trial's write past its limit ends the push with
  `trial_writes_full`. The events before it stay applied.

#### What the person must still be able to see

However well a backend resolves edits on its own, every answer to a
pushed event falls into one of three outcomes. The device must be able
to tell them apart:

| Outcome | Answer | On the device |
| --- | --- | --- |
| **Resolved.** Applied as sent, or merged by the backend's rules, a Commanded process included | `applied`, with the resulting row | The change is done. The row shows the result |
| **Needs the person.** The backend can't choose between the values | `conflict`, with `yours` and `server` per field | Kept as a conflict, with Reapply or Let go |
| **Refused, final.** The backend won't apply it, and retrying won't help | `rejected`, with a stable `reason`, and the server's row when the device should take it | Kept and marked refused, with the reason. Nothing retries it on its own. The person can choose Try again or Let go |

Better automatic resolution only moves events into the first outcome. It
never removes the other two.

- A backend that can resolve a case must still answer `conflict` when
  its rules don't settle it.
- It must answer `rejected` with a reason when a decision is final.
- It must never turn a refusal into a silent drop.
- A temporary failure, such as a timeout or the backend being
  unavailable, is a transport error, not `rejected`. The device then
  keeps the event pending and retries it.

The Rust device shows every rejection to the person, except a create
the server already has a row for. A refused create keeps its row and
holds back the events that wait with it. A refused update takes the
server's row and holds back nothing. See "Events" in
`docs/design/offline-sync.md`.

**`sync/pull`** (sample).

```json
{"actor_id": "…", "cursor": Cursor | null, "after": Continuation | null, "limit": 200}
→ Page
```

- One page is read in one snapshot: a `REPEATABLE READ READ ONLY`
  transaction.
- The first page's bound is the feed's head. A continuation keeps the
  bound it carries.
- A page holds the rows the actor sees with a version in
  `(after, bound]`. It takes the first ones from each table, merges them
  by version, and cuts at `limit`. `next` continues after the last row.
- Each row goes after its parents: a membership after its user and
  community, a file community row after its file and community. A
  parent is sent once a page.
- `cursor` is set on every page of an incremental pull. On a bootstrap
  (no cursor) it is set on the last page only. An intermediate page's
  cursor is its last row's version. The last page's cursor is the bound.
- `resync: true`, with no rows, answers a cursor or continuation from
  another feed, one below the floor, or one above the head.

The rows a user sees:

| Table | Visible to user U |
| --- | --- |
| `app_users` | U, and every live member of a community U is a live member of |
| `app_communities` | Public communities and those U is a live member of, except those of another user's trial; a trial user sees only their own. Beside those, a private one whose `made_private_global_sync_version` is after the cursor, with `name` empty and `settings` `{}`, which the device then prunes |
| `app_users_communities` | U's own, and every row of a community U is a live member of |
| `app_files` | Files with a live row in a community U is a live member of |
| `app_files_communities` | Every row of a community U is a live member of |

Deleted rows go out like any other, as tombstones.

**`sync/backfill`** (sample). `{"actor_id", "grant", "after",
"limit"}` → the same `Page`, of the live rows the grant grants, with
their parents. A grant is `{"kind": "membership", "community_id"}`, the
only kind, which grants the live rows of `app_files_communities` in the
community. The answer is `403 grant_missing` when the actor does not
hold the grant, a live membership of it, and `400 invalid` for a kind
the backend does not have. Its continuation is its own. It never
carries a `cursor`. See "Audience and grants" in `sync-modes.md`.

### Communities and memberships

**`communities/list`** (sample). `{"actor_id", "filter": {"name",
"membership", "offset", "limit"}} → {"total", "rows"}`, each row a
CommunityAndMembership, `{"community": Community, "membership":
Membership | null}`: a page of the communities the actor sees, by name,
with the actor's live membership or `null`, see
`docs/design/search.md`. `name` is contained in any case; `membership`
is `"all"`, or `"mine"` for those the actor is a live member of.

**`communities/create`** (sample). `{"actor_id", "name", "visibility",
"join_policy"} → Community`. Creates the community and the actor's
membership of it, as its admin, both published. `400 invalid` for a
blank name or one over 80 characters, and for a visibility and join
policy other than public with `open` or `request`, or private with
`invite`. A sign-up's own community is private and invite only.

A membership's `role` is a community role of `core/permissions.toml`,
which the backend reads too, see `docs/design/permissions.md`.

**`memberships/create`** (sample). `{"actor_id", "community_id"} →
Membership`. Joins, or revives a membership left before. It is
published. The role is `admin` for the community's first live member,
`member` otherwise, never the role a revived membership left with. A
community whose `join_policy` is not `"open"`, and which has a live
member, is `403 join_not_open`.

**`memberships/delete`** (sample). `{"actor_id", "community_id"} → {}`.
Leaves: it soft-deletes the membership, and publishes it. The actor's
file community rows stay. It is `403 permission_missing` when the
actor's role lacks `app:memberships:delete`, and `409 last_admin` for
the last admin while others remain.

**`invites/create`**, **`invites/list`**, **`invites/get_by_code`**,
**`invites/accept_by_code`**, **`invites/accept`**, **`invites/decline`**.
As `app::invites` does, see
`docs/design/communities-visibility-and-joining.md`. A new invite past
`invites_per_inviter` or `invites_per_email` is `429 limit_reached`.
Not in the sample.

**`join_requests/create`**, **`join_requests/list`**,
**`join_requests/cancel`**, **`join_requests/list_of_community`**,
**`join_requests/approve`**, **`join_requests/decline`**. As
`app::join_requests` does. A new request past
`join_requests_per_user_and_community` or `join_requests_per_user` is
`429 limit_reached`. Not in the sample.

**`memberships/list`**. `{"actor_id", "community_id"} →
[{"membership": Membership, "user": User}]`: the live members of a
community the actor is a member of, oldest first, else `404
not_found`. Not in the sample.

**`memberships/update`**. `{"actor_id", "id", "role"} → Membership`.
Gives a live membership another role. The actor's own takes
`app:memberships:update`, another's `app:memberships:update:community`,
else `403 permission_missing`. The last admin stays one: `409
last_admin`. A role the file lacks is `400 invalid`. Not in the sample.

Specified, not in the sample: `communities/update`, `delete`,
and the community rules for posts.

### Files

**`files/list`** (sample). `{"actor_id", "filter": FileFilter} → {"total",
"rows"}`, see `docs/design/search.md`.
The live files the actor sees in `filter.community_id`, a community
they are a live member of, newest first. The name match ignores
case. A content type matches by the type before any `;`. `total`
counts them all. Each file has its creator (`null` unless they are a
live member of one of the file's communities that the actor is in),
its communities among the actor's, `shown_as` and `"state": "synced"`.
`shown_as` comes from the type before any `;`: `text` for `text/plain`,
`pdf` for `application/pdf`, `image` for `image/*`, else `not_shown`.

**`files/get`** (sample). `{"actor_id", "id"} → FileWithState`, or
`not_found`.

**`files/create`** (sample). `{"actor_id", "file": FileNew, "uploaded": true} → File`.
The same rules as a pushed create: one community at least, each one
the actor is a live member of, and the bytes uploaded unless `content`
is set.

**`files/update`** (sample). `{"actor_id", "id", "name", "community_ids"} → File`.
Renames the file, and makes its communities among the actor's exactly
these.

**`files/delete`** (sample). `{"actor_id", "id"} → {}`. Takes the file
out of every community of the actor's. The file is deleted when those
were its last.

**`files/readable`** (sample). `{"actor_id", "id"} →
{"name", "content_type", "storage_key", "content"}`. What Rust needs to
sign a download, or to serve the content kept on the row. The storage
key is `files/<created_by_id>/<id>`.

**`files/storage_keys_list`** (sample). `{} → {"keys": […]}`. The keys
of every file row, deleted or not, for Rust's bucket sweep.

**`files/duplicates_list`** (sample). `{"actor_id", "sha256s": […]} →
[FileWithState]`: each as `files/get` answers it.

**`files_communities/create`** and **`files_communities/delete`**
(sample). `{"actor_id", "file_id", "community_id"} → FileCommunity`.
Puts the file in a community, or takes it out.

**`files_reactions/list`** (sample). `{"actor_id", "file_id"} →
{"rows": [{"reaction": FileReaction, "user": User | null}]}`: the
file's live reactions the actor sees, newest first, see
`reactions.md`. Rust keeps those of the community the page asked for,
and counts them.

**`files_reactions/create`** (sample). `{"actor_id", "file_id",
"community_id", "reaction": {"emoji"} | {"file"}} → FileReaction`.
Gives the reaction, or gives it again on the same row. Rust sends the
emoji as it is kept. A refusal is `invalid` with the reason, such as
`reaction_not_allowed`.

**`files_reactions/delete`** (sample). `{"actor_id", "id"} → {}`. Takes
the reaction back: the actor's own, or anyone's as an admin of its
community.

A pushed `app_files_reactions` event is applied as these are, and a
membership left or joined again takes its reactions with it.

### Feeds

See `feeds.md`. None is in the sample yet, which answers them `501
not_implemented`.

**`communities_feed/get`**. `{"actor_id", "community_id", "filter":
FeedFilter} → FeedPage`: a page of the community's feed for a live
member of it, newest first, its kinds merged and grouped as
`app::feeds::page` does. Not a member is `forbidden`.

**`personal_feed/get`**. `{"actor_id", "filter": FeedFilter} →
FeedPage`: a page of what others did with what the actor made.

**`feeds_viewed/get`**. `{"actor_id", "feed", "community_id"} →
FeedViewed | null`.

**`feeds_viewed/update`**. `{"actor_id", "feed", "community_id",
"viewed_until"} → FeedViewed`: moves the marker forward, never back.

A pushed `app_feeds_viewed` event keeps the later `viewed_until` and is
never a conflict, see `feeds_viewed::apply_in`. The sample rejects it
`unknown_table` until it serves the table.

### Updates

See `updates.md`. Axum holds the clients' streams; the backend, which
holds the change log, says what to send on them. Not in the sample yet,
which answers it `501 not_implemented`.

**`updates/list_after`**. `{"after": version | null, "limit"} →
{"updates": [{"user_id", "update": Update}], "last": version}`: the
updates of the changes after the version, each to its user, at most
`limit` changes, and the version of the last one read, else `after`.
`after` null asks where to start: no updates, and the head as `last`.
Axum asks again at once while there are more, and every half second
when there are none. An `Update` is `{"kind": "sync"}` for the user of
a row of an `own` table, or `{"kind": "notification", "feed":
"personal"}` for whose personal feed shows the row, never its own
maker, as `updates::ChangesReader` reads them.

Answered `not_implemented`, Axum logs it once and sends nothing: the
streams stay open and silent, and the clients read on their own
schedule.

### Notifications

See `notifications.md`. The push log and the email digest are not in
the protocol: they are the backend's own jobs, as its purge is. The
preferences `notifications_email` and `notifications_push` are served
with the others, by `accounts/preferences/*`. Not in the sample yet,
which answers these two `501 not_implemented`, and pushes and digests
nothing:

**`accounts/push_tokens/update`**. `{"actor_id", "sign_in_token",
"platform", "environment", "token"} → {}`: keeps the phone's token
under the app's sign-in, as `accounts::push_tokens::update` does.

**`accounts/unsubscribes/create`**. `{"token"} → {}`: turns off the
email digest of the person the token was made for, as
`accounts::unsubscribes::create` does. An unknown token is `not_found`.

## Conformance

The sample is checked by its own tests, against these rules, and by
the conformance suite, `core/src/app/files/conformance_tests.rs`: what a
device sees of sync, files and memberships, the same tests on the Rust
backend and against a remote one. That suite is what makes a second
backend trustworthy. How to run it is step 2 of `backend-seam.md`.
