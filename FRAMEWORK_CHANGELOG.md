# Framework changelog

What the template changed that an app built from it should know about,
newest first: what an app must change to keep working, and what it can
now turn on. The template's version is its commit; there are no
releases. A change that asks nothing of an app and gives it nothing new
is not listed: `bin/framework update` merges it. See
`docs/design/template-and-apps.md`.

`bin/framework update` prints the entries a merge brings in. Read each
one and do the steps under **What an app does** that apply to the app:
**Required** steps keep it working, **Optional** ones are for an app
that wants the new thing. Say in the summary which were done and which
were skipped, and why.

Each entry: the date and a title, the commits, **What changed**, and
**What an app does**, "Nothing" when nothing. In the template, add one
in the commit that makes such a change, naming the earlier commits it
completes.

## 2027-01-02: A switch for the header's sync menu

Commits: this one.

- **What changed**. `svelte/src/lib/layouts/app_header.js` is a new
  seam with `SYNC_MENU_ENABLED`, true in the template. When false, the
  header has no sync status (`SyncMenu`), for an app with no offline
  mode, whose server is the source of truth. A deleted account is still
  handled, by `AppLayout.svelte`.
- **What an app does**.
  - Optional: set `SYNC_MENU_ENABLED` to false to hide the sync menu.
  - Required, only for an app with a `[[divergence]]` for
    `svelte/src/lib/layouts/AppHeader.svelte` that removes `SyncMenu`:
    set `SYNC_MENU_ENABLED` to false instead. Then restore
    `AppHeader.svelte` to the template's, and remove its
    `[[divergence]]` unless it changes the header in other ways.

## 2027-01-02: The header's own items are two seams

Commits: 39434cf and this one.

- **What changed**.
  - `svelte/src/lib/layouts/AppHeaderStart.svelte` and
    `AppHeaderEnd.svelte` are new seams, empty in the template.
    `AppHeader.svelte` shows the first after Back and Forward, and the
    second just left of the person's menu. See "App navigation" in
    `docs/design/template-and-apps.md`.
  - 39434cf: a sync that finds the account deleted elsewhere is handled
    by `AppLayout.svelte`, not `SyncMenu.svelte`. The device's accounts
    open, saying so, even in an app whose header has no sync menu.
- **What an app does**.
  - Required, only for an app with a `[[divergence]]` for
    `svelte/src/lib/layouts/AppHeader.svelte` that adds items of its
    own: move them into `AppHeaderStart.svelte` or `AppHeaderEnd.svelte`,
    with their conditions, such as `{#if currentUser.value}`. Then
    restore `AppHeader.svelte` to the template's, and remove its
    `[[divergence]]` unless it changes the header in other ways.
  - Required, only for an app with a `[[divergence]]` for
    `svelte/src/lib/layouts/SyncMenu.svelte` or `AppLayout.svelte`:
    check that a deleted account is still handled once, in
    `AppLayout.svelte`.

## 2026-12-20: Community settings keys of an app's own compile

Commits: this one.

- **What changed**. A test in `core/src/app/reactions.rs` built
  `CommunitySettings` with only the template's keys, so an app that
  added a key of its own to `core/src/app/community_settings.rs` no
  longer compiled its tests. It now fills the rest with
  `..CommunitySettings::default()`.
- **What an app does**.
  - Required, only for an app that made the same change: remove its
    `[[divergence]]` for `core/src/app/reactions.rs` from
    `framework.toml`.

## 2026-12-07: Logging in with Apple, Google and GitHub

Commits: 4a47abc, 469ef29, 5ad578a, dce5522, 551a97e and this one.

- **What changed**. Logging in with another service's account, see
  `docs/design/accounts-sign-in-providers.md`.
  - A new server-only table, `accounts_users_identities`, and
    `app_core::accounts::identities`: an identity a provider proved
    signs in to its account, connects to the confirmed account with
    its verified email (mailing it, a new `identity_connected` mail),
    or signs up, confirmed at once. An account's delete deletes its
    identities, and revokes Apple's.
  - The providers' clients, `app_core::services::sign_in_providers`,
    behind core's new `sign-in-providers` feature, which the web server
    turns on; `Deployment::sign_in_providers`.
  - Three server settings keys, off by default:
    `accounts_sign_in_apple`, `accounts_sign_in_google`,
    `accounts_sign_in_github`; each needs its credentials,
    `SIGN_IN_APPLE_*`, `SIGN_IN_GOOGLE_*`, `SIGN_IN_GITHUB_*`, or the
    server won't start.
  - Routes: `GET /api/accounts/sign-in/providers/{provider}` and its
    `/callback`, GET and POST.
  - Four new remote backend operations, `accounts/identities/*`, see
    `docs/design/backend-protocol.md`, and the Elixir backend's
    answers to them.
  - The sign-in page shows a "Continue with …" button for each enabled
    provider, and reads the provider's return (`signed_in`,
    `device_code`, `sign_in_error`). `Button` has an `outline`
    variant, and `Icon` draws `logo-apple`, `logo-google` and
    `logo-github`.
  - "Ways to log in", `/accounts/current/identities`, linked from the
    Account page: the code, the password, and each provider connected
    or not, with Connect (on the web) and Disconnect. Routes
    `GET /api/accounts/current/identities` and
    `DELETE /api/accounts/current/identities/{id}`, Tauri commands
    `accounts_identities_list` and `accounts_identities_delete`.
- **What an app does**.
  - Required, only for an app with a remote backend of its own (not
    `core_elixir`): answer the four `accounts/identities/*` operations
    before enabling a provider; until then they answer
    `not_implemented`, and nothing calls them while every provider is
    off. An app on `core_elixir` merges them.
  - Required, only for an app with its own `core/translations/<locale>.po`
    beyond `es`: translate the two new messages of `identity_connected`
    (`pnpm translations:update` in `svelte/`).
  - Required, only for an app whose tests list every key of
    `ServerSettings` (as `axum/src/tests/servers.rs` does): add the
    three new keys.
  - Optional: to offer a provider, register it (see the design's
    "What each provider needs" and "Trying it on starter-pack.fly.dev"),
    set its `SIGN_IN_*` secrets, and turn on its key in
    `SERVER_SETTINGS`.
  - Required, only for an app with a `[[divergence]]` for
    `svelte/src/accounts/AccountsSignInPage.svelte`,
    `svelte/src/accounts/current/AccountsCurrentShowPage.svelte`,
    `svelte/src/lib/components/Button.svelte` or `Icon.svelte`: merge the
    changes by hand.
  - Otherwise nothing.

## 2026-12-05: Setup guide, Next goes to the step right after

Commits: e35be4a and this one.

- **What changed**. Next in the setup guide goes to the step right
  after the current one, done steps included. It went to the next
  pending step, so after Back it closed the guide or jumped over a done
  step. Opening the guide still lands on the first pending step.
- **What an app does**.
  - Required, only for an app with a `[[divergence]]` for
    `svelte/src/setup/SetupShowPage.svelte`: merge the change to `next`
    by hand.
  - Otherwise nothing.

## 2026-12-05: A setup guide

Commits: e9e01a8, d76812b, 4800230, 5a28b69, 3b8d013, c5f0b64,
961a462, fc5028f, e9783b1, 938a4b4 and this one.

- **What changed**. A full-screen guide of steps that gets the app
  ready on a device, at `/setup` and `/setup/:step`, see
  `docs/design/setup-guide.md`. `app_core::setup_guide::get` answers
  every caller: whether the guide opens at a moment (`app_opened`,
  `signed_in`, `settings_page`, `required_check`), its steps with their
  status, required first, and the required steps not done. Progress is
  kept in `device.db`, in a new table, `device_setup_guide_steps`; the
  web keeps none. The router asks once a launch, the account pages ask
  after every way in, through `setupGuideUrlAt` in
  `svelte/src/lib/setup_guide.js`, and Settings links to the guide when
  it says so. `setupGuideRequiredUrl(returnTo)` is there for a page that
  needs setup done. `navigateToUrl` takes `{replace}`. Three new seams:
  `core/src/app/setup_guide.rs` (the steps and when the guide opens),
  `svelte/src/setup/steps/index.js` (each step's component) and
  `tauri/src/app/setup_guide_facts.rs` (the device's native answers).
  `notificationsSettingsOpen()`, the `notifications_settings_open`
  command, opens the system's notification settings for the app.
  The template's two steps, Welcome and Notifications, are examples,
  shown on the desktop and the phone.
- **What an app does**.
  - Required: merge `svelte/src/settings/SettingsIndexPage.svelte`,
    `routes.js`, `lib/core/`, `tauri/src/lib.rs`, `tauri/src/app.rs`,
    `tauri/src/command_error.rs`, `axum/src/router.rs`,
    `axum/src/api_error.rs`, `core/src/app.rs` and `pages.js` (seams) by
    hand if the app changed them: the setup guide's link, paths, page
    functions, commands, route, errors, module and
    `APP_PAGES_SETUP_GUIDE_PASSED`.
  - Optional: list in `APP_PAGES_SETUP_GUIDE_PASSED` the app's pages a
    person reaches from an email or a browser, so the guide never opens
    before them.
  - Optional: to use the guide, list the app's steps in
    `core/src/app/setup_guide.rs`, with a component for each in
    `svelte/src/setup/steps/index.js`, and any native question in
    `tauri/src/app/setup_guide_facts.rs`.
  - Optional: to go without it, or without the examples, delete
    `core/src/app/setup_guide/`, `WelcomeStep.svelte` and
    `NotificationsStep.svelte`, and make `steps` answer no steps; the
    guide then never opens.

## 2026-12-05: A settings page and the app's version

Commits: this one.

- **What changed**. `/settings`, which anyone sees, shows the app's
  version, links to the website and the terms, and the theme choices;
  someone signed in also sees the account menu's content,
  `AccountMenuContent.svelte`, now shared with the header's menu. The
  Settings tile replaces the theme menu (`ThemeMenu.svelte`, removed) in
  the navigation gutter, and Settings is a link in the small-window
  menu. The version is `tauri/tauri.conf.json`'s, read by
  `core/build.rs` into `app_core::version::VERSION`, and answered by
  `GET /api/version` and the `version_get` command. A test fails when
  the workspace's `Cargo.toml` or `svelte/package.json` has another
  version. `publicPagesOpen` takes `home` as a page.
- **What an app does**.
  - Required: keep `version` in `tauri/tauri.conf.json`,
    `[workspace.package]` of `Cargo.toml` and `svelte/package.json` the
    same; `cargo test` checks it.
  - Remove any other use of `ThemeMenu.svelte`.
  - Merge `AppNav.svelte`, `BottomBar.svelte`, `routes.js`, `pages.js`
    and `lib/core/` (seams) by hand if the app changed them: add the
    Settings tile and link, the `/settings` path and page, and
    `versionGet`.
  - Optional: add the app's own settings to
    `svelte/src/settings/SettingsIndexPage.svelte`.

## 2026-12-04: `bin/build` merges a Tauri config into the DMG's

Commits: this one.

- **What changed**. `bin/build macos --macos-config=FILE` merges `FILE`
  into the DMG's Tauri config, after the version and server URL. Use it
  to turn on a cargo feature with `build.features`, which the Tauri CLI
  reads only from a config file on its command line, not from
  `TAURI_CONFIG`. The App Store package doesn't use it.
- **What an app does**.
  - Optional: pass `--macos-config=FILE` to build a DMG with its own
    Tauri settings, such as a cargo feature.
  - Remove any `[[divergence]]` for `bin/build` that added the same
    option, once the app's script matches the template.

## 2026-12-04: The web server is a library, and reads a settings file

Commits: this one.

- **What changed**. `app_web` is a library with a thin binary.
  `axum/src/lib.rs` holds the module tree `main.rs` held, and
  `ServerConfig::from_settings`, `start`, which answers a
  `RunningServer` with `address()` and `shutdown(timeout)`, and
  `run_command`. `shutdown` also stops the jobs and the server tasks:
  `jobs::spawn` and `server_tasks::spawn` take the server's `JoinSet`.
  The `config` functions read a `Settings` (`axum/src/settings.rs`)
  instead of the environment, with the same names, defaults and
  messages. A program that runs the server sets the values only it
  knows with `Settings::set`, which wins over the file and the
  environment. `app_web --config <path>`, or
  `APP_WEB_CONFIG`, reads a TOML file, one key per variable in lower
  case, with the environment over it; `axum/app_web.example.toml` lists
  the keys. An unknown key, or a secret in a file others can read, stops
  the server at start. With no file nothing changes. The binary now
  stops on Ctrl-C or `SIGTERM`, giving open requests 3 seconds.
- **What an app does**.
  - Required: nothing. Environment variables work as before.
  - Required when the app has a `[[divergence]]` on `axum/src/main.rs`:
    its module lines are now in `axum/src/lib.rs`, and the rest of
    `main` is `start` and `run_command` there. Move the change, or drop
    it when this covers it.
  - Required when the app reads a setting of its own in a `config`
    module: read it with `settings.get(NAME)` and add the name to
    `settings::NAMES`.
  - Required when the app has a `[[divergence]]` on `axum/src/jobs.rs`
    or `axum/src/server_tasks.rs`: spawn into the `background` set
    they are given, not with `tokio::spawn`, so `shutdown` stops them.
  - Optional: run a headless server from a file, `app_web --config
    <path>`.
  - Optional: start a real server in a test with `app_web::start`, as
    `axum/src/tests/start.rs` does.

## 2026-12-04: A debug build keeps its data apart from the installed app's

Commits: this one.

- **What changed**. A debug build of the desktop app wrote to the same
  Application Support folder as the installed app, so `bin/dev` on a Mac
  that also ran the app shared its `device.db` and accounts, and
  `bin/reset` deleted the installed app's. Now a debug build on a desktop
  keeps its data, cache, logs and webview storage in `<identifier>/dev`
  (`tauri/src/dev_directories.rs`, Tauri's `appDirectoriesOverride` and a
  webview `dataStoreIdentifier`). `bin/dev` from a worktree sets
  `DATA_DIR` to `dev/worktrees/<name>`, and `bin/reset` deletes only the
  dev folder, both through `bin/lib/dev_data.sh`. Needs Tauri 2.12.
- **What an app does**.
  - Required: nothing breaks, but the dev app starts with no data. Move
    or delete the dev databases in `<identifier>/` (`device.db*`,
    `accounts/`), left from before; `bin/reset` no longer reaches them.
  - Required: remove an app's own `DATA_DIR` workaround in `bin/dev` or
    `bin/reset`, or a `[[divergence]]` for them.
  - Required when the app creates its own windows: give each the webview
    storage of the debug build, as `quick_picker/panel.rs` does.
  - Reserved: the installed app's data directory must hold no entry
    named `dev`.

## 2026-12-04: Production releases for web and macOS

Commits: this one. See `bin/release --help`.

- **What changed**. `bin/release` runs `bin/build` and then `bin/deploy`.
  The web build uses Fly's remote builder by default and saves a registry
  reference for deployment. The macOS build produces a Developer ID-signed,
  notarized DMG. Deployment uploads it to an existing GitHub release or
  copies it to a local directory. Builds use the Tauri version. GitHub
  publishing defaults to the DMG's recorded version with a `v` prefix.
  `desktop` selects `macos`.
- **What an app does**.
  - Optional: run `bin/release web` for the app named in `fly.toml`.
    Pass `--docker-build=local` to use local Docker. If the app already has
    a `bin/deploy`, merge it with the template's script first.
  - Optional: configure Developer ID signing and set `MACOS_NOTARY_PROFILE`
    to release a DMG. Create the matching GitHub release before publishing.
    Pass `--tag=TAG` to select another existing release or
    `--publish-to=DIRECTORY` for a local copy.
  - Optional: supply `--app-store-config=FILE` and Apple distribution
    identities to also build a Mac App Store package for manual submission.
  - Remove any `[[divergence]]` for the same scripts once they match
    the template.

## 2026-12-04: Platform targets in `bin/dev`

Commits: this one. See `bin/dev --help`.

- **What changed**. `desktop` selects the macOS platform, and `mobile`
  selects iOS. Select either platform directly with `macos` or `ios`.
  Android remains available through its own `android` target. Each
  platform starts once when selected through both a group and its name.
- **What an app does**.
  - Optional: use `macos` or `ios` in commands that target one platform,
    and `desktop` or `mobile` in commands that should follow the group.
  - Remove any `[[divergence]]` for the same target handling once the
    app's script matches the template.

## 2026-12-03: Icons on the web

Commits: this one, completing the app icons (`bin/icons`).

- **What changed**. `bin/icons use` also writes the web icons into
  `svelte/src/static/`: `favicon.svg`, `favicon.ico`, `apple-touch-icon.png`,
  `icon-192.png`, `icon-512.png`. `svelte/src/static/site.webmanifest` is
  new, and the `<!-- icon-links -->` marker in each HTML entry's `<head>`
  becomes the links to them. `bin/icons check` confirms every icon file is
  there, and `bin/lint icons` runs it.
- **What an app does**.
  - Required: run `bin/icons use NAME` again, with the name in
    `tauri/icons/options/default`, which is the app's own icon when it has
    set one. The merge brought in the template's web icons, its paper
    plane, so until this runs the web shows the template's icon, and
    `bin/lint` fails on its new `icons` target if a file is missing. The
    command rewrites the desktop and iOS icons too, from the same picture,
    so their files may differ in bytes; commit them with the web icons. An
    app with no icon of its own yet picks one of the options or adds a
    folder with an `icon.svg` and a 1024x1024 `icon.png`, see
    `docs/design/app-icons.md`.
  - Required: put `<!-- icon-links -->` after the stylesheet link in each
    HTML page the app added to `svelte/src/`. A page without it has no
    favicon. The quick picker window needs none.
  - Required: `bin/icons use` and `cargo tauri icon` need ImageMagick
    (`magick`), as before.
  - Optional: set `name` and `short_name` in
    `svelte/src/static/site.webmanifest` to the app's name. Without it
    the manifest says "Starter Pack", which shows only if someone installs
    the web app to their home screen.
  - Remove any `[[divergence]]` the app declared for the web icons or
    `bin/icons`, since the template has them now.
  - Check: `bin/icons check`, or `bin/lint icons`.

## 2026-12-03: `ConfirmDialog`, the way to confirm an action

Commits: this one.

- **What changed**. `svelte/src/lib/components/ConfirmDialog.svelte` is a
  core component: a title, a body, and cancel and confirm buttons, with
  `variant`, `busy`, `error`, `confirmLabel`, `cancelLabel` and an
  `extraActions` snippet. It is open while it is on the page, so a page
  renders it in an `{#if}`. Its body and buttons are one form: an input
  with a `name` in the body is validated by the browser, and its value is
  in the `FormData` that `onconfirm` gets. It replaces
  `CommunitiesLeaveDialog` and `CommunitiesDeleteDialog` (deleted), the
  dialog of `AccountsRemoveDialog`, and the `confirm()` of the
  subscription page. AGENTS.md says confirmations use it.
- **What an app does**.
  - Required for an app that changed any of those files: merge by hand,
    and remove their `[[divergence]]` entries in `framework.toml` once the
    file matches the template.
  - Optional: replace the app's own confirmation dialogs and
    `window.confirm()` calls with `ConfirmDialog`. A dialog that is not a
    confirmation, such as `AccountsMoveDialog`, stays on `Dialog`.

## 2026-12-03: macOS icon is a rounded square

Commits: this one, and the 2026-12-02 entry below. See
`docs/design/app-icons.md`.

- **What changed**. macOS shows `icon.icns` as drawn and does not round
  it as iOS does, so the Dock showed the option as a large square.
  `bin/icons use` now makes `icon.icns` and `icon.png` from the option
  at 824x824 on a transparent 1024x1024 square, with rounded corners and
  a shadow. iOS and Windows icons are unchanged.
- **What an app does**.
  - Required for an app with its own icon: run `bin/icons use NAME` again
    and commit `tauri/icons/icon.icns` and `tauri/icons/icon.png`. It
    needs ImageMagick (`magick`), which it already used.

## 2026-12-02: App icon options and `bin/icons`

Commits: this one. See `docs/design/app-icons.md`.

- **What changed**. `bin/icons` makes one of the folders in
  `tauri/icons/options/` the app's icon: desktop icons in `tauri/icons/`,
  iOS icons in the Xcode asset catalog. `tauri/icons/options/default`
  names the one in use. The template's own icon is a paper plane in four
  colours. The icon files are examples in `framework.toml`. A merge
  brings the template's icon into an app that kept the default one.
- **What an app does**.
  - Optional, for an app with its own icon: delete the template's folders
    in `tauri/icons/options/`, add a folder per option with `icon.svg` and
    a 1024x1024 `icon.png`, then run `bin/icons use NAME` and commit the
    icons it writes.

## 2026-12-02: A switch for an app without feeds

Commits: this one. See `docs/design/examples-delete.md`.

- **What changed**. `FEEDS_ENABLED` in `svelte/src/lib/feeds/feeds_kinds.js`,
  a seam, shows the feed icon in the header and the Feed button on a
  community's page. It is true in the template.
- **What an app does**.
  - Optional, for an app with no kinds of feed item: set `FEEDS_ENABLED`
    to false. Remove any `[[divergence]]` the app has for taking
    `FeedsMenu` out of `AppHeader.svelte` or the Feed button out of
    `CommunitiesShowPage.svelte`.

## 2026-12-02: The feeds leave the nav; fixes found updating Code Reviewer

Commits: this one. See `docs/design/feeds.md`, `docs/design/examples-delete.md`.

- **What changed**.
  - The Feed tab is gone from the nav. The personal feed is an icon in
    the header, between the sync status and the person
    (`svelte/src/lib/layouts/FeedsMenu.svelte`, a framework file), with
    its unseen count. The community's feed is a Feed button on its
    community's page (a member's), and the list below the header of the
    home page, a default most apps change or remove. The unseen counts
    are loaded by `FeedsMenu`, no longer by `AppNav`.
  - `bin/framework update` builds `framework_check` before the merge, so
    a conflicted manifest no longer leaves every deleted example
    conflicting.
  - Reaction route files of posts and files, in `axum/src/app` and
    `tauri/src/app`, are listed as examples in `framework.toml`.
  - The ops test checks only the `ops:` permissions of `ops_staff`; the
    permissions test skips a `core_elixir/` permission whose example's
    module is deleted.
  - `core_elixir`'s tests follow private personal communities.
- **What an app does**.
  - Required, when the app's `AppNav.svelte` or `BottomBar.svelte` has
    the Feed tab or `count` badges: take out the `feeds` link,
    `isFeedPath`, `feedLink` and the unseen effects from `AppNav.svelte`
    (the merge may keep them, as seams), and the badge from
    `BottomBar.svelte`. Otherwise the app's nav keeps a second feed
    entry.
  - Optional: if the app's `HomePage.svelte` should show the community's
    feed, take it from the template's.
  - Remove the app's `[[divergence]]` for `axum/src/tests/ops.rs`, if it
    has one.
  - An app that deleted posts or files: list the new example files above
    in what it deletes (`posts_reactions.rs`, `files_reactions.rs`), and
    see the feeds lines of `examples-delete.md`.

## 2026-12-01: bin/dev builds the pages for the web server

Commits: this one. See `bin/dev --help`, The pages.

- **What changed**.
  - The web server serves the built `svelte/dist`, which `bin/dev` left
    as it was, so a page on the web port could run an old build against
    a new server. The web target now runs `pnpm build` before it starts.
  - `BUILD_PAGES=false`, in the environment or `.env`, skips the build;
    a warning then says when `svelte/dist` is older than `svelte/src`.
    The dev server on the Vite port always serves the current pages.
- **What an app does**.
  - Nothing. **Optional**: set `BUILD_PAGES=false` in `.env` when the
    build makes a start too slow, and use the Vite port for pages.

## 2026-12-01: communities are the boundary

Commits: 2c24c05, 4d83973, 9950c3d, 1531a8e, dc89a3e and this one. See
`docs/design/communities-boundary.md`, `docs/design/files-browsing.md`
and `docs/design/backend-protocol.md`.

- **What changed**.
  - The posts and files lists show the current community only.
    `posts::list` takes a `community_id`, `GET /api/posts?community_id=`;
    `FileFilter` has a required `community_id`, `GET
    /api/files?community_id=`. The person must be a live member of it.
  - The data layer filters by community in SQL, optional there:
    `app_posts::Filter::VisibleTo { user_id, community_id }`,
    `app_files::search(.., community_id, ..)`, and a `community_id` on
    both reactions tables' `*VisibleTo` filters.
  - A post names only the communities the viewer is in, and is in one
    community at least, `PostError::NoCommunity`.
  - The backend protocol's `files/list` filters by
    `filter.community_id`; `core_elixir` does.
  - A post's or file's page opened outside the current community
    switches to the item's first one of the person's,
    `currentCommunityUpdateToOneOf()`, and says so; one in none of
    theirs is not found. `currentCommunityOrFirst` is gone.
  - A post's comments are the current community's: `comments::list`
    takes a `community_id`, `?community_id=` on its route.
  - The personal feed names each item's community, `FeedItem`'s
    `community_name`.
- **What an app does**.
  - Required, for an app with its own backend: `files/list` keeps to
    `filter.community_id`, a community the actor is a live member of.
  - Required, for a page of the app's own that called
    `currentCommunityOrFirst`: use the current community,
    `currentCommunity.value`, and `currentCommunityUpdateToOneOf()` on a
    show page.
  - Optional: each resource of the app's own follows the checklist in
    `docs/design/communities-boundary.md`, A new resource.

## 2026-12-01: reactions of one community, and joining makes it current

Commits: this one. See `docs/design/reactions.md`, Pages, and
`docs/design/communities-visibility-and-joining.md`.

- **What changed**.
  - A page shows a resource's reactions in one community, the one a
    reaction is given in, not every community's. `posts_reactions::list`
    and `files_reactions::list` take a `community_id`, and so do their
    routes, `?community_id=`, and commands. The posts list's
    `reactions` are counted per community,
    `reactions::ReactionCountsInCommunity`.
  - Join on the communities pages makes the community the current one.
    A member sees Current community, or Switch to. Leave is only on a
    community's page, behind a dialog, `CommunitiesLeaveDialog`.
    `CommunitiesMembershipButton` is now `CommunitiesJoinButton`, for
    people not in the community, beside `CommunitiesCurrentButton`.
  - A grouped feed item counts the other people in its group once each,
    `FeedItem.others_count`, so one person's three reactions read as
    theirs alone, not "and 2 others". The personal feed's tab reads
    Personal, not Yours.
- **What an app does**.
  - Optional: for a resource of the app's own with reactions, take a
    community in its list and keep only that community's rows before
    `reactions::count`, as `posts_reactions::list` does.
  - Optional: a feed kind of the app's own that says "and N others" in
    `feeds_kinds.js` or `notifications_kinds.rs` reads `others_count`,
    not the length of `grouped`.
  - Required, for an app with a `[[divergence]]` on
    `CommunitiesMembershipButton.svelte`: move its change to
    `CommunitiesJoinButton.svelte` or `CommunitiesCurrentButton.svelte`.

## 2026-12-01: notifications, by push and email

Commits: c162c5a, 6cbd5b0, d1ad730, 2666082, f2cef8c and this one. See
`docs/design/notifications.md`.

- **What changed**.
  - The app's background sync runs every 2 minutes while its stream of
    updates is open, every 30 seconds while it is not: two new keys of
    the server's settings, `sync_every_seconds_with_updates_stream` and
    `sync_every_seconds_without_updates_stream`.
  - Each change a `NotificationKind` names someone for is logged in
    `app_notifications`, channel `push`, by a new server task,
    `notifications::changes_logger`, which keeps its place in the new
    table `app_notifications_cursor`. `NotificationKind` has a new
    required method, `push_text`.
  - iPhones are pushed what is for them: the new table
    `accounts_push_tokens`, `PUT /api/accounts/current/push-token`, the
    sender `services::push`, and in the app the plugin
    `tauri-plugin-notifications`, a Notify this phone button on the
    profile page, and the iOS entitlement `aps-environment`. With no
    `APPLE_PUSH_*` set the server pushes nothing.
  - Limits have a `channel`, `email` by default: two new push limits,
    one reaction pushed a day to a person and 50 pushes of any kind.
  - An email digest of what a person missed in their personal feed, at
    most once a day, `jobs::NotificationsDigest`, with a link and the
    one-click headers to stop it, `POST /api/accounts/unsubscribes`.
    `Mail` has a new field, `list_unsubscribe`. The `Deployment` carries
    the mailer and the server's address for jobs, `with_mailing`, and
    the push sender, `with_push`.
  - Two new preferences, `notifications_email` and `notifications_push`,
    on the profile page, in Rust and in the Elixir sample.
  - `app_notifications` has a `user_id`, the person a notification went
    to, and its `recipient`, the address, may be null: a push has none.
    Its create migration was edited in place.
- **What an app does**.
  - Required: `bin/reset` each database, since a migration changed in
    place.
  - Required, for an app whose own code reads a `Notification`'s
    `recipient`: it is an `Option` now.
  - Required, for an app with its own `NotificationKind`: implement
    `push_text`, as `posts_reactions.rs` does.
  - Required, for an app whose own code builds a `Mail`: add
    `list_unsubscribe: None`, or its unsubscribe address.
  - Required, for an app whose own code builds a `NotificationLimit`:
    add its `channel`.
  - Required, for an app on iOS that changed
    `tauri/gen/apple/app_tauri_iOS/app_tauri_iOS.entitlements`: add
    `aps-environment` to it, and give its App ID the Push Notifications
    capability, or its build fails to sign.
  - Required, for an app on a remote backend: serve
    `accounts/push_tokens/update` and `accounts/unsubscribes/create`,
    see `backend-protocol.md`, and run its own push log and digest, or
    the app's phones and emails get nothing.
  - Optional: push to iPhones, as "Setting up push" in
    `notifications.md` says.
  - Optional: tune the push limits in `core/limits.toml`, the two sync
    settings, and each kind's words, `push_text` and
    `notifications_kinds::digest_line`.

## 2026-12-01: updates

Commits: 6138b17, da04fad, 78b4159, ae3a3ed, 4f0353e and this one. See
`docs/design/updates.md`.

- **What changed**.
  - The server tells a signed-in client at once that something it shows
    changed: `GET /api/users/current/updates`, server-sent events, each
    a hint to read again, never the data. On the web each one fires
    `onSynced`, as a sync does in the app. In the app each one starts a
    sync. Pages loaded with `{ reloadOnSync: true }` are live on both.
  - What is sent: `sync` to the user of a row of an `own` table, such as
    preferences or a feed marker, and `notification` to whose personal
    feed shows a new row. Nothing for a community's rows.
  - The template's first server task, `updates::ChangesReader`, reads
    the change log, `app_sync_changes`. Online tables now record their
    writes there too; the pull never reads them.
  - `SyncedTable::own_user_column` names an `own` table's user, the
    owner's column by default. Whom else a row is for is a
    `NotificationKind`'s (`core/src/notifications.rs`), listed in the new
    seam `core/src/app/notifications_kinds.rs`; the reactions and
    comments examples are kinds.
  - `AppState` holds the streams open, `updates: Updates`.
  - On Fly with `min_machines_running = 0`, an open stream keeps a
    machine running: a web tab while it is shown, the app while it is in
    the foreground.
- **What an app does**.
  - Required, for an app with its own `PersonalFeedKind`: implement
    `NotificationKind` for it too, and list it in
    `core/src/app/notifications_kinds.rs`, as `posts_reactions.rs` does,
    so its people are told. For an app that deleted the reactions or
    comments example: remove its kind from that list.
  - Required, for an app with its own `own` table that its user does not
    own: implement `own_user_column`, as `user_roles.rs` does. A test
    fails for one that names none.
  - Required, for an app whose own code builds an `AppState`: add
    `updates: Updates::default()`.
  - Optional, for an app with its own online table that a personal feed
    reads: record each write with `app_sync_changes::record`, as
    `data/app_comments` does, so its rows send updates.
  - Optional, for an app on a remote backend: serve
    `updates/list_after`, see `backend-protocol.md`. Until then the
    streams stay silent.

## 2026-12-01: feeds

Commits: ed22a9b, 2378a63, 5978e8a, 1b55a25, b341493, b162b49 and this
one. See `docs/design/feeds.md`.

- **What changed**.
  - A community's feed, `/communities/:id/feed`, and the person's own,
    `/users/current/feed`: what is happening, newest first, a page at
    a time, with a switch between them and a Feed tab in the nav with
    how many items the person has not seen.
  - `app_feeds_viewed`, a new synced table in `own` mode: how far each
    person has seen each feed, on all their devices. Two devices keep
    the later time and never conflict.
  - Each kind of item is a resource's: a `CommunityFeedKind` or a
    `PersonalFeedKind` (`core/src/app/feeds.rs`), listed in the new seam
    `core/src/app/feeds_kinds.rs`. How each kind reads on the page, and
    where it links, is the new seam
    `svelte/src/lib/feeds/feeds_kinds.js`. The posts, files, reactions
    and comments examples are kinds.
  - The router no longer redirects a community's feed to Home on a
    server with a single community.
  - The sample Elixir backend answers the feed operations `501`, and
    rejects a pushed `app_feeds_viewed` event as `unknown_table`.
- **What an app does**.
  - Required, for an app that deleted the posts or files example:
    remove the example's kinds from `core/src/app/feeds_kinds.rs`, and
    its sentences and links from `svelte/src/lib/feeds/feeds_kinds.js`,
    as it did its lines in the other seams.
  - Required, for an app on a remote backend: serve the four
    `communities_feed/*`, `personal_feed/*` and `feeds_viewed/*`
    operations and the `app_feeds_viewed` table, see
    `backend-protocol.md`, or the feed pages show the backend's 501.
  - Optional: add the app's own resources to the feeds, with a kind in
    each seam, as `posts_reactions.rs` does.

## 2026-12-01: comments go with their writer's membership

Commits: this one. See step 7 of the build order in
`docs/design/reactions.md`.

- **What changed**.
  - `delete_with_membership` and `revive_with_membership` moved from
    `SyncedTable` to `EventTable`, so an online table takes part.
    Memberships call them on every table, synced and online.
  - A comment is written in a community: `app_comments` has
    `community_id` and `users_communities_id`. Its community's live
    members see it while the post is in it, and it goes and comes back
    with its writer's membership. The migration makes the table again,
    so the template's comments are dropped.
  - `comments::create` takes the community, as do the route's body
    (`community_id`), the Tauri command and `commentsCreate` in
    `svelte/src/lib/core/`. `comments::permitted_ids` no longer takes
    the post: a comment's community decides. Comments no longer
    implement `delete_of_user` and `revive_of_user`.
  - `currentCommunityOrFirst` in
    `svelte/src/lib/current_community.svelte.js` picks the community a
    person writes in about a resource in several; `reactionsCommunity`
    is gone.
- **What an app does**.
  - Required: move any `delete_with_membership` and
    `revive_with_membership` of the app's own tables from their
    `impl SyncedTable` block to their `impl EventTable` block.
  - Required, for an app that keeps the posts example: pass the
    community to `comments::create` and `commentsCreate`, as the
    template's posts pages do.

## 2026-11-30: file reactions on the Elixir backend

Commits: this one. See `files_reactions/*` in
`docs/design/backend-protocol.md`.

- **What changed**.
  - `core_elixir` serves `app_files_reactions`: pushed events, the
    pull and backfill, the three operations, and reactions leaving and
    coming back with a membership.
  - `files_reactions::list`, `create` and `delete` call the remote
    backend when the deployment has one.
  - `ReactionNew::as_kept` keeps an emoji as Rust keeps it before an
    event is made, on every backend.
- **What an app does**.
  - Optional, for an app on the Elixir backend: build its own reactions
    tables the same way, from `core_elixir/lib/core/app/files_reactions.ex`.

## 2026-11-30: file reactions

Commits: this one. See `docs/design/reactions.md`.

- **What changed**.
  - `app_files_reactions`, part of the files example: a reaction to a
    file in a community, built as `app_posts_reactions` is. The reacted
    file is `file_id`; a file given as the reaction is
    `reaction_file_id`. Routes under `/api/files/{file_id}/reactions`,
    Tauri commands `files_reactions_*`, and `filesReactions*` in
    `svelte/src/lib/core/`. A file's page has the reactions control.
  - `ReactionNew` moved to `core/src/app/reactions.rs`.
  - `reactionsCommunity` and `reactionsGiven` are in
    `svelte/src/lib/reactions/reactions.js`. The files example's
    `files_as_reactions.js` draws reactions for every page, and
    `svelte/src/posts/posts_reactions.js` is gone.
  - `core/permissions.toml` gives members `app:files_reactions:delete`
    and admins `app:files_reactions:delete:community` too.
- **What an app does**.
  - Required, for an app that keeps the files example: list
    `files_reactions::Synced` after `files_communities::Synced` in
    `core/src/app/synced_tables.rs`; add the permissions, the routes,
    the commands, the functions in `svelte/src/lib/core/`, and
    `FileReactionError` to `axum/src/api_error.rs` and
    `tauri/src/command_error.rs`, as the template has them.
  - An app that deleted the files example deletes
    `core/src/app/files_reactions.rs`, `core/src/data/app_files_reactions/`
    and the `app_files_reactions` migrations too. Its posts pages then
    draw reactions without `files_as_reactions.js`.

## 2026-11-30: a community's allowed reactions

Commits: this one. See "Which reactions a community allows" in
`docs/design/reactions.md`.

- **What changed**.
  - `CommunitySettings` has `reactions_emojis`, `null` for every emoji,
    and `reactions_file_ids`, none by default. `reactions::allows`
    checks a reaction against them, and a post reaction it refuses is
    `reaction_not_allowed`.
  - The community Edit page chooses the emojis, `CommunitiesReactionsForm`.
    A file's page makes it a reaction in a community the person is an
    admin of.
  - `ReactionsButton` and `ReactionsPicker` take `emojis`, the ones
    offered, every one when null.
- **What an app does**.
  - Required: add the two keys to the app's
    `core/src/app/community_settings.rs`, as the template has them.
  - Optional: an app with reactions of its own checks them with
    `reactions::allows`.

## 2026-11-30: post reactions on the pages

Commits: this one. See "Pages" in `docs/design/reactions.md`.

- **What changed**.
  - Routes `GET` and `POST /api/posts/{post_id}/reactions` and `DELETE
    /api/posts/{post_id}/reactions/{id}`, the Tauri commands
    `posts_reactions_list`, `posts_reactions_create` and
    `posts_reactions_delete`, and `postsReactionsList`,
    `postsReactionsCreate` and `postsReactionsDelete` in
    `svelte/src/lib/core/`.
  - A post as the pages get it has `reactions`, its counts.
  - `ReactionsButton` takes `counts` and `rows` and calls `ontakeback`
    for a reaction the person gave already, beside `onpick`.
  - The posts pages give and take back reactions.
- **What an app does**.
  - Required, for an app that keeps the posts example: add the routes
    to `axum/src/router.rs`, the commands to `tauri/src/lib.rs`, the
    functions to `svelte/src/lib/core/`, and `PostReactionError` to
    `axum/src/api_error.rs` and `tauri/src/command_error.rs`, as the
    template has them.

## 2026-11-30: post reactions

Commits: this one. See `docs/design/reactions.md`.

- **What changed**.
  - `app_posts_reactions`, part of the posts example: a person's
    reaction to a post in a community, an emoji or a file. It syncs,
    owned by its user, and goes with their membership.
    `core/src/app/posts_reactions.rs` gives, lists and takes back
    reactions.
  - `core/src/app/reactions.rs` holds what every reactions table
    shares: the `Reaction` trait and `count`. An app's own resource
    gets reactions with a table modeled on `app_posts_reactions`.
  - `helpers::emojis::one_as_kept` checks a text is one emoji, with the
    `emojis` crate.
  - `core/permissions.toml` gives members `app:posts_reactions:delete`
    and admins `app:posts_reactions:delete:community` too.
- **What an app does**.
  - Required, for an app that keeps the posts example: list
    `posts_reactions::Synced` after `posts_communities::Synced` in
    `core/src/app/synced_tables.rs`, and add the two permissions to its
    `core/permissions.toml`.
  - An app that deleted the posts example deletes
    `core/src/app/posts_reactions.rs`, `core/src/data/app_posts_reactions/`
    and the `app_posts_reactions` migrations too.

## 2026-11-30: the reactions control, and a dialog as a bottom sheet

Commits: this one. See `docs/design/reactions.md`.

- **What changed**.
  - `Dialog` takes `placement="bottom-on-mobile"`, a bottom sheet on a
    phone, and `label`, its accessible name.
  - `svelte/src/lib/reactions/` holds the reactions control from Emoji
    Status: `ReactionsButton`, `ReactionsPicker` and `ReactionsVisual`.
    A page gives it the files to offer, `customList`, and gets a pick
    through `onpick`. It saves nothing yet. A post's page shows it.
  - The pages depend on `emojibase-data`, the picker's emojis.
- **What an app does**.
  - Optional: an app that changed `Dialog` the same way removes its
    `[[divergence]]` for `svelte/src/lib/components/Dialog.svelte`.
  - Optional: an app with its own reactions control, such as Emoji
    Status's `StatusesReactions`, may use `ReactionsButton` instead.

## 2026-11-30: deleting a suspended account and blocking its email

Commits: this one. See "Deleting the account and blocking the email" in
`docs/design/suspensions.md`.

- **What changed**.
  - `accounts_suspensions` has `account_deleted_at` and
    `account_deleted_by_id`, in the migration that creates it.
  - `accounts::suspensions::delete_account_and_block_email` deletes a
    suspended account and keeps the suspension live, which blocks the
    email, and any `+tag` of it, from getting an account until the
    suspension ends. `ops:suspensions:update:all` allows it.
  - A sign-up of a blocked email is answered as when the server takes
    no sign-ups; a trial signing up with one is mailed nothing;
    `accounts users create` refuses it, `AccountError::EmailBlocked`.
  - `accounts users delete` refuses a suspended account,
    `DeletionError::Suspended`. `accounts users delete_and_block
    <email>` and `POST /api/ops/suspensions/delete-account-and-block-email`
    do it, and the ops suspensions page has a button.
  - Ending a suspension finds it by its email, so one whose account was
    deleted ends too: it unblocks the email and brings nothing back.
- **What an app does**.
  - **Required**, for an app with code of its own that makes an account:
    refuse an email `suspensions::email_blocked_in` answers true for.
  - **Required**, for an app on a remote backend of its own: answer
    `accounts/suspensions/delete_account_and_block_email`.

## 2026-11-30: every write of the shared delete an event, with its source

Commits: this one. See "Every write is an event" in
`docs/design/suspensions.md`.

- **What changed**.
  - A migration inserts `source`, `source_id` and `source_reason` on
    `app_events`: who acted for an event, `user`, `staff` or `server`,
    the staff member, and why, `account_delete`, `suspension` or
    `suspension_end`. `user_id` stays the person whose row it is.
  - `Event` has `source`, an `EventSource`, never read from or written
    to the wire, so a pushed event is always `user`. `Event::with_source`
    sets another.
  - `user_content::delete_in` and `revive_in` take an `EventSource`, and
    every row they delete or revive is an event: posts, comments,
    memberships and communities. Before, only posts were. A community
    or post revived by an event revives the rows deleted with it.
  - `EventTable::delete_of_user` and `revive_of_user` take the
    `EventSource` as their last argument.
  - Each table's apply runs the checks of what the person may do only
    when `event.source.is_user()`. `events::record` counts a trial's
    writes only then.
  - A comment has `deleted_at`, and its delete and revive are updates.
  - `accounts_suspensions.source` is `staff` or `server`, not
    `automatic`.
- **What an app does**.
  - **Required**, for an app with a table of its own that implements
    `delete_of_user` or `revive_of_user`: add the `source: &EventSource`
    argument, make each row's change an event with
    `.with_source(source)`, and apply it as a pushed one is.
  - **Required**, for an app with a table of its own: in its apply, run
    the checks of what the person may do (permissions, being the owner)
    only when `event.source.is_user()`. Keep the checks of the row
    itself for every source.
  - **Required**, for an app on a remote backend of its own: run the
    migration, which the Rust migrations do for the sample.

## 2026-11-30: ops pages for suspensions and the notifications log

Commits: this one. See `docs/design/suspensions.md`, step 3.

- **What changed**.
  - The ops app has pages at `/ops/suspensions`,
    `/ops/suspensions/new` and `/ops/notifications`, and their API
    under `/api/ops`. `svelte/src/ops/main.js` mounts the page of the
    path, from `svelte/src/ops/routes.js`; each page is framed by
    `svelte/src/ops/layouts/OpsLayout.svelte`.
  - `notifications::list`, for staff holding
    `ops:notifications:list:all`, which `ops_staff` holds.
- **What an app does**.
  - **Required**, for an app that changed `ops_staff` in
    `core/permissions.toml`: keep `ops:notifications:list:all` in it.
  - **Required**, for an app with ops pages of its own: list them in
    `PAGES` of `svelte/src/ops/main.js`.
  - **Required**, for an app on a remote backend of its own: answer
    `notifications/list`.

## 2026-11-30: suspensions

Commits: this one. See `docs/design/suspensions.md`, step 2.

- **What changed**.
  - A migration inserts `accounts_suspensions`: one row per suspension,
    with its reason, notes, who made it and who ended it.
  - `accounts::suspensions::create`, `end` and `list`. Suspending
    soft-deletes the person's content through `user_content`, expires
    their invites, cancels their join requests and deletes their
    tokens. Ending it revives the content.
  - Signing in refuses a suspended account once it proved who it is:
    403 with `"code": "account_suspended"`.
  - `ops_staff` holds `ops:suspensions:create:all`, `list:all` and
    `update:all`.
  - The command line: `accounts users suspend <email> <reason>
    [<notes>]`, `accounts users unsuspend <email> [<notes>]` and
    `accounts suspensions list [<email>]`.
- **What an app does**.
  - **Required**, for an app that changed `ops_staff` in
    `core/permissions.toml`: keep the three new permissions in it.
  - **Required**, for an app on a remote backend of its own: answer
    `accounts/suspensions/*`, and refuse a suspended account's sign-in.
  - Optional: a table of the app's whose rows a person owns implements
    `delete_of_user` and `revive_of_user`, so a suspension takes them.

## 2026-11-30: one soft delete of a person's content

Commits: this one. See `docs/design/suspensions.md`, step 1.

- **What changed**.
  - `accounts::user_content::delete_in(tx, user, at)` soft-deletes a
    person's content at one moment: each table's `delete_of_user`, each
    community nobody else is in, and each other membership.
    `revive_in(tx, user, at)` brings back exactly that. An account
    delete goes through it, and a suspension will.
  - `delete_of_user` moved from `SyncedTable` to `EventTable`, with an
    `at`, so an online table takes part. `EventTable` has
    `revive_of_user` and `delete_deleted_before`, and `SyncedTable` has
    `revive_with_community`, each doing nothing by default.
  - Comments are soft-deleted: a migration inserts
    `app_comments.deleted_at`, reads skip a deleted comment, and the
    purge removes it after 90 days. A deleted account's comments now go
    with it.
- **What an app does**.
  - **Required**, for an app table that implements `delete_of_user`:
    move it to its `impl EventTable`, take `at: DateTime<Utc>` and
    delete at that moment, and implement `revive_of_user`, which
    revives the user's rows deleted at `at`.
  - **Required**, for an app that kept the comments example: nothing
    beyond the merge, unless it changed `app_comments`; then keep its
    reads skipping `deleted_at`.
  - Optional: an app table in communities that implements
    `delete_with_community` implements `revive_with_community` too.

## 2026-11-30: every email through notifications, and one file of limits

Commits: this one. See `docs/design/limits.md`.

- **What changed**.
  - `core/limits.toml`, a seam, holds every limit: `[actions.*]` and
    `[[notifications]]`. It replaces `core/src/app/limits.rs`, and an
    action reads its limit with `limits::action("<name>")`.
  - `core/src/notifications.rs`: every email is written to a new log,
    `app_notifications`, inserted by a migration, and checked against
    the notifications' limits before it is sent. Past one it is refused,
    429, or suppressed. `Mail` has a `kind`, one of the constants of
    `mails`.
  - The in-memory limit on emails per address, `check_email` in
    `axum/src/rate_limits.rs`, is gone: `codes_per_address` replaces it.
    So is `accounts::resend_code_to`, and the protocol's
    `accounts/resend_code_to`.
  - A daily job, `notifications_delete`, deletes the log's rows past 90
    days.
  - The backend protocol has `notifications/create`, which Rust asks
    before it sends each email.
- **What an app does**.
  - **Required**, for an app with limits of its own in
    `core/src/app/limits.rs`: move them to `[actions.*]` in
    `core/limits.toml`, and read each with `limits::action`.
  - **Required**, for an app that sends email of its own: give each of
    its `Mail`s a `kind`, and send it through
    `notifications::create_in`, as "Adding a limit" in
    `docs/design/limits.md` says.
  - **Required**, for an app on a remote backend of its own: answer
    `notifications/create`, and drop `accounts/resend_code_to`.
  - Optional: tune the limits in `core/limits.toml`.

## 2026-11-30: limits on invites and join requests

Commits: this one. See `docs/design/limits.md`.

- **What changed**.
  - `core/src/limits.rs`: `Limit`, a name, a maximum and a window,
    checked against a count of the rows an action keeps, and
    `LimitReached`.
  - `core/src/app/limits.rs`, a seam: the app's limits. Invites per
    inviter and per email, and join requests per person and per
    community, each a day. A new invite or request past one is refused,
    429 in the API.
  - A migration inserts an index on `app_invites (created_by_id)`.
  - The backend protocol has `429 limit_reached` for `invites/create`
    and `join_requests/create`.
- **What an app does**.
  - Optional: tune the limits in `core/src/app/limits.rs`.
  - Optional: limit an action of the app's own, as "Adding a limit" in
    `docs/design/limits.md` says.

## 2026-11-30: a device's grace after a plan's end

Commits: this one. See `docs/design/entitlements.md`.

- **What changed**. `device_grace_hours` at the top of
  `core/entitlements.toml`: how many hours past a plan's end a device
  still trusts its grant, for a renewal it has not synced yet. 0.
- **What an app does**. Optional: set it.

## 2026-11-30: entitlements on the pages, and refusals that name them

Commits: this one. See `docs/design/entitlements.md`, step 3.

- **What changed**.
  - `GET /api/users/current` and `current_user_get` answer
    `entitlements`, `{features, limits}`, which pages read as
    `currentUser.value.entitlements`. In the app, `AppLayout` asks for
    the current user again after each sync.
  - `entitlements::NeedsEntitlement`, `check_enabled` and
    `check_under_limit`. The API answers the refusal as 403 with
    `"code": "needs_entitlement"` and `"entitlement"`. `CommandError`
    carries `code` and `entitlement` too, and both front ends put them
    on the thrown Error. `entitlementNeededOf(problem)` reads them.
- **What an app does**.
  - **Required**, for an app with its own `CurrentUserShown` in
    `axum/src/app/current_user.rs` or `tauri/src/app/current_user.rs`:
    add `entitlements`, `entitlements::of_user(deployment, &user,
    kind)`.
  - Optional: gate a feature with `entitlements::check_enabled` or a
    limit with `check_under_limit`, wrap `NeedsEntitlement` in the
    resource's error, and convert it with `ApiError::from` and
    `CommandError::from`.

## 2026-11-30: what a person bought, synced to their devices

Commits: this one. See `docs/design/entitlements.md`, step 2.

- **What changed**.
  - A migration inserts `accounts_users_product_grants`: one row per
    grant of what a person bought, with a plan's `ends_at`. It syncs in
    `own` mode, to its user's devices alone, listed in
    `core/src/app/synced_tables.rs`.
  - `accounts::user_product_grants::recompute_in` rewrites a user's rows
    in the transaction of each write of a subscription or a purchase,
    and of each refund. Account deletion and the purge remove them.
  - `entitlements::of_user(deployment, user, kind)` answers what the
    rows give. A device trusts a row until its `ends_at`.
  - `Grant::from_key`.
- **What an app does**.
  - **Required**, for an app with its own `synced_tables.rs`: list
    `user_product_grants::Synced` after `user_roles::Synced`.
  - **Required**, for an app that writes `accounts_subscriptions` or
    `accounts_purchases` other than through `subscriptions::upsert_in`,
    `upsert_from_stripe_in`, `purchases::insert_if_missing_in` or
    `refund_in`: call `user_product_grants::recompute_in` after the
    write, in the same transaction.

## 2026-11-30: entitlements, what a person may do because of what they bought

Commits: this one. See `docs/design/entitlements.md`, step 1.

- **What changed**.
  - `core/entitlements.toml`, a seam, maps each grant to the features
    and limits it gives: `local`, `trial` and `free`, one per kind of
    user, and one per `accounts::product_grants::Grant`. All are empty.
  - `core/src/entitlements.rs`: `of_grants(kind, grants)`, `enabled`
    and `limit`. Nothing calls them yet. `Core.Entitlements` mirrors
    them in core_elixir.
  - `Grant` and `ProductKind` move from `accounts::products` to
    `accounts::product_grants`, a seam, which builds without the
    `stripe` feature, so a device has them. `Grant::ALL` lists every
    grant, and `Grant::key` is its section in the file.
  - The typo test of `permissions.rs` takes a string either file lists,
    and a test fails on a string both list.
- **What an app does**.
  - **Required**, for an app that renamed or inserted a `Grant` in
    `products.rs`: move its `Grant` to `product_grants.rs`, remove the
    `[[divergence]]` for `products.rs` if that was its only change,
    import `Grant` and `ProductKind` from `accounts::product_grants`,
    list each grant in `Grant::ALL` and `Grant::key`, and give each its
    `[grants.<key>]` section in `core/entitlements.toml`, or
    `cargo test` fails.
  - Optional: list the features and limits the app's products give.

## 2026-11-30: searching communities

Commits: this one. See `docs/design/search.md`, step 2.

- **What changed**.
  - `communities::list` takes a `CommunityFilter { name, membership,
    offset, limit }`, `membership` `all` or `mine`, and answers
    `Found<CommunityAndMembership>`, by name. `GET /api/communities`
    takes them as query parameters, `limit` required, and answers
    `{total, rows, permitted_ids}`, `permissions::ListedFound`; so does
    the `communities_list` command, and `communitiesList(filter)`.
  - The communities index searches by name, and All and My communities
    are part of the query. The header's community menu and the post and
    file forms ask for the person's own communities, `membership:
    "mine"`.
  - The backend protocol's `communities/list` takes the filter and
    answers `{total, rows}`; the Elixir sample does.
  - A device's merge of a local user into a single-community account
    reads the server's communities as `{rows}`, which it read as a list
    before and failed on.
- **What an app does**.
  - **Required**, where the app calls them: pass a filter to
    `communities::list` and `communitiesList`, with a `limit`, and read
    `rows`. A page that wants the person's own communities asks for
    `membership: "mine"` rather than filtering them itself.
  - **Required**, with a remote backend of the app's own: answer
    `communities/list` with the filter.

## 2026-11-30: what every search shares

Commits: this one. See `docs/design/search.md`, step 1.

- **What changed**.
  - `helpers::search`: `Found { total, rows }`, the answer of every
    search; `MAX_LIMIT` and `checked_limit`; and the name match,
    `name_contains_sqlite!` and `name_contains_postgres!`.
  - `files::list` answers `Found<FileWithState>`, so its JSON is
    `{total, rows}` where it was `{total, files}`, on the web, from a
    command, and from a remote backend's `files/list`.
    `files::MAX_LIST_LIMIT` is `helpers::search::MAX_LIMIT`.
  - `PagedSearch` reads `{total, rows}`, and lists: `listed`, the rows
    up to the first not yet loaded, `loadMore()`,
    `startOverAfterPause()` and `stopWaiting()`. `filesListWaitMs` is
    `searchWaitMs`.
- **What an app does**.
  - **Required**, where the app reads them: `rows` for `files`, from
    `filesList` or `files::list`; `searchWaitMs` for
    `filesListWaitMs`; `search::MAX_LIMIT` for `MAX_LIST_LIMIT`.
  - **Required**, with a remote backend of the app's own: answer
    `files/list` with `rows`.
  - **Optional**: search another resource as `docs/design/search.md`
    says.

## 2026-11-30: changing a community's visibility and join policy

Commits: this one. See `docs/design/communities-visibility-and-joining.md`,
step 4.

- **What changed**.
  - `communities::update` takes a `CommunityUpdate`, each field given or
    left as it is: `name`, `visibility`, `join_policy`. The route and the
    `communities_update` command take its fields, and
    `communitiesUpdate(id, fields)` takes an object. The edit page
    changes all three.
  - `app_communities.made_private_global_sync_version` keeps the version
    at which a community last went private. A pull sends a non-member
    such a row, blanked, when it went private after their cursor, and
    their device prunes it.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices',
    since a baseline migration changed. With `core_elixir/`, also
    `mix database.reset` there.
  - **Required**, where the app calls them: pass
    `&CommunityUpdate::renamed(name)` to `communities::update`, and an
    object to `communitiesUpdate`.
  - **Required**, with a remote backend of the app's own that answers
    pulls: send the blanked rows, see "Visible to user U" in
    `docs/design/backend-protocol.md`.

## 2026-11-30: requests to join communities

Commits: this one. See `docs/design/communities-visibility-and-joining.md`,
step 3.

- **What changed**.
  - `app_join_requests`, a new migration: a person's request to join a
    community whose join policy is `request`, kept with who approved
    or declined it and when, or when it was cancelled. Only the server
    holds it. `app::join_requests` creates, lists, cancels, approves
    and declines requests; a device asks the server's API through
    `join_requests::on_device`.
  - An admin's role holds `app:join_requests:list:community` and
    `app:join_requests:update:community`, and a community's
    `permitted_ids` answer `join_requests_list` and
    `join_requests_update`.
  - The new community form offers public with requests. A community
    taking requests shows Ask to join, then Cancel request; its page
    lists the requests waiting to its admins, to approve or decline.
  - The backend protocol specifies `join_requests/*`; the Elixir sample
    does not answer them.
- **What an app does**.
  - **Required**, with its own `core/permissions.toml`: give the
    community roles that answer requests
    `app:join_requests:list:community` and
    `app:join_requests:update:community`.
  - **Required**, with a remote backend of the app's own: answer
    `join_requests/*` to use requests, see
    `docs/design/backend-protocol.md`.

## 2026-11-30: invites to communities

Commits: this one. See `docs/design/communities-visibility-and-joining.md`,
step 2.

- **What changed**.
  - `app_invites`, a new migration: an email an admin invited to a
    community, with the code mailed to it kept as its hash, who sent
    it, and who accepted it and when, or when it was declined. Only the
    server holds it, and keeps every invite. `app::invites` creates, lists, accepts and
    declines invites; a device asks the server's API through
    `invites::on_device`.
  - An admin's role holds `app:invites:create:community`, and a
    community's `permitted_ids` answer `invite`. The community page
    has an invite form for admins. The communities index lists the
    invites to the person's email. `/invites/:code` is the page the
    mailed link opens.
  - Accepting an invite joins any community, whatever its join policy.
  - The backend protocol specifies `invites/*`; the Elixir sample does
    not answer them.
- **What an app does**.
  - **Required**, with its own `core/permissions.toml`: give the
    community roles that may invite `app:invites:create:community`.
  - **Required**, with a remote backend of the app's own: answer
    `invites/*` to use invites, see `docs/design/backend-protocol.md`.
  - **Optional**: `bin/reset` is not needed; the migration is new.

## 2026-11-30: public and private communities

Commits: this one. See `docs/design/communities-visibility-and-joining.md`,
step 1.

- **What changed**.
  - `app_communities` has `visibility` (`public` or `private`) and
    `join_policy` (`open`, `request` or `invite`), public and open by
    default. `AcceptedCommunity` allows public with open or request,
    and private with invite.
  - Only a private community's live members see it, on the server and
    in what syncs. A device prunes one the user left.
  - Joining needs an open community, or one with no member yet:
    `MembershipError::JoinNotOpen`, a 403, `join_not_open` from a
    remote backend.
  - The community a person starts with, a sign-up's Personal, a
    guest's and a local user's, is private and invite only.
  - `communities::create` and `create_in` take a `CommunityNew`; the
    route and the `communities_create` command take its fields, and
    `communitiesCreate` takes `{name, visibility, join_policy}`. The new
    community form offers public and open, or private and invite only.
  - The backend protocol has `communities/create`, which the sample
    Elixir backend answers, and `communities::create` calls on a remote
    backend.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices',
    since a baseline migration changed. With `core_elixir/`, also
    `mix database.reset` there.
  - **Required**, where the app calls them: pass a `CommunityNew`
    (`public_open` or `private_invite`) to `communities::create` and
    `create_in`, and an object to `communitiesCreate`. A test that had
    one user join another's starting community needs a public one now.
  - **Required**, with a remote backend of the app's own: answer
    `communities/create`, see `docs/design/backend-protocol.md`.

## 2026-11-29: user roles sync to their user's devices

Commits: this one. See "Roles" in `docs/design/permissions.md` and
"Modes" in `docs/design/sync-modes.md`.

- **What changed**.
  - `accounts_users_roles` is a synced table in `own` mode, owned by
    nobody: each device holds its user's roles, and no device writes
    them. Its baseline migration has the sync columns and no foreign
    key, as `accounts_preferences` has; an account's delete and the
    purge remove its rows.
  - `accounts::user_roles::create` and `delete` publish the row; taking
    a role is a soft delete, so it reaches the devices. A pushed event
    for the table is refused, `set_from_the_command_line`.
  - A device's `permissions::Access` holds the user's roles, so its
    `permitted_ids` match the server's, and the app's current user
    answers `permissions` as the web's does.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices',
    since a baseline migration changed. With `core_elixir/`, also
    `mix database.reset` there. Then give staff their roles again.

## 2026-11-29: the last admin on account deletion

Commits: this one. See "The last admin" in `docs/design/permissions.md`,
step 8.

- **What changed**.
  - Deleting one's own account is `DeletionError::LastAdmin`, a 409,
    `last_admin` from a remote backend, while the person is the last
    admin of a community others are still in. It is refused before the
    code is checked, so the code still works once someone else is an
    admin.
  - `accounts::deletions::preview`, `GET /api/accounts/deletions/preview`
    and `accounts_deletions_preview`, answer those communities, and the
    ones nobody else is in, which go with the account. The delete page
    lists them first and offers no code until none need an admin.
  - Only the command line's delete makes the oldest member an admin,
    as nobody is asked.
- **What an app does**.
  - **Required**, for an app with a remote backend of its own: answer
    `accounts/deletions/preview`, and refuse `accounts/deletions/create`
    with `409 last_admin`, as `docs/design/backend-protocol.md` says.

## 2026-11-29: community settings

Commits: this one. See "Community settings" in
`docs/design/permissions.md`, step 7.

- **What changed**.
  - `app_communities` has `settings`, in its baseline migration: what a
    community's admins chose for it, synced with its row.
    `Community.settings` is a `CommunitySettings`, the seam
    `core/src/app/community_settings.rs`, with no keys yet.
  - `communities::update_settings`, `PUT /api/communities/{id}/settings`
    and `communities_settings_update`, takes them whole, as
    `app:communities:update` allows, and refuses a key the struct lacks.
  - The pages read `currentCommunity.value.settings`. core_elixir's
    `AppCommunities` carries `settings` too.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices',
    since a baseline migration changed. With `core_elixir/`, also
    `mix database.reset` there.
  - **Optional**: add the app's keys to `CommunitySettings`, with their
    defaults, a page for admins to change them with
    `communitiesSettingsUpdate`, and a check beside the permissions
    where each applies.

## 2026-11-29: feature flags

Commits: this one. See "Feature flags" in `docs/design/permissions.md`,
step 6.

- **What changed**.
  - `ServerSettings` has `feature_flags`, each flag by its key with
    `user_ids`, `community_ids`, `percent` and `everyone`: on when any
    matches. `SERVER_SETTINGS` gives them; a percent over 100, or a key
    a flag does not have, stops the server at start.
  - `feature_flags::enabled(&flags, key, user_id, community_id)` and
    `list_enabled`, the same on the server and on a device, offline too.
  - `GET /api/feature-flags/current` and `feature_flags_current_list`
    answer the keys on for the user in their current community; the
    pages read `currentFeatureFlags.value` from
    `svelte/src/lib/current_feature_flags.svelte.js`, after
    `currentFeatureFlagsLoad()`.
- **What an app does**.
  - **Required**: add `feature_flags: FeatureFlags::new()` to the
    `Default` of `core/src/app/server_settings.rs`, a seam, and the
    field beside it, if the merge leaves them out.
  - **Optional**: turn new code on with a flag: check
    `feature_flags::enabled` in Rust and `currentFeatureFlags` in the
    pages, and delete the flag and its checks once it is on for
    everyone.

## 2026-11-29: taking another's post down

Commits: this one. See `docs/design/permissions.md`, step 5.

- **What changed**.
  - A community admin takes another's post out of their community
    alone, `app:posts_communities:delete:community`:
    `posts_communities::remove`, `DELETE
    /api/posts/{post_id}/communities/{community_id}` and
    `posts_communities_delete`, a "Remove from" button on the post's
    page. A post's get answers `remove_from_community` beside its own
    permitted ids.
  - Staff delete anyone's post everywhere, `app:posts:delete:all`,
    which the `ops_staff` role holds.
  - `permissions::PermittedIds::extend` joins two resources' ids for
    one row.
- **What an app does**.
  - Nothing, unless it deleted the posts example: then also take the
    posts permissions out of `core/permissions.toml`, as
    `docs/design/examples-delete.md` now says.

## 2026-11-29: user roles replace staff

Commits: this one. See "Roles" in `docs/design/permissions.md`, step 4.

- **What changed**.
  - `accounts_users_roles (user_id, role)` replaces `ops_staff`, in
    its baseline migration: a person's roles on the server, outside any
    community. `accounts::user_roles` reads and writes them, and
    `core/permissions.toml` gains `[user_roles]`.
  - Staff are the `ops_staff` role, which holds `ops:app:get`.
    `ops::staff`, `data::ops_staff` and `StaffError` are gone.
  - `permissions::Access` holds the user roles' permissions too:
    `enabled_for_user(&access, permission)`, `of_user_roles` and
    `list_for_user`.
  - `GET /api/users/current` answers `permissions`, the user roles'
    permissions, in place of `is_staff`; the nav shows Ops for
    `ops:app:get`. `GET /api/ops/current-staff` answers
    `{user_id, permissions}`.
  - The command line is `app_web accounts users roles create <email>
    <role>` and `delete <email> <role>`, in place of `ops staff`.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices',
    since a baseline migration changed. With `core_elixir/`, also
    `mix database.reset` there. Then give staff their role again with
    the new command, on each deployment too.
  - **Required**: read `currentUser.value.permissions` where the app's
    pages read `is_staff`.
  - **Optional**: add the app's own user roles to `[user_roles]`, such
    as a support agent's, and check them with `enabled_for_user`.

## 2026-11-29: which rows a person may act on

Commits: this one. See "Which rows a person may act on" in
`docs/design/permissions.md`, step 3.

- **What changed**.
  - `permissions::Access` holds the user's role in each of their
    communities: `permissions::of_user`, then `enabled(&access,
    community_id, permission)`, `enabled_in_any` and
    `enabled_on_own_row`.
  - The lists and gets of posts, comments and communities answer
    `{rows, permitted_ids}` and `{row, permitted_ids}`, the ids the user
    may `update` or `delete`, `permissions::Listed` and `Shown`. Each
    resource's `permitted_ids` works them out from its rows. The pages
    ask `permits(permitted_ids, action, id)` from
    `svelte/src/lib/permitted_ids.js`, in place of an owner check.
  - Posts check `app:posts:update` and `app:posts:delete`. Comments
    check `app:comments:update` and `app:comments:delete`, and an admin
    deletes another's with `app:comments:delete:community`.
  - The community page lists its members, `memberships::list_of_community`
    at `GET /api/communities/{id}/memberships` and `memberships_list`,
    where an admin gives a member another role.
- **What an app does**.
  - **Required**: read `rows` and `row` from `postsList`, `postsGet`,
    `communitiesList`, `communitiesGet` and `commentsList` in the app's
    own pages.
  - **Required**: an app's resource that answers these lists does the
    same: a `permitted_ids` of its own, and `Listed` or `Shown` from
    its route and command. Its pages use `permits` instead of comparing
    `user_id`.
  - **Optional**: give the app's resources permissions in
    `core/permissions.toml`, checked in `apply_in` as posts do.

## 2026-11-29: permissions and community roles

Commits: this one. See `docs/design/permissions.md`, step 2.

- **What changed**.
  - `core/permissions.toml` maps each community role to the permissions
    it holds, `<app>:<resource>:<action>[:<qualifier>]`, with nothing
    implied. `permissions::enabled(&access, "app:communities:update")`
    checks one; `permissions::in_community` loads the user's `Access`.
    core_elixir reads the same file, `Core.Permissions`, with the `toml_elixir`
    package.
  - A community's first live member, its creator, is its `admin`;
    everyone after is a `member`. A rejoin gets the role a join would.
  - Renaming a community takes `app:communities:update`, deleting it
    `app:communities:delete`: an admin's, no longer any member's. The
    refusal is `CommunityError::PermissionMissing`, a 403,
    `permission_missing` in an event's answer.
  - `memberships::update` gives a membership another role, `PUT
    /api/memberships/{id}` and `memberships_update`. The last admin can
    neither leave while others remain nor step down:
    `MembershipError::LastAdmin`, a 409, `last_admin`.
  - Deleting an account from the command line makes the oldest other
    member an admin where the user was the last.
  - A test fails on a permission written in the code that no role in
    the file holds.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices'.
    Communities made before have no admin, so nobody could rename or
    delete them. With `core_elixir/`, also `mix deps.get` and `mix
    database.reset` there.
  - **Required**, for an app with a remote backend of its own: make the
    first live member `admin`, and refuse a leave with `403
    permission_missing` and `409 last_admin`, as
    `docs/design/backend-protocol.md` says.
  - **Optional**: add the app's own permissions to the roles of
    `core/permissions.toml`, and check them with `permissions::enabled`
    in the app's `apply_in`.

## 2026-11-29: server settings flattened

Commits: this one. See "Server settings" in `docs/design/permissions.md`
and `docs/design/multi-server.md`.

- **What changed**.
  - `ServerSettings` is the seam `core/src/app/server_settings.rs`,
    with every key at the top level: `{"accounts_sign_up": false}`, not
    `{"features": {"accounts_sign_up": false}}`. `Communities` moved
    there too.
  - `core/src/app/features.rs` and `Features` are gone.
    `servers::settings` keeps the reading, the version and
    `SettingsDocument`.
  - The pages read `currentServer.value.settings.accounts_sign_up`.
    `APP_PAGES_REQUIRED_FEATURES` is `APP_PAGES_REQUIRED_SETTINGS`.
- **What an app does**.
  - **Required**: move the app's own keys from `Features` into
    `ServerSettings` and its `Default`, and delete
    `core/src/app/features.rs`. Read them as `settings.key`, in Rust and
    in the pages.
  - **Required**: rewrite `SERVER_SETTINGS` wherever it is set, in
    `.env` and in each deployment's secrets, with the keys of
    `features` at the top level. The server refuses to start with a
    `features` key.

## 2026-11-29: backfills keyed by grant

Commits: this one. See "Audience and grants" in `docs/design/sync-modes.md`.

- **What changed**.
  - `sync::grants::Grant` names what lets a user see others' rows. A
    membership is the only kind: `Grant::Membership { community_id }`.
  - `app_sync_backfills` is keyed by `(grant_kind, grant_id)`, in its
    baseline migration, in place of `community_id`.
  - `POST /api/sync/backfill` and the backend's `sync/backfill` take
    `{"grant": {"kind": "membership", "community_id"}}` in place of
    `community_id`. A grant the user does not hold is
    `SyncError::GrantMissing`, a 403, `grant_missing` from a remote
    backend. It was `NotAMember`.
- **What an app does**.
  - **Required**: `bin/reset` the server's database and the devices',
    since a baseline migration changed. With `core_elixir/`, also
    `mix database.reset` there.
  - **Required**, for an app with a remote backend of its own: take
    the grant in `sync/backfill` and answer `403 grant_missing`, as
    `core_elixir/lib/core/sync.ex` does.

## 2026-11-29: comments, an online table

Commits: this one. See "Build order", step 4, in `docs/design/sync-modes.md`.

- **What changed**.
  - Comments on posts, part of the posts example: `app_comments`, an
    online table listed in `core/src/app/online_tables.rs`. No device
    holds a comment. A device reads them from the server and sends
    each write to it at once. A local user sees the "needs an account"
    notice instead.
  - `sync::online_reads::get` reads an online table on a device, from
    the API path the browser reads.
  - `WebServer` holds an `OnlineRequests`, with `push` and `get`. It
    was an `OnlinePush`.
  - `online_writes::send` answers the server's row or none, for an
    event that removed its row.
  - The purge removes the events of missing rows for online tables too.
- **What an app does**.
  - **Required**, for an app that deleted the posts example: delete the
    comments with it. The files and lines to take out are under "How
    an app deletes an example" in `docs/design/examples-delete.md`.
  - **Required**, for an app that calls `online_writes::send`: it
    answers an `Option<TableRow>` now.
  - **Optional**: make a table of the app's online, as
    `core/src/app/comments.rs` does, listed in `online_tables.rs`.

## 2026-11-29: sync modes and online writes

Commits: this one. See `docs/design/sync-modes.md`.

- **What changed**.
  - Every app table implements `EventTable` (`core/src/sync/event_table.rs`):
    its `table`, `mode`, `owner` and `apply_in`. `SyncedTable` extends
    it, so these methods moved out of each `impl SyncedTable`.
  - `SyncedTable::owner_column` is now `maker_column`.
  - A new seam, `core/src/app/online_tables.rs`, lists the tables written
    through events but never synced. A push answers both lists.
  - A device's `Deployment` carries its `web_server` once an account is
    active. `sync::online_writes::send` sends an event to it at once,
    and `applies_here` says when a write is applied locally instead.
  - Renaming and deleting a community are online on a device.
  - The pages have `currentConnection` (`svelte/src/lib/current_connection.svelte.js`),
    `writableNow` and `readableNow` (`svelte/src/lib/sync_modes.svelte.js`),
    and `loaded(load, { table })` with `needsConnection`. Each `synced`
    event carries `online`.
- **What an app does**.
  - **Required**, for each synced table the app added: move `table` and
    `apply_in` (and `apply_event`, if it overrides it) from its
    `impl SyncedTable` into an `impl EventTable`, and declare `mode`
    and `owner` there. Rename `owner_column` to `maker_column`.
  - **Required**, for each write the app added to a row the user does
    not own: on a device, send it with `online_writes::send` when
    `applies_here` is false, and call `sync::run_when_pending` in its
    Tauri command first, as `communities::update` does.
  - **Optional**: disable a page's actions that cannot run now with
    `writableNow(table, row)`, as `CommunitiesShowPage.svelte` does.

## 2026-11-28: bottom navigation at every width

Commits: this one.

- **What changed**.
  - The shared header, navigation and page sizing styles live in
    `svelte/src/lib/layouts/app_layout.css`.
  - `svelte/src/lib/app_navigation.js` lets an app keep `responsive`
    navigation or choose `bottom`. In `bottom`, the bar and menu stay
    centered on wider screens. Pages keep their regular or wide limit.
- **What an app does**.
  - **Optional**: set `APP_NAVIGATION` to `"bottom"` to use the bottom
    bar at every width. The default keeps the sidebar on wide screens.
  - **Required**, if the app customized the moved layout rules in
    `svelte/src/styles.css`: keep the shared stylesheet import in
    `svelte/src/app.css` and keep only app-specific overrides in
    `styles.css`. Remove any divergence for a layout override that
    the new setting replaces.

## 2026-11-28: Home in the mobile menu

Commits: this one.

- **What changed**.
  - Home is the first link in the menu that opens on small screens.
- **What an app does**.
  - **Optional**, for an app with a customized `BottomBar.svelte`: after
    `bin/framework update`, open the menu on a small screen and check
    that Home comes first. If Home is missing, have the menu render
    the full list of links from `AppNav.svelte`, including Home.

## 2026-11-28: bin/dev on the tailnet only when turned on

Commits: this one. It changes 2026-11-24's bcd10f1.

- **What changed**.
  - `bin/dev` runs `tailscale serve` only with `TAILSCALE_SERVE=true`,
    from the environment or else from `.env`. Before, it ran whenever
    Tailscale was installed and up, unless `TAILSCALE_SERVE=false`.
  - When it's unset and Tailscale is up, `bin/dev` prints a line saying
    how to turn it on. `false` leaves that line out.
- **What an app does**.
  - **Required**, for an app whose phone reaches the dev web server over
    the tailnet: `TAILSCALE_SERVE=true` in `.env.example`, for new
    checkouts, and in each checkout's `.env`. Without it, a phone can't
    reach the web server.
  - **Optional**: remove `TAILSCALE_SERVE=false` from `.env` and
    `.env.example`. It's now the same as unset, except that it leaves out
    the hint.

## 2026-11-27: pictures on a remote backend

Commits: this one. `docs/design/backend-seam.md`, step 4.

- **What changed**.
  - Beside a remote backend, `avatars::update` sends the picture's URL
    to it, `users/avatar_update`, once Rust checked the file, and
    `avatars::delete_unreferenced` asks it for every picture,
    `users/avatar_urls_list`. The `avatars_delete_unreferenced` job
    runs beside a remote backend.
  - `core_elixir/` serves both, and the conformance suite has one more
    test.
- **What an app does**.
  - **Required**, for an app with its own remote backend: serve the two
    operations, or pictures fail beside it.

## 2026-11-27: deleting an account on a remote backend

Commits: this one. `docs/design/backend-seam.md`, step 4.

- **What changed**.
  - Beside a remote backend, `accounts::deletions::code::create` and
    `accounts::deletions::create` call it,
    `accounts/deletions/code/create` and `accounts/deletions/create`.
    Rust sends the mail it answers and deletes the pictures. No Stripe
    plan is ended there. `DeletionError` has a `Backend` variant, under
    the `remote-backend` feature.
  - `core_elixir/` serves them, and the conformance suite has three
    more tests.
- **What an app does**.
  - **Required**, for an app that matches `DeletionError` exhaustively
    with the `remote-backend` feature on: handle `Backend`.
  - **Required**, for an app with its own remote backend: serve the
    two operations, deleting the app's own rows of the user by each
    table's rule, or deleting an account fails beside it.

## 2026-11-27: passwords on a remote backend

Commits: this one. `docs/design/backend-seam.md`, step 4.

- **What changed**.
  - Beside a remote backend, `accounts::password::get` and `update`,
    `sign_in_with_password` and `sign_in_with_password_for_device` call
    it. Rust still hashes and checks every password; the backend keeps
    the hash: `accounts/password/get`, `update` and `get_hash`, then
    `accounts/sign_in_with_password` or its `_for_device`.
  - `data::accounts_credentials` has `checked_hash` and `verify_hash`,
    crate-private, for the remote path.
  - `core_elixir/` serves them, and the conformance suite has two more
    tests.
- **What an app does**.
  - **Required**, for an app with its own remote backend: serve the
    five operations, or passwords fail beside it.

## 2026-11-27: renaming on a remote backend

Commits: this one. `docs/design/backend-seam.md`, step 4.

- **What changed**.
  - Beside a remote backend, `users::update` calls it, `users/update`,
    where it failed until now: `PUT /api/users/current` renames.
  - `core_elixir/` serves it, and takes `app_users` updates in its push.
  - The conformance suite has three more tests, for renaming.
- **What an app does**.
  - **Required**, for an app with its own remote backend: serve
    `users/update`, or renaming fails beside it.

## 2026-11-27: preferences on a remote backend

Commits: this one. `docs/design/backend-seam.md`, step 4.

- **What changed**.
  - Beside a remote backend, `accounts::preferences::get` and `update`
    call it, `accounts/preferences/get` and `update`, where `get`
    answered the defaults until now. `PreferenceError` has a `Backend`
    variant, under the `remote-backend` feature.
  - `core_elixir/` serves preferences, and syncs `accounts_preferences`
    in its push and pull. A code's mail is in the account's language.
    It reads the languages and themes from `core/src/app/locales.rs`
    and `core/src/helpers/themes.rs` when it compiles.
  - The conformance suite has three more tests, for preferences.
- **What an app does**.
  - **Required**, for an app that matches `PreferenceError`
    exhaustively with the `remote-backend` feature on: handle `Backend`.
  - **Required**, for an app with its own remote backend: serve
    `accounts/preferences/get` and `update`, or the current user's page
    fails beside it.

## 2026-11-27: trials on a remote backend

Commits: this one. `docs/design/backend-seam.md`, step 3.

- **What changed**.
  - `core_elixir/` has trials: `trial_users/count` and `create`,
    `accounts/sign_in_from_trial`, the write limit, and an hourly Oban
    job that removes expired trials. It records the events of the
    community and membership writes it makes for a person, as Rust
    does, so a trial's limit counts the same writes.
  - `accounts::sign_in_from_trial` calls the remote backend beside
    one. Its `not_a_trial` is `AccountError::NotATrial`.
  - `memberships::create` and `delete` map the backend's
    `trial_writes_full` to `RecordError::TrialWritesFull`, as Rust
    refuses it.
  - `MembershipError::UnknownCommunity` is removed. Only the remote
    path answered it. A refused join is now `Rejected("unknown_community")`
    on every backend, as the Rust server answers it.
  - The conformance suite has three more tests, for trials. Against a
    remote backend it runs with `--test-threads=1`, since its tests
    share the backend's data.
- **What an app does**.
  - **Required**, for an app that matches `MembershipError::UnknownCommunity`:
    match `MembershipError::Rejected` with `"unknown_community"` instead.
  - **Optional**, for an app's own dispatch of a write to a remote
    backend: map `trial_writes_full` to `RecordError::TrialWritesFull`.

## 2026-11-27: last_synced_at is removed from every synced table

Commits: this one.

- **What changed**. Synced rows have no `last_synced_at`. It was the
  server's time of a row's last write, left from the old timestamp
  cursor, and only the purge still read it, which the floor already
  covers. The change log keeps a write's time, by its
  `global_sync_version`, for the retention window. The baseline
  migrations, the structs, the SQL and the wire shape of a row all
  lose it, in Rust and in `core_elixir/`.
- **What an app does**.
  - **Required**, for each of the app's own synced tables: remove
    `last_synced_at` from its create migration, its struct and row
    struct, its SQL and binds, and its write paths, where a server
    write set it and `(version, last_synced_at)` became `version`.
  - **Required**: `bin/reset` the server's database and the devices',
    since the baseline migrations changed.

## 2026-11-27: is_trial asks the remote backend

Commits: this one.

- **What changed**. `accounts::trial_users::is_trial` answers by the
  account the remote backend keeps, beside one, where it answered "no"
  until now. Its error is `UserError`, not `sqlx::Error`.
- **What an app does**.
  - **Required**, for an app's own call of `is_trial`: convert the
    `UserError` it answers.

## 2026-11-27: the purge no longer holds the feed lock while it deletes

Commits: this one.

- **What changed**. `sync::purge::run` holds the feed lock only to
  remove the old change log, move the floor and record the run. The
  tombstones go after, a table at a time, without it, so writers don't
  wait on them. `docs/design/offline-sync.md` gains the rule for hard
  deletes: a synced row is deleted outright only when no device can
  hold it.
- **What an app does**.
  - **Required**, for an app's own hard delete of a synced row: check it
    against the rule, or soft-delete the row instead.

## 2026-11-27: app_web sync feed renew, after a restore

Commits: this one.

- **What changed**. `app_web sync feed renew`, and
  `app_core::sync::feed_id_renew`, give the server's sync feed a new id.
  Run it after restoring the database from a backup, before people sync
  again: every device resyncs at its next pull. Without it a device can
  miss changes, since the restored database may give out again versions
  it already saw.
- **What an app does**.
  - **Optional**. Add the command to the app's restore steps, as the
    README's Fly.io section does.

## 2026-11-27: device sign-in, resent codes and terms through a remote backend

Commits: this one. Step 3 of `docs/design/backend-seam.md`.

- **What changed**.
  - Beside a remote backend, the desktop and phone apps sign in,
    a code can be resent, and the last step records the terms
    accepted: `accounts::sign_in_confirm_for_device`,
    `sign_in_with_device_code`, `resend_code_to` and `resend_code` call
    it, and `sign_in_confirm` sends `TERMS_VERSION`.
  - `trial_users::count` and `create` call the remote backend, which
    the sample answers `not_implemented`, so a guest visit fails plainly
    there until a backend has trials. `trial_users::create` with a cap
    of 0 is refused before it opens a transaction, on every backend, and
    `GET /api/accounts/trial` counts nothing at a cap of 0.
  - The conformance suite has three more tests, ten in all.
  - `core_elixir/` has `mix core.feed_id_renew`, for after a restore.
- **What an app does**. Nothing.

## 2026-11-27: a conformance suite for remote backends, and Elixir in bin/lint

Commits: this one. Step 2 of `docs/design/backend-seam.md`.

- **What changed**.
  - `core/src/app/files/conformance_tests.rs`, with the files example:
    seven tests of sync, files and
    memberships, run on the Rust backend with the other tests, and
    against a remote backend with `CONFORMANCE_BACKEND_URL` and
    `--ignored`. `core_elixir/` passes them all.
  - `bin/lint` checks `core_elixir/`'s format and compile while it is
    there, the `elixir` target.
  - `core_elixir/` reads its dev port from `BACKEND_PORT`, not `PORT`,
    which is the web server's.
- **What an app does**.
  - **Optional**, for an app that deleted `core_elixir/`: nothing;
    `bin/lint` skips it.
  - **Optional**, for an app with its own remote backend: run the suite
    against it, and add a test for each resource it serves.

## 2026-11-27: the web server can call a remote backend

Commits: `52bb028`, `25cf524`, which dispatches sign-in and the
current user, `869193b`, which dispatches sync, `991d995`, which
dispatches communities, memberships and files, `5be5419`, which runs
the bucket sweep beside a remote backend, and the commit after it, which
gives `bin/dev` `BACKEND=elixir`. The first parts of step 1 of
`docs/design/backend-seam.md`.

- **What changed**.
  - `BACKEND=remote`, with `BACKEND_URL` and `BACKEND_SERVICE_TOKEN`,
    makes the web server call a remote backend, such as
    `core_elixir/`, which owns the database. The server then opens no
    database. `BACKEND` unset, or `rust`, is the server as before.
  - Core's `remote-backend` feature has the client,
    `services::backend::RemoteBackend`. `Deployment` has
    `remote_backend`, and `Database` has `None`.
  - The token check, sign-in's three steps, sign-out, the current
    user's account, sync's push, pull and backfill, the communities
    list, joining and leaving, and files call it. Reading a row's
    bytes asks `<resource>/readable`, named from the table without
    `app_`.
  - `RecurringJob` has `runs_beside_a_remote_backend`, false unless a
    job says so. Beside a remote backend only those run, the bucket
    sweep of files among them, due by when the process last ran them.
  - `BACKEND=elixir bin/dev` runs the web over `core_elixir/`, on the
    web port + 3000, see `bin/dev --help`. In remote mode, staff, plans, preferences
    and trials answer nothing, since the sample doesn't serve them.
    Every other entry fails in remote mode, until its area is
    dispatched.
- **What an app does**.
  - **Required**, for an app whose code matches on `Database`: add an
    arm for `Database::None`.
  - **Required**, for an app's code that matches on `UserError`,
    `AccountError`, `AccountUserError`, `SyncError`, `BytesError`,
    `CommunityError`, `MembershipError` or `FileError`: handle their
    `Backend` variant.
  - **Optional**, for an app's own job on what Rust keeps, such as a
    bucket, when the app will use a remote backend: answer true from
    `runs_beside_a_remote_backend`.
  - **Optional**. Nothing else changes for an app on the Rust backend.

## 2026-11-27: every rejection is shown to the person, and a refused create is kept

Commits: this one.

- **What changed**.
  - A create the server refuses, with no row of its own to send, is kept
    on the device as a conflict with the reason, for every synced table.
    Before, only a table with bytes kept it. Any other table deleted the
    row and its events without a word.
  - The row stays. Its later events, and the creates of rows pointing at
    it by a foreign key of `SyncedTable::foreign_keys`, wait with it,
    held back from each push.
  - A resync keeps it. The conflicts page offers Try again and Let go;
    letting it go removes the row and the rows waiting with it.
  - An update the server rejects is refused at once, not tried 30
    times. When the server sends its row, the row wins and the person's
    change is kept as a refused conflict, to reapply or let go; before,
    it gave way without a word. Only a file waiting for its bytes still
    counts tries.
  - `app_sync_state::maintenance::delete_not_pending` is now
    `delete_not_pending_or_refused`.
- **What an app does**.
  - **Required**, for an app's own synced table that points at another
    synced row: list that column in `foreign_keys`, so its creates wait
    with a refused parent. Most already do, for resync and purge.
  - **Required**, for an app's own table that overrides
    `delete_for_resync`: keep the rows whose create was refused, an
    `app_events` row with `status = 'conflict' AND type = 'create'`, as
    `app_files`'s does. A table on the default needs nothing.
  - **Optional**. Mark a refused row in the app's own pages, as the files
    pages do. The conflicts page already lists it.

## 2026-11-27: a sample Elixir backend replaces phoenix/

Commits: `b11afb9` removed `phoenix/`, `969ef0d` added `core_elixir/`,
`9a92088` moved its HTTP layer to Phoenix, and the commit after it
named it `core` and gave it the Rust PostgreSQL migrations.

- **What changed**. `phoenix/`, the earlier reference app, is gone.
  `core_elixir/`, the Elixir app `core`, is a sample remote backend:
  Elixir with Phoenix,
  PostgreSQL, Ecto, Oban and Commanded, answering the operations of
  `docs/design/backend-protocol.md`. Files are its synced resource.
  Its schema is the Rust core's PostgreSQL migrations, which it runs
  itself. Axum doesn't call it yet, see `docs/design/backend-seam.md`.
  It is an example, so `framework.toml` never checks it.
- **What an app does**.
  - **Optional**. An app on the Rust backend deletes `core_elixir/`. An
    app that will use an Elixir backend keeps it, and builds from it.
  - **Optional**. Delete a `phoenix/` the merge left, if the app changed
    files inside it.

## 2026-11-27: global sync versions replace timestamp cursors

Commits: `5861a22`, `53a21ec`, and the commit after it that splits
`SyncedTable`.

- **What changed**.
  - The server gives each change to a synced row a `global_sync_version`.
    The version commits in the write's own transaction, with an
    `app_sync_changes` entry. A device pulls through the versions,
    not the server's clock. Sync protocol 2 replaces protocol 1, and
    the baseline schemas changed.
  - A data context's `create` and `update` for a synced table take the
    `Role`, stamp the row, and return it. On the server they publish
    the change; on a device they keep the row's version.
  - A pull pages by the rows the user sees. Other users' changes cost
    no round trips.
  - An interrupted first pull, or community backfill, continues from
    its last page on the next sync.
  - A retried event is answered before its transaction waits for the
    feed lock. A sign-in that writes no synced row takes no feed lock.
  - The core sync tests fail on any server row written without
    publishing its change, `assert_every_row_published`.
  - `SyncedTable` keeps what a device and the server both use. The
    Rust server's pull reads, `list_synced_after`, `parents` and
    `list_live_in_community_after`, move to a new `SyncedTableServer`
    trait. A table answers `server()` with it, or with none for a table
    a remote backend serves.
  - `device_settings::upgrade` moved from `data::device_settings` to
    `core/src/device_settings.rs`. It opens its own transaction there.
- **What an app does**.
  - **Required**. For each synced table of the app's own:
    - In its create migration, add `global_sync_version INTEGER CHECK
      (global_sync_version > 0)` (`BIGINT` on PostgreSQL) and an index
      on it. Drop the `(last_synced_at, id)` index.
    - Add the field to its struct, with
      `#[serde(with = "crate::sync::version::optional")]`, and to its
      SQL.
    - Give its data context's `create` and `update` the `Role`. Stamp
      the row with `app_sync_changes::stamp` before writing it, and
      return it, as `data/app_files` does. Make the write paths call
      them, and stamp nothing by hand. Direct SQL that changes synced
      rows on the server records one change per row, as
      `trial_users::maintenance` does.
    - In its `apply_in`, answer a retried event first. Then call
      `app_sync_versions::lock_for_role` before reading the row it
      decides on.
    - Make `list_synced_after` and `list_live_in_community_after` take a
      `&VersionRange`. Select `global_sync_version > after AND
      global_sync_version <= through`, ordered by it. Declare
      `foreign_keys()` on its `SyncedTable`.
    - Move `list_synced_after`, `parents` and
      `list_live_in_community_after` from its `impl SyncedTable` to an
      `impl SyncedTableServer` for the same struct. Add
      `fn server(&self) -> Option<&dyn SyncedTableServer> { Some(self) }`
      to its `impl SyncedTable`, as `app/files.rs` does.
  - **Required** where the app calls it: call
    `app_core::device_settings::upgrade` in place of
    `app_core::data::device_settings::upgrade`.
  - **Required**. Remove any divergence for these files that the
    framework's version now covers.
  - **Required**. Stop the development server and desktop app. Run
    `bin/reset` for the development checkout and database, then
    restart. This deletes local account databases, pending changes
    and device files. It also recreates the configured development
    PostgreSQL database when it can be reached. Use `bin/reset --dry-run`
    to see its targets first. Clear the data on test phones, simulators
    and other machines separately. Then install builds that match the
    server.
  - **Verify**. Run the app's sync tests through the core `sync` test
    helper, which checks that every row is published. Sign in on two
    clean devices. Make an offline edit and see it on the other device
    after reconnecting. Check that an online edit, a deletion and a
    change in community access also reach the devices.

## 2026-11-26: restore the iPhone app layout after login

- **What changed**: after a successful return from the iPhone's sign-in
  sheet, the native plugin handles the callback on the main queue and
  restores the app webview's layout before returning the code. This
  fixes a white screen after login with a zero-size viewport, even
  though the account was saved and the Home page had loaded.
- **What an app does**:
  - **Required**, for an iOS app: rebuild and reinstall the native app.
    Updating the frontend alone does not include the Swift fix.
  - **Required**, if the app applied the temporary diagnostic or its
    own copy of this fix: remove its `[[divergence]]` for
    `tauri/plugins/web-auth-session/ios/Sources/WebAuthSessionPlugin.swift`
    and use the template's version without the diagnostic logs. Remove
    any temporary Accounts-page navigation override and its divergence.
  - **Verify** successful login opens the app at full size, cancelling
    the sheet returns to Accounts, and another login still succeeds.

## 2026-11-25: the dev database and buckets named by the app

- **What changed**: `bin/reset` and `bin/storage` name what they make
  after the `productName` in `tauri/tauri.conf.json`, as `bin/reset`
  already names the app data directory after its `identifier`.
  `bin/reset` drops the PostgreSQL database `starter_pack` for
  "Starter Pack", when `DATABASE_URL` names none. `bin/storage` makes
  the buckets `starter-pack` and `starter-pack-private` and the key
  `starter-pack-dev`. So two apps on one computer no longer share a dev
  database. The template's names are as before.
- **What an app does**:
  - **Optional**, for an app with its own `productName` and a dev
    PostgreSQL database: make it under the new name, such as
    `createdb emoji_status` for "Emoji Status", and point `DATABASE_URL`
    at it. Drop the old `starter_pack` database once no app uses it.
  - **Optional**, for an app with its own `productName` and files in
    Garage: the next `bin/storage start` makes the new buckets, empty,
    and the files in the old ones are no longer read. Run `bin/reset`,
    and delete `axum/data/garage/` to drop the old buckets.

## 2026-11-25: an app deletes the examples

- **What changed**: an app can delete posts, files or both, see "How an
  app deletes an example" in `docs/design/examples-delete.md`. The
  framework's tests name no example: the tests of the examples' own
  rules moved into them (`posts_communities.rs`, `files.rs`,
  `files_communities.rs`, and `files_uploads_are_refused_to_a_trial_user`
  in `axum/src/tests/app.rs`), and
  `framework_check_finds_no_example_named_in_the_framework` reads tests
  too. `sync_two_devices_over_http` syncs a community; the files
  example's over-HTTP tests are `files_a_file_over_http` and
  `files_many_files_over_http`. `users::list_by_ids` is `pub`, and
  Tauri's `user_auth::signed_in_with_transport` allows being unused, so
  a deleted example leaves no dead framework code. `framework.toml`
  lists the quick picker's page, `svelte/src/quick-picker/**` and
  `svelte/src/quick-picker.html`, and `tauri/capabilities/quick-picker.json`
  as the files example's, and `core/src/app.rs` and
  `core/src/data/mod.rs` as seams.
- **What an app does**:
  - **Optional**, for an app that hid an example, keeping its core
    modules, its table and its line in `synced_tables.rs` for the
    framework's sake: delete it, by the design's steps, and reset the
    local databases (`bin/reset`). Remove any `[[divergence]]` it
    declared for a framework file it changed to do so.
  - **Required**, for an app that changed the moved tests in its copy
    of `sync.rs`, `memberships.rs`, `local_users.rs` or `deletions.rs`:
    keep the template's, and carry its own changes over to the
    example's files.

## 2026-11-25: the framework's tests on a table of its own

- **What changed**: the framework's tests use `app_test_notes`, a synced
  table built for tests alone (`core/src/sync/test_notes.rs`), in place
  of posts, see `docs/design/examples-delete.md`. It is behind
  `#[cfg(any(test, feature = "test-tables"))]`, a new core feature that
  `axum/Cargo.toml` and `tauri/Cargo.toml` turn on in
  `[dev-dependencies]`. Sync runs over `sync::tables::list()`, the
  app's `synced_tables::list()` and the test table after it in tests;
  `synced_tables::get` and `position` are now `sync::tables::get` and
  `position`, and the test that every table with sync columns is
  listed moved there too. The axum tests' `test_router()` and
  `test_router_with()` return the `TestRouter` alone, with no post;
  `axum/src/tests/app.rs` has `test_router_with_a_post()`.
- **What an app does**:
  - **Required**: keep `app_core = { workspace = true, features =
    ["test-tables"] }` in the `[dev-dependencies]` of `axum/Cargo.toml`
    and `tauri/Cargo.toml` when the merge conflicts.
  - **Required**, for an app whose `core/src/app/synced_tables.rs`
    conflicts: keep its own `list()`, and drop `get`, `position` and
    the test below it, which are in `sync::tables` now. Code of the
    app's that called `synced_tables::get` or `position` calls
    `sync::tables::get` or `position`.
  - **Required**, for an app with axum tests of its own: write
    `let router = test_router().await;` for
    `let (router, _) = test_router().await;`, and use
    `test_router_with_a_post()` where a test used the post.

## 2026-11-25: the framework names no example

- **What changed**: the framework's code no longer names posts or
  files, see `docs/design/examples-delete.md`. What goes with a deleted
  account, a left or rejoined membership and a deleted community is
  each table's own, by four `SyncedTable` methods with defaults that do
  nothing: `delete_of_user`, `delete_with_membership`,
  `revive_with_membership` and `delete_with_community`. Posts implement
  the first, posts' community rows the two membership ones, and files'
  community rows the last. `DeletionError::Post` is now
  `DeletionError::Table`, and `MembershipError` and `CommunityError`
  have a `Table` variant. The conflicts page links back to Home. A test,
  `framework_check_finds_no_example_named_in_the_framework`, fails on a
  framework file naming an example outside its tests. `framework.toml`
  lists `svelte/src/posts/**` and `svelte/src/files/**` as examples.
- **What an app does**:
  - **Required**, for an app that matches `DeletionError`,
    `MembershipError` or `CommunityError` in its own code: answer the
    `Table` variant, as `axum/src/api_error.rs` does.
  - **Required**, for an app that changed `core/src/app/posts.rs`,
    `posts_communities.rs` or `files_communities.rs`: keep the new
    `SyncedTable` methods in its copy when the merge conflicts, or a
    deleted account keeps its posts, and a left membership its posts'
    community rows.
  - **Optional**: a table of the app's own whose rows go with their
    maker's account, leave with a membership, or go with a community
    implements the method.

## 2026-11-25: the theme per person

- **What changed**: the theme is a preference, `theme` in
  `accounts_preferences`, beside `locale`: per person, so each account
  on a device has its own, synced to their other devices. Its values are
  `helpers::themes::SUPPORTED`, which a core test keeps in step with
  `THEMES` in `svelte/src/lib/layouts/themes.js`, or null for "System".
  `Preferences` has a `theme` field. The theme menu writes it, and the
  pages follow it with `themesFollow` when the current user loads.
  `theme_script.js` keeps the last theme shown on the device for the
  first paint, takes `app:set-theme` with the theme in `detail.theme`,
  and dispatches `app:theme-changed`. A theme chosen before this change
  on a device is replaced by the person's preference, "System" until
  they choose. See `docs/design/locales.md`, "The theme".
- **What an app does**:
  - **Required**, for an app that changed the themes in `themes.js` or
    `theme.css`: list the same ones in `core/src/helpers/themes.rs`,
    declared as a `[[divergence]]`.
  - **Required**, for an app that dispatches `app:set-theme` itself:
    call `themesFollow` instead.
  - **Required**, for an app that builds `Preferences` field by field:
    add `theme: None`.

## 2026-11-25: a file's content on its row

- **What changed**: a row with bytes may keep small text content on the
  row instead, with nothing in the bucket, see
  `docs/design/files-content.md`. `SyncedBytes` has two methods for it,
  with defaults: `content_of_create`, a create's `content` field, and
  `content`, none. A create that carries `content` does not wait for an
  upload, `bytes::local_copy` writes the content on a device with no
  fetch, and `bytes::row_content` answers it on the server, which
  `GET /api/sync/bytes/{table}/{id}/content` now sends itself, sandboxed
  (`content_response` in `axum/src/sync/bytes.rs`). The files example
  uses it: `app_files.content`, by the migration
  `20261125000000_app_files_content_add.sql`, `content` on `FileNew`,
  with `size` and `sha256` worked out from it, at most 64 KB, and
  `files::row_content`, which `GET /api/files/{id}/content` answers.
- **What an app does**:
  - **Required**, for an app that kept the files example: keep the
    migration, and add `content: None` to any `File` or `FileNew` it
    builds field by field.
  - **Required**, for an app that changed `app_files` itself: merge the
    example's changes into its own, or delete the migration if it has
    no `app_files`.
  - **Optional**: a table of the app's own with bytes keeps content on
    its rows by a `content` field in its create and by answering
    `SyncedBytes::content`.
## 2026-11-24: Flash messages

- **What changed**: flash messages are short notices above the page,
  such as "Switched to Alice" or an error. Call
  `flashMessageShow(text, { tone, icon })` from
  `svelte/src/lib/flash_messages.svelte.js`.
  `svelte/src/lib/layouts/FlashMessages.svelte` draws them as daisyUI
  alerts. Several can show at once. Each stays until it is closed or the
  next navigation starts. `Alert` has a new `success` tone.
  `page_load_error.svelte.js` is gone: the router shows a page that
  could not load as an error flash message. The double tap on the avatar
  says who it switched to, and shows its error. The "account was
  deleted" notice is a flash message too, and `accountsIndexUrl` no
  longer takes `{ accountDeleted }`; the `?account_deleted` query is gone.
- **What an app does**:
  - **Required**, for an app that calls `pageLoadErrorShow` or
    `pageLoadErrorClear`: call `flashMessageShow(text, { tone: "error" })`
    or `flashMessagesClear()` instead.
  - **Required**, for an app that calls `accountsIndexUrl({ accountDeleted: true })`:
    call `accountsIndexUrl()`, then show the notice with `flashMessageShow`
    once the navigation finishes.
  - **Optional**: show the app's own notices with `flashMessageShow`, see
    README, Flash messages.

## 2026-11-24: A switch to an account opens its last visited page

- **What changed**: in the app, the router keeps each page loaded as
  the active account's `last_visited_page` device setting. The device's
  own pages, such as `/accounts`, are not kept. A switch to an account
  opens that page again: Switch on `/accounts`, or a double tap on the
  avatar, which switches to the next signed-in account (commit
  `5201fc5`). Signing in and starting the app still land on Home.
  `deviceAccountsSwitch` now answers `{user, last_visited_page}` instead
  of the user. `navigateToUrl` now keeps a URL's query.
- **What an app does**:
  - **Required**, for an app that calls `deviceAccountsSwitch` and uses
    what it answers: read the user from its `user`.

## 2026-11-24: bin/dev creates .env from .env.example

- **What changed**: `bin/dev` copies `.env.example` to `.env` when there
  is no `.env`, as in a new checkout or worktree, and says so. It never
  changes a `.env` that exists.
- **What an app does**:
  - **Required**, for an app that declared a `[[divergence]]` for
    `bin/dev` to do this: remove it from `framework.toml`.
  - **Optional**: keep `.env.example` ready to run as it is, since a new
    worktree's `bin/dev` now starts from it.

## 2026-11-24: Wi-Fi sync icons, no name in the header, a closer page top

- **What changed**: the header's sync status is a Wi-Fi icon online and
  a Wi-Fi-off icon offline, from Lucide: `lucide-static` and
  `svelte/vendor/lucide.js`, the `lucide-*` classes for the icons
  heroicons lacks, are the template's now. The app's name in the header
  on a single-community server is gone again, and with it
  `svelte/src/lib/identity.js`; a test still keeps the `<title>` of
  `svelte/src/index.html` equal to `APP_NAME`. On small windows a page
  starts closer below the header.
- **What an app does**:
  - **Required**: delete `svelte/src/lib/identity.js`, if the merge
    left it.
  - **Required**, for an app that had added Lucide itself: keep the
    template's `svelte/vendor/lucide.js`, the `@plugin` line in
    `svelte/src/app.css` once, and `lucide-static` in
    `svelte/package.json` once, then `pnpm install`.

## 2026-11-24: the app's name in the header on a single-community server

- **What changed**: on small windows, a server with a single community
  shows the app's name in the header, a link to Home, where the
  community menu would be. The pages read the name from the new seam
  `svelte/src/lib/identity.js`, `APP_NAME`; a test of the Tauri app
  keeps it, and the `<title>` of `svelte/src/index.html`, equal to
  `APP_NAME` in `core/src/app/identity.rs`.
- **What an app does**: **Required**: set `APP_NAME` in
  `svelte/src/lib/identity.js` and the `<title>` in
  `svelte/src/index.html` to the app's name; `cargo test --workspace`
  fails until they agree.

## 2026-11-24: no bounce on the desktop, a see-through header on small windows

- **What changed**: the desktop app's window no longer bounces past the
  page's ends (`overscroll-behavior: none`), as the phone's doesn't.
  Below 40rem the header, which scrolls away with the page, has no
  background and no line under it, so the page's background shows
  through it.
- **What an app does**: **Optional**: an app with a background of its
  own at the top of its pages, such as a pattern, may start it at the
  window's top below 40rem, behind the header and a phone's status bar.

## 2026-11-24: the sign-in scheme checked against the app's identifier

- **What changed**: a test of the Tauri app fails when `APP_URL_SCHEME`
  in `svelte/src/lib/routes.js` differs from `APP_IDENTIFIER` in
  `core/src/app/identity.rs`. Different, the iPhone's sign-in page
  showed the code to paste instead of returning to the app.
- **What an app does**: **Required**: set `APP_URL_SCHEME` to the app's
  identifier, the bundle identifier in `tauri/tauri.conf.json`.

## 2026-11-24: landing on Home after signing in, or the app's choice

- **What changed**: signing in, signing up, starting as a guest and
  switching account land on `pageAfterSignInUrl()`, in the seam
  `svelte/src/lib/pages.js`, which returns Home; they landed on Posts.
- **What an app does**: **Optional**: return another page from
  `pageAfterSignInUrl()`, for everyone or person by person.

## 2026-11-24: Avatar, the initials when a picture doesn't load

- **What changed**: the core component `Avatar` draws a person's
  picture, else their initials, else a person icon, and the initials
  when the picture doesn't load, such as a dev server's `localhost`
  address seen from a phone, or a deleted file. `AccountMenu` and
  `ProfileEditPage` use it. `.avatar-initials` no longer sets a size;
  `.avatar-sm` (28px) and `.avatar-lg` (5rem) do.
- **What an app does**:
  - **Optional**: `<Avatar user={...} />` wherever the app shows a
    person's picture, in place of an `<img>` of `avatar_url`.
  - **Required**, for an app that used `.avatar-initials` itself: add
    `.avatar-sm` beside it for its old size.

## 2026-11-24: the app's name in the identity seam

1f7ddaa.

- **What changed**: `APP_NAME` moved from the framework's
  `core/src/services/mailer/mails.rs` to the seam
  `core/src/app/identity.rs`, beside `APP_IDENTIFIER`. It names the app
  in its emails and is the server's name when `SERVER_DISPLAY_NAME` is
  unset. A test of the Tauri app keeps it equal to the `productName`
  and the main window's `title` in `tauri/tauri.conf.json`.
- **What an app does**:
  - **Required**: set `APP_NAME` in `core/src/app/identity.rs` to the
    app's name, the same as `productName` and the main window's `title`
    in `tauri/tauri.conf.json`; `cargo test --workspace` fails until
    the three agree.
  - **Required**, for an app that changed `APP_NAME` in `mails.rs`:
    move its value to `identity.rs` and remove that `[[divergence]]`
    from `framework.toml`.

## 2026-11-24: support, the forum and communities can be turned off

da06b1c, aa0b178, 0b57080, a01cf2e.

- **What changed**: `SERVER_SETTINGS` takes `"support": false` and
  `"forum": false` in `features`, and `"communities": "single"` beside
  `features`, see "Server settings" in `docs/design/multi-server.md`.
  A disabled app has no tab and its paths redirect to Home. With a
  single community the community menu, the Communities tab and the
  community choices on the post and file forms are gone, and a local
  user's communities are merged into the account's when they sign up
  or sign in, through each synced table's
  `SyncedTable::move_rows_to_community`. `svelte/src/lib/pages.js`
  gained `APP_PAGES_REQUIRED_FEATURES`, the feature each app's pages
  need.
- **What an app does**:
  - **Optional**: an app without support, a forum or several
    communities adds those keys to `SERVER_SETTINGS` in `.env.example`
    and `.env`, and in each deployment's environment.
  - **Optional**: an app of its own that a server may turn off gets a
    field in `core/src/app/features.rs` and its path in
    `APP_PAGES_REQUIRED_FEATURES`.
  - **Required**, for an app with synced tables of its own in
    communities: implement `move_rows_to_community` for each, as
    `core/src/app/posts_communities.rs` does. The default moves nothing,
    so on a single-community server a local user's rows would be left
    in a community that is deleted.

## 2026-11-24: wide pages

27d8544.

- **What changed**: `Page` takes `wide`, a wider column, for tables,
  code or long lines.
- **What an app does**: **Optional**: `<Page wide>` on such pages, in
  place of a width of the app's own.

## 2026-11-24: bin/dev on the tailnet

bcd10f1.

- **What changed**: when Tailscale is installed and up, `bin/dev` builds
  the pages and runs `tailscale serve` for the web server, so a phone on
  the tailnet reaches it at the machine's tailnet name, on the web
  server's port.
- **What an app does**: **Optional**: `TAILSCALE_SERVE=false` in `.env`
  keeps the web server off the tailnet.

## 2026-11-23: the app's own pages, services, server tasks and state

a10c3c2, 7fe89a5, 0e3f24f, a904116, 0ae5f29, 8fe6257.

- **What changed**: new seams for an app's own parts:
  `svelte/src/lib/pages.js` (its pages, out of `router.js`),
  `core/src/services.rs` (its clients of other services),
  `core/src/app/server_tasks.rs` (tasks the server runs while it is up,
  each a `ServerTask`) and `core/src/app/server_state.rs` (what the
  server keeps between requests, `ServerState`, which `ServerTask::run`
  receives too). A route that must not answer a page merely open in a
  signed-in browser takes `CurrentUserFromBearerToken`. `bin/dev` tells
  the web server where the Svelte dev server is, `PAGES_DEV_URL`.
- **What an app does**:
  - **Required**, for an app that added pages to `router.js`: list them
    in `APP_PAGES` in `pages.js` and take `router.js` back to the
    template's.
  - **Required**, for an app with a `ServerTask`: give its `run` the
    `state: &Arc<ServerState>` argument.
  - **Optional**: keep a cache or a background loop of the app's in
    `ServerState` and a `ServerTask`.

## 2026-11-23: the header scrolls away on small windows

5927fa3.

- **What changed**: below 40rem the app's header is the top of the page
  and scrolls away with it; on wider windows it stays fixed.
- **What an app does**: **Required**, for an app with sticky elements:
  stick them below the header on wide windows,
  `top: calc(var(--app-header-inset-top) + var(--app-header-height))`,
  and at the window's top below 40rem.

## 2026-11-23: sign-in by password alone, nothing sold

11782b4, 29e12e5.

- **What changed**: `SERVER_SETTINGS` takes
  `"accounts_sign_in_code": false` (sign in by password alone) and
  `"accounts_purchasing": false` (nothing sold); the server's command
  line makes, resets and deletes accounts (`accounts users`); `bin/dev`
  reads `SERVER_SETTINGS` from `.env`.
- **What an app does**: **Optional**: an app whose accounts are made by
  hand, or that sells nothing, sets those keys in `.env.example`.

## 2026-11-23: every page through ttag, checked by bin/lint

bc4c8df, 1aa2a1d, 37e6fb0, ea5f927, 191f655.

- **What changed**: every word a page shows goes through ttag, and
  `pnpm translations:check`, run by `bin/lint`, fails on English that
  skips it; a person chooses their language; emails are sent in it;
  times and money are shown in it, through `svelte/src/lib/formats.js`;
  an app lists its own languages in `core/src/app/locales.rs`.
- **What an app does**: **Required**: write the app's pages' words
  through `t`, `ngettext` or `jt`, show dates and amounts through
  `formats.js`, and run `bin/lint` before a commit.

(2026-11-22's changes, server settings, signing in to another server
and the sign-in pages, are not written up here; see `git log`.)

## 2026-11-21: the template's own files, checked

- **What changed**: sync runs over a registry of synced tables
  (`core/src/app/synced_tables.rs`) and moved to `core/src/sync/`; the
  bytes of synced rows are `core/src/sync/bytes.rs`; jobs are
  `core/src/jobs.rs` with an app's own in `core/src/app/jobs.rs`;
  `framework.toml` and `framework.lock` name and check the template's
  files.
- **What an app does**: list each synced table of its own in
  `synced_tables.rs`, implementing `SyncedTable` (and `SyncedBytes` for
  one with bytes) in the table's module, in place of the `match`
  statements sync used to have; add its jobs to `core/src/app/jobs.rs`;
  move its own changes to template files into `[[divergence]]` entries
  in `framework.toml`, or send them back with `bin/framework contribute`.
