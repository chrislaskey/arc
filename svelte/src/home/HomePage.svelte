<!-- The app's home page, at /home: the app's name and, for someone in a
     community, its feed below. Most apps change or remove the feed. -->
<script>
  import { jt, t } from "ttag";
  import { communitiesFeedGet } from "../lib/core/index.js";
  import { currentCommunity } from "../lib/current_community.svelte.js";
  import FeedsList from "../lib/feeds/FeedsList.svelte";
  import { postsIndexUrl } from "../lib/routes.js";
  import { Heading, Link, Page, Text, TranslatedParts } from "../lib/components/index.js";
</script>

{#snippet postsLink()}<Link href={postsIndexUrl()}>{t`posts`}</Link>{/snippet}

<Page>
  <!-- untranslated: the app's name -->
  <Heading level={1}>Arc</Heading>
  <Text>
    {t`The same pages on the web, on the desktop and on a phone, over the same Rust application.`}
    <TranslatedParts parts={jt`Log in, then start with the ${postsLink}.`} />
  </Text>
  {#if currentCommunity.value}
    {@const communityId = currentCommunity.value.id}
    {#key communityId}
      <FeedsList load={(filter) => communitiesFeedGet(communityId, filter)} feed="community" {communityId} />
    {/key}
  {/if}
</Page>
