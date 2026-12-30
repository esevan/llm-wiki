CREATE TABLE IF NOT EXISTS wiki_chat_task_selections (
    vault_key TEXT NOT NULL,
    session_id TEXT NOT NULL,
    task_ids_json TEXT NOT NULL,
    PRIMARY KEY(vault_key, session_id)
);
