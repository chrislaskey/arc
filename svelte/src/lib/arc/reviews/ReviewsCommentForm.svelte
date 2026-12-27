<!-- A new comment's box, under the line it is on, the code box's full
     width: what it says, then Add to review, which writes it into the
     person's draft review, of the code or, given `plan`, of that plan's
     files. `onadded` is called once it is written, so the page reads the
     reviews again. -->
<script>
  import { t } from "ttag";
  import { reviewsCommentsCreate } from "../../core/index.js";
  import { errorMessageOf } from "../../error_message.js";
  import { Button, ErrorMessage, Text, Textarea } from "../../components/index.js";
  import { fileName } from "./reviews.js";

  /**
   * @type {{
   *   projectId: string,
   *   plan?: string | null,
   *   path: string,
   *   line: number,
   *   endLine: number,
   *   draftName: string,
   *   oncancel: () => void,
   *   onadded: () => Promise<void> | void,
   * }}
   */
  let { projectId, plan = null, path, line, endLine, draftName, oncancel, onadded } = $props();

  let body = $state("");
  let busy = $state(false);
  let error = $state("");
  let name = $derived(fileName(path));
  let lines = $derived(endLine > line ? t`lines ${line}–${endLine}` : t`line ${line}`);

  /** @param {SubmitEvent} event */
  async function add(event) {
    event.preventDefault();
    busy = true;
    error = "";
    try {
      await reviewsCommentsCreate(projectId, { plan, path, line, end_line: endLine, body });
      await onadded();
    } catch (problem) {
      error = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }

  /** @param {KeyboardEvent} event */
  function keys(event) {
    if (event.key === "Escape") oncancel();
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) add(/** @type {any} */ (event));
  }
</script>

<form onsubmit={add} class="mx-2 my-1.5 flex flex-col gap-2 rounded-[10px] border border-base-300 bg-base-100 p-3 font-sans text-[13px] leading-normal">
  <Text class="text-xs font-semibold">
    {t`New comment`}<span class="ml-1.5 font-normal text-base-content/50">{name}, {lines}</span>
  </Text>
  <!-- svelte-ignore a11y_autofocus: the box opens because the person asked to write in it -->
  <Textarea
    rows={3}
    bind:value={body}
    autofocus
    onkeydown={keys}
    placeholder={t`Leave a comment or a question`}
    aria-label={t`Comment`}
    disabled={busy}
  />
  <ErrorMessage message={error} size="sm" />
  <div class="flex items-center gap-2">
    <Text as="span" tone="muted" class="mr-auto text-xs">{t`Goes into ${draftName}, sent when you submit it.`}</Text>
    <Button size="sm" variant="ghost" onclick={oncancel} disabled={busy}>{t`Cancel`}</Button>
    <Button size="sm" variant="primary" type="submit" disabled={busy || body.trim() === ""}>{t`Add to review`}</Button>
  </div>
</form>
