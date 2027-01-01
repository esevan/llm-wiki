use rusqlite::{
    params, types::ValueRef, Connection, OptionalExtension, Transaction, TransactionBehavior,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const CURRENT_SCHEMA_VERSION: i64 = 37;

type MigrationFunction = for<'connection> fn(&Transaction<'connection>) -> Result<(), String>;
type LegacyLocalizationRow = (String, String, String, String, String, String, String);

struct Migration {
    version: i64,
    name: &'static str,
    run: MigrationFunction,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "create native schema",
        run: create_native_schema,
    },
    Migration {
        version: 2,
        name: "normalize legacy Python schema",
        run: normalize_legacy_schema,
    },
    Migration {
        version: 3,
        name: "normalize AI job defaults",
        run: normalize_ai_jobs,
    },
    Migration {
        version: 4,
        name: "add dual-chat work tracking",
        run: add_work_tracking,
    },
    Migration {
        version: 5,
        name: "add bound work reviews",
        run: add_bound_reviews,
    },
    Migration {
        version: 6,
        name: "track workbench entity update timestamps",
        run: add_workbench_entity_update_timestamps,
    },
    Migration {
        version: 7,
        name: "propagate solution child updates to overview timestamps",
        run: propagate_solution_child_update_timestamps,
    },
    Migration {
        version: 8,
        name: "migrate legacy work into task aggregates",
        run: migrate_task_centered_workbench,
    },
    Migration {
        version: 9,
        name: "allow captureless task work sessions",
        run: allow_captureless_task_sessions,
    },
    Migration {
        version: 10,
        name: "add Task refinement and subtask lifecycle",
        run: add_task_hierarchy,
    },
    Migration {
        version: 11,
        name: "add Capture and refinement images",
        run: add_input_images,
    },
    Migration {
        version: 12,
        name: "allow multiple input images",
        run: allow_multiple_input_images,
    },
    Migration {
        version: 13,
        name: "cache Task journey graphs",
        run: add_task_journey_graphs,
    },
    Migration {
        version: 14,
        name: "add Task work sessions",
        run: add_task_work_sessions,
    },
    Migration {
        version: 15,
        name: "add Task Codex execution",
        run: add_task_codex_execution,
    },
    Migration {
        version: 16,
        name: "add workflow foundation contracts",
        run: add_workflow_foundation,
    },
    Migration {
        version: 17,
        name: "add Capture distillation provenance",
        run: add_capture_distillation,
    },
    Migration {
        version: 18,
        name: "add Task work Distillation projections",
        run: add_task_distillation,
    },
    Migration {
        version: 19,
        name: "add persistent multi-aspect retrieval units",
        run: add_multiaspect_retrieval,
    },
    Migration {
        version: 20,
        name: "add reference-aware work previews",
        run: add_reference_aware_workbench,
    },
    Migration {
        version: 21,
        name: "add immutable Knowledge generation",
        run: add_knowledge_distillation,
    },
    Migration {
        version: 22,
        name: "add Knowledge archive proposals and journal",
        run: add_knowledge_archive,
    },
    Migration {
        version: 23,
        name: "add version-bound Knowledge review notes",
        run: add_knowledge_review_notes,
    },
    Migration {
        version: 24,
        name: "add Task hold and execution backlog",
        run: add_task_hold,
    },
    Migration {
        version: 25,
        name: "add evidence-bound Knowledge revision chat",
        run: add_knowledge_revision_chat,
    },
    Migration {
        version: 26,
        name: "add session reasoning and follow-up queues",
        run: add_session_queue,
    },
    Migration {
        version: 27,
        name: "record first actual Run Task context",
        run: add_session_initial_context,
    },
    Migration {
        version: 28,
        name: "add explicit Knowledge publication choices",
        run: add_knowledge_publication_choices,
    },
    Migration {
        version: 29,
        name: "add reviewed Task completion stops",
        run: add_task_completion_stops,
    },
    Migration {
        version: 30,
        name: "add independent desktop reports",
        run: add_desktop_reports,
    },
    Migration {
        version: 31,
        name: "bind desktop report cleanup previews",
        run: add_desktop_report_cleanup,
    },
    Migration {
        version: 32,
        name: "index latest Capture distillation jobs",
        run: index_capture_distillation_jobs,
    },
    Migration {
        version: 33,
        name: "index active Knowledge generation by Task",
        run: index_active_knowledge_generation,
    },
    Migration {
        version: 34,
        name: "track title-based report filenames",
        run: add_report_relative_path,
    },
    Migration {
        version: 35,
        name: "persist Vault-scoped Wiki chat turns",
        run: add_wiki_chat,
    },
    Migration {
        version: 36,
        name: "persist Wiki conversation Task selections",
        run: add_wiki_task_selections,
    },
    Migration {
        version: 37,
        name: "add input plugin configuration and ingestion receipts",
        run: add_input_plugins,
    },
];

fn add_input_plugins(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("input_plugins_schema.sql")).map_err(|e| e.to_string())
}

fn add_wiki_task_selections(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("wiki_task_selection_schema.sql")).map_err(|e| e.to_string())
}

fn add_wiki_chat(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("wiki_chat_schema.sql")).map_err(|e| e.to_string())
}

fn add_report_relative_path(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("ALTER TABLE desktop_reports ADD COLUMN relative_path TEXT;")
        .map_err(|error| error.to_string())
}

fn index_active_knowledge_generation(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS active_knowledge_generation_task
           ON ai_jobs_v2(entity_id)
           WHERE entity_type='tasks' AND task_kind='knowledge_draft'
             AND status IN ('queued','running','retryable')
             AND execution_outcome='pending' AND application_disposition='pending';",
    )
    .map_err(|error| error.to_string())
}

fn index_capture_distillation_jobs(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS capture_distillation_job_owner
           ON ai_jobs_v2(entity_id, created_at)
           WHERE task_kind='capture_distillation';",
    )
    .map_err(|error| error.to_string())
}

fn add_desktop_report_cleanup(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("report_edit_schema.sql"))
        .map_err(|e| e.to_string())
}

fn add_desktop_reports(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("report_schema.sql"))
        .map_err(|e| e.to_string())
}

fn add_knowledge_publication_choices(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("CREATE TABLE task_publication_choices (
      task_id TEXT PRIMARY KEY REFERENCES tasks(id), wont_publish INTEGER NOT NULL DEFAULT 0 CHECK(wont_publish IN (0,1)),
      choice_revision INTEGER NOT NULL DEFAULT 0, reviewed_revision INTEGER, reviewed_content_hash TEXT,
      updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    );").map_err(|e|e.to_string())
}

fn add_session_initial_context(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("ALTER TABLE task_work_session_runs ADD COLUMN initial_context_json TEXT;")
        .map_err(|e| e.to_string())
}

fn add_task_completion_stops(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("CREATE TABLE task_completion_stops(operation_id TEXT PRIMARY KEY,task_id TEXT NOT NULL REFERENCES tasks(id),state TEXT NOT NULL CHECK(state IN ('stopping','cancelled','completed')),request_json TEXT NOT NULL,review_json TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP); CREATE UNIQUE INDEX task_completion_one_active ON task_completion_stops(task_id) WHERE state='stopping';").map_err(|e|e.to_string())
}

fn add_session_queue(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("task_session_queue_schema.sql"))
        .map_err(|e| e.to_string())
}

fn add_knowledge_revision_chat(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("CREATE TABLE knowledge_revision_turns (
      id TEXT PRIMARY KEY,task_id TEXT NOT NULL,base_revision INTEGER NOT NULL,
      base_content_hash TEXT NOT NULL,expected_private_revision INTEGER,request_hash TEXT NOT NULL,
      user_message TEXT NOT NULL,reply_json TEXT,prepared_json TEXT,
      source_snapshot_json TEXT NOT NULL DEFAULT '{}',prompt_version INTEGER NOT NULL DEFAULT 1,
      state TEXT NOT NULL CHECK(state IN ('running','proposed','needs_evidence','failed','cancelled','applied')),
      error TEXT NOT NULL DEFAULT '',applied_revision INTEGER,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
      FOREIGN KEY(task_id,base_revision) REFERENCES knowledge_draft_versions(task_id,revision)
    ); CREATE INDEX knowledge_revision_turns_base ON knowledge_revision_turns(task_id,base_revision);")
    .map_err(|e|e.to_string())
}

fn add_task_hold(tx: &Transaction<'_>) -> Result<(), String> {
    // Generalized ALTER: copy before dropping, never rename the referenced parent.
    tx.execute_batch("CREATE TABLE tasks_hold_upgrade (
      id TEXT PRIMARY KEY, origin_capture_id TEXT REFERENCES captures(id), current_revision INTEGER NOT NULL DEFAULT 1,
      state TEXT NOT NULL DEFAULT 'task' CHECK(state IN ('task','in_progress','on_hold','completed')),
      archived_at TEXT, category TEXT NOT NULL DEFAULT 'General', created_at TEXT NOT NULL,
      last_user_activity_at TEXT NOT NULL, started_at TEXT, completed_at TEXT, reopened_at TEXT,
      execution_backlog INTEGER NOT NULL DEFAULT 0 CHECK(execution_backlog IN (0,1))
    );
    INSERT INTO tasks_hold_upgrade SELECT *,0 FROM tasks;
    DROP TABLE tasks;
    ALTER TABLE tasks_hold_upgrade RENAME TO tasks;
    CREATE INDEX task_activity_index ON tasks(state,last_user_activity_at DESC);
    CREATE TABLE task_state_transitions (
      id TEXT PRIMARY KEY, task_id TEXT NOT NULL REFERENCES tasks(id),
      from_state TEXT NOT NULL, to_state TEXT NOT NULL, action TEXT NOT NULL,
      reason TEXT NOT NULL DEFAULT '', operation_id TEXT NOT NULL UNIQUE,
      created_at TEXT NOT NULL
    );
    CREATE INDEX task_state_transitions_task ON task_state_transitions(task_id,created_at);
    CREATE INDEX task_runs_task_status ON task_work_session_runs(task_id,status,dispatch_state);")
        .map_err(|e| e.to_string())?;
    let invalid: i64 = tx
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .map_err(|e| e.to_string())?;
    if invalid != 0 {
        return Err("Task hold migration broke foreign keys".into());
    }
    Ok(())
}

fn add_knowledge_review_notes(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("CREATE TABLE knowledge_review_notes (
        id TEXT PRIMARY KEY, task_id TEXT NOT NULL, knowledge_revision INTEGER NOT NULL,
        content_hash TEXT NOT NULL, body TEXT NOT NULL CHECK(length(trim(body))>0),
        request_hash TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        FOREIGN KEY(task_id,knowledge_revision) REFERENCES knowledge_draft_versions(task_id,revision)
    ); CREATE INDEX knowledge_review_notes_version ON knowledge_review_notes(task_id,knowledge_revision);")
        .map_err(|e|e.to_string())
}

fn add_knowledge_archive(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("knowledge_archive_schema.sql"))
        .map_err(|error| error.to_string())
}

fn add_knowledge_distillation(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("knowledge_distillation_schema.sql"))
        .map_err(|error| error.to_string())
}

fn add_reference_aware_workbench(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("reference_aware_workbench_schema.sql"))
        .map_err(|error| error.to_string())
}

fn add_multiaspect_retrieval(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS vault_search_units (
           unit_id TEXT PRIMARY KEY, document_id TEXT NOT NULL,
           path TEXT NOT NULL REFERENCES vault_documents(path) ON DELETE CASCADE, title TEXT NOT NULL,
           source_revision TEXT NOT NULL, declared_revision TEXT, section TEXT NOT NULL,
           chunk_index INTEGER NOT NULL CHECK(chunk_index >= 0),
           chunk_count INTEGER NOT NULL CHECK(chunk_count > 0),
           aspect TEXT NOT NULL CHECK(aspect IN ('applicability','decision','content','exploration')),
           information_type TEXT NOT NULL CHECK(information_type IN ('knowledge','idea')),
           status TEXT CHECK(status IS NULL OR status IN ('current','historical','unverified','deferred','rejected')),
           input_hash TEXT NOT NULL, text TEXT NOT NULL, unit_json TEXT NOT NULL,
           indexed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE INDEX IF NOT EXISTS vault_search_units_document ON vault_search_units(document_id,source_revision);
         CREATE INDEX IF NOT EXISTS vault_search_units_path ON vault_search_units(path,source_revision);
         CREATE INDEX IF NOT EXISTS vault_search_units_aspect ON vault_search_units(aspect,information_type,status);
         CREATE VIRTUAL TABLE IF NOT EXISTS vault_search_units_fts USING fts5(
           unit_id UNINDEXED,document_id UNINDEXED,path,title,section,text,
           content='vault_search_units',content_rowid='rowid'
         );
         CREATE TRIGGER IF NOT EXISTS vault_search_units_ai AFTER INSERT ON vault_search_units BEGIN
           INSERT INTO vault_search_units_fts(rowid,unit_id,document_id,path,title,section,text)
           VALUES(new.rowid,new.unit_id,new.document_id,new.path,new.title,new.section,new.text);
         END;
         CREATE TRIGGER IF NOT EXISTS vault_search_units_ad AFTER DELETE ON vault_search_units BEGIN
           INSERT INTO vault_search_units_fts(vault_search_units_fts,rowid,unit_id,document_id,path,title,section,text)
           VALUES('delete',old.rowid,old.unit_id,old.document_id,old.path,old.title,old.section,old.text);
         END;
         CREATE TRIGGER IF NOT EXISTS vault_search_units_au AFTER UPDATE ON vault_search_units BEGIN
           INSERT INTO vault_search_units_fts(vault_search_units_fts,rowid,unit_id,document_id,path,title,section,text)
           VALUES('delete',old.rowid,old.unit_id,old.document_id,old.path,old.title,old.section,old.text);
           INSERT INTO vault_search_units_fts(rowid,unit_id,document_id,path,title,section,text)
           VALUES(new.rowid,new.unit_id,new.document_id,new.path,new.title,new.section,new.text);
         END;
         CREATE TABLE IF NOT EXISTS vault_search_unit_embeddings (
           unit_id TEXT NOT NULL REFERENCES vault_search_units(unit_id) ON DELETE CASCADE,
           source_revision TEXT NOT NULL,input_hash TEXT NOT NULL,model_id TEXT NOT NULL,
           model_version TEXT NOT NULL,dimensions INTEGER NOT NULL CHECK(dimensions > 0),
           vector BLOB NOT NULL,indexed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           PRIMARY KEY(unit_id,model_id,model_version)
         );
         CREATE INDEX IF NOT EXISTS vault_search_unit_embedding_identity ON vault_search_unit_embeddings(
           model_id,model_version,dimensions,source_revision,input_hash
         );",
    ).map_err(|error| error.to_string())?;
    let unit_columns = columns(tx, "vault_search_units")?;
    for required in [
        "unit_id",
        "document_id",
        "path",
        "title",
        "source_revision",
        "input_hash",
        "unit_json",
    ] {
        if !unit_columns.iter().any(|column| column == required) {
            return Err(format!(
                "vault_search_units is missing required column {required}"
            ));
        }
    }
    let embedding_columns = columns(tx, "vault_search_unit_embeddings")?;
    for required in [
        "unit_id",
        "source_revision",
        "input_hash",
        "model_id",
        "model_version",
        "dimensions",
        "vector",
    ] {
        if !embedding_columns.iter().any(|column| column == required) {
            return Err(format!(
                "vault_search_unit_embeddings is missing required column {required}"
            ));
        }
    }
    Ok(())
}

fn add_task_distillation(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("task_distillation_schema.sql"))
        .map_err(|error| error.to_string())
}

fn add_capture_distillation(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "CREATE TABLE capture_source_heads (
           capture_id TEXT PRIMARY KEY REFERENCES captures(id) ON DELETE CASCADE,
           source_revision INTEGER NOT NULL DEFAULT 1 CHECK(source_revision > 0),
           current_revision INTEGER NOT NULL DEFAULT 1 CHECK(current_revision > 0),
           context_revision INTEGER NOT NULL DEFAULT 0 CHECK(context_revision >= 0),
           source_hash TEXT NOT NULL,
           initial_distillation_eligible INTEGER NOT NULL DEFAULT 0 CHECK(initial_distillation_eligible IN (0,1)),
           logical_operation_id TEXT NOT NULL DEFAULT '',
           last_user_activity_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE TABLE capture_source_snapshots (
           capture_id TEXT NOT NULL REFERENCES captures(id) ON DELETE CASCADE,
           source_revision INTEGER NOT NULL CHECK(source_revision > 0),
           authored_text TEXT NOT NULL,
           source_hash TEXT NOT NULL,
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           PRIMARY KEY(capture_id,source_revision)
         );
         CREATE TABLE capture_source_images (
           capture_id TEXT NOT NULL,
           source_revision INTEGER NOT NULL,
           image_index INTEGER NOT NULL CHECK(image_index >= 0),
           name TEXT NOT NULL,
           media_type TEXT NOT NULL,
           content_hash TEXT NOT NULL,
           data TEXT NOT NULL,
           PRIMARY KEY(capture_id,source_revision,image_index),
           FOREIGN KEY(capture_id,source_revision)
             REFERENCES capture_source_snapshots(capture_id,source_revision) ON DELETE CASCADE
         );
         CREATE TABLE capture_distillations (
           capture_id TEXT PRIMARY KEY REFERENCES captures(id) ON DELETE CASCADE,
           result_revision INTEGER NOT NULL CHECK(result_revision > 0),
           source_revision INTEGER NOT NULL,
           bound_current_revision INTEGER NOT NULL,
           source_hash TEXT NOT NULL,
           title TEXT NOT NULL,
           content TEXT NOT NULL,
           context TEXT NOT NULL DEFAULT '',
           explicit_requests_json TEXT NOT NULL DEFAULT '[]',
           locale TEXT NOT NULL CHECK(locale IN ('en','ko')),
           job_id TEXT NOT NULL UNIQUE REFERENCES ai_jobs_v2(id),
           applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           FOREIGN KEY(capture_id,source_revision)
             REFERENCES capture_source_snapshots(capture_id,source_revision)
         );
         CREATE TABLE capture_distillation_proposals (
           id TEXT PRIMARY KEY,
           capture_id TEXT NOT NULL REFERENCES captures(id) ON DELETE CASCADE,
           job_id TEXT NOT NULL UNIQUE REFERENCES ai_jobs_v2(id),
           source_revision INTEGER NOT NULL,
           bound_current_revision INTEGER NOT NULL,
           source_hash TEXT NOT NULL,
           title TEXT NOT NULL,
           content TEXT NOT NULL,
           context TEXT NOT NULL DEFAULT '',
           explicit_requests_json TEXT NOT NULL DEFAULT '[]',
           locale TEXT NOT NULL CHECK(locale IN ('en','ko')),
           state TEXT NOT NULL DEFAULT 'available' CHECK(state IN ('available','accepted','rejected')),
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           FOREIGN KEY(capture_id,source_revision)
             REFERENCES capture_source_snapshots(capture_id,source_revision)
         );
         CREATE INDEX capture_distillation_proposal_owner
           ON capture_distillation_proposals(capture_id,created_at DESC);",
    )
    .map_err(|error| error.to_string())?;

    let captures = {
        let mut statement = tx
            .prepare("SELECT id,text,created_at FROM captures ORDER BY id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        rows
    };
    for (capture_id, text, created_at) in captures {
        let images = {
            let mut statement = tx
                .prepare(
                    "SELECT name,media_type,data FROM input_images
                     WHERE capture_id=? ORDER BY rowid",
                )
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([&capture_id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            rows
        };
        let mut source_hasher = Sha256::new();
        source_hasher.update((text.len() as u64).to_be_bytes());
        source_hasher.update(text.as_bytes());
        let mut image_rows = Vec::with_capacity(images.len());
        for (index, (name, media_type, data)) in images.into_iter().enumerate() {
            let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &data)
                .unwrap_or_else(|_| data.as_bytes().to_vec());
            let content_hash = format!("sha256:{:x}", Sha256::digest(&bytes));
            for value in [&name, &media_type, &content_hash] {
                source_hasher.update((value.len() as u64).to_be_bytes());
                source_hasher.update(value.as_bytes());
            }
            image_rows.push((index as i64, name, media_type, content_hash, data));
        }
        let source_hash = format!("sha256:{:x}", source_hasher.finalize());
        tx.execute(
            "INSERT INTO capture_source_heads(
               capture_id,source_revision,current_revision,context_revision,source_hash,
               initial_distillation_eligible,logical_operation_id,last_user_activity_at)
             VALUES(?,1,1,0,?,0,'',?)",
            params![capture_id, source_hash, created_at],
        )
        .map_err(|error| error.to_string())?;
        tx.execute(
            "INSERT INTO capture_source_snapshots(
               capture_id,source_revision,authored_text,source_hash,created_at)
             VALUES(?,1,?,?,?)",
            params![capture_id, text, source_hash, created_at],
        )
        .map_err(|error| error.to_string())?;
        for (index, name, media_type, content_hash, data) in image_rows {
            tx.execute(
                "INSERT INTO capture_source_images(
                   capture_id,source_revision,image_index,name,media_type,content_hash,data)
                 VALUES(?,1,?,?,?,?,?)",
                params![capture_id, index, name, media_type, content_hash, data],
            )
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn add_workflow_foundation(tx: &Transaction<'_>) -> Result<(), String> {
    if table_exists(tx, "ai_jobs_v2")? {
        for (column, declaration) in [
            ("prompt_id", "TEXT NOT NULL DEFAULT ''"),
            ("prompt_version", "INTEGER NOT NULL DEFAULT 0"),
            ("source_revision", "TEXT NOT NULL DEFAULT ''"),
            ("execution_outcome", "TEXT NOT NULL DEFAULT 'pending'"),
            ("application_disposition", "TEXT NOT NULL DEFAULT 'pending'"),
        ] {
            add_missing_column(tx, "ai_jobs_v2", column, declaration)?;
        }
    }
    for table in ["task_assistance_jobs", "task_conflict_review_runs"] {
        if table_exists(tx, table)? {
            add_missing_column(tx, table, "prompt_id", "TEXT NOT NULL DEFAULT ''")?;
            add_missing_column(tx, table, "prompt_version", "INTEGER NOT NULL DEFAULT 0")?;
        }
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS workflow_version_provenance (
           owner_type TEXT NOT NULL, owner_id TEXT NOT NULL, owner_version TEXT NOT NULL,
           source_owner_type TEXT, source_owner_id TEXT, source_owner_version TEXT,
           prompt_id TEXT NOT NULL DEFAULT '', prompt_version INTEGER NOT NULL DEFAULT 0,
           operation_id TEXT NOT NULL DEFAULT '', restored_from_version TEXT,
           source_references_json TEXT NOT NULL DEFAULT '[]',
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           PRIMARY KEY(owner_type,owner_id,owner_version),
           CHECK((source_owner_type IS NULL AND source_owner_id IS NULL AND source_owner_version IS NULL)
              OR (source_owner_type IS NOT NULL AND source_owner_id IS NOT NULL AND source_owner_version IS NOT NULL))
         );
         CREATE INDEX IF NOT EXISTS workflow_provenance_operation
           ON workflow_version_provenance(operation_id) WHERE operation_id<>'';
         CREATE TABLE IF NOT EXISTS workflow_document_references (
           id TEXT PRIMARY KEY, owner_type TEXT NOT NULL, owner_id TEXT NOT NULL,
           owner_version TEXT NOT NULL, document_id TEXT NOT NULL, document_version TEXT NOT NULL,
           section TEXT NOT NULL DEFAULT '', excerpt TEXT NOT NULL DEFAULT '', claim_id TEXT NOT NULL DEFAULT '',
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           UNIQUE(owner_type,owner_id,owner_version,document_id,document_version,section,claim_id)
         );
         CREATE INDEX IF NOT EXISTS workflow_reference_owner
           ON workflow_document_references(owner_type,owner_id,owner_version);",
    )
    .map_err(|error| error.to_string())
}

fn add_task_journey_graphs(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("CREATE TABLE IF NOT EXISTS task_journey_graphs (
        task_id TEXT NOT NULL REFERENCES tasks(id), locale TEXT NOT NULL,
        source_hash TEXT NOT NULL, graph_json TEXT NOT NULL,
        model_status TEXT NOT NULL DEFAULT 'fallback', model_error TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        PRIMARY KEY(task_id,locale)
    );
    CREATE INDEX IF NOT EXISTS task_journey_graph_source ON task_journey_graphs(task_id,source_hash);")
        .map_err(|error| error.to_string())
}

fn add_task_codex_execution(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("task_execution_schema.sql"))
        .map_err(|error| error.to_string())
}

fn add_task_work_sessions(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(include_str!("task_work_session_schema.sql"))
        .map_err(|error| error.to_string())
}

fn allow_multiple_input_images(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "CREATE TABLE input_images_multiple (
        capture_id TEXT REFERENCES captures(id),
        message_id TEXT REFERENCES refinement_messages(id),
        name TEXT NOT NULL, media_type TEXT NOT NULL, data TEXT NOT NULL,
        CHECK ((capture_id IS NOT NULL) != (message_id IS NOT NULL))
    );
    INSERT INTO input_images_multiple SELECT * FROM input_images ORDER BY rowid;
    DROP TABLE input_images;
    ALTER TABLE input_images_multiple RENAME TO input_images;
    CREATE INDEX input_images_capture ON input_images(capture_id);
    CREATE INDEX input_images_message ON input_images(message_id);",
    )
    .map_err(|error| error.to_string())
}

fn add_input_images(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "CREATE TABLE input_images (
        capture_id TEXT UNIQUE REFERENCES captures(id),
        message_id TEXT UNIQUE REFERENCES refinement_messages(id),
        name TEXT NOT NULL, media_type TEXT NOT NULL, data TEXT NOT NULL,
        CHECK ((capture_id IS NOT NULL) != (message_id IS NOT NULL))
    );",
    )
    .map_err(|error| error.to_string())
}

/// Version 9 has exactly one durable purpose: an explicitly reviewed continuation of an
/// existing Task does not invent a Capture.  Keep this rebuild deliberately narrow.  In
/// particular, do not add mutation triggers here: Task writes are recorded by application
/// services and historical event bytes must remain untouched.
fn allow_captureless_task_sessions(tx: &Transaction<'_>) -> Result<(), String> {
    if !table_exists(tx, "work_tracking_sessions")? {
        return Ok(());
    }
    let capture_not_null: i64 = tx
        .query_row(
            "SELECT \"notnull\" FROM pragma_table_info('work_tracking_sessions') WHERE name='capture_id'",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if capture_not_null == 0 {
        return Ok(());
    }

    let before: i64 = tx
        .query_row("SELECT count(*) FROM work_tracking_sessions", [], |row| {
            row.get(0)
        })
        .map_err(|error| error.to_string())?;
    // SQLite validates schema objects while dropping the referenced table. A view or trigger
    // can depend indirectly on the session table through another view, so preserve the complete
    // view/trigger schema and restore its exact SQL once the canonical table name is back.
    let triggers = {
        let mut statement = tx
            .prepare(
                "SELECT name,sql FROM sqlite_master \
                 WHERE type='trigger' AND sql IS NOT NULL ORDER BY rowid",
            )
            .map_err(|error| error.to_string())?;
        let values = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        values
    };
    let indexes = {
        let mut statement = tx
            .prepare("SELECT sql FROM sqlite_master WHERE type='index' AND tbl_name='work_tracking_sessions' AND sql IS NOT NULL")
            .map_err(|error| error.to_string())?;
        let values = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        values
    };
    // Retain every view, including views which depend on a direct session view rather than
    // naming the table themselves. `sqlite_master.rowid` is creation order, which preserves
    // ordinary view-to-view dependencies on recreation.
    let views = {
        let mut statement = tx
            .prepare(
                "SELECT name,sql FROM sqlite_master \
                 WHERE type='view' AND sql IS NOT NULL \
                 ORDER BY rowid",
            )
            .map_err(|error| error.to_string())?;
        let values = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        values
    };
    // Drop views before their dependencies. SQLite permits a view definition to reference a
    // later-created view, so reverse creation order also covers chains among saved views.
    for (name, _) in views.iter().rev() {
        tx.execute_batch(&format!(
            "DROP VIEW IF EXISTS \"{}\"",
            name.replace('\"', "\"\"")
        ))
        .map_err(|error| error.to_string())?;
    }
    for (name, _) in &triggers {
        tx.execute_batch(&format!(
            "DROP TRIGGER IF EXISTS \"{}\"",
            name.replace('"', "\"\"")
        ))
        .map_err(|error| error.to_string())?;
    }
    // Foreign-key enforcement is disabled by apply_plan before this transaction, following
    // SQLite's documented generalized ALTER procedure. No child table is rebuilt or pointed at
    // the replacement table.
    tx.execute_batch(
        "CREATE TABLE work_tracking_sessions_v9 (
           id TEXT PRIMARY KEY,
           connection_id TEXT,
           source_interface TEXT NOT NULL,
           conversation_ref_hash TEXT NOT NULL,
           capture_id TEXT UNIQUE,
           head_event_id TEXT NOT NULL,
           head_revision INTEGER NOT NULL,
           state TEXT NOT NULL DEFAULT 'active',
           publication_state TEXT NOT NULL DEFAULT 'not_requested',
           publication_offer_revision INTEGER,
           parent_session_id TEXT,
           created_at TEXT NOT NULL,
           updated_at TEXT NOT NULL,
           UNIQUE(connection_id, conversation_ref_hash),
           FOREIGN KEY(connection_id) REFERENCES mcp_connections(id),
           FOREIGN KEY(capture_id) REFERENCES captures(id),
           FOREIGN KEY(parent_session_id) REFERENCES work_tracking_sessions(id)
         );
         INSERT INTO work_tracking_sessions_v9(
           id,connection_id,source_interface,conversation_ref_hash,capture_id,head_event_id,
           head_revision,state,publication_state,publication_offer_revision,parent_session_id,
           created_at,updated_at
         ) SELECT
           id,connection_id,source_interface,conversation_ref_hash,capture_id,head_event_id,
           head_revision,state,publication_state,publication_offer_revision,parent_session_id,
           created_at,updated_at
         FROM work_tracking_sessions;
         DROP TABLE work_tracking_sessions;
         ALTER TABLE work_tracking_sessions_v9 RENAME TO work_tracking_sessions;",
    )
    .map_err(|error| error.to_string())?;
    for (_, sql) in views {
        tx.execute_batch(&sql).map_err(|error| error.to_string())?;
    }
    for sql in indexes {
        tx.execute_batch(&sql).map_err(|error| error.to_string())?;
    }
    for (_, sql) in triggers {
        tx.execute_batch(&sql).map_err(|error| error.to_string())?;
    }
    let after: i64 = tx
        .query_row("SELECT count(*) FROM work_tracking_sessions", [], |row| {
            row.get(0)
        })
        .map_err(|error| error.to_string())?;
    if before != after {
        return Err("work tracking session row count changed during v9 migration".into());
    }
    let broken: i64 = tx
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .map_err(|error| error.to_string())?;
    if broken != 0 {
        return Err("foreign key validation failed after v9 session migration".into());
    }
    Ok(())
}

fn migrate_task_centered_workbench(tx: &Transaction<'_>) -> Result<(), String> {
    if !table_exists(tx, "problems")? || !table_exists(tx, "captures")? {
        return Ok(());
    }
    drop_legacy_workbench_triggers(tx)?;
    if table_exists(tx, "features")? {
        for (column, declaration) in [
            ("problem_id", "TEXT NOT NULL DEFAULT ''"),
            ("title", "TEXT NOT NULL DEFAULT ''"),
            ("outcome", "TEXT NOT NULL DEFAULT ''"),
            ("non_goals", "TEXT NOT NULL DEFAULT ''"),
            ("validation_criteria", "TEXT NOT NULL DEFAULT ''"),
            ("state", "TEXT NOT NULL DEFAULT 'proposed'"),
            ("created_at", "TEXT NOT NULL DEFAULT ''"),
        ] {
            add_missing_column(tx, "features", column, declaration)?;
        }
    }
    for (column, declaration) in [
        ("statement", "TEXT NOT NULL DEFAULT ''"),
        ("detail", "TEXT NOT NULL DEFAULT ''"),
        ("state", "TEXT NOT NULL DEFAULT 'open'"),
        ("created_at", "TEXT NOT NULL DEFAULT ''"),
    ] {
        add_missing_column(tx, "problems", column, declaration)?;
    }
    add_missing_column(tx, "problems", "capture_id", "TEXT")?;
    add_missing_column(
        tx,
        "captures",
        "source_mode",
        "TEXT NOT NULL DEFAULT 'capture'",
    )?;
    add_missing_column(
        tx,
        "captures",
        "last_user_activity_at",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    rebuild_problems_without_capture_uniqueness(tx)?;
    tx.execute_batch(include_str!("task_schema.sql"))
        .map_err(|error| error.to_string())?;
    tx.execute_batch(include_str!("task_assistance_schema.sql"))
        .map_err(|error| error.to_string())?;
    let snapshot = MigrationSnapshot::capture(tx)?;

    tx.execute(
        "UPDATE problems SET current_revision=1 WHERE current_revision=0",
        [],
    )
    .map_err(|error| error.to_string())?;
    tx.execute("UPDATE problems SET state=CASE WHEN state='completed' THEN 'resolved' WHEN state='archived' THEN 'archived' ELSE 'open' END", [])
        .map_err(|error| error.to_string())?;
    let problems = read_rows(tx, "SELECT id,statement,detail,created_at FROM problems")?;
    for row in problems {
        let id = string_field(&row, "id")?;
        let statement = string_field(&row, "statement")?;
        let detail = string_field(&row, "detail")?;
        let created = string_field(&row, "created_at")?;
        let hash = crate::domain::task::content_hash(&[&statement, &detail]);
        tx.execute("INSERT OR IGNORE INTO problem_revisions(problem_id,revision,statement,detail,content_hash,created_at) VALUES(?,1,?,?,?,?)", params![id,statement,detail,hash,created])
            .map_err(|error| error.to_string())?;
    }

    if !table_exists(tx, "features")? {
        return snapshot.validate(tx);
    }
    for (column, declaration) in [
        ("problem_id", "TEXT NOT NULL DEFAULT ''"),
        ("title", "TEXT NOT NULL DEFAULT ''"),
        ("outcome", "TEXT NOT NULL DEFAULT ''"),
        ("non_goals", "TEXT NOT NULL DEFAULT ''"),
        ("validation_criteria", "TEXT NOT NULL DEFAULT ''"),
        ("state", "TEXT NOT NULL DEFAULT 'proposed'"),
        ("created_at", "TEXT NOT NULL DEFAULT ''"),
    ] {
        add_missing_column(tx, "features", column, declaration)?;
    }
    let features = read_rows(tx, "SELECT id,problem_id,title,outcome,non_goals,validation_criteria,state,created_at FROM features")?;
    for row in features {
        let id = string_field(&row, "id")?;
        let problem = string_field(&row, "problem_id")?;
        let title = string_field(&row, "title")?;
        let outcome = string_field(&row, "outcome")?;
        let non_goals = string_field(&row, "non_goals")?;
        let criteria = string_field(&row, "validation_criteria")?;
        let state = string_field(&row, "state")?;
        let created = string_field(&row, "created_at")?;
        let new_state = match state.as_str() {
            "proposed" => "task",
            "approved" | "in_progress" => "in_progress",
            "completed" | "archived" => "completed",
            _ => return Err(format!("unknown legacy feature state: {state}")),
        };
        let (origin, category): (Option<String>, String) = tx.query_row(
            "SELECT p.capture_id,COALESCE((SELECT category FROM workbench_category_overrides WHERE entity_type='features' AND entity_id=?),(SELECT category FROM workbench_priorities WHERE entity_type='features' AND entity_id=?),'General') FROM problems p WHERE p.id=?",
            params![id,id,problem], |record| Ok((record.get(0)?,record.get(1)?)),
        ).map_err(|error| error.to_string())?;
        let deleted_at: Option<String> = tx.query_row("SELECT deleted_at FROM deleted_entities WHERE entity_type='features' AND entity_id=?", [&id], |record| record.get(0)).optional().map_err(|error| error.to_string())?;
        let archived_at = if state == "archived" {
            Some(created.clone())
        } else {
            deleted_at
        };
        tx.execute("INSERT OR IGNORE INTO tasks(id,origin_capture_id,current_revision,state,archived_at,category,created_at,last_user_activity_at,started_at,completed_at) VALUES(?,?,1,?,?,?,?,?,CASE WHEN ? IN ('approved','in_progress') THEN ? ELSE NULL END,CASE WHEN ? IN ('completed','archived') THEN ? ELSE NULL END)",params![id,origin,new_state,archived_at,category,created,created,state,created,state,created]).map_err(|error|error.to_string())?;
        let hash =
            crate::domain::task::content_hash(&[&title, "", &outcome, "", &non_goals, &criteria]);
        tx.execute("INSERT OR IGNORE INTO task_revisions(task_id,revision,title,detail,outcome,scope,non_goals,validation_criteria,content_hash,source_reference,created_at) VALUES(?,1,?,'',?,'',?,?,?,?,?)",params![id,title,outcome,non_goals,criteria,hash,format!("legacy:features:{id}"),created]).map_err(|error|error.to_string())?;
        tx.execute("INSERT OR IGNORE INTO task_problem_links(id,task_id,problem_id,problem_revision,relationship,note,created_at) VALUES(?,?,?,1,'context','legacy feature problem link',?)",params![format!("legacy-link-{id}"),id,problem,created]).map_err(|error|error.to_string())?;
        tx.execute("INSERT OR IGNORE INTO task_work_log_entries(id,task_id,body,image_data,image_media_type,image_summary,source_legacy_id,created_at) SELECT id,?,body,image_data,image_media_type,image_summary,id,created_at FROM solution_progress_entries WHERE feature_id=?",params![id,id]).map_err(|error|error.to_string())?;
        let attachments = read_rows_bound(tx, "SELECT id,image_data,image_media_type,created_at FROM solution_progress_entries WHERE feature_id=? AND image_data<>''", &id)?;
        for attachment in attachments {
            let entry_id = string_field(&attachment, "id")?;
            let data = string_field(&attachment, "image_data")?;
            let media = string_field(&attachment, "image_media_type")?;
            let attachment_created = string_field(&attachment, "created_at")?;
            let byte_hash = crate::domain::task::content_hash(&[&data]);
            tx.execute("INSERT OR IGNORE INTO task_attachments(id,task_id,entry_id,name,media_type,data,byte_hash,created_at) VALUES(?,?,?,?,?,?,?,?)",params![format!("legacy-attachment-{entry_id}"),id,entry_id,"legacy-work-log-image",media,data,byte_hash,attachment_created]).map_err(|error|error.to_string())?;
        }
        tx.execute("INSERT OR IGNORE INTO task_checklist_items(id,task_id,body,checked,created_at,updated_at) SELECT id,?,body,checked,created_at,updated_at FROM solution_checklist_items WHERE feature_id=?",params![id,id]).map_err(|error|error.to_string())?;
        tx.execute("INSERT OR IGNORE INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at) SELECT id,?,1,evidence,report,?,created_at FROM completions WHERE feature_id=?",params![id,format!("legacy-completion-{id}"),id]).map_err(|error|error.to_string())?;
    }
    for table in LEGACY_LEDGER_TABLES {
        preserve_legacy_table(tx, table)?;
    }
    tx.execute_batch("INSERT OR IGNORE INTO task_work_log_comments(id,entry_id,body,created_at) SELECT c.id,c.entry_id,c.body,c.created_at FROM solution_progress_comments c JOIN task_work_log_entries e ON e.id=c.entry_id;
      INSERT OR IGNORE INTO problem_resolution_decisions(id,problem_id,problem_revision,rationale,evidence_refs_json,operation_id,created_at) SELECT id,problem_id,1,reason,json_array(review_id),'legacy-problem-resolution-'||id,created_at FROM problem_completion_decisions;
      INSERT OR IGNORE INTO problem_resolution_decisions(id,problem_id,problem_revision,rationale,evidence_refs_json,operation_id,created_at) SELECT 'legacy-group-resolution-'||p.id,p.id,1,'legacy_group_completion','[]','legacy-group-resolution-'||p.id,p.created_at FROM problems p WHERE p.state='resolved' AND NOT EXISTS(SELECT 1 FROM problem_resolution_decisions d WHERE d.problem_id=p.id);
      INSERT OR IGNORE INTO task_decisions(id,task_id,task_revision,kind,payload_json,operation_id,created_at) SELECT 'legacy-approval-'||id,entity_id,1,'legacy_approval',json_object('sourceId',id,'action',action),'legacy-approval-'||id,created_at FROM approvals WHERE entity_type='features';
      INSERT OR IGNORE INTO task_decisions(id,task_id,task_revision,kind,payload_json,operation_id,created_at) SELECT 'legacy-conflict-resolution-'||id,feature_id,1,'legacy_conflict_resolution',json_object('sourceId',id,'runId',run_id,'conflictId',conflict_id,'action',action,'rationale',rationale),'legacy-conflict-resolution-'||id,resolved_at FROM conflict_resolutions;
      INSERT OR IGNORE INTO task_decisions(id,task_id,task_revision,kind,payload_json,operation_id,created_at) SELECT 'legacy-lineage-'||id,feature_id,1,'legacy_lineage_snapshot',json_object('sourceId',id,'version',version,'sourceHash',source_hash,'status',status),'legacy-lineage-'||id,created_at FROM lineage_snapshots;
      INSERT OR IGNORE INTO refinement_items(id,problem_id,capture_id,problem_revision,source_kind,created_at) SELECT 'legacy-problem-'||p.id,p.id,p.capture_id,1,'legacy_problem',p.created_at FROM problems p WHERE NOT EXISTS(SELECT 1 FROM task_problem_links l WHERE l.problem_id=p.id AND l.unlinked_at IS NULL);
      UPDATE captures SET last_user_activity_at=COALESCE(NULLIF(last_user_activity_at,''),created_at);
      INSERT OR IGNORE INTO localized_content(entity_type,entity_id,field_name,locale,value,origin,source_hash,created_at,updated_at) SELECT 'tasks',entity_id,field_name,locale,value,origin,source_hash,created_at,updated_at FROM localized_content WHERE entity_type='features';
      INSERT OR IGNORE INTO workbench_priority_overrides(entity_type,entity_id,manual_priority) SELECT 'tasks',entity_id,manual_priority FROM workbench_priority_overrides WHERE entity_type='features';
      INSERT OR IGNORE INTO workbench_category_overrides(entity_type,entity_id,category) SELECT 'tasks',entity_id,category FROM workbench_category_overrides WHERE entity_type='features';
      INSERT OR IGNORE INTO workbench_priorities(entity_type,entity_id,category,attention_rank,rationale,updated_at) SELECT 'tasks',entity_id,category,attention_rank,rationale,updated_at FROM workbench_priorities WHERE entity_type='features';
      INSERT OR IGNORE INTO mirror_files(entity_type,entity_id,path,source_hash) SELECT 'tasks',entity_id,path,source_hash FROM mirror_files WHERE entity_type='features';
      INSERT OR IGNORE INTO deleted_entities(entity_type,entity_id,deleted_at) SELECT 'tasks',entity_id,deleted_at FROM deleted_entities WHERE entity_type='features';
      UPDATE work_tracking_links SET entity_type='tasks' WHERE entity_type='features';
      INSERT OR IGNORE INTO work_tracking_entity_versions(entity_type,entity_id,revision,updated_at) SELECT 'tasks',entity_id,revision,updated_at FROM work_tracking_entity_versions WHERE entity_type='features';")
        .map_err(|error| error.to_string())?;
    snapshot.validate(tx)
}

const LEGACY_LEDGER_TABLES: &[&str] = &[
    "approvals",
    "conflict_reports",
    "conflict_review_runs",
    "conflict_review_conflicts",
    "conflict_resolutions",
    "completion_reviews",
    "completion_playbooks",
    "lineage_snapshots",
    "lineage_claims",
    "lineage_evidence",
    "lineage_revisions",
    "importance_assessments",
    "mirror_files",
    "patch_proposals",
    "deleted_entities",
    "workbench_priorities",
    "workbench_priority_overrides",
    "workbench_category_overrides",
    "localized_content",
    "work_tracking_sessions",
    "work_tracking_events",
    "work_tracking_decisions",
    "work_tracking_links",
    "work_tracking_idempotency_records",
];

fn drop_legacy_workbench_triggers(tx: &Transaction<'_>) -> Result<(), String> {
    let mut statement = tx.prepare("SELECT name FROM sqlite_master WHERE type='trigger' AND tbl_name IN ('problems','features','solution_progress_entries','solution_progress_comments','solution_checklist_items','completions')").map_err(|error|error.to_string())?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    drop(statement);
    for name in names {
        tx.execute_batch(&format!(
            "DROP TRIGGER IF EXISTS \"{}\"",
            name.replace('"', "\"\"")
        ))
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn rebuild_problems_without_capture_uniqueness(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch(
        "PRAGMA defer_foreign_keys=ON;
         CREATE TABLE problems_task_v8 (
           id TEXT PRIMARY KEY, capture_id TEXT REFERENCES captures(id), statement TEXT NOT NULL,
           detail TEXT NOT NULL DEFAULT '', state TEXT NOT NULL DEFAULT 'open',
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, current_revision INTEGER NOT NULL DEFAULT 1
         );
         INSERT INTO problems_task_v8(id,capture_id,statement,detail,state,created_at,current_revision)
           SELECT id,capture_id,statement,detail,state,created_at,1 FROM problems;
         DROP TABLE problems;
         ALTER TABLE problems_task_v8 RENAME TO problems;
         CREATE INDEX IF NOT EXISTS problems_capture_lookup ON problems(capture_id);",
    )
    .map_err(|error| error.to_string())
}

fn json_value(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(value) => json!(value),
        ValueRef::Real(value) => json!(value),
        ValueRef::Text(value) => Value::String(String::from_utf8_lossy(value).into_owned()),
        ValueRef::Blob(value) => Value::String(format!(
            "hex:{}",
            value
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        )),
    }
}

fn read_rows(tx: &Transaction<'_>, sql: &str) -> Result<Vec<Map<String, Value>>, String> {
    let mut statement = tx.prepare(sql).map_err(|error| error.to_string())?;
    let names = statement
        .column_names()
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    let rows = statement
        .query_map([], |row| {
            let mut value = Map::new();
            for (index, name) in names.iter().enumerate() {
                value.insert(name.clone(), json_value(row.get_ref(index)?));
            }
            Ok(value)
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(rows)
}

fn read_rows_bound(
    tx: &Transaction<'_>,
    sql: &str,
    parameter: &str,
) -> Result<Vec<Map<String, Value>>, String> {
    let mut statement = tx.prepare(sql).map_err(|error| error.to_string())?;
    let names = statement
        .column_names()
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    let rows = statement
        .query_map([parameter], |row| {
            let mut value = Map::new();
            for (index, name) in names.iter().enumerate() {
                value.insert(name.clone(), json_value(row.get_ref(index)?));
            }
            Ok(value)
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(rows)
}

fn string_field(row: &Map<String, Value>, field: &str) -> Result<String, String> {
    row.get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("legacy row missing {field}"))
}

fn preserve_legacy_table(tx: &Transaction<'_>, table: &str) -> Result<(), String> {
    if !table_exists(tx, table)? {
        return Ok(());
    }
    for row in read_rows(tx, &format!("SELECT * FROM {table}"))? {
        let payload = Value::Object(row.clone()).to_string();
        let source_id = row
            .get("id")
            .or_else(|| row.get("storage_id"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| crate::domain::task::content_hash(&[&payload]));
        let task_id = row.get("feature_id").and_then(Value::as_str).or_else(|| {
            if row.get("entity_type").and_then(Value::as_str) == Some("features") {
                row.get("entity_id").and_then(Value::as_str)
            } else {
                None
            }
        });
        let problem_id = row.get("problem_id").and_then(Value::as_str);
        let created = row
            .get("created_at")
            .or_else(|| row.get("updated_at"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let hash = crate::domain::task::content_hash(&[&payload]);
        tx.execute("INSERT OR IGNORE INTO legacy_task_migration_records(source_table,source_id,task_id,problem_id,payload_json,source_hash,created_at) VALUES(?,?,?,?,?,?,?)", params![table,source_id,task_id,problem_id,payload,hash,created]).map_err(|error|error.to_string())?;
    }
    Ok(())
}

#[derive(Default)]
struct MigrationSnapshot {
    counts: BTreeMap<String, i64>,
}

impl MigrationSnapshot {
    fn capture(tx: &Transaction<'_>) -> Result<Self, String> {
        let mut counts = BTreeMap::new();
        for table in [
            "features",
            "solution_progress_entries",
            "solution_progress_comments",
            "solution_checklist_items",
            "completions",
        ] {
            counts.insert(table.to_owned(), table_count(tx, table)?);
        }
        for table in LEGACY_LEDGER_TABLES {
            if table_exists(tx, table)? {
                counts.insert((*table).to_owned(), table_count(tx, table)?);
            }
        }
        Ok(Self { counts })
    }

    fn validate(&self, tx: &Transaction<'_>) -> Result<(), String> {
        for (source, target) in [
            ("features", "tasks"),
            ("solution_progress_entries", "task_work_log_entries"),
            ("solution_progress_comments", "task_work_log_comments"),
            ("solution_checklist_items", "task_checklist_items"),
            ("completions", "task_completions"),
        ] {
            if table_count(tx, target)? < self.counts.get(source).copied().unwrap_or(0) {
                return Err(format!("migration_invariant_count:{source}:{target}"));
            }
        }
        let missing: i64 = tx.query_row("SELECT count(*) FROM features f LEFT JOIN tasks t ON t.id=f.id LEFT JOIN task_revisions r ON r.task_id=f.id AND r.revision=1 LEFT JOIN task_problem_links l ON l.task_id=f.id AND l.problem_id=f.problem_id AND l.problem_revision=1 WHERE t.id IS NULL OR r.task_id IS NULL OR l.id IS NULL OR r.title<>f.title OR r.outcome<>f.outcome OR r.non_goals<>f.non_goals OR r.validation_criteria<>f.validation_criteria", [], |row| row.get(0)).map_err(|error|error.to_string())?;
        if missing != 0 {
            return Err("migration_invariant_task_mapping".into());
        }
        let changed_work_log:i64=tx.query_row("SELECT count(*) FROM solution_progress_entries s LEFT JOIN task_work_log_entries t ON t.id=s.id WHERE t.id IS NULL OR t.body<>s.body OR t.image_data<>s.image_data OR t.image_media_type<>s.image_media_type OR t.image_summary<>s.image_summary OR t.created_at<>s.created_at",[],|row|row.get(0)).map_err(|error|error.to_string())?;
        if changed_work_log != 0 {
            return Err("migration_invariant_work_log_hash".into());
        }
        for (name, sql) in [
            ("problem_revision", "SELECT count(*) FROM problems p LEFT JOIN problem_revisions r ON r.problem_id=p.id AND r.revision=1 WHERE r.problem_id IS NULL OR r.statement<>p.statement OR r.detail<>p.detail"),
            ("comment", "SELECT count(*) FROM solution_progress_comments s LEFT JOIN task_work_log_comments t ON t.id=s.id WHERE t.id IS NULL OR t.entry_id<>s.entry_id OR t.body<>s.body OR t.created_at<>s.created_at"),
            ("checklist", "SELECT count(*) FROM solution_checklist_items s LEFT JOIN task_checklist_items t ON t.id=s.id WHERE t.id IS NULL OR t.task_id<>s.feature_id OR t.body<>s.body OR t.checked<>s.checked OR t.created_at<>s.created_at OR t.updated_at<>s.updated_at"),
            ("completion", "SELECT count(*) FROM completions s LEFT JOIN task_completions t ON t.id=s.id WHERE t.id IS NULL OR t.task_id<>s.feature_id OR t.evidence<>s.evidence OR t.report<>s.report OR t.created_at<>s.created_at"),
            ("attachment", "SELECT count(*) FROM solution_progress_entries s LEFT JOIN task_attachments t ON t.entry_id=s.id WHERE s.image_data<>'' AND (t.id IS NULL OR t.data<>s.image_data OR t.media_type<>s.image_media_type)"),
            ("completed_evidence", "SELECT count(*) FROM tasks t WHERE t.state='completed' AND (SELECT count(*) FROM task_work_log_entries w WHERE w.task_id=t.id)<>(SELECT count(*) FROM solution_progress_entries w WHERE w.feature_id=t.id)"),
        ] {
            let mismatches: i64 = tx
                .query_row(sql, [], |row| row.get(0))
                .map_err(|error| error.to_string())?;
            if mismatches != 0 {
                return Err(format!("migration_invariant_{name}"));
            }
        }
        for (table, count) in &self.counts {
            if LEGACY_LEDGER_TABLES.contains(&table.as_str()) {
                let ledger: i64 = tx
                    .query_row(
                        "SELECT count(*) FROM legacy_task_migration_records WHERE source_table=?",
                        [table],
                        |row| row.get(0),
                    )
                    .map_err(|error| error.to_string())?;
                if ledger != *count {
                    return Err(format!("migration_invariant_ledger:{table}"));
                }
            }
        }
        let foreign_key_errors: i64 = tx
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .map_err(|error| error.to_string())?;
        if foreign_key_errors != 0 {
            return Err("migration_invariant_foreign_keys".into());
        }
        let problem_sql: String = tx
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='problems'",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if problem_sql
            .to_ascii_lowercase()
            .replace(' ', "")
            .contains("capture_idtextunique")
        {
            return Err("migration_invariant_problem_capture_unique".into());
        }
        Ok(())
    }
}

fn table_count(tx: &Transaction<'_>, table: &str) -> Result<i64, String> {
    tx.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .map_err(|error| error.to_string())
}

fn propagate_solution_child_update_timestamps(tx: &Transaction<'_>) -> Result<(), String> {
    for (table, feature_id) in [
        ("solution_progress_entries", "{row}.feature_id"),
        ("solution_checklist_items", "{row}.feature_id"),
        ("completions", "{row}.feature_id"),
        (
            "solution_progress_comments",
            "(SELECT feature_id FROM solution_progress_entries WHERE id={row}.entry_id)",
        ),
    ] {
        if !table_exists(tx, table)? {
            continue;
        }
        for (action, row) in [("INSERT", "NEW"), ("UPDATE", "NEW"), ("DELETE", "OLD")] {
            tx.execute_batch(&format!(
                "CREATE TRIGGER overview_feature_timestamp_{table}_{action} AFTER {action} ON {table} BEGIN
                   UPDATE work_tracking_entity_versions
                   SET revision=revision+1
                   WHERE entity_type='features' AND entity_id={};
                 END;",
                feature_id.replace("{row}", row),
            ))
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn add_workbench_entity_update_timestamps(tx: &Transaction<'_>) -> Result<(), String> {
    add_missing_column(
        tx,
        "work_tracking_entity_versions",
        "updated_at",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    tx.execute_batch(
        "CREATE TRIGGER tracked_entity_version_inserted AFTER INSERT ON work_tracking_entity_versions BEGIN
           UPDATE work_tracking_entity_versions
           SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
           WHERE entity_type=NEW.entity_type AND entity_id=NEW.entity_id;
         END;
         CREATE TRIGGER tracked_entity_version_changed AFTER UPDATE OF revision ON work_tracking_entity_versions BEGIN
           UPDATE work_tracking_entity_versions
           SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
           WHERE entity_type=NEW.entity_type AND entity_id=NEW.entity_id;
         END;",
    )
    .map_err(|error| error.to_string())?;
    for table in [
        "captures",
        "problems",
        "features",
        "solution_progress_entries",
        "completions",
        "work_tracking_sessions",
    ] {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
                [table],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !exists {
            continue;
        }
        for (action, row) in [("INSERT", "NEW"), ("UPDATE", "NEW"), ("DELETE", "OLD")] {
            tx.execute_batch(&format!(
                "CREATE TRIGGER tracked_updated_at_{table}_{action} AFTER {action} ON {table} BEGIN
                   UPDATE work_tracking_entity_versions
                   SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
                   WHERE entity_type='{table}' AND entity_id={row}.id;
                 END;"
            ))
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn add_bound_reviews(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute_batch("CREATE TABLE work_tracking_reviews (
      id TEXT PRIMARY KEY, connection_id TEXT NOT NULL REFERENCES mcp_connections(id),
      operation_id TEXT NOT NULL, action TEXT NOT NULL, payload_hash TEXT NOT NULL,
      payload_json TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending',
      expires_at TEXT NOT NULL, created_at TEXT NOT NULL,
      UNIQUE(connection_id,operation_id,action)
    ); CREATE TABLE work_tracking_workspace (id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL DEFAULT 0, selection_json TEXT);
    INSERT INTO work_tracking_workspace(id) VALUES(1);
    CREATE TABLE work_tracking_publication_jobs(review_id TEXT PRIMARY KEY REFERENCES work_tracking_reviews(id),state TEXT NOT NULL DEFAULT 'pending',attempts INTEGER NOT NULL DEFAULT 0,next_attempt_at TEXT,safe_error_code TEXT);
    CREATE TABLE work_tracking_entity_versions(entity_type TEXT NOT NULL,entity_id TEXT NOT NULL,revision INTEGER NOT NULL DEFAULT 0,PRIMARY KEY(entity_type,entity_id));
    ALTER TABLE mcp_elicitation_challenges ADD COLUMN target_snapshot_json TEXT;
    CREATE TABLE work_tracking_topic_memberships(topic_id TEXT NOT NULL,entity_type TEXT NOT NULL,entity_id TEXT NOT NULL,PRIMARY KEY(topic_id,entity_type,entity_id));
    CREATE TABLE knowledge_publication_undos(review_id TEXT PRIMARY KEY,draft_id TEXT NOT NULL,draft_revision INTEGER NOT NULL,recovery_path TEXT NOT NULL,created_at TEXT NOT NULL);
    CREATE INDEX work_tracking_pending_projection_order ON work_tracking_projection_jobs(created_at) WHERE state IN ('pending','claimed') AND attempts<5;
    CREATE TRIGGER topic_membership_removed AFTER DELETE ON work_tracking_topic_memberships BEGIN DELETE FROM work_tracking_evidence_grants WHERE scope_kind='topic' AND scope_target=OLD.topic_id AND path=OLD.entity_id; UPDATE work_tracking_workspace SET revision=revision+1 WHERE id=1; END;
    CREATE TRIGGER topic_membership_added AFTER INSERT ON work_tracking_topic_memberships BEGIN UPDATE work_tracking_workspace SET revision=revision+1 WHERE id=1; END;").map_err(|error| error.to_string())?;
    for table in [
        "captures",
        "problems",
        "features",
        "solution_progress_entries",
        "completions",
        "work_tracking_sessions",
    ] {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
                [table],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !exists {
            continue;
        }
        tx.execute_batch(&format!("INSERT INTO work_tracking_entity_versions(entity_type,entity_id) SELECT '{table}',id FROM {table};")).map_err(|error|error.to_string())?;
        for action in ["INSERT", "UPDATE", "DELETE"] {
            let row = if action == "DELETE" { "OLD" } else { "NEW" };
            tx.execute_batch(&format!("CREATE TRIGGER tracked_revision_{table}_{action} AFTER {action} ON {table} BEGIN UPDATE work_tracking_workspace SET revision=revision+1 WHERE id=1; INSERT INTO work_tracking_entity_versions(entity_type,entity_id,revision) VALUES('{table}',{row}.id,1) ON CONFLICT(entity_type,entity_id) DO UPDATE SET revision=revision+1; END;")).map_err(|error|error.to_string())?;
        }
    }
    for (table,related,actions) in [
        ("captures","s.capture_id={row}.id",vec!["UPDATE"]),
        ("solution_checklist_items","s.id IN (SELECT session_id FROM work_tracking_links WHERE entity_type='features' AND entity_id={row}.feature_id)",vec!["INSERT","UPDATE","DELETE"]),
        ("solution_progress_comments","s.id IN (SELECT l.session_id FROM work_tracking_links l JOIN solution_progress_entries p ON p.feature_id=l.entity_id WHERE l.entity_type='features' AND p.id={row}.entry_id)",vec!["INSERT","UPDATE","DELETE"]),
        ("solution_progress_entries","s.id IN (SELECT session_id FROM work_tracking_links WHERE entity_type='features' AND entity_id={row}.feature_id)",vec!["UPDATE","DELETE"]),
        ("completion_reviews","s.id IN (SELECT session_id FROM work_tracking_links WHERE entity_type='features' AND entity_id={row}.feature_id)",vec!["INSERT","UPDATE","DELETE"]),
        ("completions","s.id IN (SELECT session_id FROM work_tracking_links WHERE entity_type='features' AND entity_id={row}.feature_id)",vec!["INSERT","UPDATE","DELETE"]),
    ] {
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",[table],|row|row.get(0)).map_err(|error|error.to_string())?;if !exists{continue;}
        for action in actions {
            let row=if action=="DELETE"{"OLD"}else{"NEW"};let related=related.replace("{row}",row);
            tx.execute_batch(&format!("CREATE TRIGGER tracked_detail_{table}_{action} AFTER {action} ON {table} BEGIN
            INSERT INTO work_tracking_events(id,session_id,revision,previous_event_id,stream_id,source_sequence,kind,payload_json,payload_hash,occurred_at,ingested_at)
            SELECT lower(hex(randomblob(16))),s.id,s.head_revision+1,s.head_event_id,'workbench',COALESCE((SELECT MAX(source_sequence)+1 FROM work_tracking_events WHERE session_id=s.id AND stream_id='workbench'),1),'workflow_link',json_object('entityType','{table}','entityId',{row}.id,'operation','{action}'),lower(hex(randomblob(32))),strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM work_tracking_sessions s WHERE {related};
            UPDATE work_tracking_sessions SET head_revision=head_revision+1,head_event_id=(SELECT id FROM work_tracking_events WHERE session_id=work_tracking_sessions.id ORDER BY revision DESC LIMIT 1),updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id IN (SELECT s.id FROM work_tracking_sessions s WHERE {related});
            END;")).map_err(|error|error.to_string())?;
        }
    }
    Ok(())
}

pub fn apply(connection: &mut Connection) -> Result<(), String> {
    apply_plan(connection, MIGRATIONS, CURRENT_SCHEMA_VERSION)
}

fn apply_plan(
    connection: &mut Connection,
    migrations: &[Migration],
    target_version: i64,
) -> Result<(), String> {
    validate_plan(migrations, target_version)?;
    let mut current_version = schema_version(connection)?;
    if current_version > target_version {
        return Err(format!(
            "Database schema version {current_version} is newer than supported version {target_version}"
        ));
    }

    for migration in migrations {
        if migration.version <= current_version {
            continue;
        }
        // SQLite's documented generalized ALTER procedure requires FK enforcement to be
        // disabled *before* the replacement transaction.  A PRAGMA issued inside the
        // transaction is a no-op. Parent rebuilds validate the database first and the rebuilt
        // graph before commit, then restores and verifies enforcement before returning.
        let rebuild_parent = matches!(migration.version, 9 | 24);
        if rebuild_parent {
            let invalid: i64 = connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get(0)
                })
                .map_err(|error| migration_error(migration, error))?;
            if invalid != 0 {
                return Err(format!(
                    "Database migration {} cannot start with foreign key violations",
                    migration.version
                ));
            }
            connection
                .pragma_update(None, "foreign_keys", "OFF")
                .map_err(|error| migration_error(migration, error))?;
        }
        let outcome = (|| -> Result<(), String> {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| migration_error(migration, error))?;
            let observed_version = schema_version(&transaction)?;
            if observed_version != current_version {
                return Err(format!(
                    "Database schema version changed during migration: expected {current_version}, found {observed_version}"
                ));
            }
            (migration.run)(&transaction).map_err(|error| migration_error(migration, error))?;
            transaction
                .pragma_update(None, "user_version", migration.version)
                .map_err(|error| migration_error(migration, error))?;
            transaction
                .commit()
                .map_err(|error| migration_error(migration, error))?;
            Ok(())
        })();
        if rebuild_parent {
            connection
                .pragma_update(None, "foreign_keys", "ON")
                .map_err(|error| migration_error(migration, error))?;
            let enabled: i64 = connection
                .pragma_query_value(None, "foreign_keys", |row| row.get(0))
                .map_err(|error| migration_error(migration, error))?;
            if enabled != 1 {
                return Err(format!(
                    "Database migration {} did not restore foreign key enforcement",
                    migration.version
                ));
            }
            let invalid: i64 = connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get(0)
                })
                .map_err(|error| migration_error(migration, error))?;
            if invalid != 0 {
                return Err(format!(
                    "Database migration {} left foreign key violations",
                    migration.version
                ));
            }
        }
        outcome?;
        current_version = migration.version;
    }

    Ok(())
}

fn validate_plan(migrations: &[Migration], target_version: i64) -> Result<(), String> {
    if target_version < 0 || migrations.len() as i64 != target_version {
        return Err("Database migration plan does not match its target version".into());
    }
    for (index, migration) in migrations.iter().enumerate() {
        if migration.version != index as i64 + 1 {
            return Err("Database migration versions must be contiguous and ordered".into());
        }
    }
    Ok(())
}

pub(crate) fn schema_version(connection: &Connection) -> Result<i64, String> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| error.to_string())
}

fn migration_error(migration: &Migration, error: impl std::fmt::Display) -> String {
    format!(
        "Database migration {} ({}) failed: {error}",
        migration.version, migration.name
    )
}

fn create_native_schema(transaction: &Transaction<'_>) -> Result<(), String> {
    transaction
        .execute_batch(include_str!("schema.sql"))
        .map_err(|error| error.to_string())
}

fn normalize_legacy_schema(transaction: &Transaction<'_>) -> Result<(), String> {
    migrate_native_localization(transaction)?;
    for (table, column, declaration) in [
        ("problems", "detail", "TEXT NOT NULL DEFAULT ''"),
        (
            "features",
            "validation_criteria",
            "TEXT NOT NULL DEFAULT ''",
        ),
        (
            "completion_playbooks",
            "lineage_snapshot_id",
            "TEXT NOT NULL DEFAULT ''",
        ),
        (
            "completion_playbooks",
            "lineage_version",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "completion_playbooks",
            "lineage_schema_version",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "completion_playbooks",
            "report_input_hash",
            "TEXT NOT NULL DEFAULT ''",
        ),
        (
            "completion_playbooks",
            "report_generation_status",
            "TEXT NOT NULL DEFAULT 'deterministic_fallback'",
        ),
        (
            "importance_assessments",
            "created_at",
            "TEXT NOT NULL DEFAULT ''",
        ),
        (
            "provider_settings",
            "advanced_model",
            "TEXT NOT NULL DEFAULT ''",
        ),
        (
            "provider_settings",
            "advanced_tasks",
            "TEXT NOT NULL DEFAULT '{}'",
        ),
        (
            "provider_settings",
            "report_language",
            "TEXT NOT NULL DEFAULT 'ko'",
        ),
        (
            "provider_settings",
            "async_worker_count",
            "INTEGER NOT NULL DEFAULT 2",
        ),
    ] {
        add_missing_column(transaction, table, column, declaration)?;
    }
    Ok(())
}

fn normalize_ai_jobs(transaction: &Transaction<'_>) -> Result<(), String> {
    if !table_exists(transaction, "ai_jobs_v2")? {
        return Ok(());
    }
    transaction
        .execute_batch(
            "CREATE TABLE ai_jobs_v3 (
               id TEXT PRIMARY KEY, task_kind TEXT NOT NULL, entity_type TEXT NOT NULL DEFAULT '',
               entity_id TEXT NOT NULL DEFAULT '', status TEXT NOT NULL,
               input_json TEXT NOT NULL DEFAULT '{}', result_json TEXT NOT NULL DEFAULT '{}',
               source_hash TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '',
               execution_mode TEXT NOT NULL DEFAULT 'native', idempotency_key TEXT NOT NULL DEFAULT '',
               result_interface TEXT NOT NULL DEFAULT 'inline_preview',
               notification_policy TEXT NOT NULL DEFAULT 'none',
               progress_completed INTEGER NOT NULL DEFAULT 0, progress_total INTEGER NOT NULL DEFAULT 1,
               attempt INTEGER NOT NULL DEFAULT 0, worker_id TEXT NOT NULL DEFAULT '',
               lease_token TEXT NOT NULL DEFAULT '', lease_expires_at TEXT, heartbeat_at TEXT,
               available_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
               error_code TEXT NOT NULL DEFAULT '', error_message TEXT NOT NULL DEFAULT '',
               created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, started_at TEXT, finished_at TEXT
             );
             INSERT INTO ai_jobs_v3(
               id,task_kind,entity_type,entity_id,status,input_json,result_json,source_hash,model,
               execution_mode,idempotency_key,result_interface,notification_policy,
               progress_completed,progress_total,attempt,worker_id,lease_token,lease_expires_at,
               heartbeat_at,available_at,error_code,error_message,created_at,started_at,finished_at
             )
             SELECT
               id,task_kind,entity_type,entity_id,status,input_json,result_json,source_hash,model,
               execution_mode,idempotency_key,result_interface,notification_policy,
               progress_completed,progress_total,attempt,worker_id,lease_token,lease_expires_at,
               heartbeat_at,available_at,error_code,error_message,created_at,started_at,finished_at
             FROM ai_jobs_v2;
             DROP TABLE ai_jobs_v2;
             ALTER TABLE ai_jobs_v3 RENAME TO ai_jobs_v2;",
        )
        .map_err(|error| error.to_string())
}

fn add_work_tracking(transaction: &Transaction<'_>) -> Result<(), String> {
    for (column, declaration) in [
        ("model", "TEXT NOT NULL DEFAULT ''"),
        ("source_revision", "TEXT NOT NULL DEFAULT ''"),
        ("context_scope", "TEXT NOT NULL DEFAULT ''"),
        ("retrieval_snapshot_hash", "TEXT NOT NULL DEFAULT ''"),
    ] {
        add_missing_column(transaction, "ai_runs", column, declaration)?;
    }
    if table_exists(transaction, "mcp_connections")? {
        add_missing_column(
            transaction,
            "mcp_connections",
            "allowed_topics_json",
            "TEXT NOT NULL DEFAULT '[]'",
        )?;
    }
    let schema = include_str!("work_tracking_schema.sql");
    let (tables, triggers) = schema
        .split_once("-- Existing Workbench mutations")
        .ok_or("Work-tracking schema marker is missing")?;
    transaction
        .execute_batch(tables)
        .map_err(|error| error.to_string())?;
    if table_exists(transaction, "problems")?
        && table_exists(transaction, "features")?
        && table_exists(transaction, "solution_progress_entries")?
    {
        transaction
            .execute_batch(&format!("-- Existing Workbench mutations{triggers}"))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn table_exists(connection: &Connection, table: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
            [table],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())
}

fn columns(connection: &Connection, table: &str) -> Result<Vec<String>, String> {
    connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get::<_, String>(1))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|error| error.to_string())
}

fn add_missing_column(
    connection: &Connection,
    table: &str,
    column: &str,
    declaration: &str,
) -> Result<(), String> {
    if !table_exists(connection, table)?
        || columns(connection, table)?
            .iter()
            .any(|item| item == column)
    {
        return Ok(());
    }
    connection
        .execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {declaration}"
        ))
        .map_err(|error| error.to_string())
}

fn migrate_native_localization(transaction: &Transaction<'_>) -> Result<(), String> {
    if !table_exists(transaction, "localized_content")?
        || !columns(transaction, "localized_content")?
            .iter()
            .any(|column| column == "fields_json")
    {
        return Ok(());
    }
    transaction
        .execute_batch(
            "ALTER TABLE localized_content RENAME TO localized_content_native_v0;
             CREATE TABLE localized_content (
               entity_type TEXT NOT NULL, entity_id TEXT NOT NULL, field_name TEXT NOT NULL,
               locale TEXT NOT NULL, value TEXT NOT NULL, origin TEXT NOT NULL DEFAULT 'ai',
               source_hash TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
               updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
               PRIMARY KEY(entity_type,entity_id,field_name,locale));",
        )
        .map_err(|error| error.to_string())?;
    let records = legacy_localization_rows(transaction)?;
    for (entity_type, entity_id, locale, raw, source_hash, created_at, updated_at) in records {
        let fields = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        for (field, value) in fields {
            if let Some(value) = value.as_str() {
                transaction.execute(
                    "INSERT INTO localized_content(entity_type,entity_id,field_name,locale,value,origin,source_hash,created_at,updated_at) VALUES (?,?,?,?,?,'ai',?,?,?)",
                    params![entity_type,entity_id,field,locale,value,source_hash,created_at,updated_at],
                ).map_err(|error| error.to_string())?;
            }
        }
    }
    transaction.execute_batch(
        "DROP TABLE localized_content_native_v0;
         CREATE INDEX IF NOT EXISTS idx_localized_content_entity ON localized_content(entity_type,entity_id,locale);",
    ).map_err(|error| error.to_string())
}

fn legacy_localization_rows(connection: &Connection) -> Result<Vec<LegacyLocalizationRow>, String> {
    let mut statement = connection
        .prepare(
            "SELECT entity_type,entity_id,locale,fields_json,source_hash,created_at,updated_at
             FROM localized_content_native_v0",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v19_adds_rebuildable_unit_index_without_rewriting_documents() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..18], 18).unwrap();
        connection.execute("INSERT INTO vault_documents(path,title,body,source_hash,modified_at) VALUES('Knowledge/legacy.md','Legacy','# Legacy','legacy-hash',7)", []).unwrap();
        connection.execute("INSERT INTO vault_document_embeddings(path,source_hash,dimensions,vector) VALUES('Knowledge/legacy.md','legacy-hash',1,x'00000000')", []).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(table_exists(&connection, "vault_search_units").unwrap());
        assert!(table_exists(&connection, "vault_search_unit_embeddings").unwrap());
        assert_eq!(
            connection
                .query_row(
                    "SELECT body FROM vault_documents WHERE path='Knowledge/legacy.md'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "# Legacy"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM vault_document_embeddings",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM vault_search_units", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn v19_rejects_an_incompatible_preexisting_unit_table() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..18], 18).unwrap();
        connection
            .execute_batch(
                "DROP TRIGGER vault_search_units_ai;
             DROP TRIGGER vault_search_units_ad;
             DROP TRIGGER vault_search_units_au;
             DROP TABLE vault_search_unit_embeddings;
             DROP TABLE vault_search_units_fts;
             DROP TABLE vault_search_units;
             CREATE TABLE vault_search_units(unit_id TEXT PRIMARY KEY);",
            )
            .unwrap();
        let error = apply(&mut connection).unwrap_err();
        assert!(error.contains("document_id"), "{error}");
        assert_eq!(schema_version(&connection).unwrap(), 18);
        assert!(!table_exists(&connection, "vault_search_unit_embeddings").unwrap());
    }

    #[test]
    fn v20_preserves_existing_sessions_and_reopens_idempotently() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..19], 19).unwrap();
        connection
            .execute("INSERT INTO captures(id,text) VALUES('c','source')", [])
            .unwrap();
        connection.execute("INSERT INTO refinement_sessions(id,capture_id,input_draft) VALUES('s','c','draft')",[]).unwrap();
        apply(&mut connection).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection
                .query_row(
                    "SELECT input_draft FROM refinement_sessions WHERE id='s'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "draft"
        );
        assert!(table_exists(&connection, "work_preview_versions").unwrap());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn populated_main_v13_to_v15_preserves_journey_and_manual_data() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("main-v13.sqlite3");
        let mut connection = Connection::open(&db).unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..13], 13).unwrap();
        drop(connection);

        let service = crate::application::task_service::TaskApplicationService::new(&db);
        let task = service
            .execute(
                "task.create",
                &json!({"operationId":"main-v13-task","inputText":"Original","title":"Main V13 Task"}),
            )
            .unwrap();
        let task_id = task["id"].as_str().unwrap();
        let log = service
            .execute(
                "task.work-log.create",
                &json!({"operationId":"main-v13-log","taskId":task_id,"expectedTaskRevision":1,"body":"Manual v13 log"}),
            )
            .unwrap();
        let log_id = log["id"].as_str().unwrap();
        service
            .execute(
                "work-log.comment.create",
                &json!({"operationId":"main-v13-comment","entryId":log_id,"body":"Manual v13 comment"}),
            )
            .unwrap();
        let graph = json!({"events":[{"id":"v13","title":"Preserved journey"}]});
        Connection::open(&db)
            .unwrap()
            .execute(
                "INSERT INTO task_journey_graphs(task_id,locale,source_hash,graph_json,model_status,model_error) VALUES(?,'en','main-v13-source',?,'generated','')",
                params![task_id, graph.to_string()],
            )
            .unwrap();

        let mut connection = Connection::open(&db).unwrap();
        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection
                .query_row(
                    "SELECT source_hash,graph_json FROM task_journey_graphs WHERE task_id=? AND locale='en'",
                    [task_id],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .unwrap(),
            ("main-v13-source".into(), graph.to_string())
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT body FROM task_work_log_entries WHERE id=?",
                    [log_id],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
            "Manual v13 log"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT body FROM task_work_log_comments WHERE entry_id=?",
                    [log_id],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
            "Manual v13 comment"
        );
        assert!(table_exists(&connection, "task_work_sessions").unwrap());
        assert!(table_exists(&connection, "task_execution_runtime").unwrap());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn populated_v14_to_v15_preserves_sessions_attachments_manual_logs_comments_and_ids() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("v14.sqlite3");
        let mut connection = Connection::open(&db).unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..14], 14).unwrap();
        drop(connection);
        let service = crate::application::task_service::TaskApplicationService::new(&db);
        let task = service
            .execute(
                "task.create",
                &json!({"operationId":"task-v14","inputText":"Original","title":"V14 Task"}),
            )
            .unwrap();
        let task_id = task["id"].as_str().unwrap();
        let session = service
            .execute(
                "task.work-session.create",
                &json!({"operationId":"session-v14","taskId":task_id,"title":"Stable session"}),
            )
            .unwrap();
        let session_id = session["id"].as_str().unwrap();
        let entry = service.execute("task.work-session.entry.create", &json!({"operationId":"entry-v14","taskId":task_id,"sessionId":session_id,"author":"user","kind":"note","body":"Stable note","attachment":{"name":"proof.txt","mediaType":"text/plain","data":"cHJvb2Y="}})).unwrap();
        let log = service.execute("task.work-log.create", &json!({"operationId":"log-v14","taskId":task_id,"expectedTaskRevision":1,"body":"Manual log body"})).unwrap();
        let log_id = log["id"].as_str().unwrap();
        service
            .execute(
                "work-log.comment.create",
                &json!({"operationId":"comment-v14","entryId":log_id,"body":"Manual comment"}),
            )
            .unwrap();
        let mut connection = Connection::open(&db).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection
                .query_row(
                    "SELECT id,title FROM task_work_sessions WHERE id=?",
                    [session_id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                )
                .unwrap(),
            (session_id.to_owned(), "Stable session".into())
        );
        assert_eq!(connection.query_row("SELECT id,body,json_extract(attachment_json,'$.name') FROM task_work_session_entries WHERE id=?",[entry["id"].as_str().unwrap()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).unwrap(),(entry["id"].as_str().unwrap().to_owned(),"Stable note".into(),"proof.txt".into()));
        assert_eq!(
            connection
                .query_row(
                    "SELECT body FROM task_work_log_entries WHERE id=?",
                    [log_id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "Manual log body"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT body FROM task_work_log_comments WHERE entry_id=?",
                    [log_id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "Manual comment"
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                    .get::<_, i64>(
                    0
                ))
                .unwrap(),
            0
        );
    }

    #[test]
    fn v15_failure_rolls_back_and_retries_without_losing_v14_rows() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("v14-retry.sqlite3");
        let mut connection = Connection::open(&db).unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..14], 14).unwrap();
        drop(connection);
        let service = crate::application::task_service::TaskApplicationService::new(&db);
        let task = service
            .execute(
                "task.create",
                &json!({"operationId":"retry-task","inputText":"Original","title":"Retry"}),
            )
            .unwrap();
        let task_id = task["id"].as_str().unwrap();
        let session = service
            .execute(
                "task.work-session.create",
                &json!({"operationId":"retry-session","taskId":task_id,"title":"Preserved"}),
            )
            .unwrap();
        let session_id = session["id"].as_str().unwrap();
        let mut connection = Connection::open(&db).unwrap();
        connection.execute_batch("CREATE TABLE task_execution_runtime(singleton INTEGER PRIMARY KEY,connection_generation INTEGER NOT NULL);").unwrap();
        assert!(apply(&mut connection).unwrap_err().contains("migration 15"));
        assert_eq!(schema_version(&connection).unwrap(), 14);
        assert!(!columns(&connection, "task_work_sessions")
            .unwrap()
            .contains(&"codex_thread_id".to_owned()));
        assert_eq!(
            connection
                .query_row(
                    "SELECT title FROM task_work_sessions WHERE id=?",
                    [session_id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "Preserved"
        );
        connection
            .execute_batch("DROP TABLE task_execution_runtime;")
            .unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection
                .query_row(
                    "SELECT title FROM task_work_sessions WHERE id=?",
                    [session_id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "Preserved"
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                    .get::<_, i64>(
                    0
                ))
                .unwrap(),
            0
        );
    }

    #[test]
    fn input_images_upgrade_preserves_existing_captures_and_messages() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..10], 10).unwrap();
        connection.execute_batch("INSERT INTO captures(id,text) VALUES('capture-image-upgrade','Original');
            INSERT INTO refinement_sessions(id,capture_id) VALUES('session-image-upgrade','capture-image-upgrade');
            INSERT INTO refinement_messages(id,session_id,role,content,created_at) VALUES('message-image-upgrade','session-image-upgrade','user','Existing message','2026-01-01');").unwrap();
        apply(&mut connection).unwrap();
        connection.execute("INSERT INTO input_images(capture_id,name,media_type,data) VALUES('capture-image-upgrade','shot.png','image/png','bytes')", []).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(
            connection
                .query_row(
                    "SELECT content FROM refinement_messages WHERE id='message-image-upgrade'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "Existing message"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT text FROM captures WHERE id='capture-image-upgrade'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "Original"
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM input_images", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert!(connection.execute("INSERT INTO input_images(name,media_type,data) VALUES('orphan','image/png','bytes')", []).is_err());
    }

    #[test]
    fn multiple_images_upgrade_preserves_old_images_and_allows_ordered_additions() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..11], 11).unwrap();
        connection.execute_batch("INSERT INTO captures(id,text) VALUES('multi','Original');
            INSERT INTO refinement_sessions(id,capture_id) VALUES('multi-session','multi');
            INSERT INTO refinement_messages(id,session_id,role,content,created_at) VALUES('multi-message','multi-session','user','Existing','2026-01-01');
            INSERT INTO input_images(capture_id,name,media_type,data) VALUES('multi','old.png','image/png','bytes');
            INSERT INTO input_images(message_id,name,media_type,data) VALUES('multi-message','old.png','image/png','bytes');").unwrap();
        apply(&mut connection).unwrap();
        connection.execute_batch("INSERT INTO input_images(capture_id,name,media_type,data) VALUES('multi','new.png','image/png','new');
            INSERT INTO input_images(message_id,name,media_type,data) VALUES('multi-message','new.png','image/png','new');").unwrap();
        apply(&mut connection).unwrap();
        for (capture, id) in [(true, "multi"), (false, "multi-message")] {
            let images =
                crate::adapters::sqlite::input_images::get_all(&connection, capture, id).unwrap();
            assert_eq!(images.len(), 2);
            assert_eq!(images[0]["name"], "old.png");
            assert_eq!(images[0]["data"], "bytes");
            assert_eq!(images[1]["name"], "new.png");
        }
        assert!(connection.execute("INSERT INTO input_images(name,media_type,data) VALUES('orphan','image/png','bytes')", []).is_err());
    }

    #[test]
    fn fresh_database_reaches_current_version() {
        let mut connection = Connection::open_in_memory().unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(table_exists(&connection, "captures").unwrap());
    }

    #[test]
    fn legacy_database_migrates_data_and_known_columns() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE problems(id TEXT PRIMARY KEY);
                 CREATE TABLE features(id TEXT PRIMARY KEY);
                 CREATE TABLE completion_playbooks(problem_id TEXT PRIMARY KEY,path TEXT NOT NULL,source_hash TEXT NOT NULL);
                 CREATE TABLE importance_assessments(id TEXT PRIMARY KEY);
                 CREATE TABLE provider_settings(id INTEGER PRIMARY KEY,base_url TEXT NOT NULL,model TEXT NOT NULL);
                 CREATE TABLE localized_content(
                   entity_type TEXT NOT NULL,entity_id TEXT NOT NULL,locale TEXT NOT NULL,
                   fields_json TEXT NOT NULL,source_hash TEXT NOT NULL DEFAULT '',
                   created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                   updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                   PRIMARY KEY(entity_type,entity_id,locale));
                 INSERT INTO localized_content(entity_type,entity_id,locale,fields_json)
                   VALUES ('captures','legacy','ko','{\"text\":\"기존 데이터\"}');",
            )
            .unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        for (table, column) in [
            ("problems", "detail"),
            ("features", "validation_criteria"),
            ("completion_playbooks", "lineage_snapshot_id"),
            ("importance_assessments", "created_at"),
            ("provider_settings", "advanced_model"),
            ("provider_settings", "async_worker_count"),
        ] {
            assert!(columns(&connection, table)
                .unwrap()
                .contains(&column.into()));
        }
        assert_eq!(
            connection
                .query_row(
                    "SELECT value FROM localized_content WHERE entity_type='captures' AND entity_id='legacy' AND field_name='text' AND locale='ko'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
            "기존 데이터"
        );
    }

    #[test]
    fn applying_migrations_again_preserves_existing_data() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply(&mut connection).unwrap();
        connection
            .execute("INSERT INTO captures(id,text) VALUES ('one','Keep me')", [])
            .unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(
            connection
                .query_row("SELECT text FROM captures WHERE id='one'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap(),
            "Keep me"
        );
    }

    #[test]
    fn schema_eight_preserves_rich_legacy_records_and_is_idempotent() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..7], 7).unwrap();
        connection.execute_batch("INSERT INTO captures(id,text,created_at) VALUES('c1','solution already stated','2026-01-01');
          INSERT INTO problems(id,capture_id,statement,detail,state,created_at) VALUES('p1','c1','Problem','Detail','completed','2026-01-02');
          INSERT INTO problems(id,capture_id,statement,detail,state,created_at) VALUES('orphan-problem',NULL,'Unassigned','Detail','draft','2026-01-02');
          INSERT INTO features(id,problem_id,title,outcome,non_goals,validation_criteria,state,created_at) VALUES('f1','p1','Task title','Outcome','No scope creep','Evidence exists','archived','2026-01-03');
          INSERT INTO solution_progress_entries(id,feature_id,body,image_data,image_media_type,image_summary,created_at) VALUES('e1','f1','work','aGVsbG8=','image/png','screen','2026-01-04');
          INSERT INTO solution_progress_comments(id,entry_id,body,created_at) VALUES('comment1','e1','note','2026-01-05');
          INSERT INTO solution_checklist_items(id,feature_id,body,checked,created_at,updated_at) VALUES('check1','f1','verified',1,'2026-01-05','2026-01-06');
          INSERT INTO completions(id,feature_id,evidence,report,created_at) VALUES('complete1','f1','evidence','report','2026-01-07');
          INSERT INTO approvals(id,entity_type,entity_id,action,created_at) VALUES('approval1','features','f1','approve','2026-01-03');
          INSERT INTO conflict_reports(id,feature_id,state,citation,created_at) VALUES('report1','f1','conflicted','Doc.md','2026-01-04');
          INSERT INTO lineage_snapshots(id,feature_id,version,schema_version,source_hash,status,document_json,created_at) VALUES('lineage1','f1',1,1,'hash','ready','{}','2026-01-07');
          INSERT INTO localized_content(entity_type,entity_id,field_name,locale,value,origin,source_hash,created_at,updated_at) VALUES('features','f1','title','ko','작업','user','lh','2026-01-03','2026-01-03');
          INSERT INTO workbench_category_overrides(entity_type,entity_id,category) VALUES('features','f1','Delivery');
          INSERT INTO workbench_priority_overrides(entity_type,entity_id,manual_priority) VALUES('features','f1',7);
          INSERT INTO deleted_entities(entity_type,entity_id,deleted_at) VALUES('features','f1','2026-01-08');").unwrap();

        apply(&mut connection).unwrap();
        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        let task: (String, String, Option<String>) = connection
            .query_row(
                "SELECT state,category,archived_at FROM tasks WHERE id='f1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(task.0, "completed");
        assert_eq!(task.1, "Delivery");
        assert!(task.2.is_some());
        assert_eq!(
            connection
                .query_row(
                    "SELECT image_data FROM task_work_log_entries WHERE id='e1'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "aGVsbG8="
        );
        assert_eq!(connection.query_row("SELECT count(*) FROM legacy_task_migration_records WHERE source_id IN ('report1','lineage1')",[],|row|row.get::<_,i64>(0)).unwrap(),2);
        assert_eq!(connection.query_row("SELECT value FROM localized_content WHERE entity_type='tasks' AND entity_id='f1' AND field_name='title' AND locale='ko'",[],|row|row.get::<_,String>(0)).unwrap(),"작업");
        assert_eq!(connection.query_row("SELECT problem_id FROM refinement_items WHERE id='legacy-problem-orphan-problem'",[],|row|row.get::<_,String>(0)).unwrap(),"orphan-problem");
        connection.execute("INSERT INTO problems(id,capture_id,statement,created_at,current_revision) VALUES('p2','c1','Second independent problem','2026-01-09',1)",[]).unwrap();
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM problems WHERE capture_id='c1'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            2
        );
    }

    #[test]
    fn invalid_schema_eight_mapping_rolls_back_every_table_and_version() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..7], 7).unwrap();
        connection.execute_batch("INSERT INTO captures(id,text,created_at) VALUES('c1','x','2026-01-01');
          INSERT INTO problems(id,capture_id,statement,state,created_at) VALUES('p1','c1','P','draft','2026-01-01');
          INSERT INTO features(id,problem_id,title,outcome,state,created_at) VALUES('bad','p1','Bad','Bad','unknown-state','2026-01-01');").unwrap();
        let error = apply(&mut connection).unwrap_err();
        assert!(error.contains("unknown legacy feature state"));
        assert_eq!(schema_version(&connection).unwrap(), 7);
        assert!(!table_exists(&connection, "tasks").unwrap());
        assert_eq!(
            connection
                .query_row("SELECT state FROM features WHERE id='bad'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap(),
            "unknown-state"
        );
    }

    #[test]
    fn large_attachment_fixture_preserves_every_id_and_byte() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..7], 7).unwrap();
        connection.execute_batch("INSERT INTO captures(id,text,created_at) VALUES('large-capture','large','2026-01-01'); INSERT INTO problems(id,capture_id,statement,state,created_at) VALUES('large-problem','large-capture','Large','draft','2026-01-01');").unwrap();
        let image = "A".repeat(32 * 1024);
        let transaction = connection.transaction().unwrap();
        for index in 0..128 {
            let feature = format!("large-task-{index}");
            let entry = format!("large-entry-{index}");
            transaction.execute("INSERT INTO features(id,problem_id,title,outcome,state,created_at) VALUES(?,'large-problem',?,'outcome','proposed','2026-01-02')",params![feature,feature]).unwrap();
            transaction.execute("INSERT INTO solution_progress_entries(id,feature_id,body,image_data,image_media_type,image_summary,created_at) VALUES(?,?,?,?,'image/png','large','2026-01-03')",params![entry,feature,format!("body-{index}"),image]).unwrap();
        }
        transaction.commit().unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM tasks WHERE id LIKE 'large-task-%'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            128
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM task_attachments WHERE length(data)=32768",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            128
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM task_work_log_entries WHERE image_data<>?",
                    [image],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
    }

    #[test]
    fn database_at_previous_version_advances_without_data_loss() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..1], 1).unwrap();
        connection
            .execute(
                "INSERT INTO captures(id,text) VALUES ('v1','Version one')",
                [],
            )
            .unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection
                .query_row("SELECT text FROM captures WHERE id='v1'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap(),
            "Version one"
        );
    }

    #[test]
    fn populated_v15_to_v16_preserves_jobs_and_adds_foundation_metadata() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..15], 15).unwrap();
        connection.execute(
            "INSERT INTO ai_jobs_v2(id,task_kind,entity_type,entity_id,status,input_json,idempotency_key,result_json)
             VALUES('v15-job','completion_report','tasks','task-1','completed','{}','v15-key','{\"report\":true}')",
            [],
        ).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection.query_row(
                "SELECT status,result_json,prompt_id,prompt_version,source_revision,execution_outcome,application_disposition
                 FROM ai_jobs_v2 WHERE id='v15-job'", [],
                |row| Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,i64>(3)?,row.get::<_,String>(4)?,row.get::<_,String>(5)?,row.get::<_,String>(6)?)),
            ).unwrap(),
            ("completed".into(),"{\"report\":true}".into(),"".into(),0,"".into(),"pending".into(),"pending".into())
        );
        assert!(table_exists(&connection, "workflow_version_provenance").unwrap());
        assert!(table_exists(&connection, "workflow_document_references").unwrap());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn v17_baselines_existing_capture_source_without_enabling_backfill() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..16], 16).unwrap();
        connection.execute_batch(
            "INSERT INTO captures(id,text,created_at) VALUES('legacy-capture','Original raw text','2026-09-01');
             INSERT INTO input_images(capture_id,name,media_type,data)
               VALUES('legacy-capture','one.png','image/png','first-bytes'),
                     ('legacy-capture','two.jpg','image/jpeg','second-bytes');",
        ).unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        let head = connection
            .query_row(
                "SELECT source_revision,current_revision,context_revision,source_hash,
                    initial_distillation_eligible,logical_operation_id,last_user_activity_at
             FROM capture_source_heads WHERE capture_id='legacy-capture'",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            (
                head.0,
                head.1,
                head.2,
                head.4,
                head.5.as_str(),
                head.6.as_str()
            ),
            (1, 1, 0, 0, "", "2026-09-01")
        );
        assert!(head.3.starts_with("sha256:"));
        assert_eq!(connection.query_row(
            "SELECT authored_text FROM capture_source_snapshots WHERE capture_id='legacy-capture' AND source_revision=1",
            [], |row| row.get::<_,String>(0)).unwrap(), "Original raw text");
        let images = connection
            .prepare(
                "SELECT image_index,name,media_type,data FROM capture_source_images
             WHERE capture_id='legacy-capture' ORDER BY image_index",
            )
            .unwrap()
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            images,
            vec![
                (
                    0,
                    "one.png".into(),
                    "image/png".into(),
                    "first-bytes".into()
                ),
                (
                    1,
                    "two.jpg".into(),
                    "image/jpeg".into(),
                    "second-bytes".into()
                ),
            ]
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM ai_jobs_v2 WHERE task_kind='capture_distillation'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn v17_distillation_tables_require_owned_source_and_job_provenance() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply(&mut connection).unwrap();
        connection
            .execute(
                "INSERT INTO captures(id,text) VALUES('new-capture','raw')",
                [],
            )
            .unwrap();
        connection.execute("INSERT INTO capture_source_heads(capture_id,source_hash,initial_distillation_eligible,logical_operation_id) VALUES('new-capture','sha256:source',1,'capture-distillation:new-capture')", []).unwrap();
        connection.execute("INSERT INTO capture_source_snapshots(capture_id,source_revision,authored_text,source_hash) VALUES('new-capture',1,'raw','sha256:source')", []).unwrap();
        connection.execute("INSERT INTO ai_jobs_v2(id,task_kind,entity_type,entity_id,status,prompt_id,prompt_version,source_revision) VALUES('job-1','capture_distillation','captures','new-capture','completed','capture_distillation',1,'new-capture:source:1:sha256:source')", []).unwrap();
        connection.execute("INSERT INTO capture_distillations(capture_id,result_revision,source_revision,bound_current_revision,source_hash,title,content,locale,job_id) VALUES('new-capture',1,1,1,'sha256:source','Title','Content','en','job-1')", []).unwrap();
        assert!(connection.execute("INSERT INTO capture_source_images(capture_id,source_revision,image_index,name,media_type,content_hash,data) VALUES('missing',1,0,'x.png','image/png','sha256:x','bytes')", []).is_err());
        assert!(connection.execute("INSERT INTO capture_distillation_proposals(id,capture_id,job_id,source_revision,bound_current_revision,source_hash,title,content,locale) VALUES('proposal','new-capture','missing-job',1,2,'sha256:source','Title','Content','en')", []).is_err());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn v18_adds_distillation_projection_tables_without_changing_source_records() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..17], 17).unwrap();
        connection
            .execute(
                "INSERT INTO captures(id,text,created_at) VALUES('capture','raw','2026-09-01')",
                [],
            )
            .unwrap();
        connection.execute("INSERT INTO tasks(id,origin_capture_id,created_at,last_user_activity_at) VALUES('task','capture','2026-09-01','2026-09-01')", []).unwrap();
        connection.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('log','task','manual body','2026-09-02')", []).unwrap();
        connection.execute("INSERT INTO task_decisions(id,task_id,task_revision,kind,payload_json,operation_id,created_at) VALUES('decision','task',1,'choice','{\"option\":\"A\"}','decision-op','2026-09-03')", []).unwrap();
        connection.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at) VALUES('completion','task',1,'verified evidence','report','completion-op','2026-09-04')", []).unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        for table in [
            "task_distillation_revisions",
            "task_distillation_current",
            "task_distillation_nodes",
            "task_distillation_node_history",
            "task_distillation_relationships",
            "task_distillation_redirects",
            "task_distillation_topics",
            "task_distillation_completion_snapshots",
            "task_distillation_dependencies",
        ] {
            assert!(table_exists(&connection, table).unwrap(), "missing {table}");
        }
        assert_eq!(
            connection
                .query_row(
                    "SELECT body FROM task_work_log_entries WHERE id='log'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "manual body"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT payload_json FROM task_decisions WHERE id='decision'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "{\"option\":\"A\"}"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT evidence FROM task_completions WHERE id='completion'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "verified evidence"
        );
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn v18_projection_schema_enforces_current_revision_and_keeps_history() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply(&mut connection).unwrap();
        connection
            .execute("INSERT INTO captures(id,text) VALUES('capture','raw')", [])
            .unwrap();
        connection.execute("INSERT INTO tasks(id,origin_capture_id,created_at,last_user_activity_at) VALUES('task','capture',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)", []).unwrap();
        connection.execute("INSERT INTO task_distillation_revisions(owner_type,owner_id,revision,task_id,source_set_hash,prompt_id,prompt_version,rules_version,result_schema_version,locale,result_json,freshness,job_id) VALUES('task_journey','task',1,'task','sha256:a','task_journey_increment',1,'rules','schema','en','{}','current','job')", []).unwrap();
        connection.execute("INSERT INTO task_distillation_current(owner_type,owner_id,revision,source_set_hash,freshness) VALUES('task_journey','task',1,'sha256:a','current')", []).unwrap();
        assert!(connection.execute("UPDATE task_distillation_current SET revision=2 WHERE owner_type='task_journey' AND owner_id='task'", []).is_err());
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM task_distillation_revisions",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
    }

    #[test]
    fn legacy_ai_job_schema_gains_safe_defaults_without_losing_history() {
        let mut connection = Connection::open_in_memory().unwrap();
        // Model a complete version-2 database before replacing its legacy job table.
        apply_plan(&mut connection, &MIGRATIONS[..2], 2).unwrap();
        connection.execute_batch("DROP TABLE ai_jobs_v2;").unwrap();
        connection
            .execute_batch(
                "CREATE TABLE ai_jobs_v2 (
                   id TEXT PRIMARY KEY, task_kind TEXT NOT NULL, entity_type TEXT NOT NULL DEFAULT '',
                   entity_id TEXT NOT NULL DEFAULT '', status TEXT NOT NULL,
                   input_json TEXT NOT NULL DEFAULT '{}', result_json TEXT NOT NULL DEFAULT '{}',
                   source_hash TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '',
                   execution_mode TEXT NOT NULL, idempotency_key TEXT NOT NULL DEFAULT '',
                   result_interface TEXT NOT NULL DEFAULT 'none',
                   notification_policy TEXT NOT NULL DEFAULT 'none',
                   progress_completed INTEGER NOT NULL DEFAULT 0, progress_total INTEGER NOT NULL DEFAULT 0,
                   attempt INTEGER NOT NULL DEFAULT 0, worker_id TEXT NOT NULL DEFAULT '',
                   lease_token TEXT NOT NULL DEFAULT '', lease_expires_at TEXT, heartbeat_at TEXT,
                   available_at TEXT NOT NULL, error_code TEXT NOT NULL DEFAULT '',
                   error_message TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
                   started_at TEXT, finished_at TEXT
                 );
                 INSERT INTO ai_jobs_v2(
                   id,task_kind,status,execution_mode,available_at,created_at
                 ) VALUES ('legacy','workflow_draft','completed','asynchronous','before','before');
                 PRAGMA user_version=2;",
            )
            .unwrap();

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            connection
                .query_row(
                    "SELECT execution_mode,available_at,created_at FROM ai_jobs_v2 WHERE id='legacy'",
                    [],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?)),
                )
                .unwrap(),
            ("asynchronous".into(), "before".into(), "before".into())
        );
        connection
            .execute(
                "INSERT INTO ai_jobs_v2(id,task_kind,status) VALUES ('new','workflow_draft','queued')",
                [],
            )
            .unwrap();
        assert_eq!(
            connection
                .query_row(
                    "SELECT execution_mode,result_interface,progress_total FROM ai_jobs_v2 WHERE id='new'",
                    [],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?)),
                )
                .unwrap(),
            ("native".into(), "inline_preview".into(), 1)
        );
    }

    #[test]
    fn newer_database_is_rejected_without_downgrading() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();

        let error = apply(&mut connection).unwrap_err();

        assert!(error.contains("newer than supported"));
        assert_eq!(schema_version(&connection).unwrap(), 99);
    }

    #[test]
    fn work_tracking_database_advances_to_bound_reviews() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..4], 4).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), 4);

        apply(&mut connection).unwrap();

        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(table_exists(&connection, "work_tracking_reviews").unwrap());
    }

    #[test]
    fn failed_migration_rolls_back_schema_and_version() {
        fn fail_after_write(transaction: &Transaction<'_>) -> Result<(), String> {
            transaction
                .execute_batch("CREATE TABLE incomplete(id INTEGER);")
                .map_err(|error| error.to_string())?;
            Err("intentional failure".into())
        }
        let plan = [Migration {
            version: 1,
            name: "failing test migration",
            run: fail_after_write,
        }];
        let mut connection = Connection::open_in_memory().unwrap();

        let error = apply_plan(&mut connection, &plan, 1).unwrap_err();

        assert!(error.contains("migration 1"));
        assert!(!table_exists(&connection, "incomplete").unwrap());
        assert_eq!(schema_version(&connection).unwrap(), 0);
    }
    #[test]
    fn knowledge_migration_preserves_legacy_draft_bytes_hash_and_publication() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_plan(&mut connection, &MIGRATIONS[..20], 20).unwrap();
        connection
            .execute("INSERT INTO captures(id,text) VALUES('capture','raw')", [])
            .unwrap();
        connection.execute("INSERT INTO tasks(id,origin_capture_id,current_revision,state,created_at,last_user_activity_at) VALUES('task','capture',1,'completed','2026-01-01','2026-01-01')",[]).unwrap();
        connection.execute("INSERT INTO task_revisions(task_id,revision,title,detail,outcome,scope,non_goals,validation_criteria,content_hash,created_at) VALUES('task',1,'Title','','','','','','task-hash','2026-01-01')",[]).unwrap();
        connection.execute("INSERT INTO task_knowledge_drafts(task_id,revision,task_revision,completion_id,body_markdown,content_hash,lineage_json,state,path,published_hash,model_status,model_error,created_at,updated_at) VALUES('task',1,1,'completion','# Exact body','body-hash','{}','published','Knowledge/title.md','file-hash','enhanced','','2026-01-02','2026-01-02')",[]).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(connection.query_row("SELECT body_markdown||':'||content_hash FROM knowledge_draft_versions WHERE task_id='task' AND revision=1",[],|row|row.get::<_,String>(0)).unwrap(),"# Exact body:body-hash");
        assert_eq!(connection.query_row("SELECT published_revision||':'||publication_path||':'||publication_content_hash FROM knowledge_pointers WHERE task_id='task'",[],|row|row.get::<_,String>(0)).unwrap(),"1:Knowledge/title.md:file-hash");
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(
            connection
                .pragma_query_value(None, "foreign_keys", |row| row.get::<_, i64>(0))
                .unwrap()
                != 0
        );
    }

    #[test]
    fn archive_migration_preserves_v21_rows_and_rolls_back_atomically() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_plan(&mut c, &MIGRATIONS[..21], 21).unwrap();
        c.execute("INSERT INTO tasks(id,current_revision,state,created_at,last_user_activity_at) VALUES('legacy',1,'completed','2026-01-01','2026-01-01')",[]).unwrap();
        c.execute("INSERT INTO knowledge_pointers(task_id,publication_document_id,publication_path,publication_content_hash) VALUES('legacy','stable','Knowledge/Exact.md','exact-hash')",[]).unwrap();
        apply(&mut c).unwrap();
        apply(&mut c).unwrap();
        assert_eq!(schema_version(&c).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(c.query_row("SELECT publication_path||':'||publication_content_hash FROM knowledge_pointers WHERE task_id='legacy'",[],|r|r.get::<_,String>(0)).unwrap(),"Knowledge/Exact.md:exact-hash");
        assert_eq!(
            c.query_row("SELECT count(*) FROM knowledge_archive_current", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap(),
            0
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
        let mut failed = Connection::open_in_memory().unwrap();
        apply_plan(&mut failed, &MIGRATIONS[..21], 21).unwrap();
        failed
            .execute("CREATE TABLE knowledge_archive_steps(dummy INTEGER)", [])
            .unwrap();
        assert!(apply(&mut failed).is_err());
        assert_eq!(schema_version(&failed).unwrap(), 21);
        assert!(!table_exists(&failed, "knowledge_archive_proposals").unwrap());
    }

    #[test]
    fn review_notes_upgrade_preserves_v22_bytes_and_is_atomic() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_plan(&mut c, &MIGRATIONS[..22], 22).unwrap();
        c.execute("INSERT INTO tasks(id,current_revision,state,created_at,last_user_activity_at) VALUES('task',1,'completed','before','before')",[]).unwrap();
        c.execute("INSERT INTO knowledge_applicability(id,summary,representative_questions_json,helps_with_json,conditions_json,exclusions_json) VALUES('a','','[]','[]','[]','[]')",[]).unwrap();
        c.execute("INSERT INTO knowledge_draft_versions(task_id,revision,derivation_kind,article_type,title,body_markdown,content_hash,applicability_id,result_json,quality_state,model_status) VALUES('task',1,'legacy','concept','Exact title','# Exact bytes','exact-hash','a','{}','blocked_unsupported','legacy')",[]).unwrap();
        apply(&mut c).unwrap();
        apply(&mut c).unwrap();
        assert_eq!(c.query_row("SELECT title||':'||body_markdown||':'||content_hash||':'||quality_state FROM knowledge_draft_versions",[],|r|r.get::<_,String>(0)).unwrap(),"Exact title:# Exact bytes:exact-hash:blocked_unsupported");
        assert_eq!(schema_version(&c).unwrap(), CURRENT_SCHEMA_VERSION);
        c.execute("INSERT INTO knowledge_review_notes(id,task_id,knowledge_revision,content_hash,body,request_hash) VALUES('note','task',1,'exact-hash','User reviewed source','request')",[]).unwrap();
        assert!(c.execute("INSERT INTO knowledge_review_notes(id,task_id,knowledge_revision,content_hash,body,request_hash) VALUES('bad','task',2,'hash','Unknown version','request')",[]).is_err());
        assert_eq!(
            c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
        let mut failed = Connection::open_in_memory().unwrap();
        apply_plan(&mut failed, &MIGRATIONS[..22], 22).unwrap();
        failed
            .execute("CREATE TABLE knowledge_review_notes(dummy INTEGER)", [])
            .unwrap();
        assert!(apply(&mut failed).is_err());
        assert_eq!(schema_version(&failed).unwrap(), 22);
        assert_eq!(failed.query_row("SELECT count(*) FROM sqlite_master WHERE type='index' AND name='knowledge_review_notes_version'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }

    #[test]
    fn task_hold_upgrade_preserves_identity_children_and_rolls_back() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_plan(&mut c, &MIGRATIONS[..23], 23).unwrap();
        c.execute(
            "INSERT INTO captures(id,text) VALUES('c','Exact capture')",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO tasks(id,origin_capture_id,state,created_at,last_user_activity_at,started_at,reopened_at) VALUES('t','c','in_progress','created','activity','first-start','reopened')",[]).unwrap();
        c.execute("INSERT INTO task_revisions(task_id,revision,title,detail,content_hash,created_at) VALUES('t',1,'Exact title','Exact bytes','hash','created')",[]).unwrap();
        c.execute("INSERT INTO task_work_sessions(id,task_id,title,created_at,updated_at) VALUES('s','t','Existing session','created','updated')",[]).unwrap();
        c.execute("INSERT INTO task_readiness_decisions(id,task_id,task_revision,field_key,status,reason,operation_id,created_at) VALUES('r','t',1,'scope','not_applicable','Exact reason','op','created')",[]).unwrap();
        apply(&mut c).unwrap();
        apply(&mut c).unwrap();
        assert_eq!(c.query_row("SELECT origin_capture_id||':'||started_at||':'||reopened_at||':'||execution_backlog FROM tasks",[],|r|r.get::<_,String>(0)).unwrap(),"c:first-start:reopened:0");
        assert_eq!(
            c.query_row(
                "SELECT title||':'||detail||':'||content_hash FROM task_revisions",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "Exact title:Exact bytes:hash"
        );
        c.execute("UPDATE tasks SET state='on_hold' WHERE id='t'", [])
            .unwrap();
        assert_eq!(
            c.query_row("SELECT task_id FROM task_work_sessions", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "t"
        );
        assert_eq!(
            c.query_row("SELECT reason FROM task_readiness_decisions", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "Exact reason"
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
        assert!(c.execute("UPDATE tasks SET state='unknown'", []).is_err());
        assert!(c.execute("INSERT INTO task_work_sessions(id,task_id,title,created_at,updated_at) VALUES('bad','missing','','','')",[]).is_err());
        let mut failed = Connection::open_in_memory().unwrap();
        apply_plan(&mut failed, &MIGRATIONS[..23], 23).unwrap();
        failed
            .execute("CREATE TABLE task_state_transitions(dummy INTEGER)", [])
            .unwrap();
        assert!(apply(&mut failed).is_err());
        assert_eq!(schema_version(&failed).unwrap(), 23);
        assert!(!columns(&failed, "tasks")
            .unwrap()
            .contains(&"execution_backlog".into()));
        assert_eq!(
            failed
                .pragma_query_value(None, "foreign_keys", |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn knowledge_migration_is_idempotent_through_apply() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply(&mut connection).unwrap();
        apply(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(table_exists(&connection, "knowledge_evidence_snapshots").unwrap());
        assert!(table_exists(&connection, "knowledge_idea_revisions").unwrap());
    }
}

fn add_task_hierarchy(tx: &Transaction<'_>) -> Result<(), String> {
    if !table_exists(tx, "tasks")? {
        return Ok(());
    }
    tx.execute_batch(include_str!("task_hierarchy_schema.sql"))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[test]
fn session_queue_upgrade_preserves_v25_history_and_rolls_back_atomically() {
    let mut c = Connection::open_in_memory().unwrap();
    apply_plan(&mut c, &MIGRATIONS[..25], 25).unwrap();
    c.execute("INSERT INTO tasks(id,state,created_at,last_user_activity_at) VALUES('task','in_progress','created','activity')",[]).unwrap();
    c.execute("INSERT INTO task_work_sessions(id,task_id,title,created_at,updated_at,effective_settings_revision) VALUES('session','task','Legacy title','created','updated','old-preparation')",[]).unwrap();
    c.execute("INSERT INTO task_work_session_entries(id,session_id,author,kind,body,created_at) VALUES('entry','session','user','note','Saved evidence','created')",[]).unwrap();
    apply(&mut c).unwrap();
    assert_eq!(
        c.query_row(
            "SELECT title FROM task_work_sessions WHERE id='session'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "Legacy title"
    );
    assert_eq!(
        c.query_row("SELECT body FROM task_work_session_entries", [], |r| r
            .get::<_, String>(
            0
        ))
        .unwrap(),
        "Saved evidence"
    );
    assert!(c
        .query_row("SELECT reasoning_effort FROM task_work_sessions", [], |r| r
            .get::<_, Option<String>>(0))
        .unwrap()
        .is_none());
    assert!(c
        .query_row(
            "SELECT effective_settings_revision FROM task_work_sessions",
            [],
            |r| r.get::<_, Option<String>>(0)
        )
        .unwrap()
        .is_none());
    assert_eq!(
        c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
            .get::<_, i64>(
            0
        ))
        .unwrap(),
        0
    );
    apply(&mut c).unwrap();
    let mut failed = Connection::open_in_memory().unwrap();
    apply_plan(&mut failed, &MIGRATIONS[..25], 25).unwrap();
    failed
        .execute("CREATE TABLE task_session_queue_items(dummy INTEGER)", [])
        .unwrap();
    assert!(apply(&mut failed).is_err());
    assert_eq!(schema_version(&failed).unwrap(), 25);
    assert_eq!(failed.query_row("SELECT count(*) FROM pragma_table_info('task_work_sessions') WHERE name='reasoning_effort'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
}

#[cfg(test)]
mod initial_context_upgrade_tests {
    use super::*;
    #[test]
    fn initial_context_v27_is_additive_repeatable_and_atomic() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_plan(&mut c, &MIGRATIONS[..26], 26).unwrap();
        c.execute_batch("INSERT INTO tasks(id,current_revision,state,created_at,last_user_activity_at) VALUES('task',1,'in_progress','before','before'); INSERT INTO task_work_sessions(id,task_id,title,created_at,updated_at) VALUES('session','task','Exact historical title','before','before');").unwrap();
        c.execute_batch("INSERT INTO task_work_session_entries(id,session_id,author,kind,body,created_at) VALUES('entry','session','user','note','Exact request','before'); INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('log','task','Exact original bytes','before'); INSERT INTO task_work_session_runs(id,task_id,session_id,submission_key,payload_hash,instruction,user_entry_id,work_log_entry_id,model,workspace_path,context_hash,status,final_report,created_at,updated_at) VALUES('run','task','session','operation','hash','Exact request','entry','log','model','/project','context','succeeded','Exact stored report','before','before');").unwrap();
        apply(&mut c).unwrap();
        apply(&mut c).unwrap();
        assert_eq!(schema_version(&c).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(
            c.query_row(
                "SELECT final_report FROM task_work_session_runs WHERE id='run'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "Exact stored report"
        );
        assert!(c
            .query_row(
                "SELECT initial_context_json FROM task_work_session_runs WHERE id='run'",
                [],
                |r| r.get::<_, Option<String>>(0)
            )
            .unwrap()
            .is_none());
        assert_eq!(
            c.query_row(
                "SELECT title FROM task_work_sessions WHERE id='session'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "Exact historical title"
        );
        assert!(columns(&c, "task_work_session_runs")
            .unwrap()
            .contains(&"initial_context_json".into()));
        assert_eq!(
            c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
        let mut failed = Connection::open_in_memory().unwrap();
        apply_plan(&mut failed, &MIGRATIONS[..26], 26).unwrap();
        failed
            .execute_batch(
                "ALTER TABLE task_work_session_runs ADD COLUMN initial_context_json TEXT;",
            )
            .unwrap();
        assert!(apply(&mut failed).is_err());
        assert_eq!(schema_version(&failed).unwrap(), 26);
    }
}

#[cfg(test)]
mod publication_choices_upgrade_tests {
    use super::*;
    #[test]
    fn publication_choices_upgrade_preserves_existing_tasks_without_optout() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_plan(&mut c, &MIGRATIONS[..27], 27).unwrap();
        c.execute_batch("INSERT INTO tasks(id,current_revision,state,created_at,last_user_activity_at) VALUES('original',1,'completed','before','before');").unwrap();
        apply(&mut c).unwrap();
        apply(&mut c).unwrap();
        assert_eq!(
            c.query_row("SELECT state FROM tasks WHERE id='original'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "completed"
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM task_publication_choices", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
        let mut failed = Connection::open_in_memory().unwrap();
        apply_plan(&mut failed, &MIGRATIONS[..27], 27).unwrap();
        failed
            .execute_batch("CREATE TABLE task_publication_choices(conflicting TEXT);")
            .unwrap();
        assert!(apply(&mut failed).is_err());
        assert_eq!(schema_version(&failed).unwrap(), 27);
    }
}
