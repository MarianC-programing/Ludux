CREATE TABLE IF NOT EXISTS lists (
    id INTEGER PRIMARY KEY, remote_id TEXT UNIQUE, name TEXT NOT NULL,
    view TEXT NOT NULL DEFAULT 'list' CHECK (view IN ('list','board')));
CREATE TABLE IF NOT EXISTS sections (
    id INTEGER PRIMARY KEY, remote_id TEXT UNIQUE, name TEXT NOT NULL,
    list_id INTEGER NOT NULL REFERENCES lists(id) ON DELETE CASCADE,
    position INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS reminders (
    id INTEGER PRIMARY KEY, remote_id TEXT UNIQUE,
    list_id INTEGER NOT NULL REFERENCES lists(id) ON DELETE CASCADE,
    section_id INTEGER REFERENCES sections(id) ON DELETE SET NULL,
    parent_id INTEGER REFERENCES reminders(id) ON DELETE CASCADE,
    title TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '',
    due_date TEXT,      -- todo el dia: 'AAAA-MM-DD'
    due_utc INTEGER,    -- con hora: segundos UTC
    due_zone TEXT,      -- zona IANA elegida
    repeat_unit TEXT CHECK (repeat_unit IN ('day','week','month','year')),
    repeat_every INTEGER,
    priority INTEGER NOT NULL DEFAULT 0, flagged INTEGER NOT NULL DEFAULT 0,
    completed INTEGER NOT NULL DEFAULT 0,
    CHECK (due_date IS NULL OR due_utc IS NULL));
CREATE TABLE IF NOT EXISTS tags (
    reminder_id INTEGER NOT NULL REFERENCES reminders(id) ON DELETE CASCADE,
    name TEXT NOT NULL, PRIMARY KEY (reminder_id, name));
-- cambios pendientes de enviar
CREATE TABLE IF NOT EXISTS queue (
    id INTEGER PRIMARY KEY, entity TEXT NOT NULL, entity_id INTEGER NOT NULL,
    remote_id TEXT, op TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending'
        CHECK (state IN ('pending','sending','uncertain','done')));
CREATE TABLE IF NOT EXISTS conflicts (
    id INTEGER PRIMARY KEY,
    reminder_id INTEGER NOT NULL REFERENCES reminders(id) ON DELETE CASCADE,
    field TEXT NOT NULL, base TEXT, remote TEXT, local TEXT, at INTEGER NOT NULL);

-- color y emblema de cada lista segun iCloud
CREATE TABLE IF NOT EXISTS list_styles (
    remote_id TEXT PRIMARY KEY,
    color TEXT,
    emblem TEXT
);
