<!-- The settings, at /settings, which anyone sees: the app's version, the
     links to the public website, the setup guide when the app says so
     (docs/design/setup-guide.md), and the theme. Someone signed in sees
     a link to Arc's projects settings, in the Mac app the Quick Agent's,
     then the account menu's content, AccountMenuContent. -->
<script>
  import { t } from "ttag";
  import { publicPagesOpen, setupGuideGet, versionGet } from "../lib/core/index.js";
  import { loaded } from "../lib/loaded.svelte.js";
  import { SETTINGS_INDEX_PATH, settingsPresetsEditUrl, settingsProjectsEditUrl, settingsQuickAgentEditUrl, setupIndexUrl } from "../lib/routes.js";
  import { quickAgentWindow, quickAgentWindowLoad } from "../lib/arc/quick_agent_window.svelte.js";
  import { currentUser } from "../lib/current_user.svelte.js";
  import { translationsShown } from "../lib/translations.js";
  import AccountMenuContent from "../lib/layouts/AccountMenuContent.svelte";
  import ThemeChoices from "../lib/layouts/ThemeChoices.svelte";
  import { ErrorMessage, Heading, Link, Page, Text } from "../lib/components/index.js";

  const version = loaded(versionGet);
  const setupGuide = loaded(() => setupGuideGet("settings_page"));
  const locale = translationsShown();
  $effect(() => quickAgentWindowLoad());
  const prefix = locale === "en" ? "" : `/${locale}`;

  /** @param {MouseEvent} event @param {"home" | "terms"} page */
  function open(event, page) {
    event.preventDefault();
    publicPagesOpen(page, locale);
  }
</script>

<Page>
  <Heading level={1}>{t`Settings`}</Heading>
  <ErrorMessage message={version.error} />
  {#if version.value}
    <Text>{t`Version ${version.value}`}</Text>
  {/if}
  <ul class="flex flex-col gap-2">
    <li><Link href={prefix || "/"} onclick={(event) => open(event, "home")}>{t`Website`}</Link></li>
    <li><Link href={`${prefix}/terms`} onclick={(event) => open(event, "terms")}>{t`Terms of Service`}</Link></li>
    {#if setupGuide.value?.shown}
      <li><Link href={setupIndexUrl({ from: "settings_page", returnTo: SETTINGS_INDEX_PATH })}>{t`Setup guide`}</Link></li>
    {/if}
  </ul>
  <Heading level={2}>{t`Theme`}</Heading>
  <ul class="menu w-full max-w-xs p-0">
    <ThemeChoices />
  </ul>
  {#if currentUser.value}
    <Heading level={2}>{t`Projects`}</Heading>
    <ul class="flex flex-col gap-2">
      <li><Link href={settingsProjectsEditUrl()}>{t`Repository directories and artifacts`}</Link></li>
      <li><Link href={settingsPresetsEditUrl()}>{t`Presets`}</Link></li>
    </ul>
    {#if quickAgentWindow.value}
      <Heading level={2}>{t`Quick agent`}</Heading>
      <ul class="flex flex-col gap-2">
        <li><Link href={settingsQuickAgentEditUrl()}>{t`Shortcut, start command and Restart`}</Link></li>
      </ul>
    {/if}
    <Heading level={2}>{t`Account`}</Heading>
    <div class="w-full max-w-xs"><AccountMenuContent /></div>
  {/if}
</Page>
