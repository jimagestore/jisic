-- The DB stores raw data only. Everything derived is computed when loading into RAM.

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE apps (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    code       TEXT NOT NULL UNIQUE,
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    created_at TEXT NOT NULL,
    created_by TEXT NOT NULL
);

CREATE TABLE app_configs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id      INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    version     INTEGER NOT NULL,
    config_json TEXT NOT NULL,
    active      INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL,
    created_by  TEXT NOT NULL,
    UNIQUE (app_id, version)
);
CREATE UNIQUE INDEX app_configs_one_active ON app_configs (app_id) WHERE active = 1;

CREATE TABLE secrets (
    app_id     INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL CHECK (kind IN ('partner_token', 'store_info_secret')),
    value      TEXT NOT NULL,
    last4      TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (app_id, kind)
);

-- Raw rows of `app.events`. Column names follow the API field paths. Insert only.
-- `charge_id` is an empty string when there is no charge: SQLite treats NULLs as
-- distinct, so a NULL would defeat the unique key.
CREATE TABLE events (
    id                         INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id                     INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    type                       TEXT NOT NULL,
    occurredAt                 TEXT NOT NULL,
    shop_id                    TEXT NOT NULL,
    shop_myshopifyDomain       TEXT NOT NULL,
    charge_id                  TEXT NOT NULL DEFAULT '',
    charge_name                TEXT,
    charge_amount_amount       TEXT,
    charge_amount_currencyCode TEXT,
    charge_test                INTEGER,
    raw_json                   TEXT NOT NULL,
    UNIQUE (app_id, shop_id, type, occurredAt, charge_id)
);
CREATE INDEX events_app_id ON events (app_id, id);

-- Raw items of the store-info bulk API, one row per shop.
CREATE TABLE shops (
    app_id      INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    shop_id     TEXT NOT NULL,
    shop_domain TEXT,
    email       TEXT,
    error       TEXT,
    raw_json    TEXT NOT NULL,
    fetched_at  TEXT NOT NULL,
    PRIMARY KEY (app_id, shop_id)
);

CREATE TABLE sync_state (
    app_id        INTEGER PRIMARY KEY REFERENCES apps (id) ON DELETE CASCADE,
    head_at       TEXT,
    tail_at       TEXT,
    backfill_done INTEGER NOT NULL DEFAULT 0,
    updated_at    TEXT NOT NULL
);

-- Kept after an app is deleted, so `app_id` has no foreign key.
CREATE TABLE audit_log (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    at     TEXT NOT NULL,
    actor  TEXT NOT NULL,
    action TEXT NOT NULL,
    app_id INTEGER,
    detail TEXT NOT NULL DEFAULT ''
);
