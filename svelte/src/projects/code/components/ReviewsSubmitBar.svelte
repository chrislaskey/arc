<!-- The draft review's bar, pinned to the bottom of the code while there
     are comments to send: its name, how many comments, a note about the
     whole review, and Submit review, which sends it to a new agent. Above
     them, the presets shown in Code: clicking one puts its prompt in the
     note. The
     page owns the note and the sending, as the Reviews panel's Submit
     shares them. -->
<script>
  import { msgid, ngettext, t } from "ttag";
  import { Button, ErrorMessage, Input, Text } from "../../../lib/components/index.js";
  import PromptPresets from "../../../lib/arc/components/PromptPresets.svelte";

  /**
   * @type {{
   *   name: string,
   *   commentCount: number,
   *   note: string,
   *   busy: boolean,
   *   error: string,
   *   onsubmit: () => void,
   * }}
   */
  let { name, commentCount, note = $bindable(), busy, error, onsubmit } = $props();

  /** @param {SubmitEvent} event */
  function submit(event) {
    event.preventDefault();
    onsubmit();
  }
</script>

<form
  onsubmit={submit}
  class="sticky bottom-3 z-10 flex flex-col gap-1 rounded-xl border border-base-300 bg-base-100 p-2 pl-4 shadow-lg"
>
  <PromptPresets section="code" disabled={busy} onpick={(prompt) => (note = prompt)} />
  <div class="flex items-center gap-2.5 max-sm:flex-wrap">
    <span class="text-sm font-semibold">{name}</span>
    <Text as="span" tone="muted" class="text-xs whitespace-nowrap">
      {ngettext(msgid`${commentCount} comment`, `${commentCount} comments`, commentCount)}
    </Text>
    <Input bind:value={note} class="input-sm min-w-0 flex-1" placeholder={t`A note for the whole review (optional)`} aria-label={t`Note`} disabled={busy} />
    <Button variant="primary" size="sm" type="submit" disabled={busy}>{busy ? t`Sending…` : t`Submit review`}</Button>
  </div>
  <ErrorMessage message={error} size="sm" />
</form>
