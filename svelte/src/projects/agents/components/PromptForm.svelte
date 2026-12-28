<!-- A box to write a prompt to an agent, below its messages. Nothing
     reaches the agent until Enter or Send; Shift+Enter starts a new line.
     `onSend` resolves to whether it was sent, and the text is kept when it
     wasn't. The unsent text is kept on this device per agent. Files
     pasted, dropped or attached are saved by `onAttachFile` and their
     paths put in the prompt where the cursor is. Above the box, the
     presets shown in Agents: clicking one puts its prompt in the box, to
     edit and send.
     `controls` shows on the left of the Send row; `large` makes the box
     tall, for a long prompt; `presets` false hides the presets, as the
     Quick Agent's window does.
     From Code Reviewer, with the mockup's presets. -->
<script>
  import { t } from "ttag";
  import { Button, ErrorMessage, FileInput, Icon, Panel, Textarea } from "../../../lib/components/index.js";
  import { promptDraftGet, promptDraftUpdate } from "./prompt_drafts.js";
  import { filesIn, insertIntoPrompt } from "./prompt_files.js";
  import PromptPresets from "../../../lib/arc/components/PromptPresets.svelte";

  /**
   * @type {{
   *   agentId: string,
   *   disabled?: boolean,
   *   disabledReason?: string,
   *   large?: boolean,
   *   presets?: boolean,
   *   controls?: import("svelte").Snippet,
   *   onSend: (prompt: string) => Promise<boolean>,
   *   onAttachFile: (file: File) => Promise<string>,
   * }}
   */
  let { agentId, disabled = false, disabledReason = "", large = false, presets = true, controls, onSend, onAttachFile } = $props();

  // The page is shown again for another agent, so the id only matters at the start.
  // svelte-ignore state_referenced_locally
  let prompt = $state(promptDraftGet(agentId));
  let sending = $state(false);
  let attachingCount = $state(0);
  let attachmentError = $state("");
  /** The prompt's text box, from its last event, to put the cursor after a file's path. */
  /** @type {HTMLTextAreaElement | null} */
  let textarea = null;
  /** @type {HTMLInputElement | undefined} */
  let filePicker = $state();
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
  async function attachFiles(files) {
    if (files.length === 0) return;
    attachmentError = "";
    attachingCount += files.length;
    for (const file of files) {
      try {
        insertAtCursor(await onAttachFile(file));
      } catch (error) {
        const name = file.name;
        attachmentError = t`Could not add ${name}: ${error}`;
      } finally {
        attachingCount -= 1;
      }
    }
  }


  /** @param {string} text */
  function insertAtCursor(text) {
    const position = textarea?.selectionEnd ?? prompt.length;
    const inserted = insertIntoPrompt(prompt, position, text);
    prompt = inserted.prompt;
    queueMicrotask(() => textarea?.setSelectionRange(inserted.position, inserted.position));
  }

  /** @param {ClipboardEvent & { currentTarget: HTMLTextAreaElement }} event */
  function attachPastedFiles(event) {
    textarea = event.currentTarget;
    const files = filesIn(event.clipboardData);
    if (files.length === 0) return;
    event.preventDefault();
    attachFiles(files);
  }

  /** @param {DragEvent & { currentTarget: HTMLTextAreaElement }} event */
  function attachDroppedFiles(event) {
    textarea = event.currentTarget;
    const files = filesIn(event.dataTransfer);
    if (files.length === 0) return;
    event.preventDefault();
    attachFiles(files);
  }

  /** @param {Event & { currentTarget: HTMLInputElement }} event */
  function attachPickedFiles(event) {
    attachFiles(filesIn(event.currentTarget));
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
    {#if presets}
      <PromptPresets section="agents" {disabled} onpick={usePreset} />
    {/if}
    <div bind:this={promptBox}>
      <Textarea
        rows={3}
        class={["resize-y", large && "h-[55dvh]"]}
        placeholder={disabled ? disabledReason : t`Write to the agent. Enter sends, Shift+Enter starts a new line.`}
        bind:value={prompt}
        onkeydown={sendOnEnter}
        onpaste={attachPastedFiles}
        ondrop={attachDroppedFiles}
        {disabled}
      />
    </div>
    <ErrorMessage message={attachmentError} />
    <div class="flex items-center gap-2">
      {@render controls?.()}
      <div class="ml-auto flex flex-none items-center gap-2">
      <FileInput class="hidden" multiple bind:element={filePicker} onchange={attachPickedFiles} />
      <Button
        variant="ghost"
        size="sm"
        title={t`Attach a file: it is saved in the artifacts directory and its path put in the prompt. You can also paste or drop one.`}
        disabled={disabled || sending}
        onclick={() => filePicker?.click()}
      >
        <Icon name="hero-paper-clip-micro" class="size-4" />
        {attachingCount > 0 ? t`Attaching…` : t`Attach`}
      </Button>
      <Button variant="primary" type="submit" disabled={!canSend}>
        {sending ? t`Sending…` : t`Send`}
      </Button>
      </div>
    </div>
  </Panel>
</form>
