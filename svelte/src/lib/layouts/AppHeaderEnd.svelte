<!-- The app's own items at the right of the header (AppHeader), just
     left of the person (AccountMenu): for someone signed in, the Quick
     Agent's window (QuickAgentWindowButton), in the Mac app alone. A seam
     the app edits, see docs/design/template-and-apps.md. -->
<script>
  import QuickAgentWindowButton from "../arc/components/QuickAgentWindowButton.svelte";
  import { currentUser } from "../current_user.svelte.js";
</script>

{#if currentUser.value}
  <QuickAgentWindowButton />
{/if}
