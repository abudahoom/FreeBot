INSERT OR IGNORE INTO providers(id,kind,config_json,priority,paid,trains)
VALUES ('ollama','Ollama','{}',5,0,'no');
INSERT OR IGNORE INTO routes(provider,enabled,model,position)
VALUES ('ollama',0,'ollama/gemma3:latest',5);
PRAGMA user_version=3;
