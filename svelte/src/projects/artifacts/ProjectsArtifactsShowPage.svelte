<!-- An artifact, at /projects/:id/artifacts/<path>: the file shown in
     the app by its kind (components/ArtifactView.svelte), with Open in
     browser, which opens its link in the system browser, and Reload.
     Asked again every few seconds while visible; once the file changed,
     its picture or frame loads again. See
     docs/suggestions/arc-artifacts.md. -->
<script>
  import { t } from "ttag";
  import { pathParams } from "../../lib/router.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../../lib/arc/current_project.svelte.js";
  import { projectsArtifactsIndexUrl } from "../../lib/routes.js";
  import { artifactsGet, artifactsLinksCreate, artifactsLinksOpen } from "../../lib/core/index.js";
  import { errorMessageOf } from "../../lib/error_message.js";
  import { Button, ErrorMessage, Icon, Text } from "../../lib/components/index.js";
  import { fileSize } from "../../lib/file_size.js";
  import { repeatWhileVisible } from "../../lib/arc/repeat_while_visible.js";
  import PageHeader from "../../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../../lib/arc/components/PageWithBackground.svelte";
  import { timeAgo } from "../agents/components/messages_formats.js";
  import ArtifactView from "./components/ArtifactView.svelte";
  import { ARTIFACTS_REFRESH_MS, artifactFolder, artifactKindLabel, artifactName, artifactUrl } from "./components/artifacts.js";

  const id = pathParams().id;
  const path = pathParams().path;
  loaded(() => currentProjectLoad(id), { table: "app_projects" });
  const artifact = loaded(() => artifactsGet(id, path), { table: "app_projects" });
  const link = loaded(() => artifactsLinksCreate(id), { table: "app_projects" });

  $effect(() => repeatWhileVisible(artifact.reload, ARTIFACTS_REFRESH_MS));

  let reloads = $state(0);
  let openError = $state("");

  let url = $derived(artifact.value && link.value ? artifactUrl(link.value, artifact.value.file) : null);

  async function reload() {
    await artifact.reload();
    reloads += 1;
  }

  async function openInBrowser() {
    if (!url) return;
    openError = "";
    try {
      await artifactsLinksOpen(url);
    } catch (problem) {
      openError = errorMessageOf(problem);
    }
  }
</script>

<PageWithBackground>
  <PageHeader backHref={projectsArtifactsIndexUrl(id)}>
    <!-- untranslated: a file's name -->
    {artifactName(path)}
    {#snippet description()}
      {#if artifact.value}
        {@const file = artifact.value.file}
        <span class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
          {#if artifactFolder(file.path)}
            <!-- untranslated: a folder -->
            <span class="font-mono">{artifactFolder(file.path)}/</span>
          {/if}
          <span>{artifactKindLabel(file.kind)} · {fileSize(file.size)} · {timeAgo(Date.parse(file.modified_at))}</span>
        </span>
      {/if}
    {/snippet}
    {#snippet actions()}
      <div class="flex gap-2">
        {#if artifact.value?.file.kind === "html"}
          <Button size="sm" variant="ghost" onclick={reload}>
            <Icon name="hero-arrow-path-micro" class="size-4" />
            {t`Reload`}
          </Button>
        {/if}
        <Button size="sm" disabled={!url} onclick={openInBrowser}>
          <Icon name="hero-arrow-top-right-on-square-micro" class="size-4" />
          {t`Open in browser`}
        </Button>
      </div>
    {/snippet}
  </PageHeader>
  {#if artifact.needsConnection}
    <Text tone="muted">{t`Artifacts need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={artifact.error} />
  <ErrorMessage message={link.error} />
  <ErrorMessage message={openError} />
  {#if artifact.value}
    <ArtifactView artifact={artifact.value} {url} {reloads} />
  {/if}
</PageWithBackground>
