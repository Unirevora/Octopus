use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::block::BlockId;
use crate::world::{self, SaveMeta, SaveSections, WorldSnapshot};

/// Data handed to the background save thread.
///
/// `Full` carries a shared read-only block buffer for the first save (or after the edit
/// log overflows). `Delta` only carries edits since the last successful save;
/// the worker only recompresses affected sections of its last successful image.
pub enum SaveData {
    Full(WorldSnapshot),
    Delta {
        base_revision: u64,
        overrides: Vec<(u32, BlockId)>,
    },
}

pub struct SaveJob {
    pub path: PathBuf,
    pub seed: u64,
    pub revision: u64,
    pub meta: SaveMeta,
    pub data: SaveData,
}

pub struct SaveOutcome {
    pub revision: u64,
    pub result: io::Result<()>,
    pub elapsed: Duration,
    pub delta: bool,
}

struct SavedBase {
    revision: u64,
    seed: u64,
    sections: SaveSections,
}

pub struct SaveService {
    jobs: Option<Sender<SaveJob>>,
    outcomes: Receiver<SaveOutcome>,
    worker: Option<JoinHandle<()>>,
}

impl SaveService {
    pub fn spawn() -> io::Result<Self> {
        let (job_tx, job_rx) = mpsc::channel::<SaveJob>();
        let (out_tx, out_rx) = mpsc::channel::<SaveOutcome>();
        let worker = thread::Builder::new()
            .name("octopus-save".to_string())
            .spawn(move || worker_main(job_rx, out_tx))?;
        Ok(Self {
            jobs: Some(job_tx),
            outcomes: out_rx,
            worker: Some(worker),
        })
    }

    pub fn submit(&self, job: SaveJob) -> io::Result<()> {
        self.jobs
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "存档线程已关闭"))?
            .send(job)
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "存档线程已退出"))
    }

    pub fn try_recv(&self) -> io::Result<Option<SaveOutcome>> {
        match self.outcomes.try_recv() {
            Ok(outcome) => Ok(Some(outcome)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "存档线程已退出"))
            }
        }
    }

    pub fn recv(&self) -> io::Result<SaveOutcome> {
        self.outcomes
            .recv()
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "存档线程已退出"))
    }
}

impl Drop for SaveService {
    fn drop(&mut self) {
        // Closing the job channel lets the worker drain queued jobs and exit.
        self.jobs.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn worker_main(jobs: Receiver<SaveJob>, outcomes: Sender<SaveOutcome>) {
    let mut base: Option<SavedBase> = None;
    while let Ok(job) = jobs.recv() {
        let started = Instant::now();
        let revision = job.revision;
        let delta = matches!(job.data, SaveData::Delta { .. });
        let result = catch_unwind(AssertUnwindSafe(|| execute_job(&mut base, job)))
            .unwrap_or_else(|_| Err(io::Error::other("存档线程内部错误")));
        let outcome = SaveOutcome {
            revision,
            result,
            elapsed: started.elapsed(),
            delta,
        };
        if outcomes.send(outcome).is_err() {
            break;
        }
    }
}

fn invalid_input(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn execute_job(base: &mut Option<SavedBase>, job: SaveJob) -> io::Result<()> {
    let sections = match job.data {
        SaveData::Full(snapshot) => SaveSections::from_snapshot(&snapshot)?,
        SaveData::Delta {
            base_revision,
            overrides,
        } => {
            let current = base
                .as_ref()
                .ok_or_else(|| invalid_input("缺少增量存档基准"))?;
            if current.seed != job.seed || current.revision != base_revision {
                return Err(invalid_input("增量存档基准版本不匹配"));
            }
            if overrides.is_empty() && job.revision == base_revision {
                let data = world::build_save_file(job.seed, &current.sections, &job.meta);
                return world::write_save_file_atomic(&job.path, &data);
            }
            current.sections.patched(&overrides)?
        }
    };
    let data = world::build_save_file(job.seed, &sections, &job.meta);
    world::write_save_file_atomic(&job.path, &data)?;
    *base = Some(SavedBase {
        seed: job.seed,
        revision: job.revision,
        sections,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BRICK;
    use crate::world::load_world;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "octopus-save-service-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn full_then_delta_saves_roundtrip_and_invalid_base_is_rejected() {
        let dir = temp_dir("delta");
        let save_path = dir.join("world.octo");
        let mut world = world::World::generate(100);
        let service = SaveService::spawn().unwrap();
        let mut meta = SaveMeta::default();
        meta.hotbar[3] = Some(crate::block::LAST_BLOCK_ID);

        service
            .submit(SaveJob {
                path: save_path.clone(),
                seed: world.seed,
                revision: world.revision(),
                meta: meta.clone(),
                data: SaveData::Full(world.snapshot()),
            })
            .unwrap();
        let first = service.recv().unwrap();
        assert!(!first.delta);
        first.result.unwrap();
        let base_revision = first.revision;

        let original = world.get(80, 50, 80);
        assert!(world.set(80, 50, 80, BRICK));
        assert!(world.set(81, 50, 80, crate::block::LAST_BLOCK_ID));
        let revision = world.revision();
        let overrides = world.edits_since(base_revision).unwrap().to_vec();
        assert!(!overrides.is_empty());

        // A delta whose base does not match the worker's saved state must fail
        // without replacing the file or advancing the base.
        service
            .submit(SaveJob {
                path: save_path.clone(),
                seed: world.seed,
                revision,
                meta: meta.clone(),
                data: SaveData::Delta {
                    base_revision: base_revision + 99,
                    overrides: overrides.clone(),
                },
            })
            .unwrap();
        let rejected = service.recv().unwrap();
        assert!(rejected.delta);
        assert!(rejected.result.is_err());
        assert_eq!(load_world(&save_path).unwrap().0.get(80, 50, 80), original);

        // The matching delta succeeds and updates both disk and base.
        service
            .submit(SaveJob {
                path: save_path.clone(),
                seed: world.seed,
                revision,
                meta: meta.clone(),
                data: SaveData::Delta {
                    base_revision,
                    overrides,
                },
            })
            .unwrap();
        let applied = service.recv().unwrap();
        assert!(applied.delta);
        applied.result.unwrap();
        assert_eq!(applied.revision, revision);

        let (loaded, loaded_meta) = load_world(&save_path).unwrap();
        assert_eq!(loaded.seed, 100);
        assert_eq!(loaded.get(80, 50, 80), BRICK);
        assert_eq!(loaded_meta.hour, meta.hour);
        assert_eq!(loaded_meta.hotbar, meta.hotbar);
        assert_eq!(loaded.get(81, 50, 80), crate::block::LAST_BLOCK_ID);

        drop(service);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_write_keeps_the_previous_base_available() {
        let dir = temp_dir("failed-write");
        let good_path = dir.join("world.octo");
        let bad_path = dir.join("not-a-file");
        std::fs::create_dir_all(&bad_path).unwrap();
        let mut world = world::World::generate(100);
        let service = SaveService::spawn().unwrap();
        let meta = SaveMeta::default();

        service
            .submit(SaveJob {
                path: good_path.clone(),
                seed: world.seed,
                revision: world.revision(),
                meta: meta.clone(),
                data: SaveData::Full(world.snapshot()),
            })
            .unwrap();
        let first = service.recv().unwrap();
        first.result.unwrap();
        let base_revision = first.revision;

        assert!(world.set(80, 50, 80, BRICK));
        let revision = world.revision();
        let overrides = world.edits_since(base_revision).unwrap().to_vec();

        service
            .submit(SaveJob {
                path: bad_path,
                seed: world.seed,
                revision,
                meta: meta.clone(),
                data: SaveData::Delta {
                    base_revision,
                    overrides: overrides.clone(),
                },
            })
            .unwrap();
        let failed = service.recv().unwrap();
        assert!(failed.result.is_err());

        // The failed job must not advance the base; retrying with the original
        // base revision against a good path still succeeds.
        service
            .submit(SaveJob {
                path: good_path.clone(),
                seed: world.seed,
                revision,
                meta,
                data: SaveData::Delta {
                    base_revision,
                    overrides,
                },
            })
            .unwrap();
        let retried = service.recv().unwrap();
        retried.result.unwrap();
        assert_eq!(load_world(&good_path).unwrap().0.get(80, 50, 80), BRICK);

        drop(service);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
