// The project the open page is in, which the header's breadcrumbs name:
// each of a project's pages loads it with currentProjectLoad(id). The
// project's id is in the page's path, so the gutter and the breadcrumbs
// never wait for it, see project_sections.js.
import { projectsGet } from "../core/index.js";

/** @type {{value: import("../core/http-api.js").Project | null}} */
export const currentProject = $state({ value: null });

/**
 * Loads the project and keeps it as the current one.
 * @param {string} id
 */
export async function currentProjectLoad(id) {
  const project = await projectsGet(id);
  currentProject.value = project;
  return project;
}
