<!-- The app's navigation: a gutter down the window's left edge with a tab
     per part of the app, the open one joined to the page like a file
     folder's tab, and at the bottom, below the
     app's header (AppHeader), the Settings tile. On the desktop its empty parts drag the
     window. On small windows the gutter is hidden and BottomBar
     takes its place. Arc's gutter: Home, a line, then inside a project
     its sections (Project, Agents, Code and Artifacts), elsewhere
     + Project (the New project page), see
     docs/suggestions/arc-projects-and-review.md. Agents, Code and
     Artifacts open the page last opened in them in the project, such as
     an agent's or a review's, and a double click the section's own page
     (../arc/recently_opened.svelte.js).
     Arc has no Communities, Support or Forum tabs.
     A visitor sees Home only; staff on the web see Ops,
     another entry, which the router leaves to the browser (`target`).
     The open tab is the one whose path the page's starts with. An app
     whose required setting is false (APP_PAGES_REQUIRED_SETTINGS) has
     no tab. -->
<script>
  import { untrack } from "svelte";
  import { t } from "ttag";
  import BottomBar from "./BottomBar.svelte";
  import Icon from "../components/Icon.svelte";
  import { folderTabPath } from "./folder_tab.js";
  import { currentPathname, navigateToUrl } from "../router.js";
  import { homeUrl, opsHomeUrl, projectsNewUrl, settingsIndexUrl } from "../routes.js";
  import { currentUser } from "../current_user.svelte.js";
  import { currentServer, currentServerLoad } from "../current_server.svelte.js";
  import { APP_PAGES_REQUIRED_SETTINGS } from "../pages.js";
  import { projectIdOfPath, projectSections } from "../arc/project_sections.js";
  import { recentlyOpenedSectionUrl, recentlyOpenedUpdate } from "../arc/recently_opened.svelte.js";

  /** @typedef {{ id: string, label: string, icon: string, href: string, target?: string, opens?: (pathname: string) => boolean, doubleClickHref?: string }} Link */

  $effect(() => {
    const pathname = currentPathname();
    untrack(() => recentlyOpenedUpdate(pathname));
  });

  /**
   * The project's sections, each opening the page last opened in it.
   * @param {string} id
   * @returns {Link[]}
   */
  function projectLinks(id) {
    return projectSections(id).map((section) => {
      const href = recentlyOpenedSectionUrl(id, section.id);
      return href === section.href ? section : { ...section, href, doubleClickHref: section.href };
    });
  }

  /**
   * @param {MouseEvent} event
   * @param {Link} link
   */
  function openOnDoubleClick(event, link) {
    if (!link.doubleClickHref || event.detail !== 2) return;
    event.preventDefault();
    navigateToUrl(link.doubleClickHref, { replace: true });
  }

  currentServerLoad().catch(() => {});

  /** @param {Link} link */
  function linkEnabled({ href }) {
    const setting = APP_PAGES_REQUIRED_SETTINGS[href];
    const settings = /** @type {Record<string, unknown> | undefined} */ (currentServer.value?.settings);
    return !setting || (settings?.[setting] ?? true);
  }

  let projectId = $derived(projectIdOfPath(currentPathname()));

  /** @type {Link[]} */
  let everyLink = $derived([
    { id: "home", label: t`Home`, icon: "hero-home", href: homeUrl() },
    ...(currentUser.value
      ? projectId
        ? projectLinks(projectId)
        : [{ id: "projects-new", label: t`Project`, icon: "hero-plus", href: projectsNewUrl() }]
      : []),
    ...(currentUser.value?.permissions?.includes("ops:app:get")
      ? [{ id: "ops", label: t`Ops`, icon: "hero-wrench-screwdriver", href: opsHomeUrl(), target: "_self" }]
      : []),
  ]);

  let links = $derived(everyLink.filter(linkEnabled));

  const settingsHref = settingsIndexUrl();
  let settingsOpen = $derived(currentPathname() === settingsHref || currentPathname().startsWith(`${settingsHref}/`));

  let current = $derived(
    settingsOpen
      ? "settings"
      : (links.find(({ href, opens }) =>
          opens ? opens(currentPathname()) : currentPathname() === href || currentPathname().startsWith(`${href}/`),
        )?.id ?? ""),
  );

  /* The shape spills this far under the page, so the two never show a seam;
     it is clipped there, so it never covers the page. */
  const OVERLAP = 2;
  const CORNER_RADIUS = 10;
  const FEET_RADIUS = 10;

  let width = $state(0);
  let height = $state(0);
  /** @type {Record<string, HTMLElement>} */
  let tiles = $state({});

  // Measured again whenever the gutter is, or the open tab changes.
  let shape = $derived.by(() => {
    if (height === 0) return "";
    const tile = tiles[current];
    const tab = tile ? { left: tile.offsetLeft, top: tile.offsetTop, bottom: tile.offsetTop + tile.offsetHeight } : null;
    return folderTabPath({
      width: width + OVERLAP,
      height,
      edge: width,
      tab,
      cornerRadius: CORNER_RADIUS,
      feetRadius: FEET_RADIUS,
    });
  });
</script>

<nav class="app-gutter" aria-label={t`Main`} bind:clientWidth={width} bind:clientHeight={height}>
  <svg class="tab-shape" width={width + OVERLAP} {height} style="clip-path: inset(0 {OVERLAP}px 0 0)" aria-hidden="true">
    <path d={shape} />
  </svg>
  <div class="gutter-top"></div>
  {#each links as link (link.id)}
    <a href={link.href} target={link.target} class="tile" class:current={current === link.id} bind:this={tiles[link.id]} onclick={(event) => openOnDoubleClick(event, link)}>
      <Icon name={link.icon} class="tile-icon" />
      {link.label}
    </a>
    {#if link.id === "home" && links.length > 1}
      <div class="mx-4 my-4 border-t border-base-content/15" aria-hidden="true"></div>
    {/if}
  {/each}
  <div class="spacer" data-tauri-drag-region></div>
  <a href={settingsHref} class="tile" class:current={current === "settings"} bind:this={tiles.settings}>
    <Icon name="hero-cog-6-tooth" class="tile-icon" />
    {t`Settings`}
  </a>
</nav>

<BottomBar {links} {current} />
