use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::num::NonZero;
use std::path::PathBuf;

use rustc_abi::Size;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_middle::mir::RetagKind;
use rustc_span::FileName;
use smallvec::SmallVec;

use crate::borrow_tracker::stacked_borrows::EvalContextPrivExt;
use crate::borrow_tracker::stacked_borrows::diagnostics::{RetagCause, RetagInfo};
use crate::*;
use crate::{borrow_tracker::disable_mut_const::{ConstMut, EvalContextExt as _}};
pub mod stacked_borrows;
pub mod tree_borrows;
pub mod disable_mut_const;

#[derive(Copy, Clone, Debug)]
pub enum BorrowEvent {
    Alloc { alloc_id: AllocId, alloc_size: Size, tag:  Option<BorTag> },
    Dealloc { alloc_id: AllocId, alloc_size: Size, tag:  Option<BorTag> },
    Access { kind: AccessKind, alloc_id: AllocId, range: AllocRange, tag:  Option<BorTag> },
    Retag { perm: PointerType, alloc_id: AllocId, range: AllocRange, old_tag: Option<BorTag>, 
            new_tag: Option<BorTag>, im: IMKind, protector: Protector },
    FnEnd { fn_id: u64 },
    Expose { alloc_id: AllocId, tag: BorTag },
}

#[derive(Copy, Clone, Debug)]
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
    tag_map: FxHashMap<Option<BorTag>, usize>,
    fn_map: FxHashMap<u64, usize>,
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
                BorrowEvent::Access { alloc_id, range, .. } |
                BorrowEvent::Retag { alloc_id, range, .. } => {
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
                locs.push(format!("L{l}"));
            }
        }

        format!("<<{}>>", locs.join(", "))
    }

    fn get_tag(&mut self, tag: Option<BorTag>) -> String {
        if tag.is_none() {
            return "NONE".to_string();
        };

        let id = self.tag_map.len();
        let t = *self.tag_map.entry(tag).or_insert(id);
        format!("T{t}")
    }

    fn get_fn(&mut self, fn_id: u64) -> String {
        let id = self.fn_map.len();
        let f = *self.fn_map.entry(fn_id).or_insert(id);
        format!("F{f}")
    }
}

#[derive(Clone, Debug, Default)]
pub struct Logger {
    /// List of events
    pub event_log: Vec<BorrowEvent>,
}

impl Logger {
    pub fn new() -> Self {
        Logger {
            event_log: Vec::new(),
        }
    }

    pub fn push(&mut self, event: BorrowEvent) {
        self.event_log.push(event);
        println!("{:?}", event); // TODO remove
    }

    pub fn flush(&self, status: &Option<(i32, bool)>, program_name: FileName, log_file: &Option<PathBuf>) {
        let Some(file_path) = log_file else {
            return;
        };

        let program = program_name.into_local_path().expect("Somehow missing file name");
        
        // Extract the test name from the file and replace hyphens (TLA+ doesn't like them in names)
        let test_name = program.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("UnknownTest")
            .replace("-", "_");

        let mut file = OpenOptions::new()
            .create(true)
            .append(true) // Appends to the file instead of overwriting
            .open(file_path)
            .expect("Failed to open TLA+ log file");

        let mut fmt = TlaFormatter::new(&self.event_log);
        let mut events_tla = Vec::new();

        // Note: Replace `self.events` with whatever field stores your `BorrowEvent` sequence.
        for event in &self.event_log {
            let tla_op = match event {
                BorrowEvent::Alloc { alloc_id, alloc_size, tag } => {
                    let t = fmt.get_tag(*tag);
                    let locs = fmt.get_locations(*alloc_id, 0, alloc_size.bytes());
                    format!("Op_Alloc({t}, {locs})")
                }
                BorrowEvent::Dealloc { alloc_id, alloc_size, tag } => {
                    let t = fmt.get_tag(*tag);
                    let locs = fmt.get_locations(*alloc_id, 0, alloc_size.bytes());
                    format!("Op_Dealloc({t}, {locs})")
                }
                BorrowEvent::Access { kind, alloc_id, range, tag } => {
                    let k = match kind {
                        AccessKind::Read => "Read",
                        AccessKind::Write => "Write",
                    };
                    let t = fmt.get_tag(*tag);
                    let locs = fmt.get_locations(*alloc_id, range.start.bytes(), range.size.bytes());
                    format!("Op_Access({k}, {t}, {locs})")
                }
                BorrowEvent::Retag { perm, alloc_id, range, old_tag, new_tag, im, protector } => {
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
                    let locs = fmt.get_locations(*alloc_id, range.start.bytes(), range.size.bytes());
                    let i = match im {
                        IMKind::Normal => "Normal",
                        IMKind::IM => "IM",
                    };
                    let prot = match protector {
                        Protector::Strong(f) => format!("Strong({})", fmt.get_fn(*f)),
                        Protector::Weak(f) => format!("Weak({})", fmt.get_fn(*f)),
                        Protector::None => "NONE".to_string(),
                    };
                    format!("Op_Retag({p}, {t_old}, {locs}, {t_new}, {i}, {prot})")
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
        let property_str = if status.is_none() {
            "[](UB = TRUE => pending = << >>)"
        } else {
            "[](UB = FALSE)"
        };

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
            protected_tags: FxHashMap::default(),
            tracked_pointer_tags,
            event_log: Logger::new(),
            log_enabled: false,
            next_fn_id: 1,
        }
    }

    /// Generates a new pointer tag. Remember to also check track_pointer_tags and log its creation!
    fn new_ptr(&mut self) -> BorTag {
        let id = self.next_ptr_tag;
        self.next_ptr_tag = id.succ().unwrap();
        id
    }

    /// generates a new function call id and adds it to the callstack. 
    fn new_fid(&mut self) -> u64 {
        let id = self.next_fn_id;
        self.next_fn_id += 1;
        id
    }

    pub fn new_frame(&mut self) -> FrameState {
        FrameState { protected_tags: SmallVec::new(), fn_id: self.new_fid()}
    }

    fn end_call(&mut self, frame: &machine::FrameExtra<'_>) {
        if self.log_enabled {
            let fn_id = frame.borrow_tracker.as_ref()
                .expect("we should have borrow tracking data").fn_id;
            self.event_log.push(BorrowEvent::FnEnd {fn_id});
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

    pub fn borrow_tracker_method(&self) -> BorrowTrackerMethod {
        self.borrow_tracker_method
    }
    
}

/// Which borrow tracking method to use
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BorrowTrackerMethod {
    /// Stacked Borrows, as implemented in borrow_tracker/stacked_borrows
    StackedBorrows,
    /// Tree borrows, as implemented in borrow_tracker/tree_borrows
    TreeBorrows(TreeBorrowsParams),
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

        // Borrow event logging
        if self.log_enabled {
            let tag = Some(self.root_ptr_tag(id, machine));
            self.event_log.push(BorrowEvent::Alloc {alloc_id: id, alloc_size, tag});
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
            BorrowTrackerMethod::MutabilityTracker => 
                todo!(),
            BorrowTrackerMethod::DisableMutToConst =>
                AllocState::Disable(Box::new(RefCell::new(ConstMut::new_allocation()))),
        }
    }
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
        match method {
            BorrowTrackerMethod::StackedBorrows => this.sb_retag_ptr_value(kind, val),
            BorrowTrackerMethod::TreeBorrows { .. } => this.tb_retag_ptr_value(kind, val),
            BorrowTrackerMethod::MutabilityTracker => todo!(),
            BorrowTrackerMethod::DisableMutToConst => this.ds_retag_ptr_value(kind, val),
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
        match method {
            BorrowTrackerMethod::StackedBorrows => this.sb_retag_place_contents(kind, place),
            BorrowTrackerMethod::TreeBorrows { .. } => this.tb_retag_place_contents(kind, place),
            BorrowTrackerMethod::MutabilityTracker => todo!(),
            BorrowTrackerMethod::DisableMutToConst => this.ds_retag_place_contents(kind, place),
        }
    }

    fn protect_place(&mut self, place: &MPlaceTy<'tcx>) -> InterpResult<'tcx, MPlaceTy<'tcx>> {
        let _trace = enter_trace_span!(borrow_tracker::protect_place, ?place);
        let this = self.eval_context_mut();
        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        match method {
            BorrowTrackerMethod::StackedBorrows => this.sb_protect_place(place),
            BorrowTrackerMethod::TreeBorrows { .. } => this.tb_protect_place(place),
            BorrowTrackerMethod::MutabilityTracker => {
                this.tcx.tcx.dcx().warn("Mutability tracker does not support place protection");
                interp_ok(place.clone())
            },
            BorrowTrackerMethod::DisableMutToConst => {
                // this.tcx.tcx.dcx().warn("Disable Const to Mut does not support place protection");
                interp_ok(place.clone())
            },
        }
    }

    // fn protect_place(&mut self, place: &MPlaceTy<'tcx>) -> InterpResult<'tcx, MPlaceTy<'tcx>> {
    //     let _trace = enter_trace_span!(borrow_tracker::protect_place, ?place);
    //     let this = self.eval_context_mut();
    //     let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
    //     match method {
    //         BorrowTrackerMethod::StackedBorrows => {
    //             let this = self.eval_context_mut();

    //             // Retag it. With protection! That is the entire point.
    //             let new_perm = stacked_borrows::NewPermission::Uniform {
    //                 perm: Permission::Unique,
    //                 access: Some(AccessKind::Write),
    //                 protector: Some(ProtectorKind::StrongProtector),
    //             };
    //             this.sb_retag_place(
    //                 place,
    //                 new_perm,
    //                 RetagInfo { cause: RetagCause::InPlaceFnPassing, in_field: false, is_box: false},
    //                 place.layout.ty, // dummy val
    //             )
    //         },
    //         BorrowTrackerMethod::TreeBorrows { .. } => {
    //             let this = self.eval_context_mut();

    //             // Retag it. With protection! That is the entire point.
    //             let new_perm = tree_borrows::NewPermission {
    //                 // Note: If we are creating a protected Reserved, which can
    //                 // never be ReservedIM, the value of the `ty_is_freeze`
    //                 // argument doesn't matter
    //                 // (`ty_is_freeze || true` in `new_reserved` will always be `true`).
    //                 freeze_perm: tree_borrows::perms::Permission::new_reserved_frz(),
    //                 freeze_access: true,
    //                 nonfreeze_perm: tree_borrows::perms::Permission::new_reserved_frz(),
    //                 nonfreeze_access: true,
    //                 outside_perm: tree_borrows::perms::Permission::new_reserved_frz(),
    //                 protector: Some(ProtectorKind::StrongProtector),
    //             };
    //             this.tb_retag_place(place, new_perm)
    //         },
    //         _ => interp_ok(place.clone()),
    //     }
    // }

    fn expose_tag(&self, alloc_id: AllocId, tag: BorTag) -> InterpResult<'tcx> {
        let _trace =
            enter_trace_span!(borrow_tracker::expose_tag, alloc_id = alloc_id.0, tag = tag.0);
        let this = self.eval_context_ref();

        let log_enabled = this.machine.borrow_tracker.as_ref().unwrap().borrow().log_enabled;
        if log_enabled {
            let kind = this.get_alloc_info(alloc_id).kind;
            match kind {
                AllocKind::LiveData => {
                    this.machine.borrow_tracker.as_ref().unwrap().borrow_mut()
                        .event_log.push(BorrowEvent::Expose { alloc_id, tag });
                }
                _ => (),
            }
        }

        let method = this.machine.borrow_tracker.as_ref().unwrap().borrow().borrow_tracker_method;
        match method {
            BorrowTrackerMethod::StackedBorrows => this.sb_expose_tag(alloc_id, tag),
            BorrowTrackerMethod::TreeBorrows { .. } => this.tb_expose_tag(alloc_id, tag),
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
            BorrowTrackerMethod::MutabilityTracker => {
                this.tcx.tcx.dcx().warn("Mutability tracker does not support named pointers; `miri_pointer_name` is a no-op");
                interp_ok(())
            },
            BorrowTrackerMethod::DisableMutToConst => {
                this.tcx.tcx.dcx().warn("Disable Mut to Const does not support named pointers; `miri_pointer_name` is a no-op");
                interp_ok(())
            },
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
            ProvenanceExtra::Concrete(t) => Some(t),
            ProvenanceExtra::Wildcard => None,  
        };
        if let Some(tmp) = &machine.borrow_tracker {
            let mut bt = tmp.borrow_mut();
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
            AllocState::TreeBorrows(tb) =>
                tb.borrow_mut().before_memory_access(
                    AccessKind::Read,
                    alloc_id,
                    prov_extra,
                    range,
                    machine,
                ),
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
            ProvenanceExtra::Concrete(t) => Some(t),
            ProvenanceExtra::Wildcard => None,  
        };
        if let Some(tmp) = &machine.borrow_tracker {
            let mut bt = tmp.borrow_mut();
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
            AllocState::TreeBorrows(tb) =>
                tb.get_mut().before_memory_access(
                    AccessKind::Write,
                    alloc_id,
                    prov_extra,
                    range,
                    machine,
                ),
            AllocState::Disable(ds) => ds.get_mut().before_memory_write(alloc_id, prov_extra, range, machine),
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
            ProvenanceExtra::Concrete(t) => Some(t),
            ProvenanceExtra::Wildcard => None,  
        };
        if let Some(tmp) = &machine.borrow_tracker {
            let mut bt = tmp.borrow_mut();
            if bt.log_enabled {
                bt.event_log.push(BorrowEvent::Dealloc { 
                    alloc_id, 
                    alloc_size: size, 
                    tag });
            }
        }
        
        match self {
            AllocState::StackedBorrows(sb) =>
                sb.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine),
            AllocState::TreeBorrows(tb) =>
                tb.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine),
            AllocState::Disable(ds) => 
                ds.get_mut().before_memory_deallocation(alloc_id, prov_extra, size, machine),
        }
    }

    pub fn remove_unreachable_tags(&self, tags: &FxHashSet<BorTag>) {
        let _trace = enter_trace_span!(borrow_tracker::remove_unreachable_tags);
        match self {
            AllocState::StackedBorrows(sb) => sb.borrow_mut().remove_unreachable_tags(tags),
            AllocState::TreeBorrows(tb) => tb.borrow_mut().remove_unreachable_tags(tags),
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
    ) -> InterpResult<'tcx> {
        let _trace = enter_trace_span!(
            borrow_tracker::release_protector,
            alloc_id = alloc_id.0,
            tag = tag.0
        );
        match self {
            AllocState::StackedBorrows(_sb) => interp_ok(()),
            AllocState::TreeBorrows(tb) =>
                tb.borrow_mut().release_protector(machine, global, tag, alloc_id),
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
            AllocState::Disable(d) => d.visit_provenance(visit),
        }
    }
}
