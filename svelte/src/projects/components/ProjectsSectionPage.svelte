<!-- A page of one of a project's sections (Agents, Code, Artifacts): the
     project loaded from the page's path as the current project, which
     the breadcrumbs name, then the section's title with the branch under
     it, and after the branch the page's own `description`, then the
     section's content. The project's actions stay on its
     overview; a section's own buttons go beside its title. -->
<script>
  import { t } from "ttag";
  import { pathParams } from "../../lib/router.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../../lib/arc/current_project.svelte.js";
  import { ErrorMessage, Icon, Text } from "../../lib/components/index.js";
  import PageHeader from "../../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../../lib/arc/components/PageWithBackground.svelte";

  /**
   * @typedef {Object} Props
   * @property {string} title the section's name
   * @property {import("svelte").Snippet<[import("../../lib/core/http-api.js").Project]>} children the section, given the project
   * @property {import("svelte").Snippet} [actions] the section's buttons, beside its title
   * @property {import("svelte").Snippet} [description] more about the page, after the branch
   */

  /** @type {Props} */
  let { title, children, actions, description } = $props();

  const project = loaded(() => currentProjectLoad(pathParams().id), { table: "app_projects" });
</script>

<PageWithBackground>
  <PageHeader {actions}>
    {title}
    {#snippet description()}
      {#if project.value}
        <!-- untranslated: a branch name -->
        <span class="inline-flex items-center gap-1 font-mono text-sm">
          <Icon name="hero-arrows-right-left-micro" class="size-4" />{project.value.branch}
        </span>
      {/if}
      {#if description}
        <span class="ml-3 inline-flex min-w-0 items-center gap-1 text-sm">{@render description()}</span>
      {/if}
    {/snippet}
  </PageHeader>
  {#if project.needsConnection}
    <Text tone="muted">{t`Projects need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={project.error} />
  {#if project.value}
    {@render children(project.value)}
  {/if}
</PageWithBackground>
