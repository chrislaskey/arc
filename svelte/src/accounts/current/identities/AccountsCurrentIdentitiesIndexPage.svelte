<!-- The logged-in person's ways to log in, at /accounts/current/identities:
     the emailed code, their password, and each of Apple, Google and
     GitHub, connected or not. Connect goes to the provider and comes back
     here with ?connected= or ?sign_in_error=; on the web only, since the
     browser must be logged in. Disconnect asks first. The server keeps
     them, so in the app this needs a connection. See
     docs/design/accounts-sign-in-providers.md. -->
<script>
  import { t } from "ttag";
  import {
    accountsIdentitiesConnect,
    accountsIdentitiesDelete,
    accountsIdentitiesList,
    accountsPasswordGet,
  } from "../../../lib/core/index.js";
  import { currentServer, currentServerLoad } from "../../../lib/current_server.svelte.js";
  import { currentUser } from "../../../lib/current_user.svelte.js";
  import { errorMessageOf } from "../../../lib/error_message.js";
  import { loaded } from "../../../lib/loaded.svelte.js";
  import { accountsCurrentPasswordEditUrl, accountsCurrentShowUrl } from "../../../lib/routes.js";
  import {
    SIGN_IN_PROVIDERS,
    signInProviderErrorMessage,
    signInProviderName,
    signInProvidersEnabled,
  } from "../../sign_in_providers.js";
  import { Alert, Button, ConfirmDialog, ErrorMessage, Heading, Icon, Link, Page, Text } from "../../../lib/components/index.js";

  const query = new URLSearchParams(window.location.search);
  const connected = query.get("connected") ?? "";
  const providerError = query.get("sign_in_error");

  currentServerLoad().catch(() => {});
  const identities = loaded(accountsIdentitiesList);
  const password = loaded(accountsPasswordGet);

  let error = $state(providerError ? signInProviderErrorMessage(providerError, query.get("provider") ?? "") : "");
  let busy = $state(false);
  /** The identity whose Disconnect was pressed, while the dialog asks. */
  let disconnecting = $state(/** @type {import("../../../lib/core/http-api.js").Identity | null} */ (null));
  let disconnectError = $state("");

  let signInCodeEnabled = $derived(currentServer.value?.settings.accounts_sign_in_code ?? true);
  let enabled = $derived(signInProvidersEnabled(currentServer.value?.settings));
  /** Every provider to show: those enabled, and any connected that no longer is. */
  let providers = $derived(
    SIGN_IN_PROVIDERS.filter(
      (provider) => enabled.includes(provider) || (identities.value ?? []).some((identity) => identity.provider === provider),
    ),
  );

  /** @param {string} provider */
  function connectedOf(provider) {
    return (identities.value ?? []).filter((identity) => identity.provider === provider);
  }

  /** @param {string} provider */
  async function connect(provider) {
    busy = true;
    error = "";
    try {
      await accountsIdentitiesConnect(provider);
    } catch (problem) {
      error = errorMessageOf(problem);
      busy = false;
    }
  }

  async function disconnect() {
    if (!disconnecting) return;
    busy = true;
    disconnectError = "";
    try {
      await accountsIdentitiesDelete(disconnecting.id);
      disconnecting = null;
      await identities.reload();
    } catch (problem) {
      disconnectError = errorMessageOf(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Page>
  <Heading level={1}>{t`Ways to log in`}</Heading>
  {#if connected}
    {@const name = signInProviderName(connected)}
    <Alert tone="success">{t`${name} is connected. You can log in with it now.`}</Alert>
  {/if}
  <ErrorMessage message={error || identities.error || password.error} />
  <ul class="divide-base-300 flex flex-col divide-y">
    {#if signInCodeEnabled}
      <li class="flex items-center gap-3 py-3">
        <Icon name="hero-envelope" class="size-5" />
        <div class="flex-1">
          <Text>{t`Emailed code`}</Text>
          {#if currentUser.value?.email}
            {@const email = currentUser.value.email}
            <Text tone="muted" size="sm">{t`Sent to ${email}`}</Text>
          {/if}
        </div>
      </li>
    {/if}
    <li class="flex items-center gap-3 py-3">
      <Icon name="hero-key" class="size-5" />
      <div class="flex-1">
        <Text>{t`Password`}</Text>
        {#if password.value}
          <Text tone="muted" size="sm">{password.value.is_set ? t`Set` : t`Not set`}</Text>
        {/if}
      </div>
      {#if password.value}
        <Link href={accountsCurrentPasswordEditUrl()}>{password.value.is_set ? t`Change` : t`Create`}</Link>
      {/if}
    </li>
    {#if identities.value}
      {#each providers as provider (provider)}
        {@const name = signInProviderName(provider)}
        {#each connectedOf(provider) as identity (identity.id)}
          <li class="flex items-center gap-3 py-3">
            <Icon name={`logo-${provider}`} class="size-5" />
            <div class="flex-1">
              <Text>{name}</Text>
              <Text tone="muted" size="sm">{identity.email}</Text>
            </div>
            <Button size="sm" onclick={() => (disconnecting = identity)} disabled={busy}>{t`Disconnect`}</Button>
          </li>
        {:else}
          <li class="flex items-center gap-3 py-3">
            <Icon name={`logo-${provider}`} class="size-5" />
            <div class="flex-1">
              <Text>{name}</Text>
              <Text tone="muted" size="sm">{t`Not connected`}</Text>
            </div>
            <Button size="sm" onclick={() => connect(provider)} disabled={busy}>{t`Connect`}</Button>
          </li>
        {/each}
      {/each}
    {/if}
  </ul>
  <Text><Link href={accountsCurrentShowUrl()}>{t`Back to Account`}</Link></Text>
</Page>

{#if disconnecting}
  {@const name = signInProviderName(disconnecting.provider)}
  <ConfirmDialog
    title={t`Disconnect ${name}?`}
    confirmLabel={t`Disconnect`}
    variant="danger"
    {busy}
    error={disconnectError}
    onconfirm={disconnect}
    oncancel={() => {
      disconnecting = null;
      disconnectError = "";
    }}
  >
    <Text>{t`You won't be able to log in with this ${name} account anymore. You can connect it again later.`}</Text>
  </ConfirmDialog>
{/if}
