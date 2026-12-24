-- Reviews of the Shopify App Store. Unlike events, the list of reviews is updated
-- in place, because every change depends on the crawl just before.

-- Numbers at the top of the review page of one handle, at one time.
CREATE TABLE store_crawls (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id      INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    handle      TEXT NOT NULL,
    at          TEXT NOT NULL,
    app_name    TEXT NOT NULL,
    -- As shown on the page. Empty when the app has no rating yet.
    rating_text TEXT NOT NULL,
    total       INTEGER NOT NULL,
    stars_1     INTEGER NOT NULL,
    stars_2     INTEGER NOT NULL,
    stars_3     INTEGER NOT NULL,
    stars_4     INTEGER NOT NULL,
    stars_5     INTEGER NOT NULL,
    -- 1: the list of reviews is complete. 0: `list_note` says why it is not.
    list_ok     INTEGER NOT NULL,
    list_note   TEXT,
    -- 1: every page was read. 0: a quick read, which stops at known reviews.
    full_read   INTEGER NOT NULL
);
CREATE INDEX store_crawls_handle ON store_crawls (app_id, handle, at);

-- Every review ever seen, own app and competitors. Rows are never deleted.
CREATE TABLE reviews (
    app_id                INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    handle                TEXT NOT NULL,
    review_id             INTEGER NOT NULL,
    stars                 INTEGER NOT NULL,
    -- `first_*` columns are written once.
    first_date_text       TEXT NOT NULL,
    date_text             TEXT NOT NULL,
    shop_name             TEXT NOT NULL,
    country               TEXT NOT NULL,
    usage_text            TEXT NOT NULL,
    body                  TEXT NOT NULL,
    reply_id              INTEGER,
    first_reply_date_text TEXT,
    reply_date_text       TEXT,
    reply_body            TEXT,
    first_crawl_id        INTEGER NOT NULL REFERENCES store_crawls (id) ON DELETE CASCADE,
    -- The crawl that found the review gone. Null while it is on the App Store.
    archived_crawl_id     INTEGER REFERENCES store_crawls (id) ON DELETE CASCADE,
    -- Codes of the reasons picked by hand. Null: guess them. Crawls never touch it.
    reasons_json          TEXT,
    PRIMARY KEY (app_id, handle, review_id)
);

CREATE TABLE review_changes (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id    INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    handle    TEXT NOT NULL,
    crawl_id  INTEGER NOT NULL REFERENCES store_crawls (id) ON DELETE CASCADE,
    review_id INTEGER NOT NULL,
    kind      TEXT NOT NULL CHECK (kind IN ('edited', 'archived', 'back')),
    -- Old values of the fields that changed.
    old_json  TEXT
);
CREATE INDEX review_changes_crawl ON review_changes (app_id, crawl_id);

-- Will be used to match reviews with merchants. Null for events pulled before
-- this column existed.
ALTER TABLE events ADD COLUMN shop_name TEXT;
