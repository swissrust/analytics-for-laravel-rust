use std::sync::Mutex;
use std::time::Duration;

use laravel::config::{Config, Env};
use laravel::container::{Inject, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::http::middleware::PreventRequestForgery;
use laravel::session::StartSession;

use crate::collect::Senders;
use crate::config::{AnalyticsConfig, SHORTEST_TOKEN};
use crate::store::Recorder;
use crate::{collect, dashboard};

laravel::db::migrations!(fn migrations = "database/migrations");

/// How long hits wait in memory before they are written.
const WRITE_EVERY: Duration = Duration::from_secs(3);
/// How often old hits are forgotten.
const PRUNE_EVERY: Duration = Duration::from_secs(6 * 3600);

/// Registers analytics: the middleware that counts, the dashboard, the commands, the tools for
/// agents, and the migration for its two tables.
///
/// It registers nothing when `ANALYTICS_ENABLED` is off.
///
/// ```no_run
/// use laravel::Application;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(analytics::AnalyticsServiceProvider);
/// });
/// ```
pub struct AnalyticsServiceProvider;

impl ServiceProvider for AnalyticsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<AnalyticsConfig>().clone();
        if !config.enabled {
            return;
        }

        app.discover(env!("CARGO_CRATE_NAME"));
        app.migrations().add(migrations());
        app.instance(Recorder::default());
        app.instance(Mutex::new(Senders::default()));

        mcp::skill("analytics", include_str!("../skills/analytics/SKILL.md"));
        if config.agent_tools {
            crate::tools::register();
        }

        let token = config.token.as_deref().unwrap_or_default().trim().len();
        if (1..SHORTEST_TOKEN).contains(&token) {
            tracing::warn!(
                target: "analytics",
                "ANALYTICS_TOKEN is shorter than {SHORTEST_TOKEN} characters, which can be guessed. It opens nothing."
            );
        }

        // Global, so that pages that match no route are counted as not found.
        app.middleware().prepend(crate::count::track);

        app.ticks()
            .every(WRITE_EVERY, write)
            .name("analytics:write");
        app.ticks()
            .every(PRUNE_EVERY, prune)
            .name("analytics:prune");

        // The package's own routes start no session and set no cookie: analytics that promises
        // to store nothing in the browser shouldn't be the reason a cookie is set.
        app.routing().web(|route| {
            route
                .without_middleware::<StartSession>()
                .without_middleware::<PreventRequestForgery>()
                .group(|route| {
                    route.get("/_analytics/script.js", collect::script);
                    route.post("/_analytics/collect", collect::store);

                    route.middleware(dashboard::reach).group(|route| {
                        route.get("/_analytics", dashboard::show);
                        route.get("/_analytics/dashboard.js", dashboard::script);
                        route.get("/_analytics/dashboard.css", dashboard::stylesheet);
                    });
                    route.middleware(dashboard::authorize).group(|route| {
                        route.get("/_analytics/api/stats", dashboard::stats);
                        route.get("/_analytics/api/live", dashboard::live);
                    });
                });
        });
    }
}

async fn write(recorder: Inject<Recorder>) -> laravel::Result<()> {
    recorder.flush().await.map(drop)
}

async fn prune(recorder: Inject<Recorder>) -> laravel::Result<()> {
    let days = laravel::config::config()
        .section::<AnalyticsConfig>()
        .retention_days;
    if days > 0 {
        recorder.prune(days).await?;
    }

    Ok(())
}
