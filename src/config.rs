use laravel::config::Section;

/// The shortest token that opens the dashboard.
pub(crate) const SHORTEST_TOKEN: usize = 32;

/// The configuration of analytics, read from the `ANALYTICS_*` environment variables.
#[derive(Debug, Clone, Section)]
pub struct AnalyticsConfig {
    /// Whether anything is counted, and the dashboard exists.
    #[env("ANALYTICS_ENABLED", default = true)]
    pub enabled: bool,
    /// A secret of at least 32 characters that opens the dashboard and its data. Without one,
    /// only the developer's own browser is answered, while `APP_DEBUG` is on locally.
    #[env("ANALYTICS_TOKEN")]
    pub token: Option<String>,
    /// The time zone days start and end in, such as `Europe/Zurich`.
    #[env("ANALYTICS_TIMEZONE", default = "UTC".to_owned())]
    pub timezone: String,
    /// Paths that aren't counted, as patterns separated by commas: `/admin/**, /health`.
    #[env("ANALYTICS_EXCLUDE")]
    pub exclude: Option<String>,
    /// Addresses that aren't counted, such as your office's, separated by commas. An entry is
    /// an address or a network: `203.0.113.7, 198.51.100.0/24`.
    #[env("ANALYTICS_IGNORE_IPS")]
    pub ignore_ips: Option<String>,
    /// The request header a proxy names the visitor's country in, as two letters.
    #[env("ANALYTICS_COUNTRY_HEADER", default = "cf-ipcountry".to_owned())]
    pub country_header: String,
    /// How many days hits are kept. `0` keeps them forever.
    #[env("ANALYTICS_RETENTION_DAYS", default = 730)]
    pub retention_days: u64,
    /// How many minutes without a page view end a visit.
    #[env("ANALYTICS_SESSION_MINUTES", default = 30)]
    pub session_minutes: u64,
    /// Whether the browser script is served, and what it sends is taken: how fast pages were,
    /// screen sizes, clicks on outbound links and downloads, and events of your own.
    #[env("ANALYTICS_SCRIPT", default = true)]
    pub script: bool,
    /// Whether JavaScript errors in visitors' browsers are recorded. Their messages are stored
    /// without what looks like an email address, a long number, or a token.
    #[env("ANALYTICS_ERRORS", default = true)]
    pub errors: bool,
    /// Of how many visitors in a hundred speed is measured. Lower it on a site with so many
    /// visitors that a part of them tells the same.
    #[env("ANALYTICS_SPEED_SAMPLE", default = 100)]
    pub speed_sample: u64,
    /// Whether visitors whose browser sends `DNT: 1` or `Sec-GPC: 1` aren't counted at all.
    #[env("ANALYTICS_HONOR_DO_NOT_TRACK", default = false)]
    pub honor_do_not_track: bool,
    /// Whether AI agents may read reports through the application's MCP server.
    #[env("ANALYTICS_AGENT_TOOLS", default = true)]
    pub agent_tools: bool,
}

impl AnalyticsConfig {
    /// The token, when it is long enough to be one.
    pub(crate) fn usable_token(&self) -> Option<&str> {
        self.token
            .as_deref()
            .map(str::trim)
            .filter(|token| token.len() >= SHORTEST_TOKEN)
    }
}
