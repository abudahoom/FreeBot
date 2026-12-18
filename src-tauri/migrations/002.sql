CREATE TABLE IF NOT EXISTS routes(
 provider TEXT PRIMARY KEY REFERENCES providers(id), enabled INTEGER, model TEXT, position INTEGER, checked INTEGER, used REAL, resets INTEGER, secondary REAL, secondary_reset INTEGER);
INSERT OR IGNORE INTO providers(id,kind,config_json,priority,paid,trains) VALUES
 ('codex','Codex','{}',1,0,'unknown'),('opencode','OpenCode','{}',2,0,'unknown'),('claude','Anthropic','{}',4,1,'unknown');
INSERT OR IGNORE INTO routes(provider,enabled,model,position) VALUES
 ('codex',0,'codex-default',1),
 ('opencode',NOT EXISTS(SELECT 1 FROM messages),'deepseek-v4.1-flash-free',2),
 ('gemini',1,'gemini-3.5-flash-lite',3),
 ('claude',0,'claude-sonnet-5-5',4);
CREATE TABLE IF NOT EXISTS preferences(thread_id INTEGER PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE, model TEXT);
CREATE TABLE IF NOT EXISTS switches(message_id INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE, notice TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS usage_samples(id INTEGER PRIMARY KEY,provider_id TEXT REFERENCES providers(id),agent_id INTEGER DEFAULT 1,run_id INTEGER REFERENCES runs(id) ON DELETE SET NULL,model TEXT, tokens_in INTEGER,tokens_out INTEGER,status TEXT,at INTEGER);
CREATE INDEX IF NOT EXISTS sample_by_time ON usage_samples(at);
PRAGMA user_version=2;
