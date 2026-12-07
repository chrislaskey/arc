<!-- "Continue with Apple", "… Google", "… GitHub" on the Log in page,
     one full-width button for each provider the server enables. Each is
     a full page load of the server's route, which sends the browser on to
     the provider, keeping a device's sign-in as it is. See
     docs/design/accounts-sign-in-providers.md. -->
<script>
  import { accountsSignInProviderUrl } from "../../lib/routes.js";
  import { signInProviderLabel } from "../sign_in_providers.js";
  import { Button, Icon } from "../../lib/components/index.js";

  /**
   * @typedef {Object} Props
   * @property {string[]} providers the enabled ones, in order
   */

  /** @type {Props} */
  let { providers } = $props();
</script>

<div class="flex flex-col gap-2">
  {#each providers as provider (provider)}
    <Button href={accountsSignInProviderUrl(provider)} target="_self" variant="outline" class="w-full">
      <Icon name={`logo-${provider}`} class="size-5" />
      {signInProviderLabel(provider)}
    </Button>
  {/each}
</div>
