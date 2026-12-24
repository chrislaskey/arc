<!-- The controls for how an agent's page shows its messages, in the
     prompt box's bottom row: toggles to pin the prompt box in view, make
     it taller, put it below the messages and show the oldest message
     first, each off by default, so only a change shows as pressed; the size of the messages' text; and which messages show, with
     how many of them that is. `view` is changed in place and kept on this
     device (messages_view.js). From Code Reviewer's session page. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { Button, Icon, Text } from "../../../lib/components/index.js";
  import ChoiceMenu from "../../../lib/arc/components/ChoiceMenu.svelte";
  import MenuChoice from "../../../lib/arc/components/MenuChoice.svelte";
  import { messageFilters } from "./message_filters.js";
  import { messagesFontSizes } from "./messages_view.js";

  /**
   * @type {{
   *   view: import("./messages_view.js").MessagesView,
   *   shownCount: number,
   *   totalCount: number,
   * }}
   */
  let { view, shownCount, totalCount } = $props();

  /** @type {{ key: "pinned" | "large" | "promptBelow" | "oldestFirst", icon: string, title: string }[]} */
  let toggles = $derived([
    { key: "pinned", icon: "lucide-pin", title: t`Pin the prompt box in view while the messages scroll` },
    { key: "large", icon: "lucide-maximize-2", title: t`Make the prompt box taller` },
    { key: "promptBelow", icon: "lucide-panel-bottom", title: t`Put the prompt box below the messages` },
    { key: "oldestFirst", icon: "lucide-arrow-up-narrow-wide", title: t`Show the oldest message first` },
  ]);
  let filters = $derived(messageFilters());
  let filterLabel = $derived(filters.find((filter) => filter.value === view.filter)?.label);
</script>

<div class="flex min-w-0 flex-wrap items-center gap-1">
  {#each toggles as toggle (toggle.key)}
    <Button
      variant="ghost"
      size="sm"
      class={["btn-square", view[toggle.key] && "btn-active text-primary"]}
      title={toggle.title}
      aria-label={toggle.title}
      aria-pressed={view[toggle.key]}
      onclick={() => (view[toggle.key] = !view[toggle.key])}
    >
      <Icon name={toggle.icon} class="size-4" />
    </Button>
  {/each}
  <ChoiceMenu icon="lucide-a-large-small" caret={false} title={t`The size of the messages' text`} class="btn btn-ghost btn-sm btn-square" align="start">
    {#snippet children({ close })}
      {#each messagesFontSizes() as size (size.value)}
        <MenuChoice
          label={size.label}
          explanation={size.value === view.fontSize ? t`The current size.` : t`Makes the messages' text this size.`}
          onclick={() => {
            view.fontSize = /** @type {typeof view.fontSize} */ (size.value);
            close();
          }}
        />
      {/each}
    {/snippet}
  </ChoiceMenu>
  <ChoiceMenu label={t`Show ${filterLabel}`} title={t`Which messages show`} class="btn btn-ghost btn-sm" align="start">
    {#snippet children({ close })}
      {#each filters as filter (filter.value)}
        <MenuChoice
          label={filter.label}
          explanation={filter.explanation}
          onclick={() => {
            view.filter = /** @type {typeof view.filter} */ (filter.value);
            close();
          }}
        />
      {/each}
    {/snippet}
  </ChoiceMenu>
  <Text as="span" tone="muted" size="sm" class="max-sm:hidden">
    {view.filter === "all"
      ? ngettext(msgid`${totalCount} message`, `${totalCount} messages`, totalCount)
      : ngettext(msgid`${shownCount} of ${totalCount} message`, `${shownCount} of ${totalCount} messages`, totalCount)}
  </Text>
</div>
