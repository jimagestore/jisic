-- Each app has one config. Saving replaces it, older versions are not kept.
CREATE TABLE app_config (
    app_id      INTEGER PRIMARY KEY REFERENCES apps (id) ON DELETE CASCADE,
    config_json TEXT NOT NULL,
    saved_at    TEXT NOT NULL,
    saved_by    TEXT NOT NULL
);
INSERT INTO app_config (app_id, config_json, saved_at, saved_by)
    SELECT app_id, config_json, created_at, created_by FROM app_configs WHERE active = 1;
DROP TABLE app_configs;
ALTER TABLE app_config RENAME TO app_configs;
