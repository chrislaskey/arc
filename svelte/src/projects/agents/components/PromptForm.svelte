<!-- A box to write a prompt to an agent, below its messages. Nothing
     reaches the agent until Enter or Send; Shift+Enter starts a new line.
     `onSend` resolves to whether it was sent, and the text is kept when it
     wasn't. The unsent text is kept on this device per agent. Images
     pasted, dropped or picked are saved by `onAttachImage` and their
     paths put in the prompt where the cursor is. Above the box, the
     presets: clicking one puts its prompt in the box, to edit and send.
     `controls` shows on the left of the Send row; `large` makes the box
     tall, for a long prompt.
     From Code Reviewer, with the mockup's presets. -->
<script>
  import { t } from "ttag";
  import { Button, ErrorMessage, FileInput, Icon, Panel, Text, Textarea } from "../../../lib/components/index.js";
  import { promptDraftGet, promptDraftUpdate } from "./prompt_drafts.js";
  import { imageFilesIn, insertIntoPrompt } from "./prompt_images.js";
  import { promptPresets } from "./prompt_presets.js";

  /**
   * @type {{
   *   agentId: string,
   *   disabled?: boolean,
   *   disabledReason?: string,
   *   large?: boolean,
   *   controls?: import("svelte").Snippet,
   *   onSend: (prompt: string) => Promise<boolean>,
   *   onAttachImage: (file: File) => Promise<string>,
   * }}
   */
  let { agentId, disabled = false, disabledReason = "", large = false, controls, onSend, onAttachImage } = $props();

  // The page is shown again for another agent, so the id only matters at the start.
  // svelte-ignore state_referenced_locally
  let prompt = $state(promptDraftGet(agentId));
  let sending = $state(false);
  let attachingCount = $state(0);
  let attachmentError = $state("");
  /** The prompt's text box, from its last event, to put the cursor after an image's path. */
  /** @type {HTMLTextAreaElement | null} */
  let textarea = null;
  /** @type {HTMLInputElement | undefined} */
  let imagePicker = $state();
  /** The box's container, to focus the box after a preset fills it. */
  /** @type {HTMLDivElement | undefined} */
  let promptBox = $state();

  /** @param {string} text */
  function usePreset(text) {
    prompt = text;
    queueMicrotask(() => promptBox?.querySelector("textarea")?.focus());
  }

  $effect(() => promptDraftUpdate(agentId, prompt));

  let canSend = $derived(!disabled && !sending && attachingCount === 0 && prompt.trim() !== "");

  /** @param {Event} [event] */
  async function send(event) {
    event?.preventDefault();
    if (!canSend) return;
    sending = true;
    try {
      if (await onSend(prompt)) prompt = "";
    } finally {
      sending = false;
    }
  }

  /** @param {File[]} files */
  async function attachImages(files) {
    if (files.length === 0) return;
    attachmentError = "";
    attachingCount += files.length;
    for (const file of files) {
      try {
        insertAtCursor(await onAttachImage(file));
      } catch (error) {
        const name = file.name;
        attachmentError = t`Could not add ${name}: ${error}`;
      } finally {
        attachingCount -= 1;
      }
    }
  }

  /** @param {DataTransfer | HTMLInputElement | null} source */
  function filesToAttach(source) {
    const files = imageFilesIn(source);
    const items = source && "items" in source ? Array.from(source.items) : [];
    const hasFiles = Array.from(source?.files ?? []).length > 0 || items.some((item) => item.kind === "file");
    if (files.length === 0 && hasFiles) attachmentError = t`No readable image found. Choose a PNG, JPEG, GIF or WebP file.`;
    return files;
  }

  /** @param {string} text */
  function insertAtCursor(text) {
    const position = textarea?.selectionEnd ?? prompt.length;
    const inserted = insertIntoPrompt(prompt, position, text);
    prompt = inserted.prompt;
    queueMicrotask(() => textarea?.setSelectionRange(inserted.position, inserted.position));
  }

  /** @param {ClipboardEvent & { currentTarget: HTMLTextAreaElement }} event */
  function attachPastedImages(event) {
    textarea = event.currentTarget;
    const files = filesToAttach(event.clipboardData);
    if (files.length === 0) return;
    event.preventDefault();
    attachImages(files);
  }

  /** @param {DragEvent & { currentTarget: HTMLTextAreaElement }} event */
  function attachDroppedImages(event) {
    textarea = event.currentTarget;
    const files = filesToAttach(event.dataTransfer);
    if (files.length === 0) return;
    event.preventDefault();
    attachImages(files);
  }

  /** @param {Event & { currentTarget: HTMLInputElement }} event */
  function attachPickedImages(event) {
    attachImages(filesToAttach(event.currentTarget));
    event.currentTarget.value = "";
  }

  /** @param {KeyboardEvent & { currentTarget: HTMLTextAreaElement }} event */
  function sendOnEnter(event) {
    textarea = event.currentTarget;
    // isComposing: Enter that picks a character in an input method.
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) send(event);
  }
</script>

<form onsubmit={send}>
  <Panel>
    <div class="flex items-center gap-1.5 overflow-x-auto pb-0.5">
      <Text as="span" tone="muted" size="sm" class="flex-none">{t`Presets`}</Text>
      {#each promptPresets() as preset (preset.name)}
        <Button size="xs" variant="outline" class="flex-none rounded-full" disabled={disabled} onclick={() => usePreset(preset.prompt)}>
          {preset.name}
        </Button>
      {/each}
    </div>
    <div bind:this={promptBox}>
      <Textarea
        rows={3}
        class={["resize-y", large && "h-[55dvh]"]}
        placeholder={disabled ? disabledReason : t`Write to the agent. Enter sends, Shift+Enter starts a new line.`}
        bind:value={prompt}
        onkeydown={sendOnEnter}
        onpaste={attachPastedImages}
        ondrop={attachDroppedImages}
        {disabled}
      />
    </div>
    <ErrorMessage message={attachmentError} />
    <div class="flex items-center gap-2">
      {@render controls?.()}
      <div class="ml-auto flex flex-none items-center gap-2">
      <FileInput class="hidden" accept="image/png,image/jpeg,image/gif,image/webp" multiple bind:element={imagePicker} onchange={attachPickedImages} />
      <Button
        variant="ghost"
        size="sm"
        title={t`Add an image: its path is put in the prompt. You can also paste or drop one.`}
        disabled={disabled || sending}
        onclick={() => imagePicker?.click()}
      >
        <Icon name="hero-plus-micro" class="size-4" />
        {attachingCount > 0 ? t`Adding…` : t`Add image`}
      </Button>
      <Button variant="primary" type="submit" disabled={!canSend}>
        {sending ? t`Sending…` : t`Send`}
      </Button>
      </div>
    </div>
  </Panel>
</form>
