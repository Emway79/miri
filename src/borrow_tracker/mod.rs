use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::num::NonZero;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{fmt, mem};

use rustc_abi::Size;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_middle::mir::{Mutability, RetagKind};
use rustc_middle::ty::layout::HasTypingEnv;
use rustc_middle::ty::{self, Ty};
use rustc_span::FileName;
use smallvec::SmallVec;

use crate::borrow_tracker::disable_mut_const::{ConstMut, EvalContextExt as _};
use crate::borrow_tracker::harness::EvalContextPrivExt as _;
use crate::borrow_tracker::stacked_borrows::EvalContextPrivExt as _;
use crate::borrow_tracker::stacked_borrows::diagnostics::{RetagCause, RetagInfo};
use crate::borrow_tracker::tree_borrows::EvalContextPrivExt as _;
use crate::*;
pub mod disable_mut_const;
pub mod harness;
pub mod stacked_borrows;
pub mod tree_borrows;

fn borrow_harness_precise_interior_mut() -> bool {
    !std::env::args().any(|arg| arg == "-Zmiri-tree-borrows-no-precise-interior-mut")
}

#[derive(Clone, Debug)]
pub enum BorrowEvent {
    Alloc {
        alloc_id: AllocId,
        alloc_size: Size,
        tag: Option<LogTag>,
        kind: BorrowAllocKind,
    },
    Dealloc {
        alloc_id: AllocId,
        alloc_size: Size,
        tag: Option<LogTag>,
    },
    Access {
        kind: AccessKind,
        alloc_id: AllocId,
        range: AllocRange,
        tag: Option<LogTag>,
    },
    Retag {
        perm: PointerType,
        alloc_id: AllocId,
        range: AllocRange,
        old_tag: Option<LogTag>,
        new_tag: Option<LogTag>,
        im_ranges: SmallVec<[(AllocRange, IMKind); 2]>,
        protector: Protector,
    },
    FnEnd {
        fn_id: u64,
    },
    Expose {
        alloc_id: AllocId,
        tag: LogTag,
    },
}

#[derive(Copy, Clone, Debug)]
enum BorrowEventCounterKind {
    Access,
    Retag,
    Alloc,
    Dealloc,
    FnEnd,
    Expose,
}

#[derive(Copy, Clone, Debug, Default)]
struct BorrowEventCounts {
    access: u64,
    retag: u64,
    alloc: u64,
    dealloc: u64,
    fn_end: u64,
    expose: u64,
    total: u64,
}

impl BorrowEventCounts {
    fn record(&mut self, kind: BorrowEventCounterKind) {
        self.total += 1;
        match kind {
            BorrowEventCounterKind::Access => self.access += 1,
            BorrowEventCounterKind::Retag => self.retag += 1,
            BorrowEventCounterKind::Alloc => self.alloc += 1,
            BorrowEventCounterKind::Dealloc => self.dealloc += 1,
            BorrowEventCounterKind::FnEnd => self.fn_end += 1,
            BorrowEventCounterKind::Expose => self.expose += 1,
        }
    }
}

#[derive(Debug)]
struct BorrowEventProgress {
    counts: BorrowEventCounts,
    start: Instant,
    last_log: Instant,
    last_total: u64,
    interval: Duration,
}

impl BorrowEventProgress {
    const CHECK_MASK: u64 = 4095;

    fn from_env() -> Option<Self> {
        std::env::var_os("MIRI_BORROW_EVENT_PROGRESS")?;
        let interval_secs = std::env::var("MIRI_BORROW_EVENT_PROGRESS_INTERVAL_SECS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(60);
        let now = Instant::now();
        Some(Self {
            counts: BorrowEventCounts::default(),
            start: now,
            last_log: now,
            last_total: 0,
            interval: Duration::from_secs(interval_secs),
        })
    }

    fn record(&mut self, kind: BorrowEventCounterKind, method: BorrowTrackerMethod) {
        self.counts.record(kind);
        if self.counts.total & Self::CHECK_MASK == 0 {
            self.maybe_log(method);
        }
    }

    fn maybe_log(&mut self, method: BorrowTrackerMethod) {
        let now = Instant::now();
        if now.duration_since(self.last_log) >= self.interval {
            self.log(method, now, false);
        }
    }

    fn log_final(&mut self, method: BorrowTrackerMethod) {
        if self.counts.total != self.last_total {
            self.log(method, Instant::now(), true);
        }
    }

    fn log(&mut self, method: BorrowTrackerMethod, now: Instant, final_line: bool) {
        let elapsed = now.duration_since(self.start).as_secs_f64();
        let window = now.duration_since(self.last_log).as_secs_f64();
        let window_total = self.counts.total.saturating_sub(self.last_total);
        let total_rate = rate(self.counts.total, elapsed);
        let window_rate = rate(window_total, window);
        eprintln!(
            "[borrow-event-progress] final={} method={} elapsed_sec={:.3} total={} access={} retag={} alloc={} dealloc={} fnend={} expose={} total_rate={:.3} window_rate={:.3}",
            final_line,
            borrow_tracker_method_progress_name(method),
            elapsed,
            self.counts.total,
            self.counts.access,
            self.counts.retag,
            self.counts.alloc,
            self.counts.dealloc,
            self.counts.fn_end,
            self.counts.expose,
            total_rate,
            window_rate,
        );
        self.last_log = now;
        self.last_total = self.counts.total;
    }
}

fn rate(count: u64, seconds: f64) -> f64 {
    if seconds > 0.0 { count as f64 / seconds } else { 0.0 }
}

fn borrow_tracker_method_progress_name(method: BorrowTrackerMethod) -> &'static str {
    match method {
        BorrowTrackerMethod::StackedBorrows => "native-stacked",
        BorrowTrackerMethod::TreeBorrows(_) => "native-tree",
        BorrowTrackerMethod::BorrowHarness => "generated",
        BorrowTrackerMethod::MutabilityTracker => "mutability",
        BorrowTrackerMethod::DisableMutToConst => "disable-mut-to-const",
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BorrowAllocKind {
    Stack,
    CallerLocation,
    Rust,
    Miri,
    C,
    WinHeap,
    WinLocal,
    Machine,
    Runtime,
    Global,
    ExternStatic,
    Tls,
    Mmap,
}

impl From<MemoryKind> for BorrowAllocKind {
    fn from(kind: MemoryKind) -> Self {
        match kind {
            MemoryKind::Stack => Self::Stack,
            MemoryKind::CallerLocation => Self::CallerLocation,
            MemoryKind::Machine(MiriMemoryKind::Rust) => Self::Rust,
            MemoryKind::Machine(MiriMemoryKind::Miri) => Self::Miri,
            MemoryKind::Machine(MiriMemoryKind::C) => Self::C,
            MemoryKind::Machine(MiriMemoryKind::WinHeap) => Self::WinHeap,
            MemoryKind::Machine(MiriMemoryKind::WinLocal) => Self::WinLocal,
            MemoryKind::Machine(MiriMemoryKind::Machine) => Self::Machine,
            MemoryKind::Machine(MiriMemoryKind::Runtime) => Self::Runtime,
            MemoryKind::Machine(MiriMemoryKind::Global) => Self::Global,
            MemoryKind::Machine(MiriMemoryKind::ExternStatic) => Self::ExternStatic,
            MemoryKind::Machine(MiriMemoryKind::Tls) => Self::Tls,
            MemoryKind::Machine(MiriMemoryKind::Mmap) => Self::Mmap,
        }
    }
}

#[derive(Copy, Clone, Hash, PartialEq, Eq, Debug)]
pub enum LogTag {
    Real(BorTag),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Protector {
    Strong(u64),
    Weak(u64),
    None,
}

#[derive(Copy, Clone, Hash, PartialEq, Eq, Debug)]
pub enum PointerType {
    RawMut,
    RawConst,
    Shared,
    Mut,
    TwoPhase,
    InPlaceFnPassing,
}

#[derive(Copy, Clone, Hash, PartialEq, Eq, Debug)]
pub enum IMKind {
    Normal,
    IM,
}

/// Indicates which kind of access is being performed.
#[derive(Copy, Clone, Hash, PartialEq, Eq, Debug)]
pub enum AccessKind {
    Read,
    Write,
}

impl fmt::Display for AccessKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccessKind::Read => write!(f, "read access"),
            AccessKind::Write => write!(f, "write access"),
        }
    }
}

/// Helper struct to track and sequentially map IDs starting from 0.
struct TlaFormatter {
    tag_map: FxHashMap<Option<LogTag>, usize>,
    fn_map: FxHashMap<u64, usize>,
    alloc_map: FxHashMap<AllocId, usize>,
    // Maps (alloc_id, segment_index) → location id
    // where segment_index is into the sorted atomic segments for that alloc
    loc_map: FxHashMap<(AllocId, usize), usize>,
    // Sorted breakpoints per allocation — defines the atomic segments
    breakpoints: FxHashMap<AllocId, BTreeSet<u64>>,
}

impl TlaFormatter {
    fn new(events: &[BorrowEvent]) -> Self {
        let mut breakpoints: FxHashMap<AllocId, BTreeSet<u64>> = FxHashMap::default();

        for event in events {
            match event {
                BorrowEvent::Alloc { alloc_id, alloc_size, .. } => {
                    let bp = breakpoints.entry(*alloc_id).or_default();
                    bp.insert(0);
                    bp.insert(alloc_size.bytes());
                }
                BorrowEvent::Dealloc { alloc_id, alloc_size, .. } => {
                    let bp = breakpoints.entry(*alloc_id).or_default();
                    bp.insert(0);
                    bp.insert(alloc_size.bytes());
                }
                BorrowEvent::Access { alloc_id, range, .. }
                | BorrowEvent::Retag { alloc_id, range, .. } => {
                    let bp = breakpoints.entry(*alloc_id).or_default();
                    bp.insert(range.start.bytes());
                    bp.insert(range.start.bytes() + range.size.bytes());
                }
                _ => {}
            }
        }

        Self {
            tag_map: FxHashMap::default(),
            fn_map: FxHashMap::default(),
            alloc_map: FxHashMap::default(),
            loc_map: FxHashMap::default(),
            breakpoints,
        }
    }

    fn get_locations(&mut self, alloc_id: AllocId, start: u64, size: u64) -> String {
        let end = start + size;
        let bp = self.breakpoints.get(&alloc_id).expect("alloc not seen in prepass");

        // Collect the sorted breakpoints, find the segments that fall within [start, end)
        let sorted: Vec<u64> = bp.iter().copied().collect();
        let mut locs = Vec::new();

        for i in 0..sorted.len().saturating_sub(1) {
            let seg_start = sorted[i];
            let seg_end = sorted[i + 1];
            // Only include segments that are fully within [start, end)
            if seg_start >= start && seg_end <= end {
                let id = self.loc_map.len();
                let l = *self.loc_map.entry((alloc_id, i)).or_insert(id);
                locs.push(format!("{l}"));
            }
        }

        format!("<<{}>>", locs.join(", "))
    }

    fn get_tag(&mut self, tag: Option<LogTag>) -> String {
        if tag.is_none() {
            return "NONE".to_string();
        };

        let id = self.tag_map.len();
        let t = *self.tag_map.entry(tag).or_insert(id);
        format!("{t}")
    }

    fn get_fn(&mut self, fn_id: u64) -> String {
        let id = self.fn_map.len();
        let f = *self.fn_map.entry(fn_id).or_insert(id);
        format!("{f}")
    }

    fn get_alloc(&mut self, alloc_id: AllocId) -> String {
        let id = self.alloc_map.len();
        let a = *self.alloc_map.entry(alloc_id).or_insert(id);
        format!("{a}")
    }

    fn get_alloc_kind(&self, kind: BorrowAllocKind) -> &'static str {
        match kind {
            BorrowAllocKind::Stack => "Stack",
            BorrowAllocKind::CallerLocation => "CallerLocation",
            BorrowAllocKind::Rust => "Rust",
            BorrowAllocKind::Miri => "Miri",
            BorrowAllocKind::C => "C",
            BorrowAllocKind::WinHeap => "WinHeap",
            BorrowAllocKind::WinLocal => "WinLocal",
            BorrowAllocKind::Machine => "Machine",
            BorrowAllocKind::Runtime => "Runtime",
            BorrowAllocKind::Global => "Global",
            BorrowAllocKind::ExternStatic => "ExternStatic",
            BorrowAllocKind::Tls => "Tls",
            BorrowAllocKind::Mmap => "Mmap",
        }
    }

    fn get_im_kind(&self, kind: IMKind) -> &'static str {
        match kind {
            IMKind::Normal => "Normal",
            IMKind::IM => "IM",
        }
    }

    fn get_im_kinds(
        &mut self,
        alloc_id: AllocId,
        start: u64,
        size: u64,
        im_ranges: &[(AllocRange, IMKind)],
    ) -> String {
        if size == 0 {
            let kind = im_ranges.first().map(|(_, kind)| *kind).unwrap_or(IMKind::Normal);
            return format!("<<{}>>", self.get_im_kind(kind));
        }

        let end = start + size;
        let bp = self.breakpoints.get(&alloc_id).expect("alloc not seen in prepass");
        let sorted: Vec<u64> = bp.iter().copied().collect();
        let mut kinds = Vec::new();
        for i in 0..sorted.len().saturating_sub(1) {
            let seg_start = sorted[i];
            let seg_end = sorted[i + 1];
            if seg_start >= start && seg_end <= end {
                let kind = im_ranges
                    .iter()
                    .find_map(|(range, kind)| {
                        let range_start = range.start.bytes();
                        let range_end = range.start.bytes() + range.size.bytes();
                        (seg_start >= range_start && seg_end <= range_end).then_some(*kind)
                    })
                    .unwrap_or(IMKind::Normal);
                kinds.push(self.get_im_kind(kind));
            }
        }
        format!("<<{}>>", kinds.join(", "))
    }
}

fn emit_alloc_for_tag(
    tag: Option<LogTag>,
    alloc_by_tag: &FxHashMap<LogTag, (AllocId, Size, BorrowAllocKind)>,
    emitted_allocs: &mut FxHashSet<LogTag>,
    fmt: &mut TlaFormatter,
    events_tla: &mut Vec<String>,
) {
    let Some(tag @ LogTag::Real(_)) = tag else {
        return;
    };
    let Some((alloc_id, alloc_size, alloc_kind)) = alloc_by_tag.get(&tag) else {
        return;
    };
    if !emitted_allocs.insert(tag) {
        return;
    }

    let t = fmt.get_tag(Some(tag));
    let locs = fmt.get_locations(*alloc_id, 0, alloc_size.bytes());
    let a = fmt.get_alloc(*alloc_id);
    let k = fmt.get_alloc_kind(*alloc_kind);
    events_tla.push(format!("<<Op_AllocKind({t}, {locs}, {a}, {k})>>"));
}

#[derive(Clone, Debug, Default)]
pub struct Logger {
    /// List of events
    pub event_log: Vec<BorrowEvent>,
}

impl Logger {
    pub fn new() -> Self {
        Logger { event_log: Vec::new() }
    }

    pub fn push(&mut self, event: BorrowEvent) {
        self.event_log.push(event);
    }

    pub fn flush(
        &self,
        status: &Option<(i32, bool)>,
        program_name: FileName,
        log_file: &Option<PathBuf>,
    ) {
        let Some(file_path) = log_file else {
            return;
        };

        let program = program_name.into_local_path().expect("Somehow missing file name");

        // Extract the test name from the file and replace hyphens (TLA+ doesn't like them in names)
        let test_name =
            program.file_stem().and_then(|s| s.to_str()).unwrap_or("UnknownTest").replace("-", "_");

        let mut file = OpenOptions::new()
            .create(true)
            .append(true) // Appends to the file instead of overwriting
            .open(file_path)
            .expect("Failed to open TLA+ log file");

        let mut fmt = TlaFormatter::new(&self.event_log);
        let mut events_tla = Vec::new();
        let mut alloc_by_tag: FxHashMap<LogTag, (AllocId, Size, BorrowAllocKind)> =
            FxHashMap::default();
        let mut emitted_allocs: FxHashSet<LogTag> = FxHashSet::default();

        for event in &self.event_log {
            if let BorrowEvent::Alloc { alloc_id, alloc_size, tag: Some(tag), kind } = event {
                alloc_by_tag.insert(*tag, (*alloc_id, *alloc_size, *kind));
            }
        }

        // Note: Replace `self.events` with whatever field stores your `BorrowEvent` sequence.
        for event in &self.event_log {
            match event {
                BorrowEvent::Alloc { tag, .. }
                | BorrowEvent::Dealloc { tag, .. }
                | BorrowEvent::Access { tag, .. } => {
                    emit_alloc_for_tag(
                        *tag,
                        &alloc_by_tag,
                        &mut emitted_allocs,
                        &mut fmt,
                        &mut events_tla,
                    );
                }
                BorrowEvent::Retag { old_tag, new_tag, .. } => {
                    emit_alloc_for_tag(
                        *old_tag,
                        &alloc_by_tag,
                        &mut emitted_allocs,
                        &mut fmt,
                        &mut events_tla,
                    );
                    emit_alloc_for_tag(
                        *new_tag,
                        &alloc_by_tag,
                        &mut emitted_allocs,
                        &mut fmt,
                        &mut events_tla,
                    );
                }
                BorrowEvent::Expose { tag, .. } => {
                    emit_alloc_for_tag(
                        Some(*tag),
                        &alloc_by_tag,
                        &mut emitted_allocs,
                        &mut fmt,
                        &mut events_tla,
                    );
                }
                BorrowEvent::FnEnd { .. } => {}
            }

            let tla_op = match event {
                BorrowEvent::Alloc { alloc_id, alloc_size, tag, kind } => {
                    if let Some(tag) = tag {
                        if emitted_allocs.contains(tag) {
                            continue;
                        }
                        emitted_allocs.insert(*tag);
                    }
                    let t = fmt.get_tag(*tag);
                    let locs = fmt.get_locations(*alloc_id, 0, alloc_size.bytes());
                    let a = fmt.get_alloc(*alloc_id);
                    let k = fmt.get_alloc_kind(*kind);
                    format!("Op_AllocKind({t}, {locs}, {a}, {k})")
                }
                BorrowEvent::Dealloc { alloc_id, alloc_size, tag } => {
                    let t = fmt.get_tag(*tag);
                    let locs = fmt.get_locations(*alloc_id, 0, alloc_size.bytes());
                    let a = fmt.get_alloc(*alloc_id);
                    format!("Op_Dealloc({t}, {locs}, {a})")
                }
                BorrowEvent::Access { kind, alloc_id, range, tag } => {
                    let k = match kind {
                        AccessKind::Read => "Read",
                        AccessKind::Write => "Write",
                    };
                    let t = fmt.get_tag(*tag);
                    let locs =
                        fmt.get_locations(*alloc_id, range.start.bytes(), range.size.bytes());
                    let a = fmt.get_alloc(*alloc_id);
                    format!("Op_Access({k}, {t}, {locs}, {a})")
                }
                BorrowEvent::Retag {
                    perm,
                    alloc_id,
                    range,
                    old_tag,
                    new_tag,
                    im_ranges,
                    protector,
                } => {
                    let p = match perm {
                        PointerType::RawMut => "RawMut",
                        PointerType::RawConst => "RawConst",
                        PointerType::Shared => "Shared",
                        PointerType::Mut => "Mut",
                        PointerType::TwoPhase => "TwoPhase",
                        PointerType::InPlaceFnPassing => "InPlaceFnPassing",
                    };
                    let t_old = fmt.get_tag(*old_tag);
                    let t_new = fmt.get_tag(*new_tag);
                    let locs =
                        fmt.get_locations(*alloc_id, range.start.bytes(), range.size.bytes());
                    let a = fmt.get_alloc(*alloc_id);
                    let ims = fmt.get_im_kinds(
                        *alloc_id,
                        range.start.bytes(),
                        range.size.bytes(),
                        im_ranges,
                    );
                    let prot = match protector {
                        Protector::Strong(f) => format!("Strong({})", fmt.get_fn(*f)),
                        Protector::Weak(f) => format!("Weak({})", fmt.get_fn(*f)),
                        Protector::None => "NONE".to_string(),
                    };
                    format!("Op_Retag({p}, {t_old}, {locs}, {t_new}, {ims}, {prot}, {a})")
                }
                BorrowEvent::FnEnd { fn_id } => {
                    let f = fmt.get_fn(*fn_id);
                    format!("Op_FnEnd({f})")
                }
                BorrowEvent::Expose { alloc_id: _, tag } => {
                    // Assuming Expose just takes a tag, as locations aren't on the enum
                    let t = fmt.get_tag(Some(*tag));
                    format!("Op_Expose({t})")
                }
            };
            events_tla.push(format!("<<{tla_op}>>"));
        }

        // Format the pending TLA sequence
        let pending_str = if events_tla.is_empty() {
            "           << >>".to_string()
        } else {
            let mut s = format!("           {}\n", events_tla[0]);
            for op in events_tla.iter().skip(1) {
                s.push_str(&format!("        \\o {}\n", op));
            }
            s.pop(); // Remove the trailing newline
            s
        };

        // Determine the expected UB property based on the execution status
        let property_str =
            if status.is_none() { "[](UB = TRUE => pending = << >>)" } else { "[](UB = FALSE)" };

        // Outputting the exact TLA+ format
        let tla_spec = format!(
"{test_name}_Init ==
    /\\ FreshMem
    /\\ UB       = FALSE
    /\\ eventLog = << >>
    /\\ testId   = 0
    /\\ pending =
{pending_str}

{test_name}_Next     == \\/ Step \\/ Done
{test_name}_Spec     == {test_name}_Init /\\ [][{test_name}_Next]_TestVars /\\ WF_TestVars({test_name}_Next)
{test_name}_Property == {property_str}\n\n",
        );

        if let Err(e) = file.write_all(tla_spec.as_bytes()) {
            eprintln!("Failed to write to log file: {}", e);
        }
    }
}

/// Tracking pointer provenance
#[derive(Copy, Clone, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct BorTag(NonZero<u64>);

impl BorTag {
    pub fn new(i: u64) -> Option<Self> {
        NonZero::new(i).map(BorTag)
    }

    pub fn get(&self) -> u64 {
        self.0.get()
    }

    pub fn inner(&self) -> NonZero<u64> {
        self.0
    }

    pub fn succ(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }

    /// The minimum representable tag
    pub fn one() -> Self {
        Self::new(1).unwrap()
    }
}

impl std::default::Default for BorTag {
    /// The default to be used when borrow tracking is disabled
    fn default() -> Self {
        Self::one()
    }
}

impl fmt::Debug for BorTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}>", self.0)
    }
}

/// Per-call-stack-frame data for borrow tracking
#[derive(Debug)]
pub struct FrameState {
    /// If this frame is protecting any tags, they are listed here. We use this list to do
    /// incremental updates of the global list of protected tags stored in the
    /// `stacked_borrows::GlobalState` upon function return, and if we attempt to pop a protected
    /// tag, to identify which call is responsible for protecting the tag.
    /// See `Stack::item_invalidated` for more explanation.
    /// Tree Borrows also needs to know which allocation these tags
    /// belong to so that it can perform a read through them immediately before
    /// the frame gets popped.
    ///
    /// This will contain one tag per reference passed to the function, so
    /// a size of 2 is enough for the vast majority of functions.
    protected_tags: SmallVec<[(AllocId, BorTag); 2]>,
    fn_id: u64,
}

impl VisitProvenance for FrameState {
    fn visit_provenance(&self, visit: &mut VisitWith<'_>) {
        // Visit all protected tags. At least in Tree Borrows,
        // protected tags can not be GC'd because they still have
        // an access coming when the protector ends. Additionally,
        // the tree compacting mechanism of TB's GC relies on the fact
        // that all protected tags are marked as live for correctness,
        // so we _have_ to visit them here.
        for (id, tag) in &self.protected_tags {
            visit(Some(*id), Some(*tag));
        }
    }
}

/// Extra global state, available to the memory access hooks.
#[derive(Debug)]
pub struct GlobalStateInner {
    /// Borrow tracker method currently in use.
    borrow_tracker_method: BorrowTrackerMethod,
    /// Next unused pointer ID (tag).
    next_ptr_tag: BorTag,
    /// Table storing the "root" tag for each allocation.
    /// The root tag is the one used for the initial pointer.
    /// We need this in a separate table to handle cyclic statics.
    root_ptr_tags: FxHashMap<AllocId, BorTag>,
    /// Redirects MIR-visible tags that do not exist in the active model back to
    /// the semantic tag the model should use.
    tag_redirects: FxHashMap<BorTag, BorTag>,
    /// Reverse index for `tag_redirects`, used to remove redirects pointing at
    /// tags that leave the active harness state.
    tag_redirect_sources: FxHashMap<BorTag, FxHashSet<BorTag>>,
    /// Allocation ownership metadata for the harness-based tracker.
    harness_tag_alloc: FxHashMap<BorTag, AllocId>,
    /// Reverse index for `harness_tag_alloc`, so deallocation does not scan all
    /// tags ever seen by the harness.
    harness_alloc_tags: FxHashMap<AllocId, FxHashSet<BorTag>>,
    /// All currently protected tags.
    /// We add tags to this when they are created with a protector in `reborrow`, and
    /// we remove tags from this when the call which is protecting them returns, in
    /// `GlobalStateInner::end_call`. See `Stack::item_invalidated` for more details.
    protected_tags: FxHashMap<BorTag, ProtectorKind>,
    /// The pointer ids to trace
    tracked_pointer_tags: FxHashSet<BorTag>,
    /// Next unused function call id.
    pub next_fn_id: u64,
    /// Ordered log of borrow tracking events for TLA+ trace extraction
    pub event_log: Logger,
    /// flag for enabling logging
    pub log_enabled: bool,
    /// Optional low-overhead progress counters for long borrow-model benchmarks.
    event_progress: Option<BorrowEventProgress>,
}

impl VisitProvenance for GlobalStateInner {
    fn visit_provenance(&self, _visit: &mut VisitWith<'_>) {
        // All the provenance in protected_tags is also stored in FrameState, and visited there.
        // The only other candidate is base_ptr_tags, and that does not need visiting since we don't ever
        // GC the bottommost/root tag.
    }
}

/// We need interior mutable access to the global state.
pub type GlobalState = RefCell<GlobalStateInner>;

/// The flavor of the protector.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ProtectorKind {
    /// Protected against aliasing violations from other pointers.
    ///
    /// Items protected like this cause UB when they are invalidated, *but* the pointer itself may
    /// still be used to issue a deallocation.
    ///
    /// This is required for LLVM IR pointers that are `noalias` but *not* `dereferenceable`.
    WeakProtector,

    /// Protected against any kind of invalidation.
    ///
    /// Items protected like this cause UB when they are invalidated or the memory is deallocated.
    /// This is strictly stronger protection than `WeakProtector`.
    ///
    /// This is required for LLVM IR pointers that are `dereferenceable` (and also allows `noalias`).
    StrongProtector,
}

/// Utilities for initialization and ID generation
impl GlobalStateInner {
    pub fn new(
        borrow_tracker_method: BorrowTrackerMethod,
        tracked_pointer_tags: FxHashSet<BorTag>,
    ) -> Self {
        GlobalStateInner {
            borrow_tracker_method,
            next_ptr_tag: BorTag::one(),
            root_ptr_tags: FxHashMap::default(),
            tag_redirects: FxHashMap::default(),
            tag_redirect_sources: FxHashMap::default(),
            harness_tag_alloc: FxHashMap::default(),
            harness_alloc_tags: FxHashMap::default(),
            protected_tags: FxHashMap::default(),
            tracked_pointer_tags,
            event_log: Logger::new(),
            log_enabled: false,
            event_progress: BorrowEventProgress::from_env(),
            next_fn_id: 1,
        }
    }

    fn record_borrow_event(&mut self, kind: BorrowEventCounterKind) {
        let method = self.borrow_tracker_method;
        if let Some(progress) = &mut self.event_progress {
            progress.record(kind, method);
        }
    }

    /// Generates a new pointer tag. Remember to also check track_pointer_tags and log its creation!
    fn new_ptr(&mut self) -> BorTag {
        let id = self.next_ptr_tag;
        self.next_ptr_tag = id.succ().unwrap();
        id
    }

    pub fn resolve_tag(&self, mut tag: BorTag) -> BorTag {
        while let Some(next) = self.tag_redirects.get(&tag).copied() {
            if next == tag {
                break;
            }
            tag = next;
        }
        tag
    }

    pub fn resolve_provenance_extra(&self, prov: ProvenanceExtra) -> ProvenanceExtra {
        match prov {
            ProvenanceExtra::Concrete(tag) => ProvenanceExtra::Concrete(self.resolve_tag(tag)),
            ProvenanceExtra::Wildcard => ProvenanceExtra::Wildcard,
        }
    }

    pub fn harness_tag_alloc_of(&self, tag: BorTag) -> Option<AllocId> {
        self.harness_tag_alloc.get(&tag).copied()
    }

    pub fn harness_record_tag_alloc(&mut self, tag: BorTag, alloc_id: AllocId) {
        if let Some(old_alloc_id) = self.harness_tag_alloc.insert(tag, alloc_id)
            && old_alloc_id != alloc_id
        {
            let remove_old_entry =
                if let Some(tags) = self.harness_alloc_tags.get_mut(&old_alloc_id) {
                    tags.remove(&tag);
                    tags.is_empty()
                } else {
                    false
                };
            if remove_old_entry {
                self.harness_alloc_tags.remove(&old_alloc_id);
            }
        }
        self.harness_alloc_tags.entry(alloc_id).or_default().insert(tag);
    }

    pub fn harness_tags_snapshot(&self) -> FxHashSet<BorTag> {
        self.harness_tag_alloc.keys().copied().collect()
    }

    pub fn harness_set_tag_canon(&mut self, tag: BorTag, target: BorTag) {
        if let Some(old_target) = self.tag_redirects.insert(tag, target)
            && old_target != target
        {
            self.harness_remove_tag_redirect_source(tag, old_target);
        }
        self.tag_redirect_sources.entry(target).or_default().insert(tag);
    }

    pub fn harness_remove_tag_canon(&mut self, tag: BorTag) {
        if let Some(target) = self.tag_redirects.remove(&tag) {
            self.harness_remove_tag_redirect_source(tag, target);
        }
    }

    pub fn harness_replace_tag_canon(&mut self, map: FxHashMap<BorTag, BorTag>) {
        self.tag_redirects = map;
        self.harness_rebuild_tag_redirect_sources();
    }

    fn harness_remove_tag_redirect_source(&mut self, tag: BorTag, target: BorTag) {
        let remove_target_entry = if let Some(sources) = self.tag_redirect_sources.get_mut(&target)
        {
            sources.remove(&tag);
            sources.is_empty()
        } else {
            false
        };
        if remove_target_entry {
            self.tag_redirect_sources.remove(&target);
        }
    }

    fn harness_rebuild_tag_redirect_sources(&mut self) {
        self.tag_redirect_sources.clear();
        for (&tag, &target) in &self.tag_redirects {
            self.tag_redirect_sources.entry(target).or_default().insert(tag);
        }
    }

    fn harness_remove_tag_alloc_index(&mut self, tag: BorTag) {
        if let Some(alloc_id) = self.harness_tag_alloc.remove(&tag) {
            let remove_alloc_entry = if let Some(tags) = self.harness_alloc_tags.get_mut(&alloc_id)
            {
                tags.remove(&tag);
                tags.is_empty()
            } else {
                false
            };
            if remove_alloc_entry {
                self.harness_alloc_tags.remove(&alloc_id);
            }
        }
    }

    pub fn harness_tag_canon_snapshot(
        &self,
    ) -> crate::borrow_tracker::harness::CanonicalTagView<'_> {
        crate::borrow_tracker::harness::CanonicalTagView::new(&self.tag_redirects)
    }

    pub fn harness_tag_canon_owned(&self) -> FxHashMap<BorTag, BorTag> {
        self.tag_redirects.clone()
    }

    pub fn harness_remove_allocation_tags(&mut self, alloc_id: AllocId) {
        let Some(removed_tags) = self.harness_alloc_tags.remove(&alloc_id) else {
            return;
        };
        if removed_tags.is_empty() {
            return;
        }

        for &tag in &removed_tags {
            self.harness_tag_alloc.remove(&tag);
            self.harness_remove_tag_canon(tag);
        }

        let mut redirect_sources_to_remove = FxHashSet::default();
        for &target in &removed_tags {
            if let Some(sources) = self.tag_redirect_sources.remove(&target) {
                redirect_sources_to_remove.extend(sources);
            }
        }
        for source in redirect_sources_to_remove {
            self.tag_redirects.remove(&source);
        }
    }

    /// generates a new function call id and adds it to the callstack.
    fn new_fid(&mut self) -> u64 {
        let id = self.next_fn_id;
        self.next_fn_id += 1;
        id
    }

    pub fn new_frame(&mut self) -> FrameState {
        FrameState { protected_tags: SmallVec::new(), fn_id: self.new_fid() }
    }

    fn end_call(&mut self, frame: &machine::FrameExtra<'_>) {
        if self.log_enabled {
            let fn_id =
                frame.borrow_tracker.as_ref().expect("we should have borrow tracking data").fn_id;
            self.event_log.push(BorrowEvent::FnEnd { fn_id });
        }

        for (_, tag) in &frame
            .borrow_tracker
            .as_ref()
            .expect("we should have borrow tracking data")
            .protected_tags
        {
            self.protected_tags.remove(tag);
        }
    }

    pub fn root_ptr_tag(&mut self, id: AllocId, machine: &MiriMachine<'_>) -> BorTag {
        self.root_ptr_tags.get(&id).copied().unwrap_or_else(|| {
            let tag = self.new_ptr();
            if self.tracked_pointer_tags.contains(&tag) {
                machine.emit_diagnostic(NonHaltingDiagnostic::CreatedPointerTag(
                    tag.inner(),
                    None,
                    None,
                ));
            }
            trace!("New allocation {:?} has rpot tag {:?}", id, tag);
            self.root_ptr_tags.try_insert(id, tag).unwrap();
            tag
        })
    }

    pub fn remove_unreachable_allocs(&mut self, allocs: &LiveAllocs<'_, '_>) {
        self.root_ptr_tags.retain(|id, _| allocs.is_live(*id));
    }

    pub fn remove_unreachable_tags(&mut self, live_tags: &FxHashSet<BorTag>) {
        let mut live_redirect_targets = FxHashSet::default();
        self.tag_redirects.retain(|tag, target| {
            let keep = live_tags.contains(tag);
            if keep {
                live_redirect_targets.insert(*target);
            }
            keep
        });
        self.harness_rebuild_tag_redirect_sources();
        let dead_harness_tags = self
            .harness_tag_alloc
            .keys()
            .copied()
            .filter(|tag| !live_tags.contains(tag) && !live_redirect_targets.contains(tag))
            .collect::<Vec<_>>();
        for tag in dead_harness_tags {
            self.harness_remove_tag_alloc_index(tag);
        }
    }

    pub fn borrow_tracker_method(&self) -> BorrowTrackerMethod {
        self.borrow_tracker_method
    }
}

impl Drop for GlobalStateInner {
    fn drop(&mut self) {
        let method = self.borrow_tracker_method;
        if let Some(progress) = &mut self.event_progress {
            progress.log_final(method);
        }
    }
}

/// Which borrow tracking method to use
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BorrowTrackerMethod {
    /// Stacked Borrows, as implemented in borrow_tracker/stacked_borrows
    StackedBorrows,
    /// Tree borrows, as implemented in borrow_tracker/tree_borrows
    TreeBorrows(TreeBorrowsParams),
    /// Shared rule-based harness with empty-rule semantics for now.
    BorrowHarness,
    /// Check if mutability rules are followed
    MutabilityTracker,
    // Disable any cast of mut to const
    DisableMutToConst,
}

/// Parameters that Tree Borrows can take.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TreeBorrowsParams {
    pub precise_interior_mut: bool,
}

impl BorrowTrackerMethod {
    pub fn instantiate_global_state(self, config: &MiriConfig) -> GlobalState {
        RefCell::new(GlobalStateInner::new(self, config.tracked_pointer_tags.clone()))
    }

    pub fn get_tree_borrows_params(self) -> TreeBorrowsParams {
        match self {
            BorrowTrackerMethod::TreeBorrows(params) => params,
            _ => panic!("can only be called when `BorrowTrackerMethod` is `TreeBorrows`"),
        }
    }
}

impl GlobalStateInner {
    pub fn new_allocation(
        &mut self,
        id: AllocId,
        alloc_size: Size,
        kind: MemoryKind,
        machine: &MiriMachine<'_>,
    ) -> AllocState {
        let _trace = enter_trace_span!(borrow_tracker::new_allocation, ?id, ?alloc_size, ?kind);
        self.record_borrow_event(BorrowEventCounterKind::Alloc);

        // Borrow event logging
        if self.log_enabled {
            let tag = Some(LogTag::Real(self.root_ptr_tag(id, machine)));
            self.event_log.push(BorrowEvent::Alloc {
                alloc_id: id,
                alloc_size,
                tag,
                kind: kind.into(),
            });
        }

        match self.borrow_tracker_method {
            BorrowTrackerMethod::StackedBorrows =>
                AllocState::StackedBorrows(Box::new(RefCell::new(Stacks::new_allocation(
                    id, alloc_size, self, kind, machine,
                )))),
            BorrowTrackerMethod::TreeBorrows { .. } =>
                AllocState::TreeBorrows(Box::new(RefCell::new(Tree::new_allocation(
                    id, alloc_size, self, kind, machine,
                )))),
            BorrowTrackerMethod::BorrowHarness =>
                AllocState::Harness(Box::new(RefCell::new(harness::AllocState::new_allocation(
                    id, alloc_size, self, kind, machine,
                )))),
            BorrowTrackerMethod::MutabilityTracker => todo!(),
            BorrowTrackerMethod::DisableMutToConst =>
                AllocState::Disable(Box::new(RefCell::new(ConstMut::new_allocation()))),
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[doc(hidden)]
pub enum ReborrowKind {
    RefOrRaw(RetagKind),
    Box(RetagKind),
    ProtectPlace,
}

fn reborrow_protector_kind<'tcx>(
    ptr_type: Ty<'tcx>,
    info: RetagInfo,
    cx: &MiriInterpCx<'tcx>,
) -> Option<ProtectorKind> {
    match info.cause {
        RetagCause::InPlaceFnPassing => Some(ProtectorKind::StrongProtector),
        RetagCause::FnEntry =>
            if info.is_box {
                ptr_type
                    .builtin_deref(true)
                    .unwrap()
                    .is_unpin(*cx.tcx, cx.typing_env())
                    .then_some(ProtectorKind::WeakProtector)
            } else {
                match ptr_type.kind() {
                    ty::Ref(_, pointee, Mutability::Mut) =>
                        pointee
                            .is_unpin(*cx.tcx, cx.typing_env())
                            .then_some(ProtectorKind::StrongProtector),
                    ty::Ref(_, _, Mutability::Not) => Some(ProtectorKind::StrongProtector),
                    ty::Adt(adt, _) if adt.is_box() =>
                        ptr_type
                            .builtin_deref(true)
                            .unwrap()
                            .is_unpin(*cx.tcx, cx.typing_env())
                            .then_some(ProtectorKind::WeakProtector),
                    _ => None,
                }
            },
        RetagCause::Normal | RetagCause::TwoPhase => None,
    }
}

pub(crate) fn retag_pointer_type<'tcx>(ptr_type: Ty<'tcx>, info: RetagInfo) -> PointerType {
    if info.is_box {
        return PointerType::Mut;
    }

    match info.cause {
        RetagCause::TwoPhase => PointerType::TwoPhase,
        RetagCause::InPlaceFnPassing => PointerType::InPlaceFnPassing,
        _ =>
            match ptr_type.kind() {
                ty::Ref(_, _, Mutability::Mut) => PointerType::Mut,
                ty::Ref(_, _, Mutability::Not) => PointerType::Shared,
                ty::RawPtr(_, Mutability::Mut) => PointerType::RawMut,
                ty::RawPtr(_, Mutability::Not) => PointerType::RawConst,
                ty::Adt(adt, _) if adt.is_box() => PointerType::Mut,
                _ => PointerType::RawMut,
            },
    }
}

pub(crate) fn retag_pointee_is_unpin<'tcx>(
    cx: &MiriInterpCx<'tcx>,
    ptr_type: Ty<'tcx>,
    info: RetagInfo,
) -> bool {
    if info.is_box {
        return ptr_type.builtin_deref(true).unwrap().is_unpin(*cx.tcx, cx.typing_env());
    }

    match ptr_type.kind() {
        ty::Ref(_, pointee, Mutability::Mut) => pointee.is_unpin(*cx.tcx, cx.typing_env()),
        ty::Adt(adt, _) if adt.is_box() =>
            ptr_type.builtin_deref(true).unwrap().is_unpin(*cx.tcx, cx.typing_env()),
        _ => true,
    }
}

pub(crate) fn retag_is_box<'tcx>(ptr_type: Ty<'tcx>, info: RetagInfo) -> bool {
    info.is_box || matches!(ptr_type.kind(), ty::Adt(adt, _) if adt.is_box())
}

fn retag_im_kind<'tcx>(ptr_type: Ty<'tcx>, cx: &MiriInterpCx<'tcx>) -> IMKind {
    match ptr_type.kind() {
        ty::Ref(_, pointee_ty, Mutability::Not)
            if !pointee_ty.is_freeze(*cx.tcx, cx.typing_env()) =>
            IMKind::IM,
        _ => IMKind::Normal,
    }
}

pub(crate) fn retag_im_ranges<'tcx>(
    cx: &MiriInterpCx<'tcx>,
    place: &MPlaceTy<'tcx>,
    base_offset: Size,
    size: Size,
    ptr_type: Ty<'tcx>,
) -> InterpResult<'tcx, SmallVec<[(AllocRange, IMKind); 2]>> {
    let mut ranges = SmallVec::<[(AllocRange, IMKind); 2]>::new();
    let default_kind = retag_im_kind(ptr_type, cx);
    if size == Size::ZERO {
        ranges.push((alloc_range(base_offset, size), default_kind));
        return interp_ok(ranges);
    }

    let precise_interior_mut =
        match cx.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method {
            BorrowTrackerMethod::TreeBorrows(params) => params.precise_interior_mut,
            BorrowTrackerMethod::BorrowHarness => borrow_harness_precise_interior_mut(),
            _ => false,
        };
    let freeze_sensitive =
        precise_interior_mut && !place.layout.ty.is_freeze(*cx.tcx, cx.typing_env());
    if !freeze_sensitive {
        ranges.push((alloc_range(base_offset, size), default_kind));
        return interp_ok(ranges);
    }

    cx.visit_freeze_sensitive(place, size, |mut range, frozen| {
        range.start += base_offset;
        ranges.push((range, if frozen { IMKind::Normal } else { IMKind::IM }));
        interp_ok(())
    })?;
    interp_ok(ranges)
}

pub(crate) fn log_retag_event<'tcx>(
    cx: &MiriInterpCx<'tcx>,
    place: &MPlaceTy<'tcx>,
    alloc_id: AllocId,
    base_offset: Size,
    size: Size,
    old_tag: ProvenanceExtra,
    new_tag: LogTag,
    protector_kind: Option<ProtectorKind>,
    info: RetagInfo,
    ptr_type: Ty<'tcx>,
) -> InterpResult<'tcx> {
    let Some(global) = cx.machine.borrow_tracker.as_ref() else {
        return interp_ok(());
    };
    let log_enabled = {
        let mut global = global.borrow_mut();
        global.record_borrow_event(BorrowEventCounterKind::Retag);
        global.log_enabled
    };
    if !log_enabled {
        return interp_ok(());
    }

    let old_tag = match old_tag {
        ProvenanceExtra::Concrete(tag) => Some(LogTag::Real(tag)),
        ProvenanceExtra::Wildcard => None,
    };
    let protector = match protector_kind {
        Some(ProtectorKind::StrongProtector) => {
            let fn_id = cx.frame().extra.borrow_tracker.as_ref().unwrap().fn_id;
            Protector::Strong(fn_id)
        }
        Some(ProtectorKind::WeakProtector) => {
            let fn_id = cx.frame().extra.borrow_tracker.as_ref().unwrap().fn_id;
            Protector::Weak(fn_id)
        }
        None => Protector::None,
    };

    let im_ranges = retag_im_ranges(cx, place, base_offset, size, ptr_type)?;
    global.borrow_mut().event_log.push(BorrowEvent::Retag {
        perm: retag_pointer_type(ptr_type, info),
        alloc_id,
        range: alloc_range(base_offset, size),
        old_tag,
        new_tag: Some(new_tag),
        im_ranges,
        protector,
    });
    interp_ok(())
}

impl<'tcx> EvalContextExt<'tcx> for crate::MiriInterpCx<'tcx> {}
pub trait EvalContextExt<'tcx>: crate::MiriInterpCxExt<'tcx> {
    fn retag_ptr_value(
        &mut self,
        kind: RetagKind,
        val: &ImmTy<'tcx>,
    ) -> InterpResult<'tcx, ImmTy<'tcx>> {
        let _trace = enter_trace_span!(borrow_tracker::retag_ptr_value, ?kind, ?val.layout);
        let this = self.eval_context_mut();

        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        let info = RetagInfo {
            cause: match kind {
                RetagKind::TwoPhase => RetagCause::TwoPhase,
                RetagKind::FnEntry => unreachable!(),
                RetagKind::Raw | RetagKind::Default => RetagCause::Normal,
            },
            in_field: false,
            is_box: false,
        };
        match val.layout.ty.kind() {
            ty::Ref(..) | ty::RawPtr(..) =>
                match method {
                    BorrowTrackerMethod::DisableMutToConst => this.ds_retag_ptr_value(kind, val),
                    BorrowTrackerMethod::MutabilityTracker => todo!(),
                    BorrowTrackerMethod::StackedBorrows
                    | BorrowTrackerMethod::TreeBorrows(_)
                    | BorrowTrackerMethod::BorrowHarness =>
                        this.retag_reference(val, ReborrowKind::RefOrRaw(kind), info),
                },
            _ => interp_ok(val.clone()),
        }
    }

    fn retag_place_contents(
        &mut self,
        kind: RetagKind,
        place: &PlaceTy<'tcx>,
    ) -> InterpResult<'tcx> {
        let _trace = enter_trace_span!(borrow_tracker::retag_place_contents, ?kind, ?place);
        let this = self.eval_context_mut();
        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        let retag_cause = match kind {
            RetagKind::TwoPhase => unreachable!(),
            RetagKind::FnEntry => RetagCause::FnEntry,
            RetagKind::Default | RetagKind::Raw => RetagCause::Normal,
        };
        return match method {
            BorrowTrackerMethod::DisableMutToConst => this.ds_retag_place_contents(kind, place),
            BorrowTrackerMethod::MutabilityTracker => todo!(),
            BorrowTrackerMethod::StackedBorrows
            | BorrowTrackerMethod::TreeBorrows(_)
            | BorrowTrackerMethod::BorrowHarness => {
                let mut visitor = RetagVisitor { ecx: this, kind, retag_cause, in_field: false };
                visitor.visit_value(place)
            }
        };

        struct RetagVisitor<'ecx, 'tcx> {
            ecx: &'ecx mut MiriInterpCx<'tcx>,
            kind: RetagKind,
            retag_cause: RetagCause,
            in_field: bool,
        }

        impl<'ecx, 'tcx> RetagVisitor<'ecx, 'tcx> {
            #[inline(always)]
            fn retag_ptr_inplace(
                &mut self,
                place: &PlaceTy<'tcx>,
                reborrow_kind: ReborrowKind,
                is_box: bool,
            ) -> InterpResult<'tcx> {
                let val = self.ecx.read_immediate(&self.ecx.place_to_op(place)?)?;
                let val = self.ecx.retag_reference(
                    &val,
                    reborrow_kind,
                    RetagInfo { cause: self.retag_cause, in_field: self.in_field, is_box },
                )?;
                self.ecx.write_immediate(*val, place)?;
                interp_ok(())
            }
        }

        impl<'ecx, 'tcx> ValueVisitor<'tcx, MiriMachine<'tcx>> for RetagVisitor<'ecx, 'tcx> {
            type V = PlaceTy<'tcx>;

            #[inline(always)]
            fn ecx(&self) -> &MiriInterpCx<'tcx> {
                self.ecx
            }

            fn visit_box(&mut self, box_ty: Ty<'tcx>, place: &PlaceTy<'tcx>) -> InterpResult<'tcx> {
                if box_ty.is_box_global(*self.ecx.tcx) {
                    self.retag_ptr_inplace(place, ReborrowKind::Box(self.kind), true)?;
                }
                interp_ok(())
            }

            fn visit_value(&mut self, place: &PlaceTy<'tcx>) -> InterpResult<'tcx> {
                if place.layout.is_sized() && place.layout.size < self.ecx.pointer_size() {
                    return interp_ok(());
                }

                match place.layout.ty.kind() {
                    ty::Ref(..) => {
                        self.retag_ptr_inplace(place, ReborrowKind::RefOrRaw(self.kind), false)?;
                    }
                    ty::RawPtr(_, _) =>
                        if self.kind == RetagKind::Raw {
                            self.retag_ptr_inplace(
                                place,
                                ReborrowKind::RefOrRaw(self.kind),
                                false,
                            )?;
                        },
                    ty::Adt(adt, _) if adt.is_box() => {
                        self.walk_value(place)?;
                    }
                    _ => {
                        let in_field = mem::replace(&mut self.in_field, true);
                        self.walk_value(place)?;
                        self.in_field = in_field;
                    }
                }

                interp_ok(())
            }
        }
    }

    fn protect_place(&mut self, place: &MPlaceTy<'tcx>) -> InterpResult<'tcx, MPlaceTy<'tcx>> {
        let _trace = enter_trace_span!(borrow_tracker::protect_place, ?place);
        let this = self.eval_context_mut();
        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        match method {
            BorrowTrackerMethod::DisableMutToConst | BorrowTrackerMethod::MutabilityTracker =>
                interp_ok(place.clone()),
            BorrowTrackerMethod::StackedBorrows
            | BorrowTrackerMethod::TreeBorrows(_)
            | BorrowTrackerMethod::BorrowHarness =>
                this.retag_place(
                    place,
                    ReborrowKind::ProtectPlace,
                    RetagInfo {
                        cause: RetagCause::InPlaceFnPassing,
                        in_field: false,
                        is_box: false,
                    },
                    place.layout.ty,
                ),
        }
    }

    fn retag_place(
        &mut self,
        place: &MPlaceTy<'tcx>,
        kind: ReborrowKind,
        info: RetagInfo, // diagnostics info about this retag
        ptr_type: Ty<'tcx>,
    ) -> InterpResult<'tcx, MPlaceTy<'tcx>> {
        self.reborrow(place, kind, info, ptr_type)
    }

    fn retag_reference(
        &mut self,
        val: &ImmTy<'tcx>,
        kind: ReborrowKind,
        info: RetagInfo,
    ) -> InterpResult<'tcx, ImmTy<'tcx>> {
        let this = self.eval_context_mut();
        let place = this.ref_to_mplace(val)?;
        let new_place = this.retag_place(&place, kind, info, val.layout.ty)?;
        interp_ok(ImmTy::from_immediate(new_place.to_ref(this), val.layout))
    }

    fn reborrow(
        &mut self,
        place: &MPlaceTy<'tcx>,
        kind: ReborrowKind,
        info: RetagInfo,
        ptr_type: Ty<'tcx>,
    ) -> InterpResult<'tcx, MPlaceTy<'tcx>> {
        let this = self.eval_context_mut();
        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        let protector = reborrow_protector_kind(ptr_type, info, this);
        let size = match method {
            BorrowTrackerMethod::StackedBorrows => {
                let size = this.size_and_align_of_val(place)?.map(|(size, _)| size);
                let Some(size) = size else {
                    static DEDUP: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if !DEDUP.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        this.emit_diagnostic(NonHaltingDiagnostic::ExternTypeReborrow);
                    }
                    return interp_ok(place.clone());
                };
                size
            }
            BorrowTrackerMethod::TreeBorrows(_) | BorrowTrackerMethod::BorrowHarness => {
                let size = this
                    .size_and_align_of_val(place)?
                    .map(|(size, _)| size)
                    .unwrap_or(place.layout.size);
                let should_reborrow = if matches!(method, BorrowTrackerMethod::BorrowHarness) {
                    true
                } else {
                    match kind {
                        ReborrowKind::RefOrRaw(_) =>
                            match ptr_type.kind() {
                                ty::Ref(_, pointee, mutability) =>
                                    !matches!(mutability, Mutability::Mut)
                                        || pointee.is_unpin(*this.tcx, this.typing_env()),
                                ty::RawPtr(_, _) => false,
                                _ => {
                                    bug!("unexpected type in tree borrows reborrow: {}", ptr_type)
                                }
                            },
                        ReborrowKind::Box(_) => {
                            let pointee = ptr_type.builtin_deref(true).unwrap();
                            pointee.is_unpin(*this.tcx, this.typing_env())
                        }
                        ReborrowKind::ProtectPlace => true,
                    }
                };
                if !should_reborrow {
                    let loc = if size == Size::ZERO {
                        match this.ptr_try_get_alloc_id(place.ptr(), 0) {
                            Ok((alloc_id, base_offset, orig_tag)) =>
                                Some((alloc_id, base_offset, orig_tag)),
                            Err(_) => None,
                        }
                    } else {
                        let (alloc_id, base_offset, orig_tag) =
                            this.ptr_get_alloc_id(place.ptr(), 0)?;
                        Some((alloc_id, base_offset, orig_tag))
                    };
                    let new_tag = this.machine.borrow_tracker.as_mut().unwrap().get_mut().new_ptr();
                    if let Some((alloc_id, base_offset, orig_tag)) = loc {
                        log_retag_event(
                            this,
                            place,
                            alloc_id,
                            base_offset,
                            size,
                            orig_tag,
                            LogTag::Real(new_tag),
                            protector,
                            info,
                            ptr_type,
                        )?;
                    }
                    return interp_ok(place.clone());
                }

                size
            }
            BorrowTrackerMethod::MutabilityTracker | BorrowTrackerMethod::DisableMutToConst => {
                return interp_ok(place.clone());
            }
        };
        trace!("Creating new permission with size {:?}", size);
        let new_tag = this.machine.borrow_tracker.as_mut().unwrap().get_mut().new_ptr();

        if size != Size::ZERO {
            this.check_ptr_access(place.ptr(), size, CheckInAllocMsg::Dereferenceable)?;
        }

        let loc = if size == Size::ZERO {
            match this.ptr_try_get_alloc_id(place.ptr(), 0) {
                Ok((alloc_id, base_offset, orig_tag)) => Some((alloc_id, base_offset, orig_tag)),
                Err(_) => None,
            }
        } else {
            let (alloc_id, base_offset, orig_tag) = this.ptr_get_alloc_id(place.ptr(), 0)?;
            Some((alloc_id, base_offset, orig_tag))
        };

        match loc {
            Some((alloc_id, base_offset, orig_tag)) => {
                trace!(
                    "reborrow: reference {:?} derived from {:?} (pointee {}): {:?}, size {}",
                    new_tag,
                    orig_tag,
                    place.layout.ty,
                    interpret::Pointer::new(alloc_id, base_offset),
                    size.bytes()
                );
                let register_protector = match method {
                    BorrowTrackerMethod::StackedBorrows => size != Size::ZERO,
                    BorrowTrackerMethod::TreeBorrows(_) => true,
                    BorrowTrackerMethod::BorrowHarness => false,
                    BorrowTrackerMethod::MutabilityTracker
                    | BorrowTrackerMethod::DisableMutToConst => false,
                };
                if register_protector {
                    if let Some(protect) = protector {
                        this.frame_mut()
                            .extra
                            .borrow_tracker
                            .as_mut()
                            .unwrap()
                            .protected_tags
                            .push((alloc_id, new_tag));
                        this.machine
                            .borrow_tracker
                            .as_mut()
                            .unwrap()
                            .get_mut()
                            .protected_tags
                            .insert(new_tag, protect);
                    }
                }
            }
            None => {
                trace!(
                    "reborrow of size 0: reference {:?} derived from {:?} (pointee {})",
                    new_tag,
                    place.ptr(),
                    place.layout.ty,
                );
            }
        }

        let harness_retag_created = match method {
            BorrowTrackerMethod::StackedBorrows => {
                this.sb_reborrow(place, loc, size, kind, ptr_type, new_tag, protector, info)?;
                None
            }
            BorrowTrackerMethod::TreeBorrows(_) => {
                this.tb_reborrow(place, loc, size, kind, ptr_type, new_tag, protector, info)?;
                None
            }
            BorrowTrackerMethod::BorrowHarness =>
                Some(this.h_reborrow(place, loc, size, kind, ptr_type, new_tag, protector, info)?),
            _ => unreachable!("non-borrow-tracker model should have returned earlier"),
        };

        let new_prov = match loc {
            Some((alloc_id, _, _)) if harness_retag_created != Some(false) =>
                Some(Provenance::Concrete { alloc_id, tag: new_tag }),
            Some(_) => place.ptr().provenance,
            None => place.ptr().provenance,
        };

        interp_ok(place.clone().map_provenance(|_| new_prov.unwrap()))
    }

    fn expose_tag(&self, alloc_id: AllocId, tag: BorTag) -> InterpResult<'tcx> {
        let _trace =
            enter_trace_span!(borrow_tracker::expose_tag, alloc_id = alloc_id.0, tag = tag.0);
        let this = self.eval_context_ref();

        if matches!(this.get_alloc_info(alloc_id).kind, AllocKind::LiveData) {
            let mut borrow_tracker = this.machine.borrow_tracker.as_ref().unwrap().borrow_mut();
            borrow_tracker.record_borrow_event(BorrowEventCounterKind::Expose);
            if borrow_tracker.log_enabled {
                borrow_tracker
                    .event_log
                    .push(BorrowEvent::Expose { alloc_id, tag: LogTag::Real(tag) });
            }
        }

        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        match method {
            BorrowTrackerMethod::StackedBorrows => this.sb_expose_tag(alloc_id, tag),
            BorrowTrackerMethod::TreeBorrows { .. } => this.tb_expose_tag(alloc_id, tag),
            BorrowTrackerMethod::BorrowHarness => this.h_expose_tag(alloc_id, tag),
            BorrowTrackerMethod::MutabilityTracker => todo!(),
            BorrowTrackerMethod::DisableMutToConst => interp_ok(()),
        }
    }

    fn give_pointer_debug_name(
        &mut self,
        ptr: Pointer,
        nth_parent: u8,
        name: &str,
    ) -> InterpResult<'tcx> {
        let this = self.eval_context_mut();
        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        match method {
            BorrowTrackerMethod::StackedBorrows => {
                this.tcx.tcx.dcx().warn("Stacked Borrows does not support named pointers; `miri_pointer_name` is a no-op");
                interp_ok(())
            }
            BorrowTrackerMethod::TreeBorrows { .. } =>
                this.tb_give_pointer_debug_name(ptr, nth_parent, name),
            BorrowTrackerMethod::BorrowHarness => {
                this.tcx.tcx.dcx().warn("Borrow harness does not support named pointers; `miri_pointer_name` is a no-op");
                interp_ok(())
            }
            BorrowTrackerMethod::MutabilityTracker => {
                this.tcx.tcx.dcx().warn("Mutability tracker does not support named pointers; `miri_pointer_name` is a no-op");
                interp_ok(())
            }
            BorrowTrackerMethod::DisableMutToConst => {
                this.tcx.tcx.dcx().warn("Disable Mut to Const does not support named pointers; `miri_pointer_name` is a no-op");
                interp_ok(())
            }
        }
    }

    fn print_borrow_state(&mut self, alloc_id: AllocId, show_unnamed: bool) -> InterpResult<'tcx> {
        let this = self.eval_context_mut();
        let Some(borrow_tracker) = &this.machine.borrow_tracker else {
            eprintln!("attempted to print borrow state, but no borrow state is being tracked");
            return interp_ok(());
        };
        let method = borrow_tracker.borrow().borrow_tracker_method;
        match method {
            BorrowTrackerMethod::StackedBorrows => this.print_stacks(alloc_id),
            BorrowTrackerMethod::TreeBorrows { .. } => this.print_tree(alloc_id, show_unnamed),
            BorrowTrackerMethod::BorrowHarness => {
                eprintln!("borrow harness state printing is not implemented yet");
                interp_ok(())
            }
            BorrowTrackerMethod::MutabilityTracker => todo!(),
            BorrowTrackerMethod::DisableMutToConst => this.print_accesskind(alloc_id),
        }
    }

    fn on_stack_pop(
        &self,
        frame: &Frame<'tcx, Provenance, FrameExtra<'tcx>>,
    ) -> InterpResult<'tcx> {
        let _trace = enter_trace_span!(borrow_tracker::on_stack_pop);
        let this = self.eval_context_ref();
        let borrow_tracker = this.machine.borrow_tracker.as_ref().unwrap();
        // The body of this loop needs `borrow_tracker` immutably
        // so we can't move this code inside the following `end_call`.

        for (alloc_id, tag) in &frame
            .extra
            .borrow_tracker
            .as_ref()
            .expect("we should have borrow tracking data")
            .protected_tags
        {
            let fn_id = frame
                .extra
                .borrow_tracker
                .as_ref()
                .expect("we should have borrow tracking data")
                .fn_id;
            // Just because the tag is protected doesn't guarantee that
            // the allocation still exists (weak protectors allow deallocations)
            // so we must check that the allocation exists.
            // If it does exist, then we have the guarantee that the
            // pointer is readable, and the implicit read access inserted
            // will never cause UB on the pointer itself.
            let kind = this.get_alloc_info(*alloc_id).kind;
            if matches!(kind, AllocKind::LiveData) {
                let alloc_extra = this.get_alloc_extra(*alloc_id)?; // can still fail for `extern static`
                let alloc_borrow_tracker = &alloc_extra.borrow_tracker.as_ref().unwrap();
                alloc_borrow_tracker.release_protector(
                    &this.machine,
                    borrow_tracker,
                    *tag,
                    *alloc_id,
                    fn_id,
                )?;
            }
        }
        borrow_tracker.borrow_mut().end_call(&frame.extra);

        interp_ok(())
    }
}

/// Extra per-allocation data for borrow tracking
#[derive(Debug, Clone)]
pub enum AllocState {
    /// Data corresponding to Stacked Borrows
    StackedBorrows(Box<RefCell<stacked_borrows::AllocState>>),
    /// Data corresponding to Tree Borrows
    TreeBorrows(Box<RefCell<tree_borrows::AllocState>>),
    /// Data corresponding to the shared borrow harness.
    Harness(Box<RefCell<harness::AllocState>>),

    Disable(Box<RefCell<disable_mut_const::AllocState>>),
}

impl machine::AllocExtra<'_> {
    #[track_caller]
    pub fn borrow_tracker_sb(&self) -> &RefCell<stacked_borrows::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::StackedBorrows(ref sb)) => sb,
            _ => panic!("expected Stacked Borrows borrow tracking, got something else"),
        }
    }

    #[track_caller]
    pub fn borrow_tracker_sb_mut(&mut self) -> &mut RefCell<stacked_borrows::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::StackedBorrows(ref mut sb)) => sb,
            _ => panic!("expected Stacked Borrows borrow tracking, got something else"),
        }
    }

    #[track_caller]
    pub fn borrow_tracker_tb(&self) -> &RefCell<tree_borrows::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::TreeBorrows(ref tb)) => tb,
            _ => panic!("expected Tree Borrows borrow tracking, got something else"),
        }
    }

    #[track_caller]
    pub fn borrow_tracker_h(&self) -> &RefCell<harness::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::Harness(ref h)) => h,
            _ => panic!("expected borrow harness tracking, got something else"),
        }
    }

    #[track_caller]
    pub fn borrow_tracker_h_mut(&mut self) -> &mut RefCell<harness::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::Harness(ref mut h)) => h,
            _ => panic!("expected borrow harness tracking, got something else"),
        }
    }

    #[track_caller]
    pub fn borrow_tracker_ds(&self) -> &RefCell<disable_mut_const::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::Disable(ref ds)) => ds,
            _ => panic!("expected Disable mut to const, got something else"),
        }
    }

    #[track_caller]
    pub fn borrow_tracker_ds_mut(&mut self) -> &mut RefCell<disable_mut_const::AllocState> {
        match self.borrow_tracker {
            Some(AllocState::Disable(ref mut ds)) => ds,
            _ => panic!("expected Disable mut to const, got something else"),
        }
    }
}

impl AllocState {
    pub fn before_memory_read<'tcx>(
        &self,
        alloc_id: AllocId,
        prov_extra: ProvenanceExtra,
        range: AllocRange,
        machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        let _trace = enter_trace_span!(borrow_tracker::before_memory_read, alloc_id = alloc_id.0);

        // Borrow event logging
        let tag = match prov_extra {
            ProvenanceExtra::Concrete(tag) => Some(LogTag::Real(tag)),
            ProvenanceExtra::Wildcard => None,
        };
        if let Some(tmp) = &machine.borrow_tracker {
            let mut bt = tmp.borrow_mut();
            bt.record_borrow_event(BorrowEventCounterKind::Access);
            if bt.log_enabled {
                bt.event_log.push(BorrowEvent::Access {
                    kind: AccessKind::Read,
                    alloc_id,
                    range,
                    tag,
                });
            }
        }

        match self {
            AllocState::StackedBorrows(sb) =>
                sb.borrow_mut().before_memory_read(alloc_id, prov_extra, range, machine),
            AllocState::TreeBorrows(tb) => {
                let prov_extra = machine
                    .borrow_tracker
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .resolve_provenance_extra(prov_extra);
                tb.borrow_mut().before_memory_access(
                    AccessKind::Read,
                    alloc_id,
                    prov_extra,
                    range,
                    machine,
                )
            }
            AllocState::Harness(h) => {
                let prov_extra = machine
                    .borrow_tracker
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .resolve_provenance_extra(prov_extra);
                h.borrow_mut().before_memory_read(alloc_id, prov_extra, range, machine)
            }
            AllocState::Disable(_) => interp_ok(()),
        }
    }

    pub fn before_memory_write<'tcx>(
        &mut self,
        alloc_id: AllocId,
        prov_extra: ProvenanceExtra,
        range: AllocRange,
        machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        let _trace = enter_trace_span!(borrow_tracker::before_memory_write, alloc_id = alloc_id.0);

        // Borrow event logging
        let tag = match prov_extra {
            ProvenanceExtra::Concrete(tag) => Some(LogTag::Real(tag)),
            ProvenanceExtra::Wildcard => None,
        };
        if let Some(tmp) = &machine.borrow_tracker {
            let mut bt = tmp.borrow_mut();
            bt.record_borrow_event(BorrowEventCounterKind::Access);
            if bt.log_enabled {
                bt.event_log.push(BorrowEvent::Access {
                    kind: AccessKind::Write,
                    alloc_id,
                    range,
                    tag,
                });
            }
        }

        match self {
            AllocState::StackedBorrows(sb) =>
                sb.get_mut().before_memory_write(alloc_id, prov_extra, range, machine),
            AllocState::TreeBorrows(tb) => {
                let prov_extra = machine
                    .borrow_tracker
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .resolve_provenance_extra(prov_extra);
                tb.get_mut().before_memory_access(
                    AccessKind::Write,
                    alloc_id,
                    prov_extra,
                    range,
                    machine,
                )
            }
            AllocState::Harness(h) => {
                let prov_extra = machine
                    .borrow_tracker
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .resolve_provenance_extra(prov_extra);
                h.get_mut().before_memory_write(alloc_id, prov_extra, range, machine)
            }
            AllocState::Disable(ds) =>
                ds.get_mut().before_memory_write(alloc_id, prov_extra, range, machine),
        }
    }

    pub fn before_memory_deallocation<'tcx>(
        &mut self,
        alloc_id: AllocId,
        prov_extra: ProvenanceExtra,
        size: Size,
        machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        let _trace =
            enter_trace_span!(borrow_tracker::before_memory_deallocation, alloc_id = alloc_id.0);

        // Borrow event logging
        let tag = match prov_extra {
            ProvenanceExtra::Concrete(tag) => Some(LogTag::Real(tag)),
            ProvenanceExtra::Wildcard => None,
        };
        if let Some(tmp) = &machine.borrow_tracker {
            let mut bt = tmp.borrow_mut();
            bt.record_borrow_event(BorrowEventCounterKind::Dealloc);
            if bt.log_enabled {
                bt.event_log.push(BorrowEvent::Dealloc { alloc_id, alloc_size: size, tag });
            }
        }

        match self {
            AllocState::StackedBorrows(sb) =>
                sb.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine),
            AllocState::TreeBorrows(tb) => {
                let prov_extra = machine
                    .borrow_tracker
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .resolve_provenance_extra(prov_extra);
                tb.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine)
            }
            AllocState::Harness(h) => {
                let prov_extra = machine
                    .borrow_tracker
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .resolve_provenance_extra(prov_extra);
                h.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine)
            }
            AllocState::Disable(ds) =>
                ds.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine),
        }
    }

    pub fn remove_unreachable_tags(&self, tags: &FxHashSet<BorTag>) {
        let _trace = enter_trace_span!(borrow_tracker::remove_unreachable_tags);
        match self {
            AllocState::StackedBorrows(sb) => sb.borrow_mut().remove_unreachable_tags(tags),
            AllocState::TreeBorrows(tb) => tb.borrow_mut().remove_unreachable_tags(tags),
            AllocState::Harness(h) => h.borrow_mut().remove_unreachable_tags(tags),
            AllocState::Disable(_) => (),
        }
    }

    /// Tree Borrows needs to be told when a tag stops being protected.
    pub fn release_protector<'tcx>(
        &self,
        machine: &MiriMachine<'tcx>,
        global: &GlobalState,
        tag: BorTag,
        alloc_id: AllocId, // diagnostics
        function_id: u64,
    ) -> InterpResult<'tcx> {
        let _trace = enter_trace_span!(
            borrow_tracker::release_protector,
            alloc_id = alloc_id.0,
            tag = tag.0
        );
        global.borrow_mut().record_borrow_event(BorrowEventCounterKind::FnEnd);
        match self {
            AllocState::StackedBorrows(_sb) => interp_ok(()),
            AllocState::TreeBorrows(tb) => {
                let tag = global.borrow().resolve_tag(tag);
                tb.borrow_mut().release_protector(machine, global, tag, alloc_id, function_id)
            }
            AllocState::Harness(h) => {
                let tag = global.borrow().resolve_tag(tag);
                h.borrow_mut().release_protector(machine, global, tag, alloc_id, function_id)
            }
            AllocState::Disable(_) => interp_ok(()),
        }
    }
}

impl VisitProvenance for AllocState {
    fn visit_provenance(&self, visit: &mut VisitWith<'_>) {
        let _trace = enter_trace_span!(borrow_tracker::visit_provenance);
        match self {
            AllocState::StackedBorrows(sb) => sb.visit_provenance(visit),
            AllocState::TreeBorrows(tb) => tb.visit_provenance(visit),
            AllocState::Harness(h) => h.visit_provenance(visit),
            AllocState::Disable(d) => d.visit_provenance(visit),
        }
    }
}
