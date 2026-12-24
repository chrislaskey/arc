<!-- The switcher beside the project's name in the breadcrumbs: a menu of
     the community's other projects, then All projects and New project.
     A project opens in the section open now, its Agents at the agents
     page last opened there. A double click opens the project opened
     before this one (../recently_opened.svelte.js). -->
<script>
  import { t } from "ttag";
  import { projectsList } from "../../core/index.js";
  import { currentCommunityIdGet } from "../../current_community.svelte.js";
  import { loaded } from "../../loaded.svelte.js";
  import { currentPathname, navigateToUrl } from "../../router.js";
  import { homeUrl, projectsNewUrl } from "../../routes.js";
  import { projectSections } from "../project_sections.js";
  import { recentlyOpenedAgentsUrl, recentlyOpenedPreviousProjectId } from "../recently_opened.svelte.js";
  import ChoiceMenu from "./ChoiceMenu.svelte";

  /** @type {{ projectId: string }} */
  let { projectId } = $props();

  const projects = loaded(
    async () => {
      const communityId = await currentCommunityIdGet();
      return communityId ? await projectsList(communityId) : [];
    },
    { table: "app_projects" },
  );

  let otherProjects = $derived((projects.value ?? []).filter(({ id }) => id !== projectId));
  let previousProjectId = $derived(
    recentlyOpenedPreviousProjectId(
      projectId,
      otherProjects.map(({ id }) => id),
    ),
  );

  /**
   * The other project's page in the section open now.
   * @param {string} otherProjectId
   */
  function switchedUrl(otherProjectId) {
    const pathname = currentPathname();
    const sectionId = projectSections(projectId).find(({ opens }) => opens(pathname))?.id ?? "project";
    if (sectionId === "agents") return recentlyOpenedAgentsUrl(otherProjectId);
    const section = projectSections(otherProjectId).find(({ id }) => id === sectionId);
    return section?.href ?? projectSections(otherProjectId)[0].href;
  }

  function openPreviousProject() {
    if (previousProjectId) navigateToUrl(switchedUrl(previousProjectId));
  }
</script>

<ChoiceMenu
  icon="hero-chevron-up-down-micro"
  caret={false}
  title={t`Switch project`}
  class="btn btn-ghost btn-xs btn-square"
  align="start"
  onopen={projects.reload}
  ondoubleclick={openPreviousProject}
>
  {#snippet children({ close })}
    {#each otherProjects as project (project.id)}
      <li>
        <a href={switchedUrl(project.id)} class="flex flex-col items-start gap-0.5" onclick={close}>
          <span class="font-semibold">{project.name}</span>
          <!-- untranslated: a branch name -->
          <span class="font-mono text-xs text-base-content/60">{project.branch}</span>
        </a>
      </li>
    {:else}
      <li class="menu-disabled"><span>{projects.loading ? t`Loading…` : t`No other projects`}</span></li>
    {/each}
    <li class="mt-1 border-t border-base-300 pt-1"><a href={homeUrl()} onclick={close}>{t`All projects`}</a></li>
    <li><a href={projectsNewUrl()} onclick={close}>{t`New project`}</a></li>
  {/snippet}
</ChoiceMenu>
