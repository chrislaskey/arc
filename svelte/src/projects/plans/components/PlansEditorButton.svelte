<!-- Open in vim: opens the file in vim, in a new Rex window on the
     server's machine (core/src/app/plans_editor_windows.rs). Reload shows
     the edit once saved. An error shows under the page's title. -->
<script>
  import { t } from "ttag";
  import { plansEditorWindowsCreate } from "../../../lib/core/index.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { Button, Icon } from "../../../lib/components/index.js";

  /**
   * @typedef {Object} Props
   * @property {string} projectId
   * @property {string} plan the plan's folder name
   * @property {string} path the file, from the plan's folder
   * @property {(message: string) => void} onerror
   */

  /** @type {Props} */
  let { projectId, plan, path, onerror } = $props();

  let opening = $state(false);

  async function open() {
    opening = true;
    onerror("");
    try {
      await plansEditorWindowsCreate(projectId, plan, path);
    } catch (problem) {
      onerror(errorMessageOf(problem));
    } finally {
      opening = false;
    }
  }
</script>

<Button size="sm" disabled={opening} onclick={open}>
  <Icon name="hero-command-line-micro" class="size-4" />
  {t`Open in vim`}
</Button>
