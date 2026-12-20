<!-- Arc's home page, at /home (and / in the apps): the projects, each one
     feature in a worktree of its own, and New project. Signed out, Log in.
     The list is a placeholder until projects are stored. -->
<script>
  import { t } from "ttag";
  import { hasDeviceAccounts } from "../lib/core/index.js";
  import { currentUser } from "../lib/current_user.svelte.js";
  import { accountsIndexUrl, accountsSignInUrl, projectsNewUrl } from "../lib/routes.js";
  import { Button, Icon, Panel, Text } from "../lib/components/index.js";
  import PageHeader from "../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../lib/arc/components/PageWithBackground.svelte";
</script>

<PageWithBackground>
  <PageHeader>
    {t`Projects`}
    {#snippet description()}
      {t`Each project is one feature: a branch in a worktree of its own, with its chats, code and artifacts.`}
    {/snippet}
    {#snippet actions()}
      {#if currentUser.value}
        <Button variant="primary" href={projectsNewUrl()}>
          <Icon name="hero-plus-micro" class="size-4" />
          {t`New project`}
        </Button>
      {:else}
        <Button variant="primary" href={hasDeviceAccounts ? accountsIndexUrl() : accountsSignInUrl()}>{t`Log in`}</Button>
      {/if}
    {/snippet}
  </PageHeader>

  {#if currentUser.value}
    <Panel class="items-center py-10 text-center">
      <Text>{t`No projects yet.`}</Text>
      <Text tone="muted">{t`New project makes a worktree on a new branch, ready for its first chat.`}</Text>
    </Panel>
  {/if}
</PageWithBackground>
