//! Where a visitor came from: the site that linked, the campaign in the address, and the
//! channel both belong to.

/// Where a visit came from, as read from its first request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Source {
    /// The host of the page that linked here, without `www.`. `None` for the site's own pages.
    pub(crate) referrer: Option<String>,
    /// What the address names as its source: `utm_source`, `ref`, `source`.
    pub(crate) source: Option<String>,
    pub(crate) medium: Option<String>,
    pub(crate) campaign: Option<String>,
}

/// The parameters of an address that name where its visitor came from.
const SOURCE_PARAMETERS: [&str; 5] = ["utm_source", "ref", "source", "referrer", "referer"];

/// The longest a value read from an address or a header is kept.
const LONGEST: usize = 120;

pub(crate) fn read(referer: Option<&str>, query: Option<&str>, own_host: &str) -> Source {
    let mut source = Source {
        referrer: referer.and_then(|referer| referrer_of(referer, own_host)),
        ..Source::default()
    };

    for (name, value) in parameters(query.unwrap_or_default()) {
        let slot = match name.as_str() {
            name if SOURCE_PARAMETERS.contains(&name) => &mut source.source,
            "utm_medium" => &mut source.medium,
            "utm_campaign" => &mut source.campaign,
            // Click IDs follow a person across sites, so only the fact that there was one is kept.
            "gclid" | "msclkid" | "fbclid" => {
                source.medium.get_or_insert_with(|| "paid".to_owned());
                continue;
            }
            _ => continue,
        };
        if slot.is_none() && !value.is_empty() {
            *slot = Some(value);
        }
    }

    source
}

/// The host that linked here, or `None` when it is the site itself or no site at all.
fn referrer_of(referer: &str, own_host: &str) -> Option<String> {
    if let Some(app) = referer.strip_prefix("android-app://") {
        return Some(shortened(app.split('/').next()?));
    }
    let rest = referer
        .strip_prefix("https://")
        .or_else(|| referer.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let own = own_host
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let own = own.strip_prefix("www.").unwrap_or(&own);

    let is_a_host = !host.is_empty()
        && host
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-'));

    (is_a_host && host != own).then(|| shortened(host))
}

pub(crate) fn parameters(query: &str) -> impl Iterator<Item = (String, String)> + '_ {
    query.split('&').filter_map(|pair| {
        let (name, value) = pair.split_once('=')?;

        Some((name.to_ascii_lowercase(), shortened(&decoded(value))))
    })
}

/// Decodes `%20` and `+`, and leaves out what isn't text.
fn decoded(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut position = 0;

    while position < bytes.len() {
        match bytes[position] {
            b'+' => decoded.push(b' '),
            b'%' => {
                let byte = value
                    .get(position + 1..position + 3)
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok());
                if let Some(byte) = byte {
                    decoded.push(byte);
                    position += 2;
                } else {
                    decoded.push(b'%');
                }
            }
            byte => decoded.push(byte),
        }
        position += 1;
    }

    String::from_utf8_lossy(&decoded)
        .chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn shortened(value: &str) -> String {
    value.chars().take(LONGEST).collect()
}

/// The sites people know by another name than their host.
const NAMES: [(&str, &str); 38] = [
    ("google.", "Google"),
    ("bing.com", "Bing"),
    ("duckduckgo.com", "DuckDuckGo"),
    ("search.yahoo.com", "Yahoo"),
    ("yandex.", "Yandex"),
    ("baidu.com", "Baidu"),
    ("ecosia.org", "Ecosia"),
    ("search.brave.com", "Brave Search"),
    ("startpage.com", "Startpage"),
    ("qwant.com", "Qwant"),
    ("kagi.com", "Kagi"),
    ("facebook.com", "Facebook"),
    ("fb.com", "Facebook"),
    ("instagram.com", "Instagram"),
    ("t.co", "X"),
    ("twitter.com", "X"),
    ("x.com", "X"),
    ("linkedin.com", "LinkedIn"),
    ("lnkd.in", "LinkedIn"),
    ("reddit.com", "Reddit"),
    ("youtube.com", "YouTube"),
    ("youtu.be", "YouTube"),
    ("tiktok.com", "TikTok"),
    ("pinterest.", "Pinterest"),
    ("bsky.app", "Bluesky"),
    ("threads.net", "Threads"),
    ("news.ycombinator.com", "Hacker News"),
    ("github.com", "GitHub"),
    ("chatgpt.com", "ChatGPT"),
    ("openai.com", "ChatGPT"),
    ("perplexity.ai", "Perplexity"),
    ("claude.ai", "Claude"),
    ("gemini.google.com", "Gemini"),
    ("copilot.microsoft.com", "Copilot"),
    ("mistral.ai", "Mistral"),
    ("mail.google.com", "Gmail"),
    ("outlook.live.com", "Outlook"),
    ("com.google.android.gm", "Gmail"),
];

const SEARCH: [&str; 11] = [
    "Google",
    "Bing",
    "DuckDuckGo",
    "Yahoo",
    "Yandex",
    "Baidu",
    "Ecosia",
    "Brave Search",
    "Startpage",
    "Qwant",
    "Kagi",
];
const SOCIAL: [&str; 12] = [
    "Facebook",
    "Instagram",
    "X",
    "LinkedIn",
    "Reddit",
    "YouTube",
    "TikTok",
    "Pinterest",
    "Bluesky",
    "Threads",
    "Hacker News",
    "GitHub",
];
const ASSISTANTS: [&str; 6] = [
    "ChatGPT",
    "Perplexity",
    "Claude",
    "Gemini",
    "Copilot",
    "Mistral",
];
const MAIL: [&str; 2] = ["Gmail", "Outlook"];

impl Source {
    /// The name the source goes by in reports: what the address names, else the site that
    /// linked, else `Direct`.
    pub(crate) fn name(&self) -> String {
        if let Some(source) = &self.source {
            return named(source);
        }
        match &self.referrer {
            Some(referrer) => named(referrer),
            None => "Direct".to_owned(),
        }
    }

    /// The channel the source belongs to.
    pub(crate) fn channel(&self) -> &'static str {
        let medium = self
            .medium
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let name = self.name();

        if [
            "cpc",
            "ppc",
            "paid",
            "ads",
            "display",
            "paidsocial",
            "paid_social",
        ]
        .contains(&medium.as_str())
        {
            "Paid"
        } else if medium == "email" || medium == "newsletter" || MAIL.contains(&name.as_str()) {
            "Email"
        } else if ASSISTANTS.contains(&name.as_str()) {
            "AI"
        } else if SEARCH.contains(&name.as_str()) {
            "Search"
        } else if SOCIAL.contains(&name.as_str()) || medium == "social" {
            "Social"
        } else if self.source.is_some() || self.campaign.is_some() || !medium.is_empty() {
            "Campaign"
        } else if self.referrer.is_some() {
            "Referral"
        } else {
            "Direct"
        }
    }

    /// Whether the source names anything, which a page reached from the site itself doesn't.
    pub(crate) fn is_known(&self) -> bool {
        self.referrer.is_some()
            || self.source.is_some()
            || self.medium.is_some()
            || self.campaign.is_some()
    }
}

/// The name a host or a source goes by: `google.de` and `google.com` are both `Google`.
fn named(host: &str) -> String {
    let lower = host.to_ascii_lowercase();
    let known = NAMES
        .iter()
        .find(|(pattern, _)| match pattern.strip_suffix('.') {
            // `google.` matches `google.com` and `google.co.uk`, but not `google.evil.example`.
            Some(brand) => lower
                .strip_prefix(brand)
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|ending| ending.len() <= 6),
            None => lower == *pattern || lower.ends_with(&format!(".{pattern}")),
        });

    match known {
        Some((_, name)) => (*name).to_owned(),
        None if lower.contains('.') => lower,
        None => host.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(referer: &str, query: &str) -> Source {
        read(
            (!referer.is_empty()).then_some(referer),
            Some(query),
            "shop.test:8000",
        )
    }

    #[test]
    fn the_site_that_linked_is_named() {
        assert_eq!(from("https://www.google.de/", "").name(), "Google");
        assert_eq!(
            from("https://www.google.co.uk/search?q=x", "").name(),
            "Google"
        );
        assert_eq!(
            from("https://google.evil.example/", "").name(),
            "google.evil.example"
        );
        assert_eq!(
            from("https://news.ycombinator.com/item?id=1", "").name(),
            "Hacker News"
        );
        assert_eq!(
            from("https://blog.example.com/post", "").name(),
            "blog.example.com"
        );
        assert_eq!(
            from("android-app://com.google.android.gm/", "").name(),
            "Gmail"
        );
        assert_eq!(from("", "").name(), "Direct");
    }

    #[test]
    fn the_site_itself_is_no_source() {
        for own in [
            "http://shop.test:8000/cart",
            "https://www.shop.test/",
            "https://SHOP.test/",
        ] {
            let source = from(own, "");

            assert!(!source.is_known(), "{own}");
            assert_eq!(source.name(), "Direct");
        }
        assert!(!from("not a url", "").is_known());
        assert!(!from("https://exa mple.com/", "").is_known());
    }

    #[test]
    fn the_address_names_the_campaign() {
        let source = from(
            "https://www.google.com/",
            "utm_source=Spring%20News&utm_medium=email&utm_campaign=launch+week&page=2",
        );

        assert_eq!(source.name(), "Spring News");
        assert_eq!(source.medium.as_deref(), Some("email"));
        assert_eq!(source.campaign.as_deref(), Some("launch week"));
        assert_eq!(source.channel(), "Email");
        assert_eq!(from("", "ref=producthunt").name(), "producthunt");
    }

    #[test]
    fn click_ids_are_not_kept() {
        let source = from("https://www.google.com/", "gclid=EAIaIQobChMI-secret");

        assert_eq!(source.medium.as_deref(), Some("paid"));
        assert_eq!(source.channel(), "Paid");
        assert!(!format!("{source:?}").contains("secret"));
    }

    #[test]
    fn sources_belong_to_channels() {
        assert_eq!(from("https://www.bing.com/", "").channel(), "Search");
        assert_eq!(from("https://t.co/abc", "").channel(), "Social");
        assert_eq!(from("https://chatgpt.com/", "").channel(), "AI");
        assert_eq!(from("https://blog.example.com/", "").channel(), "Referral");
        assert_eq!(from("", "utm_campaign=launch").channel(), "Campaign");
        assert_eq!(from("", "").channel(), "Direct");
    }

    #[test]
    fn odd_values_are_cleaned_and_shortened() {
        let long = format!("utm_source={}", "a".repeat(500));
        let source = from("", &long);

        assert_eq!(source.source.unwrap().len(), LONGEST);
        assert_eq!(from("", "ref=%0Aevil%00").name(), "evil");
        assert_eq!(from("", "ref=100%").name(), "100%");
    }
}
