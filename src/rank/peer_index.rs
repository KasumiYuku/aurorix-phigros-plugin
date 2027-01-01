use std::collections::HashMap;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use arc_swap::{ArcSwap, Guard};
use tokio::sync::Notify;

use crate::model::Difficulty;
use crate::repo::Repo;
use crate::service::{now_seconds, PhigrosService};

pub const BUCKET_W: f64 = 0.25;

pub const BUCKETS: u16 = 68;

pub const BINS: usize = 28;

pub const AP_BIN: usize = 27;

pub const SLOTS: usize = 5;

pub const SAMPLE_BYTES: usize = BINS * size_of::<u32>();

pub const DEBOUNCE: Duration = Duration::from_secs(300);

pub const POLL: Duration = Duration::from_secs(30);

pub const KERNEL: [f64; 3] = [0.25, 0.5, 0.25];

pub const MIN_USERS: f64 = 5.0;

pub const ACC_EDGES: [f64; BINS] = [
    0.0, 90.0, 91.0, 92.0, 93.0, 94.0, 95.0, 95.5, 96.0, 96.5, 97.0, 97.5, 98.0, 98.2, 98.4, 98.6,
    98.8, 99.0, 99.1, 99.2, 99.3, 99.4, 99.5, 99.6, 99.7, 99.8, 99.9, 100.0,
];

pub fn bin_of(acc: f64) -> usize {
    let mut index = 0usize;
    while index + 1 < BINS && acc >= ACC_EDGES[index + 1] {
        index += 1;
    }
    index
}

pub fn bucket_of(rks: f64) -> u16 {
    if rks <= 0.0 {
        return 0;
    }
    ((rks / BUCKET_W).floor() as i64).clamp(0, i64::from(BUCKETS) - 1) as u16
}

pub fn at_least(suffix: &[f64; BINS], acc: f64) -> f64 {
    if acc >= 100.0 {
        return suffix[AP_BIN];
    }
    if acc <= 0.0 {
        return suffix[0];
    }
    let index = bin_of(acc);
    if index + 1 >= BINS {
        return suffix[index];
    }
    let low = ACC_EDGES[index];
    let high = ACC_EDGES[index + 1];
    if high <= low {
        return suffix[index];
    }
    let next = suffix[index + 1];
    let frac = (acc - low) / (high - low);
    next + (1.0 - frac) * (suffix[index] - next)
}

pub fn quantile(suffix: &[f64; BINS], users: f64, q: f64) -> f64 {
    if users <= 0.0 {
        return 0.0;
    }
    let need = users * (1.0 - q.clamp(0.0, 1.0));
    for index in 0..BINS - 1 {
        let high = suffix[index];
        let low = suffix[index + 1];
        if need <= high && need >= low {
            let span = high - low;
            if span <= 0.0 {
                return ACC_EDGES[index + 1];
            }
            let frac = (need - low) / span;
            return ACC_EDGES[index + 1] - frac * (ACC_EDGES[index + 1] - ACC_EDGES[index]);
        }
    }
    100.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Histo {
    pub suffix: [u32; BINS],
}

impl Histo {
    pub fn add(&mut self, acc: f64) {
        self.add_bin(bin_of(acc), 1);
    }

    pub fn add_bin(&mut self, bin: usize, count: u32) {
        let end = bin.min(BINS - 1);
        for slot in self.suffix.iter_mut().take(end + 1) {
            *slot = slot.saturating_add(count);
        }
    }

    pub fn users(&self) -> u32 {
        self.suffix[0]
    }

    pub fn merge(&mut self, other: &Histo) {
        for slot in 0..BINS {
            self.suffix[slot] = self.suffix[slot].saturating_add(other.suffix[slot]);
        }
    }

    pub fn view(&self) -> PeerView {
        let suffix = self.suffix.map(f64::from);
        let users = f64::from(self.suffix[0]);
        PeerView {
            users,
            suffix,
            median: quantile(&suffix, users, 0.5),
            p75: quantile(&suffix, users, 0.75),
            ap_rate: match users > 0.0 {
                true => (suffix[AP_BIN] / users).clamp(0.0, 1.0),
                false => 0.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PeerView {
    pub users: f64,
    pub suffix: [f64; BINS],
    pub median: f64,
    pub p75: f64,
    pub ap_rate: f64,
}

impl PeerView {
    pub fn rate(&self, acc: f64) -> f64 {
        if self.users <= 0.0 {
            return 0.0;
        }
        (at_least(&self.suffix, acc) / self.users).clamp(0.0, 1.0)
    }

    pub fn ap(&self) -> f64 {
        self.ap_rate
    }

    pub fn available(&self) -> bool {
        self.users >= MIN_USERS
    }
}

pub trait PeerQuery {
    fn view(&self, song_id: &str, difficulty: Difficulty) -> Option<PeerView>;
}

impl PeerQuery for () {
    fn view(&self, _song_id: &str, _difficulty: Difficulty) -> Option<PeerView> {
        None
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChartPeers {
    by_diff: [Vec<(u16, Histo)>; SLOTS],
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerRow {
    pub bucket: u16,
    pub song_id: String,
    pub difficulty: usize,
    pub bin: usize,
    pub count: u32,
}

impl PeerRow {
    pub fn from_tuple(bucket: i64, song_id: String, difficulty: i64, tenths: i64, count: i64) -> Self {
        let acc = (tenths.clamp(0, 1000) as f64) / 10.0;
        Self {
            bucket: bucket.clamp(0, i64::from(BUCKETS) - 1) as u16,
            song_id,
            difficulty: difficulty.clamp(0, SLOTS as i64 - 1) as usize,
            bin: bin_of(acc),
            count: count.clamp(0, i64::from(u32::MAX)) as u32,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PeerSnapshot {
    pub ready: bool,
    pub built_at: i64,
    charts: HashMap<String, ChartPeers>,
}

impl PeerSnapshot {
    pub fn from_rows(rows: impl IntoIterator<Item = PeerRow>) -> Self {
        let mut temp: HashMap<(String, usize), HashMap<u16, Histo>> = HashMap::new();
        for row in rows {
            if row.difficulty >= SLOTS || row.bin >= BINS || row.count == 0 {
                continue;
            }
            temp.entry((row.song_id, row.difficulty))
                .or_default()
                .entry(row.bucket)
                .or_default()
                .add_bin(row.bin, row.count);
        }
        let mut charts: HashMap<String, ChartPeers> = HashMap::with_capacity(temp.len());
        for ((song_id, difficulty), slots) in temp {
            let mut list: Vec<(u16, Histo)> = slots.into_iter().collect();
            list.sort_by_key(|(bucket, _)| *bucket);
            charts.entry(song_id).or_default().by_diff[difficulty] = list;
        }
        Self {
            ready: true,
            built_at: now_seconds(),
            charts,
        }
    }

    pub fn bytes(&self) -> usize {
        let mut total = size_of::<Self>();
        for (song_id, entry) in &self.charts {
            total += song_id.len() + size_of::<ChartPeers>();
            for rows in &entry.by_diff {
                total += rows.len() * (size_of::<(u16, Histo)>());
            }
        }
        total
    }

    pub fn entries(&self) -> usize {
        self.charts
            .values()
            .map(|entry| entry.by_diff.iter().map(Vec::len).sum::<usize>())
            .sum()
    }

    pub fn at(&self, rks: f64) -> PeerAt<'_> {
        PeerAt {
            snap: self,
            bucket: bucket_of(rks),
        }
    }

    fn rows(&self, song_id: &str, difficulty: Difficulty) -> Option<&[(u16, Histo)]> {
        let index = difficulty.index();
        if index >= SLOTS {
            return None;
        }
        let rows = &self.charts.get(song_id)?.by_diff[index];
        match rows.is_empty() {
            true => None,
            false => Some(rows.as_slice()),
        }
    }
}

pub struct PeerAt<'a> {
    snap: &'a PeerSnapshot,
    bucket: u16,
}

impl PeerQuery for PeerAt<'_> {
    fn view(&self, song_id: &str, difficulty: Difficulty) -> Option<PeerView> {
        let rows = self.snap.rows(song_id, difficulty)?;
        let mut suffix = [0.0_f64; BINS];
        let mut users = 0.0_f64;
        let mut weight_sum = 0.0_f64;
        for (offset, weight) in [(-1i32, KERNEL[0]), (0, KERNEL[1]), (1, KERNEL[2])] {
            let bucket = i32::from(self.bucket) + offset;
            if bucket < 0 || bucket >= i32::from(BUCKETS) {
                continue;
            }
            let Ok(index) = rows.binary_search_by_key(&(bucket as u16), |(slot, _)| *slot) else {
                continue;
            };
            let histo = &rows[index].1;
            let count = f64::from(histo.suffix[0]);
            if count <= 0.0 {
                continue;
            }
            weight_sum += weight;
            users += weight * count;
            for slot in 0..BINS {
                suffix[slot] += weight * f64::from(histo.suffix[slot]);
            }
        }
        if weight_sum <= 0.0 || users <= 0.0 {
            return None;
        }
        for value in suffix.iter_mut() {
            *value /= weight_sum;
        }
        users /= weight_sum;
        Some(PeerView {
            users,
            median: quantile(&suffix, users, 0.5),
            p75: quantile(&suffix, users, 0.75),
            ap_rate: (suffix[AP_BIN] / users).clamp(0.0, 1.0),
            suffix,
        })
    }
}

static SWAP: OnceLock<ArcSwap<PeerSnapshot>> = OnceLock::new();

static DIRTY: AtomicBool = AtomicBool::new(false);

static WAKE: Notify = Notify::const_new();

fn cell() -> &'static ArcSwap<PeerSnapshot> {
    SWAP.get_or_init(|| ArcSwap::from_pointee(PeerSnapshot::default()))
}

pub fn snapshot() -> Guard<Arc<PeerSnapshot>> {
    cell().load()
}

pub fn publish(snapshot: PeerSnapshot) {
    cell().store(Arc::new(snapshot));
}

pub fn mark_dirty() {
    DIRTY.store(true, AtomicOrdering::Release);
    WAKE.notify_one();
}

pub fn take_dirty() -> bool {
    DIRTY.swap(false, AtomicOrdering::AcqRel)
}

pub fn spawn(service: Arc<PhigrosService>) {
    tokio::spawn(async move {
        refresh(&service).await;
        loop {
            if take_dirty() {
                tokio::time::sleep(DEBOUNCE).await;
                take_dirty();
                refresh(&service).await;
                continue;
            }
            tokio::select! {
                _ = WAKE.notified() => {}
                _ = tokio::time::sleep(POLL) => {}
            }
        }
    });
}

async fn refresh(service: &Arc<PhigrosService>) {
    let repo: Repo = service.repo();
    let Ok(rows) = repo.peer_rows().await else {
        return;
    };
    publish(PeerSnapshot::from_rows(rows));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(acc: f64) -> PeerRow {
        PeerRow {
            bucket: 60,
            song_id: String::from("song"),
            difficulty: Difficulty::In.index(),
            bin: bin_of(acc),
            count: 1,
        }
    }

    #[test]
    fn histogram_matches_exact_counts_at_key_thresholds() {
        assert_eq!(size_of::<Histo>(), SAMPLE_BYTES);
        assert_eq!(SAMPLE_BYTES, 112);
        let mut histo = Histo::default();
        let mut raw: Vec<f64> = Vec::new();
        for index in 0..400 {
            let acc = 96.0 + index as f64 * 0.0095;
            histo.add(acc);
            raw.push(acc);
        }
        let view = histo.view();
        assert_eq!(histo.users(), 400);
        for threshold in [98.0_f64, 99.0, 99.5, 100.0] {
            let exact = raw.iter().filter(|acc| **acc >= threshold).count() as f64;
            let got = at_least(&view.suffix, threshold);
            let tolerance = match threshold {
                100.0 => 0.0,
                _ => 400.0 * 0.01 + 1.0,
            };
            assert!(
                (got - exact).abs() <= tolerance,
                "阈值 {threshold} 的计数必须贴近精确值: {got} 对 {exact}"
            );
        }
        assert!(view.rate(100.0) <= 1.0 / 400.0 + 1e-9, "AP 格必须精确为 0");
        assert!(view.rate(96.0) >= 0.99);
        assert!(view.median > 97.0 && view.median < 98.4);
    }

    #[test]
    fn kernel_glues_neighbour_buckets_without_a_cliff() {
        let mut rows: Vec<PeerRow> = Vec::new();
        for index in 0..40 {
            rows.push(PeerRow {
                bucket: 60,
                song_id: String::from("song"),
                difficulty: Difficulty::In.index(),
                bin: bin_of(99.2),
                count: 1,
            });
            let _ = index;
        }
        for _ in 0..40 {
            rows.push(PeerRow {
                bucket: 61,
                song_id: String::from("song"),
                difficulty: Difficulty::In.index(),
                bin: bin_of(98.0),
                count: 1,
            });
        }
        let snap = PeerSnapshot::from_rows(rows);
        let below = snap.at(0.25 * 60.0 + 0.01).view("song", Difficulty::In).expect("桶 60");
        let above = snap.at(0.25 * 61.0 + 0.01).view("song", Difficulty::In).expect("桶 61");
        assert!(below.available() && above.available());
        assert!(
            (below.rate(99.2) - 0.5).abs() < 0.35 && (above.rate(99.2) - 0.5).abs() < 0.35,
            "相邻桶必须被三角核抹平: {} 对 {}",
            below.rate(99.2),
            above.rate(99.2)
        );
        assert!(below.median > 98.0 && above.median < 99.2);
        assert!(snap.bytes() < 4_096, "单曲快照必须极小: {}", snap.bytes());
        assert!(snap.at(0.0).view("missing", Difficulty::In).is_none());
    }

    #[test]
    fn dirty_flag_coalesces_and_snapshot_swap_never_blocks_readers() {
        take_dirty();
        mark_dirty();
        mark_dirty();
        assert!(take_dirty(), "期间所有写入必须合并成一次刷新");
        assert!(!take_dirty(), "取走后必须归零");

        let first = PeerSnapshot::from_rows([sample(99.0)]);
        publish(first);
        let handle = std::thread::spawn(|| {
            let mut seen = 0usize;
            let mut last = 0.0_f64;
            for _ in 0..50_000 {
                let guard = snapshot();
                if guard.ready {
                    let view = guard.at(0.25 * 60.0).view("song", Difficulty::In).expect("视图");
                    assert!(view.users >= 1.0);
                    seen += 1;
                    last = view.rate(99.0);
                }
                assert!((0.0..=1.0).contains(&last));
            }
            seen
        });
        for round in 1..=200 {
            let bucket = 60u16;
            let mut rows: Vec<PeerRow> = Vec::new();
            for _ in 0..round {
                rows.push(PeerRow {
                    bucket,
                    song_id: String::from("song"),
                    difficulty: Difficulty::In.index(),
                    bin: bin_of(99.5),
                    count: 1,
                });
            }
            publish(PeerSnapshot::from_rows(rows));
        }
        let seen = handle.join().expect("读线程不得被写路径阻塞");
        assert!(seen > 0, "并发读必须观测到不可变快照");
    }
}
