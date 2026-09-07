use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    io,
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
};

use glam::DVec3;

use crate::{
    lod,
    terrain::{Key, Vertex, World, chunk_at},
};

pub const DRAW_DISTANCE: f32 = 250.0;
pub const RADIUS: i64 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Pending,
    Running,
    Ready,
}

struct Request {
    id: u64,
    lod: u8,
    status: Status,
    edited: bool,
}

struct Job {
    key: Key,
    id: u64,
    lod: u8,
    world: World,
}

struct Completed {
    worker: usize,
    key: Key,
    id: u64,
    vertices: Vec<Vertex>,
}

struct Worker {
    sender: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    busy: Option<u64>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("Terrain meshing worker panicked");
        }
    }
}

pub struct Streamer {
    desired: HashMap<Key, Request>,
    // Dirty work first, then nearest chunks. Stale tickets are discarded on pop.
    queue: BinaryHeap<Reverse<(u8, i64, Key, u64)>>,
    center: Option<Key>,
    next_id: u64,
    workers: Vec<Worker>,
    completed: Receiver<Completed>,
}

fn distance(
    key: Key,
    center: Key,
) -> i64 {
    (0..3).map(|i| (key[i] - center[i]).abs()).max().unwrap()
}

fn level(
    distance: i64,
    previous: Option<u8>,
) -> u8 {
    if distance <= 3 {
        return 0;
    }
    if let Some(previous) = previous {
        let low = previous as i64 * 4;
        let high = (previous as i64 + 1) * 4 + 1;
        if (low..=high).contains(&distance) {
            return previous;
        }
    }
    ((distance - 1) / 4).min(3) as u8
}

impl Streamer {
    pub fn new() -> io::Result<Self> {
        let workers = thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).clamp(1, 6));
        Self::with_workers(workers)
    }

    fn with_workers(count: usize) -> io::Result<Self> {
        let (sender, completed) = mpsc::channel();
        let mut workers = Vec::new();
        for index in 0..count {
            let (jobs, receiver) = mpsc::channel::<Job>();
            let sender = sender.clone();
            let thread = thread::Builder::new()
                .name(format!("terrain-mesh-{index}"))
                .spawn(move || {
                    while let Ok(job) = receiver.recv() {
                        let vertices = lod::simplify(job.world.mesh(job.key), job.lod);
                        if sender
                            .send(Completed {
                                worker: index,
                                key: job.key,
                                id: job.id,
                                vertices,
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })?;
            workers.push(Worker {
                sender: Some(jobs),
                thread: Some(thread),
                busy: None,
            });
        }
        Ok(Self {
            desired: HashMap::new(),
            queue: BinaryHeap::new(),
            center: None,
            next_id: 0,
            workers,
            completed,
        })
    }

    fn request(
        &mut self,
        key: Key,
        lod: u8,
        edited: bool,
    ) {
        self.next_id += 1;
        let id = self.next_id;
        self.desired.insert(
            key,
            Request {
                id,
                lod,
                status: Status::Pending,
                edited,
            },
        );
        self.enqueue(key, id, edited);
    }

    fn enqueue(
        &mut self,
        key: Key,
        id: u64,
        edited: bool,
    ) {
        let center = self.center.unwrap();
        let squared_distance = (0..3).map(|i| (key[i] - center[i]).pow(2)).sum();
        self.queue.push(Reverse((u8::from(!edited), squared_distance, key, id)));
    }

    /// Returns evicted keys; the renderer can keep an old mesh during LOD rebuilds.
    pub fn update_view(
        &mut self,
        world: &World,
        eye: DVec3,
    ) -> Vec<Key> {
        let center = chunk_at(eye);
        if self.center == Some(center) {
            return Vec::new();
        }
        self.center = Some(center);
        let evicted: Vec<_> = self
            .desired
            .keys()
            .copied()
            .filter(|&key| distance(key, center) > RADIUS)
            .collect();
        for key in &evicted {
            self.desired.remove(key);
        }
        self.queue.clear();
        for z in -RADIUS..=RADIUS {
            for y in -RADIUS..=RADIUS {
                for x in -RADIUS..=RADIUS {
                    let key = [center[0] + x, center[1] + y, center[2] + z];
                    if !world.may_have_surface(key) {
                        continue;
                    }
                    let previous = self.desired.get(&key);
                    let lod = level(distance(key, center), previous.map(|r| r.lod));
                    let edited = previous.is_some_and(|r| r.edited && r.status != Status::Ready);
                    match previous {
                        Some(r) if r.lod == lod => {
                            if r.status == Status::Pending {
                                self.enqueue(key, r.id, edited);
                            }
                        },
                        _ => self.request(key, lod, edited),
                    }
                }
            }
        }
        evicted
    }

    pub fn invalidate(
        &mut self,
        dirty: HashSet<Key>,
    ) {
        let Some(center) = self.center else {
            return;
        };
        for key in dirty {
            if distance(key, center) <= RADIUS {
                let lod = level(distance(key, center), self.desired.get(&key).map(|r| r.lod));
                self.request(key, lod, true);
            }
        }
        // Sustained input must not accumulate obsolete queue entries indefinitely.
        if self.queue.len() > self.desired.len() * 2 {
            self.queue.retain(|Reverse((_, _, key, id))| {
                self.desired
                    .get(key)
                    .is_some_and(|r| r.id == *id && r.status == Status::Pending)
            });
        }
    }

    /// At most one job/result per worker exists at once. No queued World copies,
    /// no unbounded completed-mesh backlog, and no renderer/GPU work off-thread.
    pub fn dispatch(
        &mut self,
        world: &World,
    ) -> io::Result<()> {
        for worker in &mut self.workers {
            if worker.thread.as_ref().unwrap().is_finished() {
                return Err(io::Error::other("Terrain meshing worker stopped unexpectedly"));
            }
            if worker.busy.is_some() {
                continue;
            }
            while let Some(Reverse((_, _, key, id))) = self.queue.pop() {
                let Some(request) = self.desired.get_mut(&key) else {
                    continue;
                };
                if request.id != id || request.status != Status::Pending {
                    continue;
                }
                let job = Job {
                    key,
                    id,
                    lod: request.lod,
                    world: world.snapshot(key),
                };
                worker
                    .sender
                    .as_ref()
                    .unwrap()
                    .send(job)
                    .map_err(|_| io::Error::other("Terrain worker disconnected"))?;
                worker.busy = Some(id);
                request.status = Status::Running;
                break;
            }
        }
        Ok(())
    }

    pub fn poll(&mut self) -> Option<(Key, Vec<Vertex>)> {
        while let Ok(result) = self.completed.try_recv() {
            if let Some(mesh) = self.accept(result) {
                return Some(mesh);
            }
        }
        None
    }

    fn accept(
        &mut self,
        result: Completed,
    ) -> Option<(Key, Vec<Vertex>)> {
        debug_assert_eq!(self.workers[result.worker].busy, Some(result.id));
        self.workers[result.worker].busy = None;
        let request = self.desired.get_mut(&result.key)?;
        if request.id != result.id {
            return None;
        }
        request.status = Status::Ready;
        Some((result.key, result.vertices))
    }

    pub fn pending_count(&self) -> usize {
        self.desired.values().filter(|r| r.status != Status::Ready).count()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn detail_bands_keep_brush_range_fine_and_have_hysteresis() {
        assert_eq!(level(3, Some(3)), 0);
        assert_eq!(level(4, None), 0);
        assert_eq!(level(5, None), 1);
        assert_eq!(level(5, Some(0)), 0);
        assert_eq!(level(4, Some(1)), 1);
        assert_eq!(level(9, None), 2);
        assert_eq!(level(13, None), 3);
        assert!(DRAW_DISTANCE < RADIUS as f32 * crate::terrain::SIZE as f32);
    }

    #[test]
    fn edited_or_evicted_in_flight_results_are_rejected() {
        for evict in [false, true] {
            let world = World::default();
            let mut streamer = Streamer::with_workers(1).unwrap();
            streamer.center = Some([0, 0, 0]);
            let key = [0, 0, 0];
            streamer.request(key, 0, false);
            streamer.dispatch(&world).unwrap();
            let old_id = streamer.desired[&key].id;
            if evict {
                streamer.desired.remove(&key);
            } else {
                streamer.invalidate(HashSet::from([key]));
                assert_ne!(streamer.desired[&key].id, old_id);
            }
            let result = streamer.completed.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(streamer.accept(result).is_none());
            assert!(streamer.workers[0].busy.is_none());
            if !evict {
                assert_eq!(streamer.pending_count(), 1);
            }
        }
    }

    #[test]
    fn latest_edit_is_eventually_installed_and_job_backlog_is_bounded() {
        let mut world = World::default();
        world.brush(DVec3::new(8.0, 8.0, 8.0), 4.0, 50.0);
        let mut streamer = Streamer::with_workers(1).unwrap();
        streamer.center = Some([0, 0, 0]);
        let key = [0, 0, 0];
        streamer.request(key, 0, false);
        streamer.dispatch(&world).unwrap();
        for _ in 0..20 {
            world.brush(DVec3::new(8.0, 8.0, 8.0), 3.0, -1.0);
            streamer.invalidate(HashSet::from([key]));
            streamer.dispatch(&world).unwrap();
            assert!(streamer.queue.len() <= 2);
        }
        let stale = streamer.completed.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(streamer.accept(stale).is_none());
        streamer.dispatch(&world).unwrap();
        let fresh = streamer.completed.recv_timeout(Duration::from_secs(10)).unwrap();
        let (_, mesh) = streamer.accept(fresh).unwrap();
        let expected = world.mesh(key);
        assert_eq!(mesh.len(), expected.len());
        assert!(
            mesh.iter()
                .zip(expected)
                .all(|(a, b)| a.position == b.position && a.normal == b.normal)
        );
        assert_eq!(streamer.pending_count(), 0);
        assert!(streamer.workers[0].busy.is_none());
    }

    #[test]
    fn stale_lod_results_do_not_replace_new_detail_requests() {
        let world = World::default();
        let mut streamer = Streamer::with_workers(1).unwrap();
        streamer.center = Some([0, 0, 0]);
        let key = [0, 0, 0];
        streamer.request(key, 3, false);
        streamer.dispatch(&world).unwrap();
        streamer.request(key, 0, false);
        let stale = streamer.completed.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(streamer.accept(stale).is_none());
        streamer.dispatch(&world).unwrap();
        let fresh = streamer.completed.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(streamer.accept(fresh).unwrap().1.len(), world.mesh(key).len());
    }

    #[test]
    fn residency_is_bounded_and_follows_vertical_movement() {
        let mut world = World::default();
        let mut streamer = Streamer::with_workers(1).unwrap();
        streamer.update_view(&world, DVec3::ZERO);
        assert!(streamer.desired.len() > 343);
        assert!(streamer.desired.len() <= (2 * RADIUS + 1).pow(3) as usize);
        let center = DVec3::new(-800.0, -800.0, 800.0);
        world.brush(center, 4.0, -1000.0);
        let evicted = streamer.update_view(&world, center);
        assert!(!evicted.is_empty());
        assert!(streamer.desired.contains_key(&chunk_at(center)));
        assert!(
            streamer
                .desired
                .keys()
                .all(|&key| distance(key, chunk_at(center)) <= RADIUS)
        );
    }
}
