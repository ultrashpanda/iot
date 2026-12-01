CREATE TABLE devices (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ttn_id      TEXT    NOT NULL UNIQUE,
    name        TEXT,
    source      TEXT    NOT NULL CHECK (source IN ('physical', 'simulated')),
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE device_boots (
    id           INTEGER     PRIMARY KEY AUTOINCREMENT,
    device_id    INTEGER     NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    recorded_at  TEXT        NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    firmware_version_major   INTEGER NOT NULL,
    firmware_version_minor   INTEGER NOT NULL,
    reset_cause  INTEGER     NOT NULL,
    boot_count   INTEGER     NOT NULL DEFAULT 0
);

CREATE TABLE device_states (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id    INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    recorded_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    status       TEXT    NOT NULL CHECK (status IN ('online', 'offline', 'sleeping')),
    latitude     TEXT,
    longitude    TEXT,
    battery      REAL             CHECK (battery BETWEEN 0.0 AND 1.0),
    wakeup_in_nanos INTEGER
);

CREATE TABLE device_samples (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id               INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    recorded_at             TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    vol_avg                 REAL,
    vol_peak                REAL,
    temperature             REAL,
    rel_humidity            REAL    CHECK (rel_humidity BETWEEN 0.0 AND 1.0),
    battery_voltage_nowifi  REAL    NOT NULL,
    battery_voltage_wifi    REAL    NOT NULL
);

-- Fast "history for device X" and "latest value for device X" lookups
CREATE INDEX idx_device_boots_device_time   ON device_boots(device_id, recorded_at);
CREATE INDEX idx_device_states_device_time  ON device_states(device_id, recorded_at);
CREATE INDEX idx_device_samples             ON device_samples(device_id, recorded_at);
