CREATE TABLE desktop_report_cleanup_previews (
  preview_id TEXT PRIMARY KEY,
  report_id TEXT NOT NULL REFERENCES desktop_reports(id) ON DELETE CASCADE,
  base_hash TEXT NOT NULL,
  candidate_hash TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX desktop_report_cleanup_previews_report ON desktop_report_cleanup_previews(report_id, created_at);
