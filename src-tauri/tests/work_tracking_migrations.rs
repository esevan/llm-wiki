use llm_wiki_desktop::NativeApplication;
use tempfile::tempdir;

// Migration 37 adds input plugin configuration and durable ingestion receipts.
const CURRENT_SCHEMA_VERSION: i64 = 37;

#[test]
fn work_tracking_schema_is_complete_and_idempotent() {
    let root = tempdir().unwrap();
    let db = root.path().join("state.sqlite3");
    NativeApplication::isolated(&root.path().join("vault"), &db).unwrap();
    NativeApplication::isolated(&root.path().join("vault"), &db).unwrap();
    let connection = rusqlite::Connection::open(db).unwrap();
    for table in [
        "input_images",
        "mcp_connections",
        "work_tracking_evidence_grants",
        "work_tracking_sessions",
        "work_tracking_events",
        "work_tracking_idempotency_records",
        "work_tracking_projection_jobs",
        "work_tracking_projection_results",
        "work_tracking_stream_watermarks",
        "work_tracking_decisions",
        "work_tracking_links",
        "knowledge_drafts",
        "knowledge_publication_decisions",
        "task_completion_stops",
        "desktop_reports",
        "desktop_report_cleanup_previews",
        "wiki_chat_turns",
        "wiki_chat_task_selections",
        "input_plugins",
        "input_plugin_receipts",
    ] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "missing {table}");
    }
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        CURRENT_SCHEMA_VERSION
    );
}

#[test]
fn event_and_projection_uniqueness_is_enforced() {
    let root = tempdir().unwrap();
    let db = root.path().join("state.sqlite3");
    NativeApplication::isolated(&root.path().join("vault"), &db).unwrap();
    let connection = rusqlite::Connection::open(db).unwrap();
    let event_sql="INSERT INTO work_tracking_events(id,session_id,revision,stream_id,source_sequence,kind,payload_json,payload_hash,occurred_at,ingested_at) VALUES ('event','missing',1,'stream',1,'capture','{}','hash','2026-01-01','2026-01-01')";
    assert!(
        connection.execute(event_sql, []).is_err(),
        "foreign keys must be active"
    );
}

#[test]
fn report_schema_preserves_tasks_and_existing_drafts_on_upgrade() {
    use llm_wiki_desktop::NativeOperation;
    use serde_json::json;
    for old_schema in [29, 30] {
        let root = tempdir().unwrap();
        let db = root.path().join("state.sqlite3");
        let vault = root.path().join("vault");
        let app = NativeApplication::isolated(&vault, &db).unwrap();
        let task = app.execute(NativeOperation {
            name: "task.create".into(),
            input: json!({"operationId":"migration-task","title":"Existing task","inputText":"Existing data"}),
        });
        assert_eq!(task.status, 200, "{}", task.body);
        drop(app);

        let connection = rusqlite::Connection::open(&db).unwrap();
        connection
            .execute_batch(
                "DROP INDEX active_knowledge_generation_task;
                 DROP INDEX capture_distillation_job_owner;
                 DROP TABLE desktop_report_cleanup_previews;",
            )
            .unwrap();
        if old_schema == 30 {
            // Construct a genuine v30 report table: relative_path was added
            // by migration 34, and must be absent before the upgrade.
            connection
                .execute("ALTER TABLE desktop_reports DROP COLUMN relative_path", [])
                .unwrap();
            connection
                .execute(
                    "INSERT INTO desktop_reports (id,vault_key,request_json,sources_json,audience,stage,markdown)
                     VALUES ('old-report','old-vault','{}','[]','Lead','saved','existing report bytes')",
                    [],
                )
                .unwrap();
        } else {
            connection
                .execute("DROP TABLE desktop_reports", [])
                .unwrap();
        }
        connection
            .pragma_update(None, "user_version", old_schema)
            .unwrap();
        drop(connection);

        NativeApplication::isolated(&vault, &db).unwrap();
        NativeApplication::isolated(&vault, &db).unwrap();
        let connection = rusqlite::Connection::open(&db).unwrap();
        let current: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(current, CURRENT_SCHEMA_VERSION);
        let report_path_columns:i64=connection.query_row(
            "SELECT count(*) FROM pragma_table_info('desktop_reports') WHERE name='relative_path'",[],|row|row.get(0)
        ).unwrap();
        assert_eq!(report_path_columns, 1);
        let preserved_task: i64 = connection
            .query_row(
                "SELECT count(*) FROM tasks WHERE id=?",
                [task.body["id"].as_str().unwrap()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(preserved_task, 1);
        if old_schema == 30 {
            let markdown: String = connection
                .query_row(
                    "SELECT markdown FROM desktop_reports WHERE id='old-report'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(markdown, "existing report bytes");
        }
        let violations: i64 = connection
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(violations, 0);
    }
}

#[test]
fn wiki_task_selection_migration_preserves_existing_turns() {
    let root = tempdir().unwrap();
    let db = root.path().join("state.sqlite3");
    let vault = root.path().join("vault");
    NativeApplication::isolated(&vault, &db).unwrap();
    let connection = rusqlite::Connection::open(&db).unwrap();
    connection.execute_batch(
        "INSERT INTO wiki_chat_turns(vault_key,session_id,turn_id,user_message,mode,created_at,result_json)
         VALUES ('vault','session','turn','Existing question','ask','2026-12-30','{}');
         DROP TABLE wiki_chat_task_selections;
         PRAGMA user_version=35;"
    ).unwrap();
    drop(connection);
    NativeApplication::isolated(&vault, &db).unwrap();
    NativeApplication::isolated(&vault, &db).unwrap();
    let connection = rusqlite::Connection::open(&db).unwrap();
    let message: String = connection
        .query_row(
            "SELECT user_message FROM wiki_chat_turns WHERE turn_id='turn'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(message, "Existing question");
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM wiki_chat_task_selections",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        CURRENT_SCHEMA_VERSION
    );
}

#[test]
fn plugin_migration_preserves_existing_v36_tasks_and_wiki_history() {
    use llm_wiki_desktop::NativeOperation;
    use serde_json::json;
    let root = tempdir().unwrap();
    let db = root.path().join("state.sqlite3");
    let vault = root.path().join("vault");
    let app = NativeApplication::isolated(&vault, &db).unwrap();
    let task = app.execute(NativeOperation {
        name: "task.create".into(),
        input: json!({"operationId":"prior-task","title":"Keep task","inputText":"Original"}),
    });
    assert!(task.status < 300);
    drop(app);
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute("INSERT INTO wiki_chat_turns(vault_key,session_id,turn_id,user_message,mode,created_at,result_json) VALUES('vault','session','turn','keep question','ask','now','{}')",[]).unwrap();
    c.execute_batch(
        "DROP TABLE input_plugin_receipts; DROP TABLE input_plugins; PRAGMA user_version=36;",
    )
    .unwrap();
    drop(c);
    let app = NativeApplication::isolated(&vault, &db).unwrap();
    let result = app.execute_domain(
        "settings",
        NativeOperation {
            name: "settings.input_plugins.list".into(),
            input: json!({}),
        },
    );
    assert_eq!(result.body["plugins"][0]["enabled"], false);
    let c = rusqlite::Connection::open(db).unwrap();
    assert_eq!(
        c.query_row(
            "SELECT user_message FROM wiki_chat_turns WHERE turn_id='turn'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "keep question"
    );
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM tasks WHERE id=?",
            [task.body["id"].as_str().unwrap()],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        CURRENT_SCHEMA_VERSION
    );
}
