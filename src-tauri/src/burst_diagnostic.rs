//! Isolated test-build instrumentation. No provider payloads or real IDs.
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::Path,
    sync::{Mutex, OnceLock},
    time::Instant,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Fixture {
    Parent,
    Child,
}

type Samples = (Instant, Vec<(u128, &'static str)>);
static TRACES: OnceLock<Mutex<HashMap<Fixture, Samples>>> = OnceLock::new();

impl Fixture {
    pub(crate) fn for_executable(executable: &Path) -> Option<Self> {
        std::env::var_os("LLM_WIKI_BURST_DIAGNOSTIC_LOG")?;
        match executable.file_name()?.to_str()? {
            "fake-codex-burst" => Some(Self::Parent),
            "fake-codex-child-burst" => Some(Self::Child),
            _ => None,
        }
    }

    pub(crate) fn begin(self) {
        if std::env::var_os("LLM_WIKI_BURST_DIAGNOSTIC_LOG").is_some() {
            TRACES
                .get_or_init(Default::default)
                .lock()
                .unwrap()
                .insert(self, (Instant::now(), Vec::with_capacity(64)));
        }
    }

    pub(crate) fn mark(self, stage: &'static str) {
        if let Some(traces) = TRACES.get() {
            if let Some((start, samples)) = traces.lock().unwrap().get_mut(&self) {
                if samples.len() < 64 {
                    samples.push((start.elapsed().as_micros(), stage));
                }
            }
        }
    }

    pub(crate) fn finish(self, timed_out: bool, db: &Path, run: &str, fixture_log: Option<&Path>) {
        let Some(log) = std::env::var_os("LLM_WIKI_BURST_DIAGNOSTIC_LOG") else {
            return;
        };
        let Some((_, samples)) = TRACES
            .get()
            .and_then(|traces| traces.lock().unwrap().remove(&self))
        else {
            return;
        };
        // Diagnostic only, after the original timeout returned. Never uses the
        // application snapshot/outbox path or recovers an otherwise failed test.
        let snapshot = timed_out.then(|| fail_fast_snapshot(db, run));
        let rejections = if timed_out {
            fixture_log.and_then(rejection_flags)
        } else {
            None
        };
        let log = std::path::PathBuf::from(log).with_extension(format!("{self:?}.log"));
        let mut lines = format!("fixture={self:?} timeout={timed_out} snapshot={snapshot:?} rejections={rejections:?}\n");
        for (micros, stage) in samples {
            lines.push_str(&format!(
                "fixture={self:?} elapsed_us={micros} stage={stage}\n"
            ));
        }
        // The only file write is once per fixture, after the measured deadline.
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(log)
            .and_then(|mut file| file.write_all(lines.as_bytes()))
            .expect("write isolated burst diagnostic");
    }
}

fn fail_fast_snapshot(db: &Path, run: &str) -> &'static str {
    use rusqlite::{Connection, Error, OpenFlags};
    let result = (|| {
        let db = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(std::time::Duration::ZERO)?;
        db.query_row(
            "SELECT status, final_report IS NOT NULL FROM task_work_session_runs WHERE id=?1",
            [run],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
    })();
    match result {
        Ok((status, true)) if status == "succeeded" => "succeeded_with_report",
        Ok((status, false)) if status == "succeeded" => "succeeded_without_report",
        Ok((status, _)) if status == "running" || status == "awaiting_response" => "active",
        Ok(_) => "other_state",
        Err(Error::QueryReturnedNoRows) => "missing",
        Err(_) => "read_unavailable",
    }
}

fn rejection_flags(path: &Path) -> Option<(bool, bool)> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(4096)
        .read_to_end(&mut bytes)
        .ok()?;
    let log = String::from_utf8_lossy(&bytes);
    Some((
        log.lines()
            .any(|line| line == "rejected:fixture-child-approval"),
        log.lines()
            .any(|line| line == "rejected:fixture-stale-approval"),
    ))
}

// finish_turn is synchronous: the call and commit share one thread and
// no other task can inherit this probe by crossing an await boundary.
thread_local! {
    static ACTIVE_FINISH: std::cell::Cell<Option<Fixture>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn observe_finish<T>(fixture: Option<Fixture>, run: impl FnOnce() -> T) -> T {
    ACTIVE_FINISH.with(|active| {
        struct Reset<'a>(&'a std::cell::Cell<Option<Fixture>>, Option<Fixture>);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.set(self.1);
            }
        }
        let _reset = Reset(active, active.replace(fixture));
        run()
    })
}

pub(crate) fn mark_finish(stage: &'static str) {
    ACTIVE_FINISH.with(|active| {
        if let Some(fixture) = active.get() {
            fixture.mark(stage);
        }
    });
}
