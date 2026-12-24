<!-- Open, in an agent's status bar: a menu of the ways to get to the
     agent, for now one, which brings its terminal to the front on the
     server's machine, in Rex or the terminal app, opening a window when
     none shows it. A phone has no terminal app of the server's to bring
     forward, so it has no menu. From Code Reviewer's OpenMenu. -->
<script>
  import { t } from "ttag";
  import ChoiceMenu from "../../../lib/arc/components/ChoiceMenu.svelte";
  import MenuChoice from "../../../lib/arc/components/MenuChoice.svelte";

  /**
   * @type {{
   *   agent: import("../../../lib/core/http-api.js").Agent,
   *   onShowInTerminal: () => void,
   * }}
   */
  let { agent, onShowInTerminal } = $props();

  const onPhone = document.documentElement.dataset.app === "mobile";
</script>

{#if !onPhone}
  <ChoiceMenu label={t`Open`} title={t`Get to the agent`}>
    {#snippet children({ close })}
      {#if agent.terminal === "rex"}
        <MenuChoice
          label={t`Open in Rex`}
          explanation={t`Shows the agent's terminal in the Rex app.`}
          onclick={() => {
            close();
            onShowInTerminal();
          }}
        />
      {:else}
        <MenuChoice
          label={t`Open in the terminal app`}
          explanation={t`Brings the agent's terminal window to the front, or opens a new window attached to it.`}
          onclick={() => {
            close();
            onShowInTerminal();
          }}
        />
      {/if}
    {/snippet}
  </ChoiceMenu>
{/if}
