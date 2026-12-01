CREATE TABLE desktop_reports (
  id TEXT PRIMARY KEY,
  vault_key TEXT NOT NULL,
  request_json TEXT NOT NULL,
  sources_json TEXT NOT NULL,
  audience TEXT NOT NULL,
  title TEXT NOT NULL DEFAULT '',
  stage TEXT NOT NULL DEFAULT 'queued' CHECK(stage IN ('queued','save_pending','saved','save_failed','external_conflict','no_reportable_content')),
  candidate_json TEXT,
  markdown TEXT,
  file_hash TEXT,
  edit_signature TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX desktop_reports_vault_activity ON desktop_reports(vault_key,created_at DESC);
