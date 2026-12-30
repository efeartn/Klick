use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rand::rngs::ThreadRng;
use rand::Rng;
use rand_distr::{Distribution, Normal, Triangular};

use crate::core::config::MAX_SEQUENCE_POINTS;
use crate::core::input_backend::{InputBackend, MouseButton};
use crate::core::timing::{HighResolutionTimer, StopSignal};
use crate::core::validation::{MAX_INTERVAL_MS, MIN_INTERVAL_MS};

pub const CORNER_FAILSAFE_PX: i32 = 2;

pub fn is_in_failsafe_corner(
    x: i32,
    y: i32,
    margin: i32,
    virtual_origin: Option<(i32, i32)>,
) -> bool {
    let in_primary = (0..=margin).contains(&x) && (0..=margin).contains(&y);
    let in_virtual = virtual_origin.is_some_and(|(vx, vy)| {
        (vx..=vx.saturating_add(margin)).contains(&x)
            && (vy..=vy.saturating_add(margin)).contains(&y)
    });
    in_primary || in_virtual
}

#[derive(Debug, Clone)]
pub struct ClickSettings {
    pub interval_ms: f64,
    pub button: MouseButton,
    pub double_click: bool,
    pub hold_button: bool,
    pub repeat_count: u64,      // 0 = infinite
    pub max_duration_secs: f64, // 0.0 = unlimited
    pub fixed_position: Option<(i32, i32)>,
    pub sequence_points: Vec<(i32, i32)>,
    pub sequence_random: bool,
    pub humanize: bool,
    pub jitter_pct: f64,
    pub hold_min_ms: f64,
    pub hold_max_ms: f64,
    pub position_jitter_px: i32,
    pub corner_failsafe: bool,
}

impl Default for ClickSettings {
    fn default() -> Self {
        Self {
            interval_ms: 10.0,
            button: MouseButton::Left,
            double_click: false,
            hold_button: false,
            repeat_count: 0,
            max_duration_secs: 0.0,
            fixed_position: None,
            sequence_points: Vec::new(),
            sequence_random: false,
            humanize: false,
            jitter_pct: 15.0,
            hold_min_ms: 18.0,
            hold_max_ms: 42.0,
            position_jitter_px: 2,
            corner_failsafe: true,
        }
    }
}

impl ClickSettings {
    pub fn sanitized(&self) -> Self {
        let safe_f = |v: f64, d: f64| if v.is_finite() { v } else { d };
        let mut hold_lo = safe_f(self.hold_min_ms, 18.0).clamp(0.0, 500.0);
        let mut hold_hi = safe_f(self.hold_max_ms, 42.0).clamp(0.0, 500.0);
        if hold_lo > hold_hi {
            std::mem::swap(&mut hold_lo, &mut hold_hi);
        }
        let max_duration_secs =
            if self.max_duration_secs.is_finite() && self.max_duration_secs > 0.0 {
                self.max_duration_secs.clamp(0.1, 86_400.0)
            } else {
                0.0
            };
        let sequence_points = self
            .sequence_points
            .iter()
            .take(MAX_SEQUENCE_POINTS)
            .map(|&(x, y)| (x.clamp(-32768, 32767), y.clamp(-32768, 32767)))
            .collect();
        Self {
            interval_ms: safe_f(self.interval_ms, 10.0).clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS),
            button: self.button,
            double_click: self.double_click && !self.hold_button,
            hold_button: self.hold_button,
            repeat_count: if self.hold_button {
                0
            } else {
                self.repeat_count.min(10_000_000)
            },
            max_duration_secs,
            fixed_position: self.fixed_position,
            sequence_points,
            sequence_random: self.sequence_random,
            humanize: self.humanize,
            jitter_pct: safe_f(self.jitter_pct, 15.0).clamp(0.0, 80.0),
            hold_min_ms: hold_lo,
            hold_max_ms: hold_hi,
            position_jitter_px: self.position_jitter_px.clamp(0, 50),
            corner_failsafe: self.corner_failsafe,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Stopped,
    Completed,
    Failsafe,
}

#[derive(Debug, Clone, Copy)]
pub struct EngineSnapshot {
    pub active: bool,
    pub total: u64,
    pub run_clicks: u64,
    pub target: u64,
    pub target_duration_secs: f64,
    pub current_point_idx: usize,
    pub cps: usize,
    pub elapsed_secs: f64,
}

pub type StoppedCallback = Arc<dyn Fn(StopReason) + Send + Sync>;

struct TimingState {
    timestamps: VecDeque<Instant>,
    run_start: Option<Instant>,
    last_elapsed_secs: f64,
}

impl TimingState {
    fn prune(&mut self, now: Instant) {
        while self
            .timestamps
            .front()
            .is_some_and(|&t| now.saturating_duration_since(t) > Duration::from_secs(1))
        {
            self.timestamps.pop_front();
        }
    }
}

struct WorkerSlot {
    handle: Option<JoinHandle<()>>,
    stop_signal: Option<Arc<StopSignal>>,
}

pub struct ClickEngine {
    backend: Arc<dyn InputBackend>,
    on_stopped: Option<StoppedCallback>,
    worker: Mutex<WorkerSlot>,
    active: AtomicBool,
    click_count: AtomicU64,
    run_clicks: AtomicU64,
    target_count: AtomicU64,
    target_duration_ms: AtomicU64,
    current_point_idx: AtomicUsize,
    held_button: Mutex<Option<MouseButton>>,
    timing: Mutex<TimingState>,
}

impl ClickEngine {
    pub fn with_backend(
        backend: Arc<dyn InputBackend>,
        on_stopped: Option<StoppedCallback>,
    ) -> Self {
        Self {
            backend,
            on_stopped,
            worker: Mutex::new(WorkerSlot {
                handle: None,
                stop_signal: None,
            }),
            active: AtomicBool::new(false),
            click_count: AtomicU64::new(0),
            run_clicks: AtomicU64::new(0),
            target_count: AtomicU64::new(0),
            target_duration_ms: AtomicU64::new(0),
            current_point_idx: AtomicUsize::new(0),
            held_button: Mutex::new(None),
            timing: Mutex::new(TimingState {
                timestamps: VecDeque::new(),
                run_start: None,
                last_elapsed_secs: 0.0,
            }),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let active = self.is_active();
        let total = self.click_count.load(Ordering::Relaxed);
        let run_clicks = self.run_clicks.load(Ordering::Relaxed);
        let target = self.target_count.load(Ordering::Relaxed);
        let target_duration_secs = self.target_duration_ms.load(Ordering::Relaxed) as f64 / 1000.0;
        let current_point_idx = self.current_point_idx.load(Ordering::Relaxed);
        let now = Instant::now();

        let mut t = self.timing.lock().unwrap_or_else(|e| e.into_inner());
        if active {
            t.prune(now);
        }
        let cps = if active { t.timestamps.len() } else { 0 };
        let elapsed_secs = if active {
            t.run_start
                .map(|s| now.saturating_duration_since(s).as_secs_f64())
                .unwrap_or(0.0)
        } else {
            t.last_elapsed_secs
        };
        EngineSnapshot {
            active,
            total,
            run_clicks,
            target,
            target_duration_secs,
            current_point_idx,
            cps,
            elapsed_secs,
        }
    }

    pub fn clear_idle_targets(&self) {
        if !self.is_active() {
            self.run_clicks.store(0, Ordering::Relaxed);
            self.target_count.store(0, Ordering::Relaxed);
            self.target_duration_ms.store(0, Ordering::Relaxed);
            self.current_point_idx.store(0, Ordering::Relaxed);
        }
    }

    pub fn reset_stats(&self) {
        self.click_count.store(0, Ordering::Relaxed);
        self.clear_idle_targets();
        let mut t = self.timing.lock().unwrap_or_else(|e| e.into_inner());
        t.timestamps.clear();
        t.last_elapsed_secs = 0.0;
        if self.is_active() {
            t.run_start = Some(Instant::now());
        } else {
            t.run_start = None;
        }
    }

    pub fn start(self: &Arc<Self>, settings: ClickSettings) -> bool {
        let mut slot = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        if self.active.load(Ordering::Acquire) {
            return false;
        }
        if let Some(prev) = slot.handle.take() {
            if let Some(sig) = &slot.stop_signal {
                sig.set();
            }
            let _ = prev.join();
        }

        let sanitized = settings.sanitized();
        let stop_signal = Arc::new(StopSignal::new());
        let clicks_per_action = if sanitized.double_click { 2u64 } else { 1u64 };
        let target_ms = (sanitized.max_duration_secs * 1000.0).round() as u64;
        self.run_clicks.store(0, Ordering::Relaxed);
        let target_count = if sanitized.hold_button {
            0
        } else {
            sanitized.repeat_count.saturating_mul(clicks_per_action)
        };
        self.target_count.store(target_count, Ordering::Relaxed);
        self.target_duration_ms.store(target_ms, Ordering::Relaxed);
        self.current_point_idx.store(0, Ordering::Relaxed);
        {
            let mut t = self.timing.lock().unwrap_or_else(|e| e.into_inner());
            t.timestamps.clear();
            if t.timestamps.capacity() < 128 {
                t.timestamps.reserve(128);
            }
            t.run_start = Some(Instant::now());
            t.last_elapsed_secs = 0.0;
        }
        self.active.store(true, Ordering::Release);

        let engine = Arc::clone(self);
        let sig_worker = Arc::clone(&stop_signal);
        let handle = thread::Builder::new()
            .name("KlickWorker".to_string())
            .spawn(move || engine.run_worker(sanitized, sig_worker))
            .expect("failed to spawn clicker worker");

        slot.stop_signal = Some(stop_signal);
        slot.handle = Some(handle);
        true
    }

    pub fn stop(&self, wait: bool) -> bool {
        let (was_active, handle) = {
            let mut slot = self.worker.lock().unwrap_or_else(|e| e.into_inner());
            let was_active = self.finish_run();
            if let Some(sig) = &slot.stop_signal {
                sig.set();
            }
            self.release_held();
            let h = if wait { slot.handle.take() } else { None };
            (was_active, h)
        };

        if let Some(h) = handle {
            if h.thread().id() != thread::current().id() {
                let _ = h.join();
            }
        }
        was_active
    }

    // Manual stop and worker completion can race. Only the first one freezes elapsed time.
    fn finish_run(&self) -> bool {
        let mut t = self.timing.lock().unwrap_or_else(|e| e.into_inner());
        let was_active = self.active.swap(false, Ordering::AcqRel);
        if let Some(start) = t.run_start.take() {
            t.last_elapsed_secs = start.elapsed().as_secs_f64();
        }
        t.timestamps.clear();
        was_active
    }

    fn press_button(&self, button: MouseButton, stop: &StopSignal) -> bool {
        let mut held = self.held_button.lock().unwrap_or_else(|e| e.into_inner());
        if stop.is_set() {
            return false;
        }
        *held = Some(button);
        self.backend.press(button);
        true
    }

    pub fn release_held(&self) {
        let mut held = self.held_button.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(btn) = held.take() {
            self.backend.release(btn);
        }
    }

    fn run_worker(&self, s: ClickSettings, stop: Arc<StopSignal>) {
        let _hr_timer = HighResolutionTimer::new(1);
        let mut rng = rand::thread_rng();
        let period_s = s.interval_ms / 1000.0;
        let period = Duration::from_secs_f64(period_s);
        let sigma_s = if s.humanize {
            period_s * s.jitter_pct / 100.0
        } else {
            0.0
        };
        let use_hold = s.humanize && s.hold_max_ms > 0.0;
        let hold_cap_s = period_s * 0.6;
        let clicks_per_action = if s.double_click { 2 } else { 1 };
        let double_gap_s = (period_s * 0.25).min(0.008);

        let spread = if s.humanize { s.position_jitter_px } else { 0 };
        let virtual_origin = self.backend.virtual_origin();
        let targets = if s.sequence_points.is_empty() {
            s.fixed_position.as_slice()
        } else {
            &s.sequence_points[..]
        };
        let check_corner = s.corner_failsafe
            && !targets.iter().any(|&(x, y)| {
                is_in_failsafe_corner(x, y, CORNER_FAILSAFE_PX + spread, virtual_origin)
            });

        let hold_dist = if use_hold && (s.hold_max_ms - s.hold_min_ms).abs() >= 1e-6 {
            let mode = (s.hold_min_ms + s.hold_max_ms) * 0.5;
            Triangular::new(s.hold_min_ms, s.hold_max_ms, mode).ok()
        } else {
            None
        };
        let normal_dist = if sigma_s > 0.0 {
            Normal::new(0.0, sigma_s).ok()
        } else {
            None
        };

        let mut remaining = s.repeat_count;
        let mut seq_idx: usize = 0;
        let end_deadline = (s.max_duration_secs > 0.0)
            .then(|| Instant::now() + Duration::from_secs_f64(s.max_duration_secs));
        let limit = |deadline: Instant| end_deadline.map_or(deadline, |end| deadline.min(end));
        let wait =
            |seconds| stop.wait_until(limit(Instant::now() + Duration::from_secs_f64(seconds)));
        let mut jitter_anchor: Option<(i32, i32)> = None;
        let mut last_jitter_pos: Option<(i32, i32)> = None;
        let mut rel_offset: (i32, i32) = (0, 0);
        let mut next_deadline = Instant::now();
        let mut last_corner_check: Option<Instant> = None;
        const CORNER_CHECK_INTERVAL: Duration = Duration::from_millis(20);
        let mut reason = StopReason::Stopped;

        if s.hold_button {
            if check_corner
                && self.backend.position().is_some_and(|(x, y)| {
                    is_in_failsafe_corner(x, y, CORNER_FAILSAFE_PX, virtual_origin)
                })
            {
                reason = StopReason::Failsafe;
            } else {
                if let Some(&(fx, fy)) = targets.first() {
                    let (mut tx, mut ty) = if spread > 0 {
                        jitter_point(&mut rng, fx, fy, spread)
                    } else {
                        (fx, fy)
                    };
                    if check_corner
                        && !is_in_failsafe_corner(fx, fy, CORNER_FAILSAFE_PX, virtual_origin)
                        && is_in_failsafe_corner(tx, ty, CORNER_FAILSAFE_PX, virtual_origin)
                    {
                        tx = fx;
                        ty = fy;
                    }
                    self.backend.move_to(tx, ty);
                }
                if !stop.is_set() && self.press_button(s.button, &stop) {
                    self.click_count.fetch_add(1, Ordering::Relaxed);
                    self.run_clicks.fetch_add(1, Ordering::Relaxed);
                    const HOLD_POLL_SLICE: Duration = Duration::from_millis(50);
                    loop {
                        let now = Instant::now();
                        if end_deadline.is_some_and(|end| now >= end) {
                            reason = StopReason::Completed;
                            break;
                        }
                        if !stop.wait_until(limit(now + HOLD_POLL_SLICE)) {
                            break;
                        }
                        if check_corner
                            && self.backend.position().is_some_and(|(x, y)| {
                                is_in_failsafe_corner(x, y, CORNER_FAILSAFE_PX, virtual_origin)
                            })
                        {
                            reason = StopReason::Failsafe;
                            break;
                        }
                    }
                }
            }
            self.finish_run();
            self.release_held();
            if let Some(cb) = &self.on_stopped {
                cb(reason);
            }
            return;
        }

        'run: while !stop.is_set() {
            let iter_now = Instant::now();
            if end_deadline.is_some_and(|end| iter_now >= end) {
                reason = StopReason::Completed;
                break;
            }
            let mut cached_pos: Option<(i32, i32)> = None;
            if check_corner
                && last_corner_check
                    .is_none_or(|t| iter_now.saturating_duration_since(t) >= CORNER_CHECK_INTERVAL)
            {
                last_corner_check = Some(iter_now);
                cached_pos = self.backend.position();
                if cached_pos.is_some_and(|(x, y)| {
                    is_in_failsafe_corner(x, y, CORNER_FAILSAFE_PX, virtual_origin)
                }) {
                    reason = StopReason::Failsafe;
                    break;
                }
            }

            if targets.len() > 1 {
                let pick = if s.sequence_random {
                    rng.gen_range(0..targets.len())
                } else {
                    let cur = seq_idx;
                    seq_idx = (seq_idx + 1) % targets.len();
                    cur
                };
                self.current_point_idx.store(pick, Ordering::Relaxed);
                let (fx, fy) = targets[pick];
                let (x, y) = if spread > 0 {
                    jitter_point(&mut rng, fx, fy, spread)
                } else {
                    (fx, fy)
                };
                self.backend.move_to(x, y);
            } else if let Some(&(fx, fy)) = targets.first() {
                let (x, y) = if spread > 0 {
                    jitter_point(&mut rng, fx, fy, spread)
                } else {
                    (fx, fy)
                };
                self.backend.move_to(x, y);
            } else if spread > 0 {
                if let Some(cur) = cached_pos.or_else(|| self.backend.position()) {
                    if jitter_anchor.is_none() || Some(cur) != last_jitter_pos {
                        jitter_anchor = Some(cur);
                    }
                    if let Some((ax, ay)) = jitter_anchor {
                        let (mut jx, mut jy) = jitter_point(&mut rng, ax, ay, s.position_jitter_px);
                        if check_corner
                            && !is_in_failsafe_corner(ax, ay, CORNER_FAILSAFE_PX, virtual_origin)
                            && is_in_failsafe_corner(jx, jy, CORNER_FAILSAFE_PX, virtual_origin)
                        {
                            jx = ax;
                            jy = ay;
                        }
                        last_jitter_pos = Some((jx, jy));
                        self.backend.move_to(jx, jy);
                    }
                } else {
                    let (tx, ty) = jitter_point(&mut rng, 0, 0, s.position_jitter_px);
                    let dx = tx - rel_offset.0;
                    let dy = ty - rel_offset.1;
                    rel_offset = (tx, ty);
                    if dx != 0 || dy != 0 {
                        self.backend.move_relative(dx, dy);
                    }
                }
            }

            let mut last_click_at: Option<Instant> = None;
            for idx in 0..clicks_per_action {
                if stop.is_set() {
                    break 'run;
                }
                if end_deadline.is_some_and(|end| Instant::now() >= end) {
                    reason = StopReason::Completed;
                    break 'run;
                }
                let gap_s = if use_hold {
                    let sampled_ms = hold_dist
                        .as_ref()
                        .map(|dist| dist.sample(&mut rng))
                        .unwrap_or(s.hold_min_ms);
                    let hold_s = (sampled_ms / 1000.0).min(hold_cap_s / clicks_per_action as f64);
                    if !self.press_button(s.button, &stop) {
                        break 'run;
                    }
                    wait(hold_s);
                    self.release_held();
                    hold_s
                } else {
                    self.backend.click(s.button);
                    double_gap_s
                };

                let click_now = Instant::now();
                last_click_at = Some(click_now);
                self.click_count.fetch_add(1, Ordering::Relaxed);
                self.run_clicks.fetch_add(1, Ordering::Relaxed);
                self.record_timestamp(click_now);

                if stop.is_set() || (idx + 1 < clicks_per_action && !wait(gap_s)) {
                    break 'run;
                }
            }

            if remaining > 0 {
                remaining -= 1;
                if remaining == 0 {
                    reason = StopReason::Completed;
                    break;
                }
            }

            next_deadline += if let Some(normal) = &normal_dist {
                let noise = normal.sample(&mut rng).clamp(-2.5 * sigma_s, 2.5 * sigma_s);
                Duration::from_secs_f64((period_s + noise).max(MIN_INTERVAL_MS / 1000.0))
            } else {
                period
            };
            let now = if !use_hold && clicks_per_action == 1 {
                last_click_at.unwrap_or_else(Instant::now)
            } else {
                Instant::now()
            };
            if next_deadline + period < now {
                next_deadline = now;
            }
            let target_wake = limit(next_deadline);
            if check_corner {
                const SLOW_FAILSAFE_SLICE: Duration = Duration::from_millis(100);
                loop {
                    let now = Instant::now();
                    if now >= target_wake {
                        break;
                    }
                    let slice_end = (now + SLOW_FAILSAFE_SLICE).min(target_wake);
                    if !stop.wait_until(slice_end) {
                        break 'run;
                    }
                    if slice_end < target_wake {
                        last_corner_check = Some(Instant::now());
                        if self.backend.position().is_some_and(|(x, y)| {
                            is_in_failsafe_corner(x, y, CORNER_FAILSAFE_PX, virtual_origin)
                        }) {
                            reason = StopReason::Failsafe;
                            break 'run;
                        }
                    }
                }
            } else if !stop.wait_until(target_wake) {
                break;
            }
        }

        if rel_offset != (0, 0) {
            self.backend.move_relative(-rel_offset.0, -rel_offset.1);
        }
        self.finish_run();
        self.release_held();

        if let Some(cb) = &self.on_stopped {
            cb(reason);
        }
    }

    fn record_timestamp(&self, now: Instant) {
        let mut t = self.timing.lock().unwrap_or_else(|e| e.into_inner());
        // Keep a bounded rolling window even when the UI is minimized.
        if t.timestamps.len() >= 256 {
            t.prune(now);
            if t.timestamps.len() >= 4096 {
                t.timestamps.pop_front();
            }
        }
        t.timestamps.push_back(now);
    }
}

fn jitter_point(rng: &mut ThreadRng, x: i32, y: i32, radius: i32) -> (i32, i32) {
    let r = (radius as f64) * rng.gen::<f64>().sqrt();
    let angle = rng.gen_range(0.0..TAU);
    let dx = (r * angle.cos()).round() as i32;
    let dy = (r * angle.sin()).round() as i32;
    (x + dx, y + dy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::input_backend::{DummyBackend, DummyEvent};
    use std::sync::mpsc;

    #[test]
    fn fixed_repeat_completes_and_resets_cps_on_stop() {
        let backend = Arc::new(DummyBackend::new((300, 300)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |reason| {
                let _ = tx.send(reason);
            })),
        ));

        let settings = ClickSettings {
            interval_ms: 2.0,
            repeat_count: 5,
            corner_failsafe: false,
            ..Default::default()
        };
        assert!(engine.start(settings));
        let reason = rx.recv_timeout(Duration::from_secs(2)).expect("stopped");
        assert_eq!(reason, StopReason::Completed);
        thread::sleep(Duration::from_millis(15));

        let snap = engine.snapshot();
        assert!(!snap.active);
        assert_eq!(snap.total, 5);
        assert_eq!(snap.cps, 0);
        assert_eq!(
            backend
                .events()
                .iter()
                .filter(|e| matches!(e, DummyEvent::Click(MouseButton::Left)))
                .count(),
            5
        );
    }

    #[test]
    fn anchored_follow_cursor_spread_has_zero_drift() {
        let backend = Arc::new(DummyBackend::new((500, 500)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));

        let settings = ClickSettings {
            interval_ms: 1.0,
            repeat_count: 25,
            fixed_position: None,
            humanize: true,
            jitter_pct: 0.0,
            hold_min_ms: 0.0,
            hold_max_ms: 0.0,
            position_jitter_px: 4,
            corner_failsafe: false,
            ..Default::default()
        };
        assert!(engine.start(settings));
        rx.recv_timeout(Duration::from_secs(2)).unwrap();

        for ev in backend.events() {
            if let DummyEvent::Move(x, y) = ev {
                assert!(
                    (x - 500).abs() <= 5 && (y - 500).abs() <= 5,
                    "drifted too far: ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn corner_failsafe_stops_run() {
        let backend = Arc::new(DummyBackend::new((0, 0)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend,
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 5.0,
            corner_failsafe: true,
            ..Default::default()
        };
        assert!(engine.start(settings));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Failsafe
        );
    }

    #[test]
    fn guaranteed_mouse_release_when_stopped_mid_hold() {
        let backend = Arc::new(DummyBackend::new((400, 400)));
        let engine = Arc::new(ClickEngine::with_backend(backend.clone(), None));
        let settings = ClickSettings {
            interval_ms: 500.0,
            humanize: true,
            hold_min_ms: 200.0,
            hold_max_ms: 200.0,
            corner_failsafe: false,
            ..Default::default()
        };
        assert!(engine.start(settings));
        thread::sleep(Duration::from_millis(30));
        engine.stop(true);
        let events = backend.events();
        let presses = events
            .iter()
            .filter(|e| matches!(e, DummyEvent::Press(_)))
            .count();
        let releases = events
            .iter()
            .filter(|e| matches!(e, DummyEvent::Release(_)))
            .count();
        assert_eq!(presses, releases);
    }

    #[test]
    fn relative_follow_cursor_spread_has_zero_drift() {
        let backend = Arc::new(DummyBackend::with_unknown_pos());
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 1.0,
            repeat_count: 15,
            fixed_position: None,
            humanize: true,
            jitter_pct: 0.0,
            hold_min_ms: 0.0,
            hold_max_ms: 0.0,
            position_jitter_px: 5,
            corner_failsafe: false,
            ..Default::default()
        };
        assert!(engine.start(settings));
        rx.recv_timeout(Duration::from_secs(2)).unwrap();

        let (sum_dx, sum_dy) = backend.events().into_iter().fold((0, 0), |(sx, sy), ev| {
            if let DummyEvent::MoveRel(dx, dy) = ev {
                (sx + dx, sy + dy)
            } else {
                (sx, sy)
            }
        });
        assert_eq!((sum_dx, sum_dy), (0, 0));
    }

    #[test]
    fn double_stop_preserves_elapsed_duration() {
        let backend = Arc::new(DummyBackend::new((400, 400)));
        let engine = Arc::new(ClickEngine::with_backend(backend, None));
        let settings = ClickSettings {
            interval_ms: 50.0,
            corner_failsafe: false,
            ..Default::default()
        };
        assert!(engine.start(settings));
        thread::sleep(Duration::from_millis(25));
        engine.stop(true);
        let first_elapsed = engine.snapshot().elapsed_secs;
        assert!(first_elapsed > 0.0);

        thread::sleep(Duration::from_millis(30));
        engine.stop(false);
        let second_elapsed = engine.snapshot().elapsed_secs;
        assert!((second_elapsed - first_elapsed).abs() < 1e-9);
    }

    #[test]
    fn second_fixed_run_resets_run_clicks_and_preserves_session_total() {
        let backend = Arc::new(DummyBackend::new((350, 350)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend,
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 2.0,
            repeat_count: 4,
            corner_failsafe: false,
            ..Default::default()
        };

        assert!(engine.start(settings.clone()));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );
        thread::sleep(Duration::from_millis(10));

        assert!(engine.start(settings));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );
        thread::sleep(Duration::from_millis(10));

        let snap = engine.snapshot();
        assert_eq!(snap.run_clicks, 4);
        assert_eq!(snap.target, 4);
        assert_eq!(snap.total, 8);
    }

    #[test]
    fn double_click_fixed_repeat_matches_target() {
        let backend = Arc::new(DummyBackend::new((350, 350)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend,
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 5.0,
            repeat_count: 5,
            double_click: true,
            corner_failsafe: false,
            ..Default::default()
        };

        assert!(engine.start(settings));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );
        thread::sleep(Duration::from_millis(10));

        let snap = engine.snapshot();
        assert_eq!(snap.run_clicks, 10);
        assert_eq!(snap.target, 10);
        assert_eq!(snap.total, 10);
    }

    #[test]
    fn timer_releases_hold_without_waiting_for_second_click() {
        let backend = Arc::new(DummyBackend::new((400, 400)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |reason| tx.send(reason).unwrap())),
        ));
        assert!(engine.start(ClickSettings {
            interval_ms: 2000.0,
            max_duration_secs: 0.1,
            double_click: true,
            humanize: true,
            hold_min_ms: 500.0,
            hold_max_ms: 500.0,
            position_jitter_px: 0,
            ..Default::default()
        }));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );
        let snap = engine.snapshot();
        assert!(snap.elapsed_secs < 0.45, "timer overran: {snap:?}");
        assert_eq!(snap.run_clicks, 1);
        assert!(matches!(
            backend.events().as_slice(),
            [DummyEvent::Press(_), DummyEvent::Release(_)]
        ));
    }

    #[test]
    fn timer_duration_stops_run_as_completed() {
        let backend = Arc::new(DummyBackend::new((400, 400)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend,
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 15.0,
            max_duration_secs: 0.12,
            corner_failsafe: false,
            ..Default::default()
        };

        assert!(engine.start(settings));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );
        thread::sleep(Duration::from_millis(10));
        let snap = engine.snapshot();
        assert!(!snap.active);
        assert!(snap.total >= 1);
        assert!((snap.target_duration_secs - 0.12).abs() < 1e-3);
    }

    #[test]
    fn multi_point_sequence_cycles_in_order() {
        let backend = Arc::new(DummyBackend::new((100, 100)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 2.0,
            repeat_count: 5,
            sequence_points: vec![(100, 100), (250, 150), (400, 300)],
            corner_failsafe: false,
            ..Default::default()
        };

        assert!(engine.start(settings));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );

        let moves: Vec<(i32, i32)> = backend
            .events()
            .into_iter()
            .filter_map(|e| match e {
                DummyEvent::Move(x, y) => Some((x, y)),
                _ => None,
            })
            .collect();
        assert_eq!(
            moves,
            vec![(100, 100), (250, 150), (400, 300), (100, 100), (250, 150)]
        );
    }

    #[test]
    fn negative_secondary_monitor_coords_do_not_trigger_failsafe() {
        // Middle of a secondary monitor at (-1920, -1080) must NOT false-trigger failsafe.
        let backend = Arc::new(DummyBackend::with_virtual_origin(
            (-500, -100),
            (-1920, -1080),
        ));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend,
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        let settings = ClickSettings {
            interval_ms: 2.0,
            repeat_count: 3,
            corner_failsafe: true,
            ..Default::default()
        };
        assert!(engine.start(settings));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Completed
        );

        // Top-left of the virtual desktop (-1920, -1080) SHOULD trigger failsafe.
        let v_corner = Arc::new(DummyBackend::with_virtual_origin(
            (-1919, -1079),
            (-1920, -1080),
        ));
        let (tx2, rx2) = mpsc::channel();
        let engine2 = Arc::new(ClickEngine::with_backend(
            v_corner,
            Some(Arc::new(move |r| {
                let _ = tx2.send(r);
            })),
        ));
        assert!(engine2.start(ClickSettings {
            interval_ms: 5.0,
            corner_failsafe: true,
            ..Default::default()
        }));
        assert_eq!(
            rx2.recv_timeout(Duration::from_secs(2)).unwrap(),
            StopReason::Failsafe
        );
    }

    #[test]
    fn corner_failsafe_interrupts_slow_interval_wait() {
        let backend = Arc::new(DummyBackend::new((300, 300)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        assert!(engine.start(ClickSettings {
            interval_ms: 5_000.0,
            corner_failsafe: true,
            ..Default::default()
        }));
        thread::sleep(Duration::from_millis(30));
        backend.set_cursor((0, 0));
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(600)),
            Ok(StopReason::Failsafe)
        );
    }

    #[test]
    fn follow_cursor_spread_near_corner_does_not_self_failsafe() {
        let backend = Arc::new(DummyBackend::new((4, 4)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        assert!(engine.start(ClickSettings {
            interval_ms: 1.0,
            repeat_count: 40,
            fixed_position: None,
            humanize: true,
            jitter_pct: 0.0,
            hold_min_ms: 0.0,
            hold_max_ms: 0.0,
            position_jitter_px: 10,
            corner_failsafe: true,
            ..Default::default()
        }));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)),
            Ok(StopReason::Completed)
        );
        for ev in backend.events() {
            if let DummyEvent::Move(x, y) = ev {
                assert!(
                    !is_in_failsafe_corner(x, y, CORNER_FAILSAFE_PX, Some((0, 0))),
                    "spread moved into failsafe corner: ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn continuous_hold_presses_once_and_releases_on_timer() {
        let backend = Arc::new(DummyBackend::new((200, 200)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        assert!(engine.start(ClickSettings {
            hold_button: true,
            max_duration_secs: 0.12,
            corner_failsafe: false,
            ..Default::default()
        }));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)),
            Ok(StopReason::Completed)
        );
        let events = backend.events();
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, DummyEvent::Press(MouseButton::Left)))
                .count(),
            1
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, DummyEvent::Release(MouseButton::Left)))
                .count(),
            1
        );
    }

    #[test]
    fn continuous_hold_stops_on_corner_failsafe() {
        let backend = Arc::new(DummyBackend::new((300, 300)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        assert!(engine.start(ClickSettings {
            hold_button: true,
            corner_failsafe: true,
            ..Default::default()
        }));
        thread::sleep(Duration::from_millis(25));
        backend.set_cursor((0, 0));
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(500)),
            Ok(StopReason::Failsafe)
        );
        assert!(backend
            .events()
            .iter()
            .any(|e| matches!(e, DummyEvent::Release(MouseButton::Left))));
    }

    #[test]
    fn random_sequence_visits_valid_targets() {
        let pts = vec![(100, 100), (200, 200), (300, 300), (400, 400)];
        let backend = Arc::new(DummyBackend::new((50, 50)));
        let (tx, rx) = mpsc::channel();
        let engine = Arc::new(ClickEngine::with_backend(
            backend.clone(),
            Some(Arc::new(move |r| {
                let _ = tx.send(r);
            })),
        ));
        assert!(engine.start(ClickSettings {
            interval_ms: 1.0,
            repeat_count: 30,
            sequence_points: pts.clone(),
            sequence_random: true,
            corner_failsafe: false,
            ..Default::default()
        }));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)),
            Ok(StopReason::Completed)
        );
        let mut seen = std::collections::HashSet::new();
        for ev in backend.events() {
            if let DummyEvent::Move(x, y) = ev {
                assert!(pts.contains(&(x, y)), "unexpected target ({x}, {y})");
                seen.insert((x, y));
            }
        }
        assert!(seen.len() >= 2, "expected random sequence to vary targets");
    }
}
