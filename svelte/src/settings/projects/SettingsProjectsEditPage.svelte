<!-- The projects' settings, at /settings/projects/edit: the directories
     New project finds repositories in, and where artifacts go. They are
     kept in the current community's settings, see
     core/src/app/repositories.rs. Below the form, each saved directory
     with how many repositories it holds. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { communitiesGet, communitiesSettingsUpdate, repositoriesList } from "../../lib/core/index.js";
  import { currentCommunityIdGet } from "../../lib/current_community.svelte.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { settingsIndexUrl } from "../../lib/routes.js";
  import { Button, ErrorMessage, Heading, Input, Label, Page, Text, Textarea } from "../../lib/components/index.js";

  /** @type {Record<string, any>} */
  let settings = $state({});
  let communityId = $state("");
  let directoriesText = $state("");
  let artifactsDirectory = $state("");
  let busy = $state(false);
  let error = $state("");
  let saved = $state(false);

  const community = loaded(async () => {
    const id = await currentCommunityIdGet();
    if (!id) throw new Error(t`Log in to change the projects' settings.`);
    communityId = id;
    settings = (await communitiesGet(id)).row.community.settings;
    directoriesText = (settings.projects_repository_directories ?? []).join("\n");
    artifactsDirectory = settings.projects_artifacts_directory ?? "";
    return id;
  });

  const repositories = loaded(async () => {
    const id = await currentCommunityIdGet();
    return id ? repositoriesList(id) : undefined;
  });

  /** @param {{full_path: boolean, exists: boolean, repository_count: number}} directory */
  function describe(directory) {
    if (!directory.full_path) return t`Not a full path: start it with / or ~/`;
    if (!directory.exists) return t`Not found`;
    const count = directory.repository_count;
    if (count === 0) return t`No repositories`;
    return ngettext(msgid`${count} repository`, `${count} repositories`, count);
  }

  /** @param {SubmitEvent} event */
  async function save(event) {
    event.preventDefault();
    busy = true;
    error = "";
    saved = false;
    try {
      const updated = await communitiesSettingsUpdate(communityId, {
        ...settings,
        projects_repository_directories: directoriesText
          .split("\n")
          .map((line) => line.trim())
          .filter(Boolean),
        projects_artifacts_directory: artifactsDirectory.trim() || null,
      });
      settings = updated.settings;
      saved = true;
      await repositories.reload();
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Page>
  <Heading level={1}>{t`Projects settings`}</Heading>
  <ErrorMessage message={community.error} />
  {#if community.value}
    <form class="flex max-w-2xl flex-col gap-4" onsubmit={save}>
      <Label text={t`Repository directories`}>
        <!-- untranslated: paths -->
        <Textarea bind:value={directoriesText} class="font-mono" rows="4" placeholder="~/code" spellcheck="false" />
        <Text tone="muted" size="sm">
          {t`One per line: a repository, or a folder of them such as ~/code. New project offers the repositories found here.`}
        </Text>
      </Label>
      <Label text={t`Artifacts directory`}>
        <!-- untranslated: a path -->
        <Input bind:value={artifactsDirectory} class="font-mono" placeholder="artifacts" spellcheck="false" />
        <Text tone="muted" size="sm">
          {t`Inside each repository, or a full path (starting with / or ~/) that holds a folder per repository. Each project gets a folder in it.`}
        </Text>
      </Label>
      <ErrorMessage message={error} />
      {#if saved}
        <Text tone="muted">{t`Saved.`}</Text>
      {/if}
      <div class="flex justify-end gap-2">
        <Button variant="ghost" href={settingsIndexUrl()}>{t`Back`}</Button>
        <Button variant="primary" type="submit" disabled={busy}>{t`Save`}</Button>
      </div>
    </form>

    <ErrorMessage message={repositories.error} />
    {#if repositories.value?.directories.length}
      <Heading level={2}>{t`Found`}</Heading>
      <ul class="flex max-w-2xl flex-col gap-1">
        {#each repositories.value.directories as directory (directory.path)}
          <li class="flex justify-between gap-4">
            <!-- untranslated: a path -->
            <span class="font-mono">{directory.path}</span>
            <Text tone="muted">{describe(directory)}</Text>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</Page>
