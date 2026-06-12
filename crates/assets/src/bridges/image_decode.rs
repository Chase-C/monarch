use std::collections::HashMap;
use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};

use crate::bridge::{Bridge, DirtyAsset, SyncResult};
use crate::id::AssetId;
use crate::image::RawImage;
use crate::storage::{FileData, StorageRef};

pub struct ImageDecodeBridge;

enum DecodeStatus {
    /// Decode task spawned or still in progress.
    Pending,
    /// Decode finished.
    Ready(Result<RawImage, DecodeError>),
}

#[derive(Debug, thiserror::Error)]
#[error("image decode failed for {path}: {message}")]
pub struct DecodeError {
    path: String,
    message: String,
}

/// Tracks in-flight decode jobs keyed by `AssetId`.
pub struct DecodeQueue {
    job_tx: Sender<DecodeJob>,
    result_rx: Receiver<DecodeResult>,
    in_flight: HashMap<AssetId, ()>,
    completed: HashMap<AssetId, Result<RawImage, DecodeError>>,
}

struct DecodeJob {
    id: AssetId,
    bytes: Arc<Vec<u8>>,
    path: String,
}

struct DecodeResult {
    id: AssetId,
    result: Result<RawImage, DecodeError>,
}

impl Default for DecodeQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl DecodeQueue {
    pub fn new() -> Self {
        let (job_tx, job_rx) = crossbeam_channel::unbounded::<DecodeJob>();
        let (result_tx, result_rx) = crossbeam_channel::unbounded::<DecodeResult>();

        let num_threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(2);

        for _ in 0..num_threads {
            let rx = job_rx.clone();
            let tx = result_tx.clone();
            std::thread::spawn(move || {
                while let Ok(job) = rx.recv() {
                    let result = decode_image(&job.bytes, &job.path);
                    let _ = tx.send(DecodeResult { id: job.id, result });
                }
            });
        }

        Self {
            job_tx,
            result_rx,
            in_flight: HashMap::new(),
            completed: HashMap::new(),
        }
    }

    /// If a completed result exists for this asset, return it.
    /// If bytes are provided and no decode is in-flight, spawn a
    /// decode task. Returns `Pending` if work is still in progress.
    fn poll(
        &mut self,
        id: AssetId,
        bytes: Option<Arc<Vec<u8>>>,
        path: &std::path::Path,
    ) -> DecodeStatus {
        // Drain all completed results.
        while let Ok(result) = self.result_rx.try_recv() {
            self.in_flight.remove(&result.id);
            self.completed.insert(result.id, result.result);
        }

        // Check if we have a completed result for this asset.
        if let Some(result) = self.completed.remove(&id) {
            return DecodeStatus::Ready(result);
        }

        // If already in-flight, just wait.
        if self.in_flight.contains_key(&id) {
            return DecodeStatus::Pending;
        }

        // If we have bytes, spawn a decode job.
        if let Some(bytes) = bytes {
            self.in_flight.insert(id, ());
            let _ = self.job_tx.send(DecodeJob {
                id,
                bytes,
                path: path.display().to_string(),
            });
            return DecodeStatus::Pending;
        }

        // No bytes, no in-flight job, no completed result.
        DecodeStatus::Pending
    }
}

fn decode_image(
    bytes: &[u8],
    path: &str,
) -> Result<RawImage, DecodeError> {
    let img = image::load_from_memory(bytes).map_err(|e| DecodeError {
        path: path.to_string(),
        message: e.to_string(),
    })?;

    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();

    Ok(RawImage {
        pixels: rgba.into_raw(),
        width,
        height,
        format: crate::image::PixelFormat::R8G8B8A8,
    })
}

impl Bridge for ImageDecodeBridge {
    type Source = StorageRef;
    type Target = RawImage;
    type Context<'a> = (FileData, DecodeQueue);

    fn sync(
        dirty: &[DirtyAsset<'_, StorageRef, RawImage>],
        ctx: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<RawImage>)> {
        let (file_data, decode_queue) = ctx;
        let mut results = Vec::new();

        for asset in dirty {
            let bytes = file_data.take(asset.id);

            match decode_queue.poll(asset.id, bytes, &asset.source.path) {
                DecodeStatus::Pending => continue,
                DecodeStatus::Ready(Ok(decoded)) => {
                    results.push((asset.id, SyncResult::Value(decoded)));
                },
                DecodeStatus::Ready(Err(e)) => {
                    results.push((asset.id, SyncResult::Failed(e.into())));
                },
            }
        }
        results
    }
}
