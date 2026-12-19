use super::*;
use crate::save_service::{SaveData, SaveJob, SaveOutcome, SaveService};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SaveStats {
    pub count: u64,
    pub full_saves: u64,
    pub delta_saves: u64,
    pub total_ms: f64,
    pub max_ms: f64,
    pub last_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SaveFlavor {
    Auto,
    Explicit,
    Silent,
}

impl App {
    pub fn save_stats(&self) -> SaveStats {
        self.save_stats
    }

    fn save_meta(&self) -> SaveMeta {
        SaveMeta {
            player_pos: self.player.pos,
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            flying: self.player.flying,
            hour: self.hour,
            time_frozen: self.time_frozen,
            page: self.page,
            slot: self.slot,
            mined: self.mined,
            placed: self.placed,
            play_seconds: self.play_seconds,
        }
    }

    fn prepare_save_job(&self) -> SaveJob {
        let revision = self.world.revision();
        let data = match self
            .saved_revision
            .and_then(|base| self.world.edits_since(base).map(|edits| (base, edits)))
        {
            Some((base_revision, edits)) => SaveData::Delta {
                base_revision,
                overrides: edits.to_vec(),
            },
            None => SaveData::Full(self.world.blocks_raw().to_vec()),
        };
        SaveJob {
            path: self.save_path.clone(),
            seed: self.seed,
            revision,
            meta: self.save_meta(),
            data,
        }
    }

    fn report_save_failure(&mut self, flavor: SaveFlavor, error: &str) {
        match flavor {
            SaveFlavor::Explicit => {
                self.save_status = Some(if self.exit_save_failed {
                    "保存失败 · F5 重试 · F10 放弃进度退出".into()
                } else {
                    format!("保存失败：{error}")
                });
                self.toast("保存失败，请检查存档目录", ToastTone::Warn);
                audio::play(Sound::CommandError);
            }
            SaveFlavor::Auto => {
                self.toast("自动保存失败，请检查存档目录", ToastTone::Warn);
            }
            SaveFlavor::Silent => {}
        }
    }

    fn submit_save_job(&mut self, flavor: SaveFlavor) -> bool {
        if self.save_service.is_none() {
            match SaveService::spawn() {
                Ok(service) => self.save_service = Some(service),
                Err(err) => {
                    self.report_save_failure(flavor, &err.to_string());
                    return false;
                }
            }
        }
        if self.backup_pending && self.save_path.exists() {
            let backup = backup_path(&self.save_path);
            if let Err(err) = backup_world(&self.save_path, &backup) {
                if flavor == SaveFlavor::Explicit && !self.exit_save_failed {
                    let message = format!("备份旧存档失败：{err}");
                    self.save_status = Some(message);
                    self.toast("旧存档备份失败，已保留原文件", ToastTone::Warn);
                    audio::play(Sound::CommandError);
                } else {
                    self.report_save_failure(flavor, &err.to_string());
                }
                return false;
            }
            self.backup_pending = false;
        }
        let job = self.prepare_save_job();
        let submitted = match self.save_service.as_ref() {
            Some(service) => service.submit(job),
            None => Err(std::io::Error::other("存档服务不可用")),
        };
        match submitted {
            Ok(()) => {
                self.save_in_flight = Some(flavor);
                if flavor == SaveFlavor::Explicit {
                    self.save_status = Some("正在保存…".to_string());
                }
                true
            }
            Err(err) => {
                self.save_service = None;
                self.saved_revision = None;
                self.report_save_failure(flavor, &err.to_string());
                false
            }
        }
    }

    fn handle_save_outcome(&mut self, outcome: SaveOutcome, flavor: SaveFlavor) -> bool {
        self.save_stats.count += 1;
        if outcome.delta {
            self.save_stats.delta_saves += 1;
        } else {
            self.save_stats.full_saves += 1;
        }
        let elapsed_ms = outcome.elapsed.as_secs_f64() * 1000.0;
        self.save_stats.last_ms = elapsed_ms;
        self.save_stats.total_ms += elapsed_ms;
        self.save_stats.max_ms = self.save_stats.max_ms.max(elapsed_ms);
        match outcome.result {
            Ok(()) => {
                self.saved_revision = Some(outcome.revision);
                self.exit_save_failed = false;
                if flavor == SaveFlavor::Explicit {
                    let status = format!("已保存  ·  世界时间 {}", format_hour(self.hour));
                    self.save_status = Some(status);
                    self.toast("世界已保存", ToastTone::Success);
                    audio::play(Sound::Save);
                }
                true
            }
            Err(err) => {
                self.report_save_failure(flavor, &err.to_string());
                false
            }
        }
    }

    pub(super) fn finish_save(&mut self, received: std::io::Result<SaveOutcome>) -> bool {
        let mut flavor = self.save_in_flight.take().unwrap_or(SaveFlavor::Silent);
        if !matches!(&received, Ok(outcome) if outcome.result.is_ok()) {
            // A failed automatic save also cancels any queued manual request.
            if self.save_queued.take() == Some(SaveFlavor::Explicit) {
                flavor = SaveFlavor::Explicit;
            }
        }
        match received {
            Ok(outcome) => self.handle_save_outcome(outcome, flavor),
            Err(err) => {
                // A new worker cannot use the previous worker's in-memory base.
                self.save_service = None;
                self.saved_revision = None;
                self.report_save_failure(flavor, &err.to_string());
                false
            }
        }
    }

    pub(super) fn poll_save(&mut self) {
        while let Some(service) = self.save_service.as_ref() {
            let received = match service.try_recv() {
                Ok(None) => break,
                Ok(Some(outcome)) => Ok(outcome),
                Err(err) => Err(err),
            };
            if !self.finish_save(received) {
                break;
            }
            if let Some(queued) = self.save_queued.take() {
                self.submit_save_job(queued);
            }
        }
    }

    fn wait_for_save(&mut self) -> bool {
        let received = self
            .save_service
            .as_ref()
            .ok_or_else(|| std::io::Error::other("存档服务不可用"))
            .and_then(SaveService::recv);
        self.finish_save(received)
    }

    pub(super) fn request_save_async(&mut self, explicit: bool) -> bool {
        if self.no_save {
            if explicit {
                self.save_status = Some("不存档模式：进度不会写入磁盘".to_string());
                self.toast("不存档模式：进度不会写入磁盘", ToastTone::Warn);
                audio::play(Sound::CommandError);
            }
            return false;
        }
        self.poll_save();
        if self.save_in_flight.is_some() {
            if explicit {
                self.save_queued = Some(SaveFlavor::Explicit);
                self.save_status = Some("正在保存…".to_string());
            } else if self.save_queued.is_none() {
                self.save_queued = Some(SaveFlavor::Auto);
            }
            return true;
        }
        self.submit_save_job(if explicit {
            SaveFlavor::Explicit
        } else {
            SaveFlavor::Auto
        })
    }

    pub(super) fn save_current(&mut self, explicit: bool) -> bool {
        if self.no_save {
            if explicit {
                self.save_status = Some("不存档模式：进度不会写入磁盘".to_string());
                self.toast("不存档模式：进度不会写入磁盘", ToastTone::Warn);
                audio::play(Sound::CommandError);
            }
            return false;
        }
        // The synchronous snapshot includes any queued edits and metadata.
        let queued = self.save_queued.take();
        if self.save_in_flight.is_some() {
            self.wait_for_save();
        }
        let flavor = if explicit || queued == Some(SaveFlavor::Explicit) {
            SaveFlavor::Explicit
        } else {
            SaveFlavor::Silent
        };
        self.submit_save_job(flavor) && self.wait_for_save()
    }
}
