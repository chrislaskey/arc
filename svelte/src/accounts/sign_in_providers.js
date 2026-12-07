// Apple, Google and GitHub on the account pages: which the server
// enables, their names, and what a sign-in that came back without one
// says. See docs/design/accounts-sign-in-providers.md.
import { t } from "ttag";

/** The providers in the order the pages show them. */
export const SIGN_IN_PROVIDERS = ["apple", "google", "github"];

/** @type {Record<string, string>} each provider's own name, never translated */
const NAMES = { apple: "Apple", google: "Google", github: "GitHub" };

/**
 * The providers the server's settings enable.
 * @param {import("../lib/current_server.svelte.js").ServerSettings | undefined} settings
 */
export function signInProvidersEnabled(settings) {
  if (!settings) return [];
  return SIGN_IN_PROVIDERS.filter((provider) => settings[/** @type {"accounts_sign_in_apple"} */ (`accounts_sign_in_${provider}`)]);
}

/** @param {string} provider */
export function signInProviderName(provider) {
  return NAMES[provider] ?? provider;
}

/**
 * The button's words. Apple allows only "Sign in", "Sign up" or
 * "Continue" with Apple.
 * @param {string} provider
 */
export function signInProviderLabel(provider) {
  if (provider === "apple") return t`Continue with Apple`;
  if (provider === "google") return t`Continue with Google`;
  return t`Continue with GitHub`;
}

/**
 * What the page says when the server sent the browser back with
 * `sign_in_error`, as `axum/src/accounts/identities.rs` names it.
 * @param {string} error
 * @param {string} provider
 */
export function signInProviderErrorMessage(error, provider) {
  const name = signInProviderName(provider);
  switch (error) {
    case "expired":
      return t`That login took too long, or started in another browser. Try again.`;
    case "cancelled":
      return t`Logging in with ${name} was cancelled.`;
    case "email_not_verified":
      return t`${name} didn't share a verified email. Verify your email with ${name}, or log in with a code.`;
    case "sign_ups_closed":
      return t`No account has that ${name} login, and this server takes no new sign-ups.`;
    case "suspended":
      return t`This account is suspended.`;
    case "identity_taken":
      return t`That ${name} account is connected to another account.`;
    default:
      return t`Couldn't log in with ${name}. Try again, or log in with your email.`;
  }
}
