//! Every email the app sends, composed here, text only, and handed to
//! the `mailer`, in the language given: its English is in `t!`, see
//! `helpers::translations`, and which language a mail goes in is the
//! sender's, see `accounts::preferences::mail_locale_in`. The app's name
//! is `app::identity::APP_NAME`, the `{app}` in each text.

use crate::app::identity::APP_NAME;
use crate::helpers::translations::t;
use crate::services::mailer::Mail;

/// Each mail's kind, which `notifications` logs and counts, and the
/// backend protocol names.
pub const SIGN_IN_CODE: &str = "sign_in_code";
pub const NO_ACCOUNT: &str = "no_account";
pub const DELETE_CODE: &str = "delete_code";
pub const ACCOUNT_DELETED: &str = "account_deleted";
pub const PASSWORD_CHANGED: &str = "password_changed";
pub const IDENTITY_CONNECTED: &str = "identity_connected";
pub const INVITE: &str = "invite";
pub const FEED_DIGEST: &str = "feed_digest";

/// The code a sign-in is finished with.
pub fn sign_in_code(locale: &str, to: &str, code: &str) -> Mail {
    Mail {
        kind: SIGN_IN_CODE,
        to: to.to_string(),
        subject: t!(locale, "Your {app} code", app = APP_NAME),
        text: t!(
            locale,
            "Your code is {code}. It expires in ten minutes.\n\n\
             If you did not ask for it, ignore this email.",
            code = code,
        ),
        list_unsubscribe: None,
    }
}

/// To an email with no account someone signed in with on a server that
/// takes no new sign-ups; the sign-in answered as if it had one, see
/// `accounts::sign_in`.
pub fn no_account(locale: &str, to: &str) -> Mail {
    Mail {
        kind: NO_ACCOUNT,
        to: to.to_string(),
        subject: t!(locale, "No {app} account for this email", app = APP_NAME),
        text: t!(
            locale,
            "Someone, likely you, tried to log in to {app} with this email. \
             There is no account for it, and {app} is not taking new sign-ups \
             right now: log in with the email you signed up with.\n\n\
             If this was not you, ignore this email.",
            app = APP_NAME,
        ),
        list_unsubscribe: None,
    }
}

/// The code that confirms deleting an account, see
/// `accounts::deletions::code::create`.
pub fn delete_code(locale: &str, to: &str, code: &str) -> Mail {
    Mail {
        kind: DELETE_CODE,
        to: to.to_string(),
        subject: t!(
            locale,
            "Your code to delete your {app} account",
            app = APP_NAME
        ),
        text: t!(
            locale,
            "Your code is {code}. It expires in ten minutes. Entering it deletes \
             your account and everything in it, and cannot be undone.\n\n\
             If you did not ask for it, someone is logged in to your account: \
             log in and change your password.",
            code = code,
        ),
        list_unsubscribe: None,
    }
}

/// To the address an account had, once it was deleted.
pub fn account_deleted(locale: &str, to: &str) -> Mail {
    Mail {
        kind: ACCOUNT_DELETED,
        to: to.to_string(),
        subject: t!(locale, "Your {app} account was deleted", app = APP_NAME),
        text: t!(
            locale,
            "Your {app} account and everything in it were deleted, as you asked. \
             A plan bought in the App Store is billed by Apple until you cancel it \
             in your Apple ID's subscriptions.\n\n\
             You can sign up again with this email at any time.",
            app = APP_NAME,
        ),
        list_unsubscribe: None,
    }
}

/// To an account whose password was made or changed, see
/// `accounts::password::update`.
pub fn password_changed(locale: &str, to: &str) -> Mail {
    Mail {
        kind: PASSWORD_CHANGED,
        to: to.to_string(),
        subject: t!(locale, "Your password was changed"),
        text: t!(
            locale,
            "The password of your {app} account was just set.\n\n\
             If this was not you, log in with a code sent to this email and \
             change it, then check who else can read your email.",
            app = APP_NAME,
        ),
        list_unsubscribe: None,
    }
}

/// To an account another service's sign-in was connected to, such as
/// Google's, `provider` its name, see `accounts::identities`.
pub fn identity_connected(locale: &str, to: &str, provider: &str) -> Mail {
    Mail {
        kind: IDENTITY_CONNECTED,
        to: to.to_string(),
        subject: t!(
            locale,
            "{provider} was connected to your account",
            provider = provider
        ),
        text: t!(
            locale,
            "You can now log in to {app} with {provider}.\n\n\
             If this was not you, log in with a code sent to this email and \
             disconnect it in Account settings, then check who else can read \
             your email.",
            app = APP_NAME,
            provider = provider,
        ),
        list_unsubscribe: None,
    }
}

/// An invite to a community, with the link that accepts it, see
/// `app::invites::create`.
pub fn invite(locale: &str, to: &str, inviter: &str, community: &str, link: &str) -> Mail {
    Mail {
        kind: INVITE,
        to: to.to_string(),
        subject: t!(
            locale,
            "{inviter} invited you to {community} on {app}",
            inviter = inviter,
            community = community,
            app = APP_NAME,
        ),
        text: t!(
            locale,
            "{inviter} invited you to join {community} on {app}. To accept, \
             open this link, then log in or sign up with this email:\n\n{link}\n\n\
             The link works for seven days. If you do not want to join, ignore \
             this email.",
            inviter = inviter,
            community = community,
            app = APP_NAME,
            link = link,
        ),
        list_unsubscribe: None,
    }
}

/// What a person missed in their personal feed, see
/// `notifications::digests`: a line for each item, whether there were
/// more than the lines, and the links to the feed, to the page that
/// stops the digest, and to the route a mail client posts to for it.
pub struct FeedDigest<'a> {
    pub lines: &'a [String],
    pub more: bool,
    pub link: &'a str,
    pub unsubscribe_link: &'a str,
    pub unsubscribe_post_url: &'a str,
}

/// The digest of `FeedDigest`.
pub fn feed_digest(locale: &str, to: &str, digest: &FeedDigest) -> Mail {
    let FeedDigest {
        lines,
        more,
        link,
        unsubscribe_link,
        unsubscribe_post_url,
    } = digest;
    let mut listed: String = lines.iter().map(|line| format!("- {line}\n")).collect();
    if *more {
        listed.push_str(&format!("- {}\n", t!(locale, "And more.")));
    }
    Mail {
        kind: FEED_DIGEST,
        to: to.to_string(),
        subject: t!(locale, "What you missed on {app}", app = APP_NAME),
        text: t!(
            locale,
            "While you were away:\n\n{listed}\nSee it all: {link}\n\n\
             You get this email at most once a day, when there is something \
             you have not seen. To stop it: {unsubscribe_link}",
            listed = &listed,
            link = link,
            unsubscribe_link = unsubscribe_link,
        ),
        list_unsubscribe: Some(unsubscribe_post_url.to_string()),
    }
}

/// The six-digit code an email carries, for a test reading it back.
pub fn code_in(mail: &Mail) -> Option<String> {
    let digits: Vec<char> = mail.text.chars().collect();
    digits
        .windows(6)
        .find(|window| window.iter().all(char::is_ascii_digit))
        .map(|window| window.iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helpers::locales;

    #[test]
    fn mails_sign_in_code_carries_the_code_and_code_in_reads_it_back() {
        let mail = sign_in_code(locales::DEFAULT, "alice@example.com", "042137");
        assert_eq!(mail.to, "alice@example.com");
        assert!(mail.subject.contains(APP_NAME));
        assert_eq!(code_in(&mail), Some("042137".to_string()));
        assert_eq!(
            code_in(&no_account(locales::DEFAULT, "alice@example.com")),
            None
        );
    }

    #[test]
    fn mails_go_in_the_language_given_with_their_placeholders_filled() {
        let mail = sign_in_code("es", "alice@example.com", "042137");
        assert!(mail.subject.contains(APP_NAME));
        assert!(!mail.subject.contains("{app}"));
        assert!(
            !mail.subject.starts_with("Your"),
            "in Spanish: {}",
            mail.subject
        );
        assert_eq!(code_in(&mail), Some("042137".to_string()));
    }
}
