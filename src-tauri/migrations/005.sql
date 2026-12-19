CREATE TABLE IF NOT EXISTS workflows(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, graph TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS schedules(id INTEGER PRIMARY KEY AUTOINCREMENT, config TEXT NOT NULL, next_at INTEGER);
CREATE TABLE IF NOT EXISTS automation_runs(
 id INTEGER PRIMARY KEY AUTOINCREMENT, schedule_id INTEGER REFERENCES schedules(id) ON DELETE SET NULL,
 workflow_id INTEGER REFERENCES workflows(id) ON DELETE SET NULL, name TEXT NOT NULL, job TEXT NOT NULL,
 scheduled INTEGER NOT NULL, status TEXT NOT NULL, created INTEGER NOT NULL, started INTEGER, ended INTEGER,
 node INTEGER, error TEXT, output TEXT, tokens INTEGER NOT NULL DEFAULT 0, decision INTEGER
);
CREATE INDEX IF NOT EXISTS automation_due ON schedules(next_at) WHERE next_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS automation_queue ON automation_runs(status,id);
UPDATE automation_runs SET status='interrupted', error='FreeBot closed during this run.', ended=CAST(unixepoch('subsec')*1000 AS INTEGER)
 WHERE status IN ('running','approval');
PRAGMA user_version=5;
