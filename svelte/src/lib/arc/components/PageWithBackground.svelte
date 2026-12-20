<!-- A page of Arc with its background: the flow lines behind the top
     (TopBackgroundPattern), the waves at the bottom (StillWaves) and room
     below the content for them. As Code Reviewer's pages. -->
<script>
  import { Page } from "../../components/index.js";
  import StillWaves from "./StillWaves.svelte";
  import TopBackgroundPattern from "./TopBackgroundPattern.svelte";

  /** @type {{ wide?: boolean, class?: any, children: import("svelte").Snippet }} */
  let { wide = true, class: class_, children } = $props();
</script>

<StillWaves rippleOnLoad />

<TopBackgroundPattern />

<Page {wide} class={["with-waves", class_]}>
  {@render children()}
</Page>
