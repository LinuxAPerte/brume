//! Sites that receive messages for the user: their pages must go on while they are not shown.

use url::Url;

use crate::privacy::site::belongs_to;

/// Hosts, with the start of the path when the rest of the site is something else.
const MESSENGERS: [(&str, &str); 38] = [
    ("app.element.io", ""),
    ("app.fastmail.com", ""),
    ("app.gitter.im", ""),
    ("app.slack.com", ""),
    ("app.tuta.com", ""),
    ("chat.google.com", ""),
    ("chat.zalo.me", ""),
    ("discord.com", "/channels"),
    ("facebook.com", "/messages"),
    ("instagram.com", "/direct"),
    ("linkedin.com", "/messaging"),
    ("mail.aol.com", ""),
    ("mail.free.fr", ""),
    ("mail.google.com", ""),
    ("mail.orange.fr", ""),
    ("mail.proton.me", ""),
    ("mail.sfr.fr", ""),
    ("mail.tutanota.com", ""),
    ("mail.yahoo.com", ""),
    ("mail.zoho.com", ""),
    ("mail.zoho.eu", ""),
    ("messages.google.com", ""),
    ("messenger.com", ""),
    ("mattermost.com", ""),
    ("outlook.cloud.microsoft", ""),
    ("outlook.live.com", ""),
    ("outlook.office.com", ""),
    ("outlook.office365.com", ""),
    ("reddit.com", "/chat"),
    ("snapchat.com", "/web"),
    ("teams.cloud.microsoft", ""),
    ("teams.live.com", ""),
    ("teams.microsoft.com", ""),
    ("web.skype.com", ""),
    ("web.telegram.org", ""),
    ("web.whatsapp.com", ""),
    ("webmail.laposte.net", ""),
    ("x.com", "/messages"),
];

pub fn is_messenger(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    MESSENGERS
        .iter()
        .any(|(site, path)| belongs_to(host, site) && url.path().starts_with(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_part_that_receives_messages_counts() {
        for (address, expected) in [
            ("https://web.whatsapp.com/", true),
            ("https://discord.com/channels/@me", true),
            ("https://discord.com/blog", false),
            ("https://www.facebook.com/messages/t/1", true),
            ("https://www.facebook.com/", false),
            ("https://notweb.whatsapp.com.example/", false),
            ("https://example.com/messages", false),
        ] {
            let url = Url::parse(address).unwrap();
            assert_eq!(is_messenger(&url), expected, "{address}");
        }
    }
}
