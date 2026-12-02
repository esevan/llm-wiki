import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const source = process.argv[2];
if (!source) throw new Error("Pass the isolated checkout path.");
function update(relative, changes) {
  const file = join(source, relative);
  let content = readFileSync(file, "utf8").replaceAll("\r\n", "\n");
  for (const [before, after] of changes) {
    if (content.split(before).length !== 2) {
      throw new Error(`Expected one injection anchor in ${relative}: ${before}`);
    }
    content = content.replace(before, after);
  }
  writeFileSync(file, content);
}

update("src-tauri/src/lib.rs", [
  ["pub mod workflow_foundation;", `pub mod workflow_foundation;

// Temporary diagnostic only. Activated on the benchmark thread after seeding.
#[doc(hidden)]
pub mod windows_write_profile {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};
    struct Probe {
        previous: Instant,
        spans: [Duration; 5],
    }
    thread_local! {
        static ACTIVE: RefCell<Option<Probe>> = const { RefCell::new(None) };
    }
    pub fn start() {
        ACTIVE.with(|slot| {
            *slot.borrow_mut() = Some(Probe {
                previous: Instant::now(),
                spans: [Duration::ZERO; 5],
            });
        });
    }
    pub(crate) fn begin_transaction() {
        ACTIVE.with(|slot| {
            if let Some(probe) = slot.borrow_mut().as_mut() {
                probe.previous = Instant::now();
            }
        });
    }
    pub(crate) fn mark(stage: usize) {
        ACTIVE.with(|slot| {
            if let Some(probe) = slot.borrow_mut().as_mut() {
                let now = Instant::now();
                probe.spans[stage] = now.duration_since(probe.previous);
                probe.previous = now;
            }
        });
    }
    pub fn take() -> [Duration; 5] {
        ACTIVE.with(|slot| slot.borrow_mut().take().expect("benchmark probe active").spans)
    }
}`],
]);

const transaction = `        let mut c = crate::native::database::open(&self.path)?;
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let x = f(&tx)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(x)`;
update("src-tauri/src/adapters/sqlite/task_repository.rs", [
  [transaction, `        use crate::windows_write_profile as write_profile;
        write_profile::begin_transaction();
        let mut c = crate::native::database::open(&self.path)?;
        write_profile::mark(0);
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        write_profile::mark(1);
        let x = f(&tx)?;
        write_profile::mark(2);
        tx.commit().map_err(|e| e.to_string())?;
        write_profile::mark(3);
        drop(c);
        write_profile::mark(4);
        Ok(x)`],
]);

const report = `    // Emit only after measurement. Read tail phases from the same ranked request,
    // not a sum of independently ranked phase p95 values.
    fn profile_report(op: &str, samples: &mut [(f64, [std::time::Duration; 5])]) {
        let phase_names = ["open", "begin", "mutation", "commit", "close", "outer"];
        samples.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut shares: [Vec<f64>; 6] = std::array::from_fn(|_| Vec::with_capacity(10));
        for (rank, (total, spans)) in samples.iter().take(10).enumerate() {
            let mut ms = spans.map(|span| span.as_secs_f64() * 1_000.0).to_vec();
            ms.push((total - ms.iter().sum::<f64>()).max(0.0));
            for (share, stage) in shares.iter_mut().zip(&ms) {
                share.push(stage / total.max(f64::EPSILON));
            }
            eprintln!("write_stage_tail op={op} rank={} total_ms={total:.3} open_ms={:.3} begin_ms={:.3} mutation_ms={:.3} commit_ms={:.3} close_ms={:.3} outer_ms={:.3}",
                rank + 1, ms[0], ms[1], ms[2], ms[3], ms[4], ms[5]);
        }
        let mut dominant = "none";
        for (name, values) in phase_names.into_iter().zip(&mut shares) {
            values.sort_by(f64::total_cmp);
            let median = (values[4] + values[5]) / 2.0;
            if median > 0.5 { dominant = name; }
        }
        eprintln!("write_stage_dominant op={op} phase={dominant} samples={}", samples.len());
    }
    profile_report("capture", &mut capture_stages);
    profile_report("task", &mut task_stages);
`;
update("src-tauri/tests/application_commands.rs", [
  [`    let mut capture_ms = Vec::new();
    for index in 0..100 {
        let started = Instant::now();`, `    use llm_wiki_desktop::windows_write_profile as write_profile;
    let mut capture_ms = Vec::new();
    let mut capture_stages = Vec::with_capacity(100);
    for index in 0..100 {
        write_profile::start();
        let started = Instant::now();`],
  [`        capture_ms.push(started.elapsed().as_secs_f64() * 1_000.0);
    }
    let mut task_ms = Vec::new();
    for index in 0..100 {
        let started = Instant::now();`, `        let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
        capture_ms.push(elapsed);
        capture_stages.push((elapsed, write_profile::take()));
    }
    let mut task_ms = Vec::new();
    let mut task_stages = Vec::with_capacity(100);
    for index in 0..100 {
        write_profile::start();
        let started = Instant::now();`],
  [`        task_ms.push(started.elapsed().as_secs_f64() * 1_000.0);`, `        let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
        task_ms.push(elapsed);
        task_stages.push((elapsed, write_profile::take()));`],
  ["    capture_ms.sort_by(f64::total_cmp);", report + "    capture_ms.sort_by(f64::total_cmp);"],
]);
