CREATE TABLE IF NOT EXISTS input_plugins (
  id TEXT PRIMARY KEY,
  manifest_json TEXT NOT NULL,
  module_blob BLOB,
  module_sha256 TEXT,
  settings_json TEXT NOT NULL DEFAULT '{}',
  enabled INTEGER NOT NULL DEFAULT 0,
  revision INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS input_plugin_receipts (
  plugin_id TEXT NOT NULL,
  external_id TEXT NOT NULL,
  payload_hash TEXT NOT NULL,
  label TEXT NOT NULL,
  status TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT '',
  capture_id TEXT,
  updated_at TEXT NOT NULL,
  receipt_json TEXT,
  config_revision INTEGER NOT NULL DEFAULT 0,
  config_hash TEXT NOT NULL DEFAULT '',
  screening_decision TEXT,
  screening_reason TEXT,
  capture_locale TEXT NOT NULL DEFAULT 'en',
  PRIMARY KEY(plugin_id, external_id)
);
CREATE INDEX IF NOT EXISTS input_plugin_receipts_recent
ON input_plugin_receipts(updated_at DESC);
