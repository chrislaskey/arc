<!-- An agent's live status as a badge: busy, idle, running (no status
     reported), no agent (its terminal runs, the agent exited), stopped
     (its terminal is gone) or unknown. From Code Reviewer's AgentBadge. -->
<script>
  import { t } from "ttag";
  import { Badge } from "../../../lib/components/index.js";

  /** @type {{ status: import("../../../lib/core/http-api.js").AgentLiveStatus | null }} */
  let { status } = $props();

  let shown = $derived(status?.status ?? "unknown");
  /** @type {"primary" | "warning" | "ghost"} */
  let tone = $derived(shown === "busy" ? "primary" : shown === "stopped" || shown === "no_agent" ? "warning" : "ghost");

  /** @param {string} value */
  function labelOf(value) {
    switch (value) {
      case "busy":
        return t`busy`;
      case "idle":
        return t`idle`;
      case "running":
        return t`running`;
      case "no_agent":
        return t`no agent`;
      case "stopped":
        return t`stopped`;
      default:
        return t`unknown`;
    }
  }
</script>

<Badge {tone}>{labelOf(shown)}</Badge>
