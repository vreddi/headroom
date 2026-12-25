CREATE TABLE series (
    id        INTEGER PRIMARY KEY,
    component TEXT NOT NULL,
    metric    TEXT NOT NULL,
    UNIQUE (component, metric)
) STRICT;

CREATE TABLE rollup_minute (
    series_id INTEGER NOT NULL REFERENCES series (id),
    start_ms  INTEGER NOT NULL,
    min       REAL NOT NULL,
    mean      REAL NOT NULL,
    max       REAL NOT NULL,
    samples   INTEGER NOT NULL,
    PRIMARY KEY (series_id, start_ms)
) STRICT, WITHOUT ROWID;
CREATE INDEX rollup_minute_start ON rollup_minute (start_ms);

CREATE TABLE rollup_hour (
    series_id INTEGER NOT NULL REFERENCES series (id),
    start_ms  INTEGER NOT NULL,
    min       REAL NOT NULL,
    mean      REAL NOT NULL,
    max       REAL NOT NULL,
    samples   INTEGER NOT NULL,
    PRIMARY KEY (series_id, start_ms)
) STRICT, WITHOUT ROWID;
CREATE INDEX rollup_hour_start ON rollup_hour (start_ms);

CREATE TABLE setting (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
