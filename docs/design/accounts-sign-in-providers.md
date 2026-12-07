# Signing in with Apple, Google and GitHub

**Status: built 2026-12-06 and 2026-12-07 on `arc-Oauthlogins`,
phases 2 to 9, one commit each; tested against fake providers, not yet
against the real ones. What is left needs a person: see "Hands-on
checklist" at the end.** This is template work (`starter_pack`). Each decision
under "To decide" has a recommendation. It is **Open** until the user
agrees, then **Agreed** with the date. "Progress" at the end says
where the work stands, so a new session can continue from it.

## The request, as written

> Now that we have production builds on real domains, let's revisit
> and build oauth logins. Specifically we want Apple, Google, and
> Github. We want apps to be able to configure which specific ones are
> enabled or not.

## What this adds, in short

- Three buttons on `/accounts/sign-in`: "Continue with Apple",
  "Continue with Google", "Continue with GitHub". Each shows only when
  the server has that provider enabled.
- Each app enables the ones it wants per server, through
  `ServerSettings` keys. Each provider's credentials are secrets in
  the server's settings. A server with a provider enabled but missing
  its credentials refuses to start.
- A provider proves who the person is. The sign-in then finishes
  exactly as a code or a password does: same terms, same suspension
  check, same session or device code.
- The desktop and phone apps change nothing. They already sign in on
  the server's web pages, in the browser or the iPhone's sheet, and
  get back a device code. The provider buttons sit on those same
  pages.
- Signed in, the account page lists the ways the person logs in. They
  can connect a provider or disconnect one.

Not here, see "Later": native Sign in with Apple on the iPhone (the
system sheet without a web page), Android, more providers, pictures
from providers, Apple's server-to-server notifications.

## How sign-in works today, where it matters

Read `docs/design/accounts-sign-in.md` for all of it. The parts this
plan builds on:

- **One page, one finish.** `/accounts/sign-in` is the only sign-in
  page, for signing up and signing in. Every way in ends in
  `finish_proven_in` in `core/src/accounts.rs`. It records the terms
  (`TERMS_VERSION`), then `finish_in` refuses a suspended user and
  makes either a `session` token (the browser's cookie) or a
  `device_code` (for the app whose PKCE challenge started it). The
  design left this ready for providers ("OAuth later, what this leaves
  ready").
- **Devices sign in through the browser.** The app opens the sign-in
  page with `challenge`, plus `app_port` (desktop loopback) or
  `app_scheme` (iPhone sheet, `ASWebAuthenticationSession`). When the
  page has the device code it hands it back to the app. The sheet is
  ephemeral and shares no cookies with Safari.
- **Sign-up is the same flow.** An unknown email becomes an account
  when the server takes sign-ups (`accounts_sign_up`). The name comes
  from the email's part before the @, numbered when taken. A new
  account gets its first community at the last step
  (`open_account_in`).
- **Trial users** (web "guests") who sign in to an existing confirmed
  account leave the trial behind. One who signs up with a new address
  turns the trial into the account (`sign_up_trial_in`).
- **Not telling who has an account.** Every email and password
  failure answers the same.
- **Server settings** (`core/src/app/server_settings.rs`, read by
  `core/src/servers/settings.rs`): one field per feature, named for
  its app (`accounts_sign_up`, `accounts_sign_in_code`). The server
  reads them strictly at start. Devices and pages read them through
  `/api/servers/current/settings` (`svelte/src/lib/current_server.svelte.js`).
- **Secrets** are server settings listed in `axum/src/settings.rs`
  (`NAMES`, `SECRET_NAMES`), read by `axum/src/config/*.rs`, kept as
  `SecretString`. The Apple push key is the model: `APPLE_PUSH_KEY`,
  `APPLE_PUSH_KEY_ID`, `APPLE_PUSH_TEAM_ID`, signed with
  `jsonwebtoken`, which core already uses under `apple-push`.
- **The session cookie is `SameSite=Strict`** (`axum/src/user_auth.rs`).
  This matters for the callback, see "The callback and the Strict
  cookie".
- **A remote backend** (`docs/design/backend-seam.md`,
  `backend-protocol.md`) may hold the accounts, such as the Elixir one.
  Sign-in operations go to it as protocol operations
  (`accounts/sign_in_confirm`, and others).

## What each provider needs

Facts to confirm against each provider's current docs when building.
Each provider is registered once per server (per domain), by whoever
runs the app.

### Apple

- **Registration** (Apple Developer account): a **Services ID**, which
  is the web `client_id`. Its configuration lists the domain and the
  exact return URL. The return URL must be **HTTPS on a real domain**:
  no `localhost`, no IP address. Apple can therefore only be tried on
  a deployed server, which is why this waited for real domains. Also
  needed: a **Sign in with Apple key** (`.p8`) with its key id, and
  the team id.
- **Client secret**: not a fixed string. It is a JWT the server signs
  with the `.p8` key (ES256, `iss` team id, `sub` the Services ID,
  `aud` `https://appleid.apple.com`, up to six months). Made when
  needed, as the push key's token is.
- **The flow**: `https://appleid.apple.com/auth/authorize` with
  `scope=name email`. Asking for any scope requires
  `response_mode=form_post`: Apple returns with a **cross-site POST**
  to the callback, not a GET. That decides the state cookie's
  `SameSite`, see "The flow state".
- **What comes back**: an `id_token` (JWT) with `sub` (stable per
  team), `email`, `email_verified`, `is_private_email`. The person's
  **name comes only on the first authorization**, in a `user` form
  field beside the code. It never comes again, so it must be kept the
  first time.
- **Hide My Email**: the person may give a relay address
  (`…@privaterelay.appleid.com`). Mail to it reaches them only when
  the app's sending domain is registered with Apple ("Sign in with
  Apple for Email Communication", with SPF and DKIM). Otherwise sign-in
  codes, notifications and digests to that address bounce. This is a
  setup step for every app, not code.
- **Revoking on delete**: App Store rules require an app with Sign in
  with Apple and account deletion to revoke the person's Apple tokens
  when the account is deleted (`/auth/revoke`). Revoking needs a
  token, so the server keeps the **refresh token** from the first
  exchange. See decision 7.
- **App Store guideline 4.8**: an iPhone app that offers a third-party
  login (Google, GitHub) for the person's main account must also offer
  an equivalent private login, in practice Sign in with Apple. The
  emailed code is the app's own login and does not count. See
  decision 9.
- **In the iPhone's sheet**: Apple's web page works in
  `ASWebAuthenticationSession`. Whether it offers the device's Apple
  ID with Face ID or asks for the Apple ID password (the sheet is
  ephemeral) is to try on a phone. If it asks for the password, the
  native flow (see "Later") becomes worth doing sooner.

### Google

- **Registration** (Google Cloud console): an OAuth client of type
  "Web application", with its exact return URLs. `http://localhost`
  return URLs are allowed, so Google can be tried in `bin/dev`. Also
  an OAuth consent screen. `openid email profile` are non-sensitive
  scopes, so no security review. Published past "Testing" (which
  allows 100 test users), it needs the app's home page and privacy
  policy on a verified domain to show the app's name and logo.
- **The flow**: OpenID Connect, endpoints from
  `https://accounts.google.com/.well-known/openid-configuration`,
  `scope=openid email profile`, PKCE and `nonce` supported. It returns
  with a GET.
- **What comes back**: an `id_token` with `sub` (stable), `email`,
  `email_verified`, `name`, `picture`.
- **Web views**: Google refuses sign-in inside embedded web views
  (`disallowed_useragent`). The system browser and
  `ASWebAuthenticationSession` are allowed. The apps never sign in
  inside their own web view, so this holds as long as that stays true.

### GitHub

- **Registration** (GitHub settings, Developer settings): an **OAuth
  App**, with a client id, a client secret and **one** callback URL.
  The `redirect_uri` must sit under it. `http://localhost` works, so
  `bin/dev` can try it. (A GitHub App is the other kind. It allows
  several callback URLs, but its tokens expire and the setup is
  heavier, and nothing here needs it.)
- **The flow**: OAuth 2.0, not OpenID Connect. `scope=read:user
  user:email`. PKCE is supported (to confirm when building). Returns
  with a GET. The token is exchanged at
  `https://github.com/login/oauth/access_token` with `Accept:
  application/json`.
- **What comes back**: no `id_token`. The server calls
  `GET https://api.github.com/user` (numeric `id`, which is stable;
  `login`, which can change; `name`) and
  `GET https://api.github.com/user/emails` for the **primary,
  verified** address. A GitHub account with no verified email cannot
  sign in. The access token is used for these two calls only and is
  not kept.

## The design

### The flow, step by step

1. The person presses "Continue with Google" on `/accounts/sign-in`.
   The button is a link (a full-page navigation, not `fetch`) to
   `GET /api/accounts/sign-in/providers/google`, carrying the page's
   own `challenge`, `app_port` or `app_scheme` when it has them.
2. The server makes a random `state`, a PKCE verifier and a `nonce`.
   It keeps them, with the device's `challenge`, `app_port` or
   `app_scheme`, in a short-lived cookie (see "The flow state"). It
   then redirects (303) to the provider's authorize URL.
3. The person approves at the provider. The provider returns to
   `/api/accounts/sign-in/providers/google/callback` with `code` and
   `state`: a GET for Google and GitHub, a POST for Apple.
4. The server checks `state` against the cookie and deletes the
   cookie. It exchanges `code` with the PKCE verifier and the client
   secret, and reads the identity: `provider`, `subject`, `email`,
   `email_verified`, `name`. For Google and Apple it checks the
   `id_token`'s issuer, audience, expiry and `nonce`. For GitHub it
   calls the two API routes.
5. Core takes it from there: `accounts::identities::sign_in` for the
   browser's session, or `identities::sign_in_for_device` when the
   cookie had a device's challenge. It finds or makes the account (see "Which account a
   provider signs in to"), then calls `finish_proven_in` like every
   other way in.
6. The server ends the browser's part:
   - **Web**: it sets the session cookie and answers a small page that
     moves on to `/` (see "The callback and the Strict cookie").
   - **Device**: it moves on to the sign-in page's finished screen with
     the device code, which returns it to the app by the loopback or
     the scheme, as after a code today.
   - **Failure**: it moves on to `/accounts/sign-in?error=<kind>`, and
     the page shows a message ("Apple didn't share a verified email",
     "Sign-ups are closed on this server", "This sign-in expired, try
     again").

### The flow state

The server must remember `state`, the PKCE verifier, the `nonce` and
the device's details between steps 2 and 4, bound to the browser that
started (so a stranger can't finish someone else's sign-in, or log a
victim in to the attacker's account).

**Recommended: one short-lived cookie**, `HttpOnly`, `Secure`,
ten minutes, holding these values as JSON. This is the common
practice (Lucia/Arctic, Auth.js). It needs no table, no migration and
no key, and works with several server machines. The values are only
useful for this one flow, in this browser. Changing them only changes
the person's own flow.

- **`SameSite=None`**, because Apple returns with a cross-site POST. A
  `Lax` cookie would not be sent with it. `None` requires `Secure`,
  so in `bin/dev` over plain `http` the cookie is `Lax`. Apple can't
  be tried there anyway.
- Its name is per provider, so two tabs signing in with two providers
  don't overwrite each other.

The other options were weighed in decision 3.

### The callback and the Strict cookie

The session cookie is `SameSite=Strict`. After the provider, the
browser's navigation began on another site. Browsers then treat the
redirects that follow as cross-site, so the Strict cookie set by the
callback is **not sent** on a redirect to `/`. The person would
appear logged out until they click something.

**Recommended**: the callback answers `200` with a tiny HTML page
that sets the cookie and moves on to `/` itself (`<meta
http-equiv="refresh">`, no script needed). That navigation starts on
our own site, so the Strict cookie goes with it. Changing the session
cookie to `Lax` was also weighed and rejected: it loosens every route
for one flow.

### Which account a provider signs in to

The identity's `(provider, subject)` is the key, never the email. An
email can change at the provider, and an Apple relay email can be
turned off.

1. **The identity is known**: sign in its user. The account's email
   is left as it is, even when the provider's changed.
2. **Unknown identity, and a confirmed account has the provider's
   verified email**: connect the identity to that account and sign in
   (decision 4). Then mail the account "Google was connected to your
   account", so a surprise is noticed.
3. **Unknown identity, no confirmed account has the email**: a
   sign-up, when the server takes them. A new account, **confirmed at
   once** (the provider proved the email), its first community made,
   and the identity connected. An unconfirmed account left by an
   abandoned code sign-up with the same email gives way, as in
   `sign_up_trial_in`. When the server takes no sign-ups, the answer is
   "Sign-ups are closed on this server". It tells nothing the email
   path wouldn't, because the person proved they own the address.
4. **The provider's email is not verified** (or GitHub has no
   verified email): refused, "<Provider> didn't share a verified
   email". Rules 2 and 3 depend on the email being real.
5. **A suspension blocks the email**: refused as the email path
   refuses it (`suspensions.md`). A suspended user is refused by
   `finish_in`, as today.
6. **From a trial user's browser**: as `sign_in_from_trial`. Rule 1
   or 2 signs in to that account and leaves the trial. Rule 3 turns
   the trial into the account (`sign_up_trial_in`), so what the guest
   made is kept.

**The name** of a new account: the provider's name when it gives one
(Apple's first-time `user` field, Google's `name`, GitHub's `name`,
else its `login`), else the email's part before the @, as today. A
relay address would give a name like `x7f9k2c4`, which is the reason
for taking the provider's (decision 6).

**Keep me logged in**: a provider sign-in always keeps the person
logged in, the 60-day cookie. The passkey plan agreed this for
one-tap ways in (`docs/suggestions/sign-in.md`).

**Terms**: the line at the foot of the sign-in page covers every way
in, and `finish_proven_in` records `TERMS_VERSION`.

### The data

A new server-only table. It is not synced, like `accounts_users`.
Being a migration, it is asked for first (decision 5).

`accounts_users_identities`:

| column | for |
| --- | --- |
| `id` | uuid v7 |
| `user_id` | the account, deleted with it |
| `provider` | `apple`, `google` or `github`, validated in Rust |
| `subject` | the provider's stable user id |
| `email` | the provider's email when connected, shown on the account page |
| `refresh_token` | Apple's, for revoking; null for the others (decision 7) |
| `inserted_at`, `last_signed_in_at` | shown on the account page |

Unique on `(provider, subject)`. Indexed on `user_id`. Whether one
account may have two identities of one provider (two GitHub accounts)
is in decision 8.

`core/src/data/accounts_users_identities/` holds the schema, the
`Accepted*` row and its reads and writes. `core/src/accounts/identities.rs`
holds the account page's list, connect and disconnect.

### The code, by crate

- **Core**
  - `core/src/accounts/identities.rs`: `sign_in` (its `SignUp` is
    `Enabled`, `Disabled` or `FromTrial`) and `sign_in_for_device`,
    taking a `ProviderIdentity { provider, subject, email,
    email_verified, name, refresh_token }`; `list`, `connect` and
    `delete` for the account page. Tested with no network: tests hand
    it identities directly.
  - `core/src/services/sign_in_providers.rs` and one file per provider
    (`apple.rs`, `google.rs`, `github.rs`), behind a new feature
    `sign-in-providers`: the authorize URL, the code exchange, the
    identity read, Apple's revoke. `SignInProviders` holds the ones
    with credentials, on `Deployment`. Each provider's endpoints can be
    changed (`with_endpoints`), so the web server's tests point them at
    a fake provider on this machine; `test_keys` signs their
    `id_token`s.
  - `core/src/app/server_settings.rs`: three keys, see "Configuring
    which providers an app offers".
  - `core/src/accounts/deletions.rs`: delete identities with the
    account. Revoke Apple's token, logging a failure without blocking
    the delete.
- **Axum**
  - `axum/src/config/sign_in_providers.rs`: reads the credentials and
    refuses to start when an enabled provider lacks one.
  - `axum/src/accounts/identities.rs`, at the path of the core module:
    the start and callback routes, the flow cookie, the hand-off page.
  - `axum/src/settings.rs`: the new names and secret names.
  - The accounts routes' per-IP rate limit covers the new routes.
- **Svelte**
  - `AccountsSignInPage.svelte`: the buttons, from
    `currentServer` settings, and the `error` query's message.
  - The account page: "Ways to log in", see below.
  - Every word through ttag.
- **Tauri**: nothing for sign-in. The account page's connect needs a
  look, since in the app it opens the browser (see Phase 5).
- **Remote backend**: protocol operations `accounts/identities/sign_in`,
  `list`, `connect` and `delete` (Rust does the provider exchange; the
  backend finds or makes the account and records the identity). Until a backend has them
  it answers 501, and the server says plainly that this way in is not
  available. No fallback.

### Configuring which providers an app offers

Two layers, both per server:

- **Enabled**: `ServerSettings` keys, one per provider, following the
  existing naming: `accounts_sign_in_apple`, `accounts_sign_in_google`,
  `accounts_sign_in_github`. **Off by default**, since each needs
  credentials. Turned on in the server's `SERVER_SETTINGS` (or the
  settings file's `server_settings` table). The pages show only the
  enabled ones. The server refuses the routes of the others (404).
- **Credentials**: secrets in the server's settings:
  - `SIGN_IN_APPLE_CLIENT_ID` (the Services ID), `SIGN_IN_APPLE_TEAM_ID`,
    `SIGN_IN_APPLE_KEY_ID`, `SIGN_IN_APPLE_PRIVATE_KEY` (secret)
  - `SIGN_IN_GOOGLE_CLIENT_ID`, `SIGN_IN_GOOGLE_CLIENT_SECRET` (secret)
  - `SIGN_IN_GITHUB_CLIENT_ID`, `SIGN_IN_GITHUB_CLIENT_SECRET` (secret)

  Return URLs are `SERVER_URL` plus the callback path, so they are not
  settings. The README lists each one to register.

At start, `parse_strict`'s checks gain: a provider enabled without its
credentials stops the server, naming the missing setting. The settings
are checked in core; whether the credentials are present is known in
axum, so axum does that check. A provider's credentials present but
the key off is fine (staged). Both layers are per server, so a second
server of the same app (`multi-server.md`) registers its own
providers. Its pages and devices show what that server offers.

Order on the page is fixed: Apple, Google, GitHub. Apple's guidelines
ask that its button be no less prominent than others.

### The pages

`/accounts/sign-in`, following mockup L2 agreed 2026-11-22
(`docs/suggestions/sign-in.md`, "Where it sits"): after "Use my
password", an "or" rule, then a full-width button per enabled
provider, each with the provider's logo. Then the terms line, last.
When no provider is enabled the page is as today.

- The labels are "Continue with Apple", "Continue with Google" and
  "Continue with GitHub". Apple allows only "Sign in", "Sign up" or
  "Continue" with Apple. "Continue" also fits a page that does both.
- The logos follow each provider's brand rules (Apple's HIG button
  styles, Google's branding guidelines). They are SVGs. Where they go
  is decision 10, since it touches the core components.
- A device's sign-in page (with `challenge`) shows the same buttons.
  The links carry the device's query.
- On the code step and the password step, the buttons are not
  shown. They belong to the first screen only.

**The account page**, "Ways to log in": "Email code" (always, when
the server allows codes), "Password" (set or not, with its existing
link), and each enabled provider, connected (with its email and
"Disconnect") or not ("Connect"). Connect runs the same flow while
signed in and attaches the identity to the current account. It is
refused when the identity already belongs to another account ("That
Google account is connected to another account"). Disconnect needs a
`ConfirmDialog`. The emailed code always remains, so nobody is locked
out. On a password-only server (`accounts_sign_in_code` off),
disconnecting the last provider of an account with no password is
refused.

## To decide

Each has a recommendation. Items 1 to 11 were agreed as recommended
on 2026-12-06, with the migration (5) and the library (1) approved.

1. **Library or our own client.** *Agreed 2026-12-06, as recommended;
   changed when building, see the note below.* AGENTS.md asks before
   writing our own.
   - **Recommended: the `openidconnect` crate** (it includes the
     `oauth2` crate) for Apple and Google: discovery, PKCE, `nonce`,
     `id_token` checks with the provider's keys. Its `oauth2` part for
     GitHub. Both use `reqwest` 0.12, which core already has. Apple
     needs its quirks handled around it: form_post, the JWT client
     secret, the `user` field, `email_verified` sent as a string.
   - Our own, on `reqwest` and `jsonwebtoken`, which core already has.
     Three providers, about five HTTP calls in all. Less code to pull
     in, but we write the `id_token` checks ourselves.
   - Checked with `cargo audit` either way.
   - **Note, 2026-12-06, building phase 3**: `openidconnect` 4.1
     depends on the `rsa` crate, whose advisory RUSTSEC-2023-0071 has
     no fixed version, so `cargo audit` fails with it. The repository
     adds no advisory ignores (`dependency-security.md`). So the
     `oauth2` crate alone (5.0, which `openidconnect` is built on, no
     `rsa`) does the authorize URL, PKCE and the code exchange, and
     `jsonwebtoken` 12, already in core for Apple's pushes, checks the
     `id_token`s against the provider's published keys
     (`services::sign_in_providers::checked_claims`). To revisit if
     `openidconnect` drops `rsa`.
2. **Route paths.** *Agreed 2026-12-06, as recommended.* They are registered with every provider,
   so they are hard to change later.
   **Recommended**: `/api/accounts/sign-in/providers/{provider}` and
   `/api/accounts/sign-in/providers/{provider}/callback`, under the
   existing sign-in routes, resource first.
   Shorter: `/api/accounts/sign-in/{provider}`, but a provider named
   like an existing step (`code`, `password`, `confirm`) would collide.
3. **Where the flow state lives.** *Agreed 2026-12-06, as recommended.*
   **Recommended**: one cookie per flow, as in "The flow state".
   Others: a row in `accounts_tokens` (a migration on a framework
   table, a row per abandoned attempt for the purge to clear; it binds
   to the browser only with a cookie anyway); an encrypted cookie
   (`axum-extra`'s private jar, which needs a new server key to manage
   and rotate, and protects values that only matter in this browser).
4. **Connecting by email.** *Agreed 2026-12-06, as recommended.* When a provider's verified email
   matches a confirmed account:
   - **Recommended: connect at once and sign in**, and mail the
     account that the provider was connected. Supabase and Clerk do
     this. It trusts the provider's `email_verified`, which Apple,
     Google and GitHub's verified emails earn.
   - Ask for proof first: mail a code to the account ("Is this you?
     Enter the code to connect Google") and connect when it matches.
     It is safer against a provider that verifies email badly. It
     costs one code, once per provider, and reuses the code step.
   - Refuse, and tell the person to log in and connect from the
     account page (Auth.js's default). Safest, and the most confusing.
5. **The table.** *Agreed 2026-12-06, as recommended.* A migration, asked for here. The name
   `accounts_users_identities` follows `accounts_users_roles` and
   `accounts_users_product_grants`. Columns as in "The data".
6. **A new account's name.** *Agreed 2026-12-06, as recommended.*
   **Recommended**: the provider's name when given, else the email's
   part before the @. Numbered when taken, as today. The other way:
   the email always, as for codes, which gives relay addresses names
   like `x7f9k2c4`.
7. **Apple's refresh token, for revoking.** *Agreed 2026-12-06, as recommended.* Revoking on delete
   is an App Store requirement and needs a token.
   **Recommended**: keep Apple's refresh token in the identity row, in
   the clear, in the server-only table. It proves the person's Apple
   ID to this app and nothing more: no data, no access elsewhere.
   Other way: encrypt it with a new server key, safer if the database
   leaks but another secret to keep and rotate.
8. **Two identities of one provider on an account** (two GitHub
   accounts). *Agreed 2026-12-06, as recommended.* **Recommended**: allowed. The table's key is
   `(provider, subject)` either way, and refusing it is a rule to
   write. Showing more than one per provider on the account page is
   already the list's shape.
9. **Apple's rule on the iPhone** (guideline 4.8). *Agreed 2026-12-06, as recommended.*
   **Recommended**: documentation only. The README and changelog say
   that an app shipping to the App Store with Google or GitHub enabled
   needs Apple enabled too, and the server logs a warning at start
   when Google or GitHub is on without Apple. Not a refusal, since a
   web-only server doesn't need Apple. Other way: in the iPhone's
   sheet (the page has `app_scheme`), show Google and GitHub only when
   Apple is enabled.
10. **The provider buttons, as components.** *Agreed 2026-12-06, as recommended.* AGENTS.md asks
    before a new atom or a new option on one.
    **Recommended**: a `variant` on `Button` for the provider style
    (Apple black or white, the others outlined), and the logos as
    names in `Icon`. One component in `svelte/src/accounts/components/`
    composes them for the sign-in and account pages. The other way: a
    `ProviderButton` component in `lib/components/`.
11. **The callback hand-off.** *Agreed 2026-12-06, as recommended.* **Recommended**: a `200` page
    with a meta refresh, as in "The callback and the Strict cookie".
12. **Which domain and app to try it on first.** *Agreed 2026-12-06:
    `https://starter-pack.fly.dev`*, see "Trying it on
    starter-pack.fly.dev". The user registers the provider apps in
    each console, following the steps there. Anything run with `fly`
    is asked for first.

## Trying it on starter-pack.fly.dev

The template's deployment is HTTPS on its own host, which is all the
three providers need. The return URLs to register are:

- `https://starter-pack.fly.dev/api/accounts/sign-in/providers/apple/callback`
- `https://starter-pack.fly.dev/api/accounts/sign-in/providers/google/callback`
- `https://starter-pack.fly.dev/api/accounts/sign-in/providers/github/callback`

And for `bin/dev`, on its port, `http://localhost:<port>/…` the same
paths, for Google and GitHub only.

- **GitHub**: two OAuth Apps, one per callback, since an OAuth App has
  one callback URL. "Starter Pack" with the fly.dev callback, and
  "Starter Pack (dev)" with the `localhost` one. Each has its own
  client id and secret.
- **Google**: one OAuth client of type "Web application" can list both
  return URLs. The consent screen stays in "Testing", with the
  user's own Google accounts added as test users. Publishing is for a
  real app on its own domain.
- **Apple**: an App ID with Sign in with Apple enabled (the app's,
  `com.starterpack.app`), a Services ID for the web (such as
  `com.starterpack.app.web`) configured with the domain
  `starter-pack.fly.dev` and the Apple return URL, and a key with Sign
  in with Apple enabled (the `.p8`, downloadable once, and its key
  id). Apple no longer asks for a file on the domain to verify it.
  - **To check first**: `fly.dev` is on the Public Suffix List, like
    `vercel.app` and `herokuapp.com`. Nothing found says Apple refuses
    such hosts, and nothing says it accepts them. If the Services ID
    refuses the domain, or the sign-in answers "Invalid web redirect
    url", Apple waits for a domain of our own (a `CNAME` to
    `starter-pack.fly.dev`, `fly certs add`, `SERVER_URL`), and GitHub
    and Google go ahead on fly.dev.
  - **Hide My Email** can't deliver yet: Apple relays only from a
    sending domain registered with it, and `MAIL_FROM` is Resend's
    test sender. Choose "Share My Email" while trying it. A relay
    address still signs in; only its mail fails.
- **Secrets**: `fly secrets set --stage` for the client secrets and
  the `.p8`, the non-secret ids and `SERVER_SETTINGS` in `fly.toml`,
  then a deploy. Each is asked for first, and the user may run them.

## Phases

Each phase is small and verified on its own (`bin/lint`, the tests),
and committed by the user. Each phase updates "Progress" below.

1. **Decide.** The user answers "To decide". The agreed ones are
   marked with the date.
2. **Core, no network.** The migration (both databases), the data
   module, `ProviderIdentity`, `identities::sign_in` with its
   device and trial forms, the rules in "Which account a provider
   signs in to", the "connected" email, delete with the account. Tests
   on both databases for each rule.
3. **Providers and routes, GitHub first.** The `sign-in-providers`
   feature, the providers with changeable endpoints, the settings keys and
   their start check, the credentials config, the start and callback
   routes, the flow cookie, the hand-off page. Axum tests through a
   fake provider server: a happy path, a wrong `state`, a missing
   cookie, an unverified email, sign-ups closed. Then GitHub for real
   in `bin/dev` with an OAuth App on `localhost`.
4. **The sign-in page.** The buttons, the errors, the device's query
   carried through. Checked in a browser on the web, then the desktop
   app's loopback.
5. **Google.** The OpenID Connect pieces (`nonce`, `id_token`). Tried
   in `bin/dev`, then on the deployed domain, the desktop app and the
   iPhone's sheet.
6. **Apple.** The JWT client secret, form_post and its `SameSite=None`
   cookie, the first-time name, the refresh token, revoke on delete.
   Tried only on the deployed domain: web, desktop, iPhone sheet.
   This settles whether the sheet asks for the Apple ID password.
7. **The account page.** "Ways to log in", connect and disconnect,
   Apple's revoke on disconnect.
8. **Remote backend.** The protocol operations in
   `backend-protocol.md`, and the Elixir backend's side.
9. **Docs and the template.** The README's per-provider setup
   (consoles, return URLs, secrets, Apple's email relay
   registration), `docs/design/accounts-sign-in.md` pointing here,
   `docs/suggestions/sign-in.md` item 3 marked done, a
   `FRAMEWORK_CHANGELOG.md` entry whose **What an app does** says how
   to enable each provider. Then `cargo run -p framework_check -- lock`
   last.

GitHub goes first because it is the simplest (no OpenID Connect,
works on `localhost`) and exercises the whole shared path. Apple goes
last among the providers because it can only run deployed.

## Risks and edge cases

- **Losing the relay email**: a person who turns off Apple's relay
  for the app has an account email that no longer delivers. They
  still sign in with Apple (the `subject` is the key), but codes and
  notifications don't arrive. Apple's server notifications
  (`email-disabled`) could flag this later.
- **Two accounts for one person**: someone who signed up with a code
  at their real email, then uses Apple with Hide My Email, gets a
  second account, since the emails differ. They can avoid it by
  connecting Apple from the account page first. Merging accounts is
  not planned.
- **An email changed at the provider** does not change the account's
  email. The account page shows the provider's email at the time of
  connecting.
- **Login CSRF**: the `state` must match the flow cookie, so a
  callback the browser didn't start is refused.
- **A device code in the URL**: after a device's provider sign-in, the
  device code passes through the browser's address bar. PKCE makes it
  useless without the app's verifier, as for the code typed today.
- **Abandoned flows** leave only an expiring cookie. Nothing to purge.
- **Rate limits**: the per-IP limit on the accounts routes covers the
  start route, so nobody can make the server call a provider in a
  loop. The callback also calls out, once per valid `state`.
- **A provider is down**: the callback fails with "Couldn't reach
  Google, try again or use your email". The code way in is always
  there.
- **Embedded web views**: if an app ever opens the sign-in page in its
  own web view instead of the browser or the sheet, Google refuses it.
  Keep sign-in in the browser.

## Later

Written to `docs/suggestions/sign-in.md` when this is built:

- **Native Sign in with Apple on the iPhone** (`ASAuthorizationController`):
  the system sheet with Face ID and no web page. It needs a Tauri
  plugin, a server route that takes Apple's identity token with the
  bundle id as its audience, and the Sign in with Apple capability in
  the app. Sooner if the web flow in the sheet asks for the password.
- **Apple's server-to-server notifications**: email disabled or
  enabled, consent revoked, account deleted.
- **Pictures**: Google's and GitHub's picture as the new account's
  avatar.
- **More providers** (Microsoft, GitLab, generic OpenID Connect for a
  company's own sign-in): one more file under
  `services/sign_in_providers/` and one settings key each.
- **Android**: the Custom Tab sheet, `docs/suggestions/sign-in.md`
  item 5.

## Progress

- **2026-12-06**: plan written. All twelve decisions agreed the same
  day, the migration and `openidconnect` approved; the first deployed
  tries on `starter-pack.fly.dev`. Phase 1 done.
- **2026-12-06, phase 2 done**: the migration
  (`20261206000000_accounts_users_identities_create.sql`), the data
  module `core/src/data/accounts_users_identities/`, and
  `core/src/accounts/identities.rs` (not `accounts.rs`, which is long
  already): `sign_in` (with `SignUp::Enabled`, `Disabled` or
  `FromTrial`), `sign_in_for_device`, `list`, `connect`, `delete`, and
  `delete_of_user_in`, called by an account's delete. The
  `identity_connected` mail (`mails.rs`, Spanish too). New
  `AccountError` variants with their HTTP statuses. The remote
  backend's calls, `accounts/identities/*`, are written in Rust and
  documented in `backend-protocol.md`; the Elixir side is phase 8.
  Eight tests, on SQLite and PostgreSQL.
- **2026-12-06, phase 3 done, but for trying GitHub for real**: the
  `sign-in-providers` feature in core with `oauth2` and `jsonwebtoken`
  (not `openidconnect`, see decision 1's note), the three providers in
  `core/src/services/sign_in_providers/`, `SignInProviders` on
  `Deployment`, the three settings keys
  (`ServerSettings::accounts_sign_in_providers` lists the enabled
  ones), the credentials in `axum/src/config/sign_in_providers.rs`
  with its start checks, and the routes in
  `axum/src/accounts/identities.rs`. The callback hands off to
  `/accounts/sign-in?signed_in=1` (the page then goes on as after a
  code), `/accounts/sign-in?device_code=…` with the device's query, or
  `/accounts/sign-in?provider=…&sign_in_error=…`, one of `expired`,
  `cancelled`, `email_not_verified`, `sign_ups_closed`, `suspended`,
  `identity_taken`, `failed`; connect goes to
  `/accounts/current/identities?connected=…` (phase 7's page). Apple's revoke on an account's delete is built (from phase 6).
  Tests in `axum/src/tests/accounts_identities.rs` drive the real
  routes against fake providers on this machine, every provider and
  every failure. Not done, needing a person: an OAuth App on GitHub
  and a try in `bin/dev`.
- **2026-12-06, phase 4 done**: the sign-in page shows "or" and a
  full-width outlined button per enabled provider under "Use my
  password" (hidden once "Use my password" is chosen),
  `svelte/src/accounts/components/AccountsProviderButtons.svelte`; the
  link is `accountsSignInProviderUrl` in `routes.js`, with
  `target="_self"` since the router takes over same-site links
  otherwise. The page reads `?signed_in=1` (moves on as after a code,
  showing "Logging in…"), `?device_code=` (the device's code screen)
  and `?sign_in_error=` (`svelte/src/accounts/sign_in_providers.js`
  has the messages). Decision 10 as built: `Button` gained an
  `outline` variant, used for all three (Apple's and Google's rules
  both allow a white button with a border), and `Icon` draws
  `logo-apple`, `logo-google` (its four colors) and `logo-github` from
  `svelte/src/lib/components/logos.js`. Spanish translations added.
  Checked in headless Chrome against a local server with Google and
  GitHub enabled (placeholder credentials): the buttons, an error, the
  device's code; the start routes answer 303 to the providers with
  PKCE and the state. Next: phase 5, Google, which needs its OAuth
  client; then phase 7 can go ahead without a person.
- **2026-12-07, phase 7 done**: "Ways to log in" at
  `/accounts/current/identities`
  (`svelte/src/accounts/current/identities/AccountsCurrentIdentitiesIndexPage.svelte`),
  linked from the Account page: the emailed code (when the server
  takes codes), the password (Change or Create), and each provider
  enabled or connected, with Disconnect (a `ConfirmDialog`) or Connect.
  `?connected=` shows a success alert, `?sign_in_error=` the message.
  Routes `GET /api/accounts/current/identities` and
  `DELETE /api/accounts/current/identities/{id}` (which revokes
  Apple's); Tauri commands `accounts_identities_list` and
  `accounts_identities_delete`, through `identities::list_on_device`
  and `delete_on_device`. Connect is the web's only:
  `accountsIdentitiesConnect` loads the start route with
  `connect=true` on the web, and in the app answers "Connect a new way
  to log in on the website", since the browser it would open is not
  signed in (an idea for later in `docs/suggestions/sign-in.md`).
  Checked in headless Chrome, signed in, against a local server: the
  list, the alert, the dialog, and Connect landing on GitHub's page.
  Next: phase 8, the Elixir backend's side.
- **2026-12-07, phase 8 done**: the Elixir backend answers
  `accounts/identities/sign_in`, `list`, `connect` and `delete`
  (`core_elixir/lib/core/accounts/identities.ex`, its data module
  `lib/core/data/accounts_users_identities.ex`, `IdentitiesController`),
  with the error codes `sign_ups_closed`, `provider_email_not_verified`,
  `identity_taken`, `identity_needs_account`, `identity_last_way_in`;
  its account delete deletes the identities. The table comes from the
  Rust migration, as every table does there. Five ExUnit tests; the
  whole suite passes. **Known gap**: over a remote backend, an account's
  delete does not revoke Apple's sign-in, since the backend keeps the
  refresh token and the delete operation answers none. To fix if an
  app ships Apple over a remote backend: the delete answers the
  identities to revoke, with their tokens, for Rust to revoke. The
  Elixir backend has no suspensions yet, so it does not refuse a
  suspended person's provider sign-in, as it does not for codes.
  Next: phase 9, the README and the changelog.
- **2026-12-07, phase 9 done**: the README's "Who the user is" names
  the providers, and "Logging in with Apple, Google and GitHub", under
  Fly.io, gives each console's steps, the secrets and the setting. The
  changelog entry is complete. Phases 5 and 6 (Google and Apple) are
  built and tested against fakes; what they still need is the hands-on
  part below.

## Hands-on checklist

What the build could not do without a person, in order. Each `fly`
command is asked for first.

1. **GitHub in `bin/dev`.** Register an OAuth App with the callback
   `http://localhost:<bin/dev's port>/api/accounts/sign-in/providers/github/callback`.
   Run `bin/dev` with `SIGN_IN_GITHUB_CLIENT_ID`,
   `SIGN_IN_GITHUB_CLIENT_SECRET` and
   `SERVER_SETTINGS='{"accounts_sign_in_github": true}'`. Try: sign up
   with GitHub; log out and in again; Ways to log in shows it;
   Disconnect; Connect again; the desktop app's Sign in through GitHub
   (the loopback return).
2. **Google in `bin/dev`.** A Web application client with the
   `localhost` return URL, the consent screen in Testing with your
   accounts as test users. The same tries, and a Google account whose
   email matches an existing account (connects, and the account gets
   the "Google was connected" email in the log).
3. **On `starter-pack.fly.dev`.** A second GitHub OAuth App for the
   fly.dev callback, Google's fly.dev return URL, and Apple's Services
   ID, key and team id. Secrets staged, `SERVER_SETTINGS` in
   `fly.toml`, deploy. If the Services ID refuses the `fly.dev` domain,
   or Apple answers "Invalid web redirect url", Apple waits for a
   domain of our own.
4. **Apple on fly.dev.** Web: the first sign-in brings the name;
   "Share My Email" while the mail domain isn't registered with Apple.
   Then the desktop app, and the iPhone's sign-in sheet: note whether
   the sheet offers Face ID or asks for the Apple ID password (which
   decides whether native Sign in with Apple comes sooner). Delete a
   test account signed up with Apple and check, at
   appleid.apple.com, Sign in with Apple, that the app is gone (the
   revoke).
5. **Spot checks**: a GitHub account with no verified email answers
   "didn't share a verified email"; `accounts_sign_up` off answers
   "takes no new sign-ups" for a new person and still signs in a
   connected one; cancelling at the provider comes back with
   "cancelled".

Things noticed while building, to look at during the checks:

- The provider buttons use `Button`'s new `outline` variant for all
  three. Apple's and Google's rules allow a white button with a
  border; check them in the dark theme, where daisyUI's outline button
  is dark.
- The Google "G" and the Apple and GitHub marks are hand-copied SVG
  paths (`svelte/src/lib/components/logos.js`); they render right in
  Chrome, worth comparing against the providers' own assets.
- Each Apple or Google sign-in fetches the provider's keys; no cache
  yet (`docs/suggestions/sign-in.md`).
