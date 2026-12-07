//! Where the server's settings come from: a TOML file, then the
//! environment over it. The file has one key per environment variable,
//! its name in lower case, `port` for `PORT`, with the same values as
//! strings, numbers or `true`/`false`; `server_settings` may also be a
//! table, read as the JSON document `SERVER_SETTINGS` takes. An unknown
//! key stops the server at start, and so does a file that holds a secret
//! and that other users can read. A program that runs the server sets
//! the values only it knows, such as a path, over both, with `set`. The `config` modules read each setting
//! by its variable's name through `Settings::get`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

/// Every setting the `config` modules read, by its variable's name.
pub const NAMES: [&str; 45] = [
    "HOST",
    "PORT",
    "DATABASE_URL",
    "SVELTE_DIST",
    "SVELTE_OPS_DIST",
    "SERVER_URL",
    "SERVER_NAME",
    "SERVER_DISPLAY_NAME",
    "SERVER_SETTINGS",
    "LISTED_SERVERS",
    "TRIAL_USERS_MAX",
    "TRUST_PROXY_HEADERS",
    "BACKEND",
    "BACKEND_URL",
    "BACKEND_SERVICE_TOKEN",
    "MAILER",
    "MAIL_FROM",
    "RESEND_API_KEY",
    "STRIPE_SECRET_KEY",
    "STRIPE_TAX",
    "STRIPE_WEBHOOK_SECRET",
    "STORAGE_BUCKET",
    "STORAGE_PUBLIC_URL",
    "STORAGE_PRIVATE_BUCKET",
    "STORAGE_ENDPOINT",
    "STORAGE_REGION",
    "STORAGE_ACCESS_KEY_ID",
    "STORAGE_SECRET_ACCESS_KEY",
    "APPLE_PUSH_KEY",
    "APPLE_PUSH_KEY_ID",
    "APPLE_PUSH_TEAM_ID",
    "APPLE_PUSH_TOPIC",
    "APP_STORE_BUNDLE_ID",
    "APP_STORE_ISSUER_ID",
    "APP_STORE_KEY_ID",
    "APP_STORE_PRIVATE_KEY",
    "APP_STORE_APP_ID",
    "SIGN_IN_APPLE_CLIENT_ID",
    "SIGN_IN_APPLE_TEAM_ID",
    "SIGN_IN_APPLE_KEY_ID",
    "SIGN_IN_APPLE_PRIVATE_KEY",
    "SIGN_IN_GOOGLE_CLIENT_ID",
    "SIGN_IN_GOOGLE_CLIENT_SECRET",
    "SIGN_IN_GITHUB_CLIENT_ID",
    "SIGN_IN_GITHUB_CLIENT_SECRET",
];

/// The settings that are secrets: a file holding one must be readable by
/// its owner alone.
const SECRET_NAMES: [&str; 10] = [
    "BACKEND_SERVICE_TOKEN",
    "RESEND_API_KEY",
    "STRIPE_SECRET_KEY",
    "STRIPE_WEBHOOK_SECRET",
    "STORAGE_SECRET_ACCESS_KEY",
    "APPLE_PUSH_KEY",
    "APP_STORE_PRIVATE_KEY",
    "SIGN_IN_APPLE_PRIVATE_KEY",
    "SIGN_IN_GOOGLE_CLIENT_SECRET",
    "SIGN_IN_GITHUB_CLIENT_SECRET",
];

/// The server's settings by their variable's name: the file's, the
/// environment's, which win over the file's, and the ones `set`, which
/// win over both.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    file: BTreeMap<String, String>,
    environment: BTreeMap<String, String>,
    values_set: BTreeMap<String, String>,
}

impl Settings {
    /// The environment alone.
    pub fn from_environment() -> Settings {
        Settings {
            file: BTreeMap::new(),
            environment: process_environment(),
            values_set: BTreeMap::new(),
        }
    }

    /// The file at `path`, then the environment over it.
    pub fn from_file_and_environment(path: &Path) -> Result<Settings, String> {
        Ok(Settings {
            file: read_file(path)?,
            environment: process_environment(),
            values_set: BTreeMap::new(),
        })
    }

    /// The file at `path` alone, for a program whose environment must not
    /// change its server, such as a desktop app that runs one.
    pub fn from_file(path: &Path) -> Result<Settings, String> {
        Ok(Settings {
            file: read_file(path)?,
            environment: BTreeMap::new(),
            values_set: BTreeMap::new(),
        })
    }

    /// Sets `name`, such as `DATABASE_URL`, over the file and the
    /// environment. The value is read as theirs are, when the
    /// `ServerConfig` is made.
    pub fn set(&mut self, name: &str, value: impl Into<String>) -> Result<(), String> {
        if !NAMES.contains(&name) {
            return Err(format!("unknown setting '{name}'"));
        }
        self.values_set.insert(name.to_string(), value.into());
        Ok(())
    }

    /// The setting `name`, such as `PORT`: the one set, else the
    /// environment's, else the file's, else none.
    pub fn get(&self, name: &str) -> Option<String> {
        self.values_set
            .get(name)
            .or_else(|| self.environment.get(name))
            .or_else(|| self.file.get(name))
            .cloned()
    }
}

/// The process's variables that are settings, leaving out any that is
/// not Unicode, as `env::var` does.
fn process_environment() -> BTreeMap<String, String> {
    NAMES
        .iter()
        .filter_map(|name| Some((name.to_string(), env::var(name).ok()?)))
        .collect()
}

fn read_file(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("settings file {}: {error}", path.display()))?;
    let values =
        parse_file(&text).map_err(|error| format!("settings file {}: {error}", path.display()))?;
    if let Some(secret) = SECRET_NAMES.iter().find(|name| values.contains_key(**name))
        && readable_by_others(path)?
    {
        return Err(format!(
            "settings file {} holds {} and others can read it: chmod 600 it",
            path.display(),
            secret.to_lowercase()
        ));
    }
    Ok(values)
}

/// The file's settings by their variable's name.
fn parse_file(text: &str) -> Result<BTreeMap<String, String>, String> {
    let table: toml::Table = text.parse().map_err(|error| format!("{error}"))?;
    table
        .into_iter()
        .map(|(key, value)| {
            let name = key.to_uppercase();
            if key != key.to_lowercase() || !NAMES.contains(&name.as_str()) {
                return Err(format!("unknown key '{key}'"));
            }
            let value = match value {
                toml::Value::String(value) => value,
                toml::Value::Integer(value) => value.to_string(),
                toml::Value::Float(value) => value.to_string(),
                toml::Value::Boolean(value) => value.to_string(),
                toml::Value::Table(table) if name == "SERVER_SETTINGS" => {
                    serde_json::to_string(&table).map_err(|error| format!("{key}: {error}"))?
                }
                _ => return Err(format!("{key} must be a string, a number or true/false")),
            };
            Ok((name, value))
        })
        .collect()
}

#[cfg(unix)]
fn readable_by_others(path: &Path) -> Result<bool, String> {
    use std::os::unix::fs::PermissionsExt;
    let metadata =
        fs::metadata(path).map_err(|error| format!("settings file {}: {error}", path.display()))?;
    Ok(metadata.permissions().mode() & 0o077 != 0)
}

#[cfg(not(unix))]
fn readable_by_others(_path: &Path) -> Result<bool, String> {
    Ok(false)
}

#[cfg(test)]
impl Settings {
    /// Settings from these values, the file's then the environment's, by
    /// their variable's name.
    pub fn from_values(file: &[(&str, &str)], environment: &[(&str, &str)]) -> Settings {
        let map = |values: &[(&str, &str)]| {
            values
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect()
        };
        Settings {
            file: map(file),
            environment: map(environment),
            values_set: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_file(name: &str, text: &str, mode: u32) -> std::path::PathBuf {
        let directory =
            env::temp_dir().join(format!("app_web_settings_{}_{name}", std::process::id()));
        fs::create_dir_all(&directory).expect("a temp dir");
        let path = directory.join("app_web.toml");
        fs::write(&path, text).expect("written");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("its mode");
        }
        path
    }

    #[test]
    fn settings_parse_file_reads_each_key_as_its_variable() {
        let values = parse_file(
            "port = 4821\nhost = \"0.0.0.0\"\ntrust_proxy_headers = true\n\
             [server_settings]\naccounts_sign_up = false\n",
        )
        .expect("parsed");
        assert_eq!(values.get("PORT").map(String::as_str), Some("4821"));
        assert_eq!(values.get("HOST").map(String::as_str), Some("0.0.0.0"));
        assert_eq!(
            values.get("TRUST_PROXY_HEADERS").map(String::as_str),
            Some("true")
        );
        assert_eq!(
            values.get("SERVER_SETTINGS").map(String::as_str),
            Some(r#"{"accounts_sign_up":false}"#)
        );
    }

    #[test]
    fn settings_parse_file_refuses_an_unknown_key() {
        let error = parse_file("prot = 4821").expect_err("unknown");
        assert!(error.contains("prot"), "{error}");
        let error = parse_file("PORT = 4821").expect_err("upper case");
        assert!(error.contains("PORT"), "{error}");
        let error = parse_file("[mailer]\nname = \"log\"").expect_err("a table");
        assert!(error.contains("mailer"), "{error}");
    }

    #[test]
    fn settings_get_takes_the_environment_over_the_file() {
        let settings = Settings::from_values(
            &[("PORT", "4821"), ("HOST", "0.0.0.0")],
            &[("PORT", "4003")],
        );
        assert_eq!(settings.get("PORT").as_deref(), Some("4003"));
        assert_eq!(settings.get("HOST").as_deref(), Some("0.0.0.0"));
        assert_eq!(settings.get("MAILER"), None);
    }

    #[test]
    fn settings_set_wins_over_the_environment_and_the_file() {
        let mut settings = Settings::from_values(&[("PORT", "4821")], &[("PORT", "4003")]);
        settings.set("PORT", "4900").expect("a setting");
        assert_eq!(settings.get("PORT").as_deref(), Some("4900"));
        let error = settings.set("PROT", "4900").expect_err("unknown");
        assert!(error.contains("PROT"), "{error}");
    }

    #[test]
    fn settings_from_file_reads_the_file_alone() {
        let path = write_file("alone", "port = 4821\nmailer = \"log\"\n", 0o644);
        let settings = Settings::from_file(&path).expect("read");
        assert_eq!(settings.get("PORT").as_deref(), Some("4821"));
        assert_eq!(settings.get("MAILER").as_deref(), Some("log"));
        assert_eq!(settings.get("SERVER_NAME"), None);
    }

    #[cfg(unix)]
    #[test]
    fn settings_from_file_refuses_a_secret_others_can_read() {
        let text = "stripe_secret_key = \"sk_test_x\"\n";
        let path = write_file("secret_open", text, 0o644);
        let error = Settings::from_file(&path).expect_err("readable by others");
        assert!(error.contains("stripe_secret_key"), "{error}");
        let path = write_file("secret_closed", text, 0o600);
        let settings = Settings::from_file(&path).expect("owner only");
        assert_eq!(
            settings.get("STRIPE_SECRET_KEY").as_deref(),
            Some("sk_test_x")
        );
    }

    #[test]
    fn settings_names_list_each_secret() {
        for secret in SECRET_NAMES {
            assert!(NAMES.contains(&secret), "{secret}");
        }
    }

    /// The environment holds only the listed names, so each one the
    /// `config` modules read must be among them.
    #[test]
    fn settings_names_list_each_name_the_config_modules_read() {
        let sources = [
            include_str!("config.rs"),
            include_str!("config/app_store.rs"),
            include_str!("config/backend.rs"),
            include_str!("config/database.rs"),
            include_str!("config/mailer.rs"),
            include_str!("config/push.rs"),
            include_str!("config/storage.rs"),
            include_str!("config/stripe.rs"),
        ];
        for source in sources {
            for literal in source.split('"').skip(1).step_by(2) {
                let is_name = literal.len() > 2
                    && !["CARGO_MANIFEST_DIR", "AWS"].contains(&literal)
                    && literal.starts_with(|first: char| first.is_ascii_uppercase())
                    && literal
                        .chars()
                        .all(|each| each.is_ascii_uppercase() || each == '_');
                if is_name {
                    assert!(NAMES.contains(&literal), "{literal} is not in NAMES");
                }
            }
        }
    }
}
