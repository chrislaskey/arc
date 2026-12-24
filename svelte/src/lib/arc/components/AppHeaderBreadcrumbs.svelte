<!-- The app's name and the page's breadcrumbs (../breadcrumbs.js), in the
     app's header: "Arc  Projects › New project", or inside a project
     "Arc  Projects › Sign-in providers › Agents", with a switcher beside
     the project's name and an agent's. Hidden on small windows, whose
     header comes later. -->
<script>
  import { t } from "ttag";
  import { Icon } from "../../components/index.js";
  import { currentPathname } from "../../router.js";
  import { breadcrumbsFor } from "../breadcrumbs.js";
  import { currentAgent } from "../current_agent.svelte.js";
  import { currentProject } from "../current_project.svelte.js";
  import AgentsSwitcher from "./AgentsSwitcher.svelte";
  import ProjectsSwitcher from "./ProjectsSwitcher.svelte";

  let breadcrumbs = $derived(breadcrumbsFor(currentPathname(), currentProject.value, currentAgent.value));
</script>

<div class="flex min-w-0 items-center gap-3 px-2 max-sm:hidden" data-tauri-drag-region>
  <!-- untranslated: the app's name -->
  <span class="font-semibold" data-tauri-drag-region>Arc</span>
  {#if breadcrumbs.length > 0}
    <nav class="flex min-w-0 items-center gap-1 text-sm" aria-label={t`Breadcrumbs`}>
      {#each breadcrumbs as breadcrumb, index (index)}
        {#if index > 0}
          <Icon name="hero-chevron-right-micro" class="size-4 flex-none text-base-content/40" />
        {/if}
        {#if breadcrumb.href}
          <a href={breadcrumb.href} class="truncate rounded px-1 text-base-content/70 hover:bg-base-content/5 hover:text-base-content">
            {breadcrumb.label}
          </a>
        {:else}
          <span class="truncate px-1 font-medium" aria-current="page">{breadcrumb.label}</span>
        {/if}
        {#if breadcrumb.switcher?.kind === "projects"}
          <ProjectsSwitcher projectId={breadcrumb.switcher.projectId} />
        {:else if breadcrumb.switcher?.kind === "agents"}
          {#key breadcrumb.switcher.projectId}
            <AgentsSwitcher projectId={breadcrumb.switcher.projectId} agentId={breadcrumb.switcher.agentId} />
          {/key}
        {/if}
      {/each}
    </nav>
  {/if}
</div>
