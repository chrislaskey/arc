<!-- Lines added and removed, as in Code Reviewer. -->
<script>
  import { t } from "ttag";

  /** @type {{ added: number, removed: number, class?: any }} */
  let { added, removed, class: class_ = "" } = $props();
</script>

<span class={["flex shrink-0 gap-1.5 font-mono text-[11px]", class_]} title={t`Lines added and removed`}>
  {#if added > 0}<span class="text-success">+{added}</span>{/if}
  {#if removed > 0}<span class="text-error">−{removed}</span>{/if}
</span>
