<!-- A page of one of a project's sections (Agents, Code, Artifacts): the
     project loaded from the page's path as the current project, which
     the breadcrumbs name, then the page's title, a link up a level
     (`backHref`), with its `description` under it, a short sentence
     about the page, then the section's content. The project's actions
     stay on its overview; a section's own buttons go beside its title. -->
<script>
  import { t } from "ttag";
  import { pathParams } from "../../lib/router.js";
  import { loaded } from "../../lib/loaded.svelte.js";
  import { currentProjectLoad } from "../../lib/arc/current_project.svelte.js";
  import { ErrorMessage, Text } from "../../lib/components/index.js";
  import PageHeader from "../../lib/arc/components/PageHeader.svelte";
  import PageWithBackground from "../../lib/arc/components/PageWithBackground.svelte";

  /**
   * @typedef {Object} Props
   * @property {string} title the section's name
   * @property {string} backHref the page a level up
   * @property {string} description what the page shows, in a sentence or two
   * @property {import("svelte").Snippet<[import("../../lib/core/http-api.js").Project]>} children the section, given the project
   * @property {import("svelte").Snippet} [actions] the section's buttons, beside its title
   * @property {any} [class] the page's, such as a wider column
   */

  /** @type {Props} */
  let { title, backHref, description: descriptionText, children, actions, class: class_ } = $props();

  const project = loaded(() => currentProjectLoad(pathParams().id), { table: "app_projects" });
</script>

<PageWithBackground class={class_}>
  <PageHeader {actions} {backHref}>
    {title}
    {#snippet description()}{descriptionText}{/snippet}
  </PageHeader>
  {#if project.needsConnection}
    <Text tone="muted">{t`Projects need a connection to the server.`}</Text>
  {/if}
  <ErrorMessage message={project.error} />
  {#if project.value}
    {@render children(project.value)}
  {/if}
</PageWithBackground>
