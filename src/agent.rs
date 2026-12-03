//! What a `User-Agent` header tells: the browser, the system, the kind of device, and whether
//! it is a person's browser at all.

/// What is read from a `User-Agent`. The header itself is never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Agent {
    pub(crate) browser: &'static str,
    pub(crate) os: &'static str,
    pub(crate) device: &'static str,
}

/// Words that only programs put in a `User-Agent`. Browsers never name a URL or a library.
const PROGRAMS: [&str; 34] = [
    "bot",
    "crawl",
    "spider",
    "slurp",
    "http",
    "headless",
    "python",
    "curl",
    "wget",
    "java/",
    "okhttp",
    "node",
    "axios",
    "ruby",
    "perl",
    "php",
    "scrapy",
    "monitor",
    "uptime",
    "pingdom",
    "lighthouse",
    "pagespeed",
    "preview",
    "scan",
    "fetch",
    "phantom",
    "selenium",
    "playwright",
    "puppeteer",
    "facebookexternalhit",
    "whatsapp",
    "feed",
    "archive",
    "validator",
];

/// Whether the request comes from a program and not from a person's browser.
pub(crate) fn is_program(user_agent: &str) -> bool {
    let agent = user_agent.to_ascii_lowercase();

    agent.len() < 20
        || !agent.contains("mozilla/")
        || PROGRAMS.iter().any(|word| agent.contains(word))
}

pub(crate) fn read(user_agent: &str) -> Agent {
    let has = |word: &str| user_agent.contains(word);

    let os = if has("Windows") {
        "Windows"
    } else if has("iPhone") || has("iPad") || has("iPod") {
        "iOS"
    } else if has("Android") {
        "Android"
    } else if has("CrOS") {
        "Chrome OS"
    } else if has("Macintosh") || has("Mac OS X") {
        "macOS"
    } else if has("Linux") || has("X11") {
        "Linux"
    } else {
        "Other"
    };

    // Order matters: most browsers also name the ones they descend from.
    let browser = if has("Edg/") || has("EdgA/") || has("EdgiOS/") {
        "Edge"
    } else if has("OPR/") || has("Opera") {
        "Opera"
    } else if has("SamsungBrowser/") {
        "Samsung Internet"
    } else if has("Firefox/") || has("FxiOS/") {
        "Firefox"
    } else if has("Chrome/") || has("CriOS/") {
        "Chrome"
    } else if has("Safari/") {
        "Safari"
    } else {
        "Other"
    };

    let device = if has("iPad") || (has("Android") && !has("Mobile")) {
        "Tablet"
    } else if has("Mobi") || has("iPhone") || has("iPod") {
        "Mobile"
    } else {
        "Desktop"
    };

    Agent {
        browser,
        os,
        device,
    }
}

/// The first language of an `Accept-Language` header, such as `de` for `de-CH,de;q=0.9`.
pub(crate) fn language_of(accept_language: &str) -> Option<String> {
    let first = accept_language.split([',', ';']).next()?.trim();
    let language = first.split('-').next()?.to_ascii_lowercase();

    ((2..=3).contains(&language.len())
        && language.chars().all(|letter| letter.is_ascii_lowercase()))
    .then_some(language)
}

/// The class of a screen by its width, as dashboards group them.
pub(crate) fn screen_class(width: i64) -> &'static str {
    match width {
        ..576 => "Phone",
        576..992 => "Tablet",
        992..1440 => "Laptop",
        _ => "Desktop",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    const SAFARI_IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
    const FIREFOX_LINUX: &str =
        "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";
    const EDGE_MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
    const ANDROID_TABLET: &str = "Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

    #[test]
    fn browsers_systems_and_devices_are_told_apart() {
        let read = |agent| {
            let Agent {
                browser,
                os,
                device,
            } = read(agent);
            (browser, os, device)
        };

        assert_eq!(read(CHROME), ("Chrome", "Windows", "Desktop"));
        assert_eq!(read(SAFARI_IPHONE), ("Safari", "iOS", "Mobile"));
        assert_eq!(read(FIREFOX_LINUX), ("Firefox", "Linux", "Desktop"));
        assert_eq!(read(EDGE_MAC), ("Edge", "macOS", "Desktop"));
        assert_eq!(read(ANDROID_TABLET), ("Chrome", "Android", "Tablet"));
    }

    #[test]
    fn programs_are_told_from_browsers() {
        for browser in [
            CHROME,
            SAFARI_IPHONE,
            FIREFOX_LINUX,
            EDGE_MAC,
            ANDROID_TABLET,
        ] {
            assert!(!is_program(browser), "{browser}");
        }
        for program in [
            "",
            "curl/8.7.1",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
            "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; GPTBot/1.2; +https://openai.com/gptbot)",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/131.0.0.0 Safari/537.36",
            "python-requests/2.32.3",
            "Mozilla/5.0 (compatible; UptimeRobot/2.0; http://www.uptimerobot.com/)",
        ] {
            assert!(is_program(program), "{program}");
        }
    }

    #[test]
    fn the_first_language_is_read() {
        assert_eq!(
            language_of("de-CH,de;q=0.9,en;q=0.8").as_deref(),
            Some("de")
        );
        assert_eq!(language_of("EN").as_deref(), Some("en"));
        assert_eq!(language_of("*"), None);
        assert_eq!(language_of(""), None);
    }

    #[test]
    fn screens_are_grouped_by_width() {
        assert_eq!(screen_class(390), "Phone");
        assert_eq!(screen_class(820), "Tablet");
        assert_eq!(screen_class(1366), "Laptop");
        assert_eq!(screen_class(1920), "Desktop");
    }
}
