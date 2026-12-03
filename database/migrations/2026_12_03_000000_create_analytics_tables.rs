use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("analytics_hits", |table| {
            table.id();
            // Milliseconds since 1970, in UTC.
            table.big_integer("at");
            // A number that stands for one visitor for one day. It can't be turned back into
            // an address, and tomorrow the same visitor gets another.
            table.big_integer("visitor");
            // 0: a page view, 1: an event, 2: how fast a page was for its visitor.
            table.small_integer("kind");
            table.string("path");
            table.string("name").nullable();
            table.text("meta").nullable();
            table.boolean("interactive");
            table.small_integer("status");
            table.string("referrer").nullable();
            table.string("source").nullable();
            table.string("medium").nullable();
            table.string("campaign").nullable();
            table.string("country").nullable();
            table.string("language").nullable();
            table.string("browser").nullable();
            table.string("os").nullable();
            table.string("device").nullable();
            table.integer("screen").nullable();
            table.integer("duration").nullable();
            table.integer("lcp").nullable();
            table.integer("inp").nullable();
            table.integer("cls").nullable();
            table.integer("fcp").nullable();
            table.integer("ttfb").nullable();

            table.index(["at"]);
        })
        .await?;

    tx.schema()
        .create("analytics_salts", |table| {
            // Days since 1970, in UTC.
            table.integer("day");
            table.string("salt");

            table.unique(["day"]);
        })
        .await
}
