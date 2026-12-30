CREATE TABLE IF NOT EXISTS wiki_chat_turns (
    vault_key TEXT NOT NULL,
    session_id TEXT NOT NULL,
    turn_id TEXT NOT NULL,
    user_message TEXT NOT NULL,
    mode TEXT NOT NULL,
    created_at TEXT NOT NULL,
    result_json TEXT NOT NULL,
    saved_path TEXT,
    PRIMARY KEY(vault_key, turn_id)
);
CREATE INDEX IF NOT EXISTS wiki_chat_session_turns
ON wiki_chat_turns(vault_key, session_id, created_at);
