use analytics::{AnalyticsServiceProvider, Filter, Step};
use laravel::config::database::{ConnectionConfig, Database};
use laravel::db;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Response;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const SAFARI: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn html(body: &'static str) -> Response {
    Response::new(body).with_header("content-type", "text/html; charset=utf-8")
}

async fn order() -> &'static str {
    analytics::event("order.placed")
        .with("plan", "team")
        .with("seats", 5)
        .record()
        .await;

    "ordered"
}

async fn visit() -> Response {
    Response::new(json!({ "component": "Posts/Index", "props": {}, "url": "/posts" }).to_string())
        .with_header("content-type", "application/json")
        .with_header("x-inertia", "true")
}

fn configure(envs: Vec<(&'static str, &'static str)>) -> ApplicationBuilder {
    let mut all = vec![("APP_DEBUG", "true"), ("DB_CONNECTION", "sqlite")];
    all.extend(envs);

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(all)
        .with_config(|config, _| {
            config.section_mut::<Database>().add_connection(
                "sqlite",
                ConnectionConfig::new("sqlite::memory:".to_owned()),
            );
        })
        .with_providers(|providers| {
            providers.add(AnalyticsServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", async || html("<h1>Home</h1>"));
                route.get("/pricing", async || html("<h1>Pricing</h1>"));
                route.get("/cart", async || html("<h1>Cart</h1>"));
                route.get("/reset", async || html("<h1>Reset</h1>"));
                route.get("/admin/users", async || html("<h1>Users</h1>"));
                route.get("/posts", visit);
                route.get("/order", order);
                route.get("/data.json", async || "{}");
            });
        })
        .refresh_database()
}

fn create() -> Application {
    configure(Vec::new()).create()
}

/// As in production: without `APP_DEBUG`, nothing opens by itself.
fn in_production() -> Application {
    configure(vec![("APP_DEBUG", "false"), ("ANALYTICS_TOKEN", TOKEN)]).create()
}

fn in_production_without_a_token() -> Application {
    configure(vec![("APP_DEBUG", "false")]).create()
}

fn turned_off() -> Application {
    configure(vec![("ANALYTICS_ENABLED", "false")]).create()
}

fn with_exclusions() -> Application {
    configure(vec![
        ("ANALYTICS_EXCLUDE", "/admin/**"),
        ("ANALYTICS_SCRIPT", "false"),
    ])
    .create()
}

async fn browse(app: &Application, path: &str, user_agent: &str) -> TestResponse {
    app.get(path)
        .header("user-agent", user_agent)
        .header("accept", "text/html")
        .header("accept-language", "de-CH,de;q=0.9")
        .header("cf-ipcountry", "CH")
        .await
}

async fn today() -> analytics::Stats {
    analytics::stats("today", Filter::default())
        .await
        .expect("a report")
}

#[laravel::test(app = create)]
async fn pages_people_view_are_counted(app: Application) {
    browse(&app, "/", CHROME).await.assert_ok();
    browse(&app, "/pricing", CHROME).await.assert_ok();
    browse(&app, "/", SAFARI).await.assert_ok();

    let stats = today().await;

    assert_eq!(stats.totals.visitors, 2);
    assert_eq!(stats.totals.visits, 2);
    assert_eq!(stats.totals.pageviews, 3);
    assert_eq!(stats.totals.bounce_rate, 50.0);
    assert_eq!(
        (stats.pages[0].path.as_str(), stats.pages[0].visitors),
        ("/", 2)
    );
    assert_eq!(stats.countries[0].name, "CH");
    assert_eq!(stats.languages[0].name, "de");
    assert_eq!(stats.sources[0].name, "Direct");
    let devices: Vec<&str> = stats.devices.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(devices, ["Desktop", "Mobile"]);
    assert_eq!(stats.previous.map(|previous| previous.visitors), Some(0));
    assert_eq!(analytics::live().await.unwrap(), 2);
}

#[laravel::test(app = create)]
async fn what_is_no_page_view_is_not_counted(app: Application) {
    // A program, an answer that is no page, a prefetch, and the package's own pages.
    browse(&app, "/", "curl/8.7.1").await.assert_ok();
    browse(
        &app,
        "/",
        "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
    )
    .await;
    browse(&app, "/data.json", CHROME).await.assert_ok();
    app.get("/")
        .header("user-agent", CHROME)
        .header("purpose", "prefetch")
        .await;
    browse(&app, "/_analytics", CHROME).await;
    app.get("/posts")
        .header("user-agent", CHROME)
        .header("x-inertia", "true")
        .header("x-inertia-partial-data", "posts")
        .await;

    let stats = today().await;

    assert_eq!(stats.totals.pageviews, 0);
    assert_eq!(stats.totals.visitors, 0);
}

#[laravel::test(app = create)]
async fn inertia_visits_are_page_views(app: Application) {
    browse(&app, "/", CHROME).await;
    app.get("/posts")
        .header("user-agent", CHROME)
        .header("x-inertia", "true")
        .await
        .assert_ok();

    let stats = today().await;

    assert_eq!(stats.totals.pageviews, 2);
    assert_eq!(stats.totals.visits, 1);
    assert!(stats.pages.iter().any(|page| page.path == "/posts"));
}

#[laravel::test(app = create)]
async fn where_visitors_come_from_is_read_and_nothing_more(app: Application) {
    app.get("/reset?token=s3cret&utm_source=Spring+News&utm_medium=email&utm_campaign=launch&gclid=abc123")
        .header("user-agent", CHROME)
        .header("accept", "text/html")
        .header("referer", "https://www.google.com/search?q=private+words")
        .await
        .assert_ok();
    app.get("/pricing")
        .header("user-agent", SAFARI)
        .header("accept", "text/html")
        .header("referer", "https://news.ycombinator.com/item?id=1")
        .await;

    let stats = today().await;
    let sources: Vec<&str> = stats.sources.iter().map(|row| row.name.as_str()).collect();

    assert_eq!(sources, ["Hacker News", "Spring News"]);
    assert_eq!(stats.campaigns[0].name, "launch");
    assert!(stats.channels.iter().any(|row| row.name == "Email"));
    assert!(stats.pages.iter().any(|page| page.path == "/reset"));

    // Neither the query, the address, the browser's full name, nor a click ID is stored.
    let stored = db::query!("SELECT * FROM analytics_hits")
        .select()
        .await
        .unwrap();
    let everything = format!("{stored:?}");
    assert_eq!(stored.len(), 2);
    for secret in [
        "s3cret",
        "private",
        "abc123",
        "Mozilla",
        "AppleWebKit",
        "127.0.0.1",
    ] {
        assert!(!everything.contains(secret), "{secret} was stored");
    }
}

#[laravel::test(app = create)]
async fn pages_that_do_not_exist_are_listed(app: Application) {
    browse(&app, "/old-page", CHROME).await.assert_not_found();
    browse(&app, "/old-page", SAFARI).await.assert_not_found();

    let stats = today().await;

    assert_eq!(stats.totals.pageviews, 0);
    assert_eq!(
        (stats.not_found[0].name.as_str(), stats.not_found[0].count),
        ("/old-page", 2)
    );
}

#[laravel::test(app = create)]
async fn events_goals_and_funnels_are_counted(app: Application) {
    analytics::goal("Ordered", Step::event("order.placed"));
    analytics::goal("Saw pricing", Step::path("/pricing"));
    analytics::funnel(
        "Checkout",
        [Step::path("/cart"), Step::event("order.placed")],
    );

    browse(&app, "/pricing", CHROME).await;
    browse(&app, "/cart", CHROME).await;
    browse(&app, "/order", CHROME).await.assert_ok();
    browse(&app, "/pricing", SAFARI).await;
    // Outside a request there is no visitor, but the event still counts.
    analytics::event("invoice.paid").record().await;

    let stats = today().await;
    let event = stats
        .events
        .iter()
        .find(|event| event.name == "order.placed")
        .unwrap();
    let goal = |name: &str| {
        stats
            .goals
            .iter()
            .find(|goal| goal.name == name)
            .unwrap()
            .visitors
    };
    let funnel = stats
        .funnels
        .iter()
        .find(|funnel| funnel.name == "Checkout")
        .unwrap();

    assert_eq!((event.count, event.visitors), (1, 1));
    assert_eq!(event.conversion_rate, 50.0);
    assert_eq!(goal("Ordered"), 1);
    assert_eq!(goal("Saw pricing"), 2);
    assert_eq!((funnel.steps[0].visitors, funnel.steps[1].visitors), (1, 1));
    assert_eq!(stats.totals.events, 2);

    let details = db::query!("SELECT meta FROM analytics_hits WHERE name = 'order.placed'")
        .scalar::<String>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&details).unwrap(),
        json!({ "plan": "team", "seats": "5" })
    );
}

async fn send(app: &Application, message: Value, site: &str) -> TestResponse {
    app.post("/_analytics/collect")
        .header("user-agent", CHROME)
        .header("sec-fetch-site", site)
        .json(message)
        .await
}

#[laravel::test(app = create)]
async fn the_script_reports_speed_and_events(app: Application) {
    browse(&app, "/pricing", CHROME).await;
    let speed = json!({ "t": "speed", "p": "/pricing?plan=team", "w": 390, "lcp": 1800.4, "inp": 120, "cls": 0.034, "fcp": 900, "ttfb": 210 });
    send(&app, speed, "same-origin").await.assert_no_content();
    let event = json!({ "t": "event", "p": "/pricing", "n": "Outbound Link", "m": { "url": "example.com/docs" }, "i": false });
    send(&app, event, "same-origin").await.assert_no_content();

    let stats = today().await;
    let speed = stats.speed.expect("speed was measured");

    assert_eq!(speed.samples, 1);
    assert_eq!(
        (speed.lcp_ms, speed.inp_ms, speed.cls),
        (Some(1800.0), Some(120.0), Some(0.034))
    );
    assert_eq!(speed.rating, Some("good"));
    assert_eq!(speed.pages[0].path, "/pricing");
    assert_eq!(stats.screens[0].name, "Phone");
    assert_eq!(stats.events[0].name, "Outbound Link");
    // A click that leads away isn't staying: the visit is still a bounce.
    assert_eq!(stats.totals.bounce_rate, 100.0);
    assert_eq!(stats.totals.visits, 1);

    let script = app.get("/_analytics/script.js").await;
    script.assert_ok().assert_see("sendBeacon");
    // Analytics itself sets no cookie, not even the application's session cookie.
    assert!(script.header("set-cookie").is_none());
    let taken = send(
        &app,
        json!({ "t": "speed", "p": "/", "lcp": 900 }),
        "same-origin",
    )
    .await;
    assert!(taken.header("set-cookie").is_none());
    assert!(app.get("/_analytics").await.header("set-cookie").is_none());
    assert!(analytics::script_tag().contains("/_analytics/script.js"));
}

#[laravel::test(app = create)]
async fn the_script_s_endpoint_takes_little(app: Application) {
    let speed = || json!({ "t": "speed", "p": "/", "lcp": 1000 });

    // Another site's page, a program, nonsense, and numbers no browser measures.
    send(&app, speed(), "cross-site").await.assert_no_content();
    app.post("/_analytics/collect")
        .header("user-agent", "curl/8.7.1")
        .header("sec-fetch-site", "same-origin")
        .json(speed())
        .await
        .assert_no_content();
    app.post("/_analytics/collect")
        .header("user-agent", CHROME)
        .header("origin", "https://attacker.example")
        .json(speed())
        .await
        .assert_no_content();
    assert!(
        today().await.speed.is_none(),
        "another site's page was listened to"
    );
    send(&app, json!({ "t": "other", "p": "/" }), "same-origin")
        .await
        .assert_no_content();
    send(&app, json!({ "nonsense": true }), "same-origin")
        .await
        .assert_no_content();
    send(
        &app,
        json!({ "t": "event", "p": "/", "n": "" }),
        "same-origin",
    )
    .await
    .assert_no_content();
    send(
        &app,
        json!({ "t": "speed", "p": "/", "note": "x".repeat(5000) }),
        "same-origin",
    )
    .await
    .assert_no_content();
    assert!(today().await.speed.is_none());
    assert_eq!(today().await.totals.events, 0);

    send(
        &app,
        json!({ "t": "speed", "p": "/", "lcp": 9e12, "cls": -4, "ttfb": 80 }),
        "same-origin",
    )
    .await;
    let speed = today().await.speed.expect("the plausible number is kept");
    assert_eq!(
        (speed.lcp_ms, speed.cls, speed.ttfb_ms),
        (None, None, Some(80.0))
    );

    // One visitor only sends so much a minute.
    for _ in 0..80 {
        send(
            &app,
            json!({ "t": "event", "p": "/", "n": "Clicked" }),
            "same-origin",
        )
        .await;
    }
    assert!(today().await.totals.events < 62);

    // Neither does one address, whatever browser it says it is each time.
    for browser in 0..700 {
        app.post("/_analytics/collect")
            .header("user-agent", format!("{CHROME} Variant/{browser}"))
            .header("sec-fetch-site", "same-origin")
            .json(json!({ "t": "event", "p": "/", "n": "Clicked" }))
            .await;
    }
    assert!(
        today().await.totals.events < 610,
        "{}",
        today().await.totals.events
    );
}

#[laravel::test(app = with_exclusions)]
async fn excluded_paths_are_not_counted_and_the_script_can_be_turned_off(app: Application) {
    browse(&app, "/admin/users", CHROME).await.assert_ok();
    browse(&app, "/", CHROME).await.assert_ok();

    let stats = today().await;

    assert_eq!(stats.totals.pageviews, 1);
    assert_eq!(stats.pages[0].path, "/");
    app.get("/_analytics/script.js").await.assert_not_found();
    send(
        &app,
        json!({ "t": "speed", "p": "/", "lcp": 1000 }),
        "same-origin",
    )
    .await;
    assert!(today().await.speed.is_none());
}

#[laravel::test(app = create)]
async fn a_report_is_narrowed_down_and_bad_spans_are_refused(app: Application) {
    browse(&app, "/", CHROME).await;
    browse(&app, "/pricing", SAFARI).await;

    let mobile = analytics::stats(
        "7d",
        Filter {
            device: Some("mobile".to_owned()),
            ..Filter::default()
        },
    )
    .await
    .unwrap();

    assert_eq!(mobile.totals.visitors, 1);
    assert_eq!(mobile.pages[0].path, "/pricing");
    assert_eq!(mobile.series.len(), 7);
    assert!(
        analytics::stats("someday", Filter::default())
            .await
            .is_err()
    );

    let asked = app
        .get("/_analytics/api/stats?period=today&device=Mobile")
        .await;
    assert_eq!(asked.assert_ok().json()["totals"]["visitors"], 1);
    app.get("/_analytics/api/stats?period=someday")
        .await
        .assert_status(422);
    assert_eq!(
        app.get("/_analytics/api/live").await.assert_ok().json()["visitors"],
        2
    );
}

#[laravel::test(app = create)]
async fn the_developer_s_own_browser_reads_the_dashboard_locally(app: Application) {
    app.get("/_analytics")
        .await
        .assert_ok()
        .assert_see("Analytics");
    app.get("/_analytics/dashboard.js").await.assert_ok();
    app.get("/_analytics/dashboard.css").await.assert_ok();
    app.get("/_analytics/api/stats").await.assert_ok();
    // A page on another site that points its name at this machine isn't the developer.
    app.get("/_analytics/api/stats")
        .header("host", "attacker.example")
        .await
        .assert_not_found();
    app.get("/_analytics/api/stats")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_not_found();
}

#[laravel::test(app = in_production)]
async fn in_production_only_the_token_opens_the_numbers(app: Application) {
    app.get("/_analytics").await.assert_ok();
    app.get("/_analytics/api/stats").await.assert_not_found();
    app.get("/_analytics/api/live").await.assert_not_found();
    app.get("/_analytics/api/stats")
        .header("authorization", "Bearer 0123456789abcdef0123456789abcdeX")
        .await
        .assert_not_found();
    app.get("/_analytics/api/stats")
        .header("authorization", format!("Bearer {TOKEN}"))
        .await
        .assert_ok();
}

#[laravel::test(app = in_production_without_a_token)]
async fn in_production_without_a_token_there_is_no_dashboard(app: Application) {
    app.get("/_analytics").await.assert_not_found();
    app.get("/_analytics/api/stats").await.assert_not_found();
    // Counting goes on.
    browse(&app, "/", CHROME).await.assert_ok();
    assert_eq!(today().await.totals.pageviews, 1);
}

#[laravel::test(app = turned_off)]
async fn turned_off_nothing_is_counted_or_served(app: Application) {
    browse(&app, "/", CHROME).await.assert_ok();

    app.get("/_analytics").await.assert_not_found();
    app.get("/_analytics/script.js").await.assert_not_found();
    assert!(analytics::stats("today", Filter::default()).await.is_err());
}

#[laravel::test(app = create)]
async fn the_report_is_printed_and_told_to_agents(app: Application) {
    browse(&app, "/", CHROME).await;
    browse(&app, "/pricing", CHROME).await;

    let shown = app.command("analytics:report today").await;
    shown.assert_successful();
    shown.assert_output_contains("1 visitors");
    shown.assert_output_contains("/pricing");
    app.command("analytics:report someday")
        .await
        .assert_exit_code(2);

    let told =
        mcp::testing::tool("analytics_report", json!({ "period": "today", "limit": 1 })).await;
    let report = &told.assert_ok().structured()["report"];
    assert_eq!(report["totals"]["pageviews"], 2);
    assert_eq!(report["pages"].as_array().unwrap().len(), 1);
    assert!(
        told.structured()["summary"]
            .as_str()
            .unwrap()
            .contains("2 page views")
    );

    let live = mcp::testing::tool("analytics_live", json!({})).await;
    assert_eq!(live.assert_ok().structured()["visitors"], 1);

    let compared = mcp::testing::tool(
        "analytics_compare",
        json!({ "before": "2020-01-01..2020-01-07", "period": "today" }),
    )
    .await;
    assert_eq!(compared.assert_ok().structured()["pages"][0]["change"], 1);
    mcp::testing::tool("analytics_report", json!({ "period": "someday" }))
        .await
        .assert_has_errors();
}

#[laravel::test(app = create)]
async fn old_hits_are_forgotten(app: Application) {
    browse(&app, "/", CHROME).await;
    analytics::flush().await.unwrap();
    let long_ago = 1_000_i64;
    db::query!("UPDATE analytics_hits SET at = {long_ago}")
        .update()
        .await
        .unwrap();
    browse(&app, "/pricing", CHROME).await;

    let pruned = app.command("analytics:prune --days 30").await;
    pruned.assert_successful();
    pruned.assert_error_output_contains("1 hits older than 30 days");
    analytics::flush().await.unwrap();

    let left = db::query!("SELECT COUNT(*) FROM analytics_hits")
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(left, Some(1));
}

fn measuring_few() -> Application {
    configure(vec![
        ("ANALYTICS_SPEED_SAMPLE", "0"),
        ("ANALYTICS_ERRORS", "false"),
        ("ANALYTICS_HONOR_DO_NOT_TRACK", "true"),
    ])
    .create()
}

#[laravel::test(app = create)]
async fn real_users_report_loads_page_changes_and_errors(app: Application) {
    browse(&app, "/pricing", CHROME).await;
    let load = json!({
        "t": "speed", "p": "/pricing", "w": 1366, "lcp": 2100, "inp": 90, "cls": 0.02, "fcp": 1100, "ttfb": 300,
        "dns": 12, "con": 48, "dom": 1500, "load": 2300, "net": "4g"
    });
    send(&app, load, "same-origin").await.assert_no_content();
    send(
        &app,
        json!({ "t": "speed", "p": "/", "lcp": 5200, "net": "carrier-pigeon" }),
        "same-origin",
    )
    .await;
    send(
        &app,
        json!({ "t": "nav", "p": "/cart", "ms": 140.6 }),
        "same-origin",
    )
    .await;
    let error = json!({
        "t": "error", "p": "/cart", "msg": "No account for anna@example.com (order 12345678)",
        "src": "https://shop.test/build/app.js?v=9", "line": 10, "col": 5
    });
    send(&app, error.clone(), "same-origin")
        .await
        .assert_no_content();
    send(&app, error, "same-origin").await;
    send(
        &app,
        json!({ "t": "error", "p": "/", "msg": "   " }),
        "same-origin",
    )
    .await;

    let stats = today().await;
    let speed = stats.speed.expect("speed was measured");
    let lcp = speed
        .vitals
        .iter()
        .find(|vital| vital.name == "LCP")
        .unwrap();
    let loading = speed.loading.expect("the load was broken down");
    let changes = speed.page_changes.expect("a page change was timed");

    assert_eq!(speed.samples, 2);
    assert_eq!((lcp.samples, lcp.p50, lcp.p95), (2, 2100.0, 5200.0));
    assert_eq!((lcp.good, lcp.poor), (50.0, 50.0));
    assert_eq!(
        (loading.dns_ms, loading.connect_ms),
        (Some(12.0), Some(48.0))
    );
    assert_eq!(
        (loading.dom_ms, loading.load_ms),
        (Some(1500.0), Some(2300.0))
    );
    assert_eq!((changes.samples, changes.p75_ms), (1, 141.0));
    assert_eq!(
        speed.connections.len(),
        1,
        "a made-up kind of connection isn't one"
    );
    assert_eq!(speed.connections[0].name, "4g");
    assert_eq!(speed.devices[0].name, "Desktop");
    assert_eq!(
        speed.series.iter().map(|point| point.samples).sum::<u64>(),
        2
    );

    assert_eq!(stats.errors.len(), 1);
    assert_eq!(
        stats.errors[0].message,
        "No account for [email] (order [number])"
    );
    assert_eq!(stats.errors[0].source, "/build/app.js:10:5");
    assert_eq!((stats.errors[0].count, stats.errors[0].visitors), (2, 1));
    assert_eq!(stats.errors[0].pages, ["/cart"]);
    // Errors and measurements are no visits, and no events.
    assert_eq!((stats.totals.visits, stats.totals.events), (1, 0));

    // The exact width of a screen isn't kept, only its size.
    let widths = db::query!("SELECT DISTINCT screen FROM analytics_hits WHERE screen IS NOT NULL")
        .select()
        .await
        .unwrap();
    assert_eq!(widths.len(), 1);
    assert_eq!(widths[0].try_get::<i32>("screen").unwrap(), 1280);
    let stored = format!(
        "{:?}",
        db::query!("SELECT name, meta FROM analytics_hits")
            .select()
            .await
            .unwrap()
    );
    assert!(
        !stored.contains("anna") && !stored.contains("12345678") && !stored.contains("v=9"),
        "{stored}"
    );

    let told = mcp::testing::tool("analytics_real_users", json!({ "period": "today" })).await;
    let report = told.assert_ok().structured();
    assert_eq!(report["speed"]["samples"], 2);
    assert_eq!(report["errors"][0]["count"], 2);
}

#[laravel::test(app = measuring_few)]
async fn speed_is_sampled_errors_are_optional_and_do_not_track_is_honored(app: Application) {
    browse(&app, "/", CHROME).await;
    send(
        &app,
        json!({ "t": "speed", "p": "/", "lcp": 1000 }),
        "same-origin",
    )
    .await;
    send(
        &app,
        json!({ "t": "nav", "p": "/", "ms": 100 }),
        "same-origin",
    )
    .await;
    send(
        &app,
        json!({ "t": "error", "p": "/", "msg": "x is not a function" }),
        "same-origin",
    )
    .await;
    send(
        &app,
        json!({ "t": "event", "p": "/", "n": "Clicked" }),
        "same-origin",
    )
    .await;
    app.get("/pricing")
        .header("user-agent", SAFARI)
        .header("accept", "text/html")
        .header("sec-gpc", "1")
        .await
        .assert_ok();
    app.get("/pricing")
        .header("user-agent", SAFARI)
        .header("accept", "text/html")
        .header("dnt", "1")
        .await
        .assert_ok();

    let stats = today().await;

    assert!(stats.speed.is_none());
    assert!(stats.errors.is_empty());
    assert_eq!(stats.totals.events, 1);
    assert_eq!((stats.totals.visitors, stats.totals.pageviews), (1, 1));
}
