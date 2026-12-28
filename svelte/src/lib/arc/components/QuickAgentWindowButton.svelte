<!-- The header's link to the Quick Agent's window, in the Mac app alone
     (lib/arc/quick_agent_window.svelte.js): an icon left of the avatar,
     its tooltip naming the shortcut. A click opens the window, as the
     shortcut does. -->
<script>
  import { t } from "ttag";
  import { quickPickerOpen } from "../../core/index.js";
  import { quickAgentWindow, quickAgentWindowLoad } from "../quick_agent_window.svelte.js";
  import { Button, Icon } from "../../components/index.js";

  $effect(() => quickAgentWindowLoad());

  let label = $derived(quickAgentWindow.value?.label ?? "");
  let title = $derived(t`Quick agent (${label})`);
</script>

{#if quickAgentWindow.value}
  <Button variant="ghost" size="sm" class="btn-square" aria-label={title} {title} onclick={() => quickPickerOpen()}>
    <Icon name="hero-chat-bubble-oval-left-ellipsis" class="size-5" />
  </Button>
{/if}
