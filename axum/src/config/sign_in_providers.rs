//! The credentials of the services a person may log in with, read at
//! start, never committed, see `docs/design/accounts-sign-in-providers.md`:
//! `SIGN_IN_APPLE_CLIENT_ID` (the Services ID), `SIGN_IN_APPLE_TEAM_ID`,
//! `SIGN_IN_APPLE_KEY_ID` and `SIGN_IN_APPLE_PRIVATE_KEY` (the Sign in
//! with Apple key's `.p8`, its newlines as they are or as `\n`);
//! `SIGN_IN_GOOGLE_CLIENT_ID` and `SIGN_IN_GOOGLE_CLIENT_SECRET`;
//! `SIGN_IN_GITHUB_CLIENT_ID` and `SIGN_IN_GITHUB_CLIENT_SECRET`. A
//! provider with some of its settings and not the others is a mistake,
//! and so is one the server's settings enable without them; both are
//! refused at start. Credentials the settings don't enable are kept and
//! not offered.

use secrecy::SecretString;

use app_core::app::server_settings::ServerSettings;
use app_core::data::accounts_users_identities::{PROVIDER_APPLE, PROVIDER_GITHUB, PROVIDER_GOOGLE};
use app_core::services::sign_in_providers::SignInProviders;
use app_core::services::sign_in_providers::apple::Apple;
use app_core::services::sign_in_providers::github::GitHub;
use app_core::services::sign_in_providers::google::Google;

use crate::settings::Settings;

const APPLE: [&str; 4] = [
    "SIGN_IN_APPLE_CLIENT_ID",
    "SIGN_IN_APPLE_TEAM_ID",
    "SIGN_IN_APPLE_KEY_ID",
    "SIGN_IN_APPLE_PRIVATE_KEY",
];
const GOOGLE: [&str; 2] = ["SIGN_IN_GOOGLE_CLIENT_ID", "SIGN_IN_GOOGLE_CLIENT_SECRET"];
const GITHUB: [&str; 2] = ["SIGN_IN_GITHUB_CLIENT_ID", "SIGN_IN_GITHUB_CLIENT_SECRET"];

pub fn open(
    settings: &Settings,
    server_settings: &ServerSettings,
) -> Result<SignInProviders, String> {
    let apple = match values(settings, &APPLE)? {
        Some([client_id, team_id, key_id, key]) => {
            let key = SecretString::from(key.replace("\\n", "\n"));
            Some(Apple::new(client_id, team_id, key_id, &key).map_err(|error| error.to_string())?)
        }
        None => None,
    };
    let google = values(settings, &GOOGLE)?
        .map(|[client_id, secret]| Google::new(client_id, SecretString::from(secret)));
    let github = values(settings, &GITHUB)?
        .map(|[client_id, secret]| GitHub::new(client_id, SecretString::from(secret)));
    let providers = SignInProviders {
        apple,
        google,
        github,
    };
    for provider in server_settings.accounts_sign_in_providers() {
        if !providers.has(provider) {
            let names = match provider {
                PROVIDER_APPLE => APPLE.join(", "),
                PROVIDER_GOOGLE => GOOGLE.join(", "),
                _ => GITHUB.join(", "),
            };
            return Err(format!(
                "SERVER_SETTINGS enables accounts_sign_in_{provider}, which needs {names}"
            ));
        }
    }
    let enabled = server_settings.accounts_sign_in_providers();
    if !enabled.contains(&PROVIDER_APPLE)
        && (enabled.contains(&PROVIDER_GOOGLE) || enabled.contains(&PROVIDER_GITHUB))
    {
        tracing::warn!(
            "sign-in: Google or GitHub without Apple; an iPhone app on the App Store needs \
             Sign in with Apple beside them, see docs/design/accounts-sign-in-providers.md"
        );
    }
    if !enabled.is_empty() {
        tracing::info!("sign-in: with {}", enabled.join(", "));
    }
    Ok(providers)
}

/// The provider's settings, all set, or none; some is a mistake.
fn values<const N: usize>(
    settings: &Settings,
    names: &[&str; N],
) -> Result<Option<[String; N]>, String> {
    let values = names.map(|name| {
        settings
            .get(name)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    });
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    let missing: Vec<&str> = names
        .iter()
        .zip(&values)
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| *name)
        .collect();
    if !missing.is_empty() {
        return Err(format!("sign-in: missing {}", missing.join(", ")));
    }
    Ok(Some(values.map(Option::unwrap_or_default)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn google_enabled() -> ServerSettings {
        ServerSettings {
            accounts_sign_in_google: true,
            ..ServerSettings::default()
        }
    }

    #[test]
    fn sign_in_providers_need_every_credential_of_one_the_settings_enable() {
        let none = Settings::from_values(&[], &[]);
        let refused = open(&none, &google_enabled()).expect_err("no credentials");
        assert!(
            refused.contains("SIGN_IN_GOOGLE_CLIENT_SECRET"),
            "{refused}"
        );

        let half = Settings::from_values(&[], &[("SIGN_IN_GOOGLE_CLIENT_ID", "id")]);
        let refused = open(&half, &ServerSettings::default()).expect_err("half set");
        assert_eq!(refused, "sign-in: missing SIGN_IN_GOOGLE_CLIENT_SECRET");

        let google = Settings::from_values(
            &[],
            &[
                ("SIGN_IN_GOOGLE_CLIENT_ID", "id"),
                ("SIGN_IN_GOOGLE_CLIENT_SECRET", "secret"),
            ],
        );
        let providers = open(&google, &google_enabled()).expect("set up");
        assert!(providers.has(PROVIDER_GOOGLE));
        assert!(!providers.has(PROVIDER_APPLE));
        let staged = open(&google, &ServerSettings::default()).expect("kept, not offered");
        assert!(staged.has(PROVIDER_GOOGLE));
    }

    #[test]
    fn sign_in_providers_refuse_an_apple_key_that_is_not_one() {
        let apple = Settings::from_values(
            &[],
            &[
                ("SIGN_IN_APPLE_CLIENT_ID", "com.example.web"),
                ("SIGN_IN_APPLE_TEAM_ID", "TEAM"),
                ("SIGN_IN_APPLE_KEY_ID", "KEY"),
                ("SIGN_IN_APPLE_PRIVATE_KEY", "not a key"),
            ],
        );
        let refused = open(&apple, &ServerSettings::default()).expect_err("a bad key");
        assert!(refused.contains("Apple key"), "{refused}");
    }
}
