CREATE TABLE IF NOT EXISTS library(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 thread_id INTEGER REFERENCES threads(id) ON DELETE CASCADE,
 automation_id INTEGER REFERENCES automation_runs(id) ON DELETE CASCADE,
 call_id INTEGER REFERENCES tool_calls(id) ON DELETE SET NULL,
 kind TEXT NOT NULL CHECK(kind IN ('image','document','report')),
 title TEXT NOT NULL, prompt TEXT NOT NULL DEFAULT '', source TEXT NOT NULL DEFAULT '',
 body BLOB NOT NULL, private INTEGER NOT NULL, created INTEGER NOT NULL,
 UNIQUE(automation_id)
);
CREATE INDEX IF NOT EXISTS library_thread ON library(thread_id,created DESC);
CREATE TABLE IF NOT EXISTS app_settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);
INSERT OR IGNORE INTO library(automation_id,kind,title,source,body,private,created)
 SELECT id,'report',name,'Ollama',CAST(output AS BLOB),1,coalesce(ended,created) FROM automation_runs
 WHERE output IS NOT NULL AND status='done' AND NOT EXISTS(SELECT 1 FROM app_settings WHERE key='library_backfill');
INSERT INTO library(thread_id,call_id,kind,title,source,body,private,created)
 SELECT r.thread_id,t.id,'document',t.target,'Project file',CAST(json_extract(m.content_json,'$.text') AS BLOB),m.private,m.at
 FROM tool_calls t JOIN runs r ON t.run=r.id JOIN messages m ON m.id=(
   SELECT last.id FROM messages last WHERE last.thread_id=r.thread_id AND last.at=r.ended_at AND last.role='model' ORDER BY last.seq DESC LIMIT 1
 )
 WHERE t.status='done' AND t.digest IS NOT NULL AND r.status='done' AND json_type(m.content_json,'$.text')='text'
 AND NOT EXISTS(SELECT 1 FROM app_settings WHERE key='library_backfill')
 AND NOT EXISTS(SELECT 1 FROM library l WHERE l.call_id=t.id);
INSERT OR IGNORE INTO app_settings VALUES('library_backfill','done');
CREATE TABLE IF NOT EXISTS prompt_notes(id INTEGER PRIMARY KEY AUTOINCREMENT,agent INTEGER NOT NULL REFERENCES agents(id),
 kind TEXT NOT NULL CHECK(kind IN ('skill','memory')),name TEXT NOT NULL,text TEXT NOT NULL,private INTEGER NOT NULL,enabled INTEGER NOT NULL);
PRAGMA user_version=6;
