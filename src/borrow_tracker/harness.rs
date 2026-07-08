#![allow(dead_code)]

use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rustc_abi::Size;
use rustc_const_eval::interpret::AllocRange;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_middle::ty::layout::HasTypingEnv;
use rustc_middle::ty::{self, Ty};

use crate::borrow_tracker::stacked_borrows::diagnostics::RetagInfo;
use crate::borrow_tracker::{
    BorTag, BorrowAllocKind, GlobalState, GlobalStateInner, IMKind, PointerType, Protector,
    ProtectorKind, ReborrowKind,
};
use crate::concurrency::data_race::{NaReadType, NaWriteType};
use crate::data_structures::dedup_range_map::DedupRangeMap;
use crate::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HarnessRuntimeCounterSnapshot {
    pub graph_clones: u64,
    pub graph_drops: u64,
    pub local_target_queries: u64,
    pub tag_scans: u64,
    pub materialized_set_entries: u64,
    pub graph_delta_entries: u64,
    pub range_map_merges: u64,
    pub graph_deep_eq_calls: u64,
    pub graph_query_frames: u64,
    pub graph_query_actions: u64,
}

impl HarnessRuntimeCounterSnapshot {
    fn saturating_delta_since(self, before: Self) -> Self {
        Self {
            graph_clones: self.graph_clones.saturating_sub(before.graph_clones),
            graph_drops: self.graph_drops.saturating_sub(before.graph_drops),
            local_target_queries: self
                .local_target_queries
                .saturating_sub(before.local_target_queries),
            tag_scans: self.tag_scans.saturating_sub(before.tag_scans),
            materialized_set_entries: self
                .materialized_set_entries
                .saturating_sub(before.materialized_set_entries),
            graph_delta_entries: self
                .graph_delta_entries
                .saturating_sub(before.graph_delta_entries),
            range_map_merges: self.range_map_merges.saturating_sub(before.range_map_merges),
            graph_deep_eq_calls: self
                .graph_deep_eq_calls
                .saturating_sub(before.graph_deep_eq_calls),
            graph_query_frames: self.graph_query_frames.saturating_sub(before.graph_query_frames),
            graph_query_actions: self
                .graph_query_actions
                .saturating_sub(before.graph_query_actions),
        }
    }
}

#[derive(Debug, Default)]
struct HarnessRuntimeCounters {
    graph_clones: AtomicU64,
    graph_drops: AtomicU64,
    local_target_queries: AtomicU64,
    tag_scans: AtomicU64,
    materialized_set_entries: AtomicU64,
    graph_delta_entries: AtomicU64,
    range_map_merges: AtomicU64,
    graph_deep_eq_calls: AtomicU64,
    graph_query_frames: AtomicU64,
    graph_query_actions: AtomicU64,
}

static HARNESS_RUNTIME_COUNTERS: HarnessRuntimeCounters = HarnessRuntimeCounters {
    graph_clones: AtomicU64::new(0),
    graph_drops: AtomicU64::new(0),
    local_target_queries: AtomicU64::new(0),
    tag_scans: AtomicU64::new(0),
    materialized_set_entries: AtomicU64::new(0),
    graph_delta_entries: AtomicU64::new(0),
    range_map_merges: AtomicU64::new(0),
    graph_deep_eq_calls: AtomicU64::new(0),
    graph_query_frames: AtomicU64::new(0),
    graph_query_actions: AtomicU64::new(0),
};

#[inline(always)]
fn harness_counter_add(counter: &AtomicU64, value: usize) {
    counter.fetch_add(value as u64, Ordering::Relaxed);
}

pub fn harness_runtime_counter_snapshot() -> HarnessRuntimeCounterSnapshot {
    HarnessRuntimeCounterSnapshot {
        graph_clones: HARNESS_RUNTIME_COUNTERS.graph_clones.load(Ordering::Relaxed),
        graph_drops: HARNESS_RUNTIME_COUNTERS.graph_drops.load(Ordering::Relaxed),
        local_target_queries: HARNESS_RUNTIME_COUNTERS.local_target_queries.load(Ordering::Relaxed),
        tag_scans: HARNESS_RUNTIME_COUNTERS.tag_scans.load(Ordering::Relaxed),
        materialized_set_entries: HARNESS_RUNTIME_COUNTERS
            .materialized_set_entries
            .load(Ordering::Relaxed),
        graph_delta_entries: HARNESS_RUNTIME_COUNTERS.graph_delta_entries.load(Ordering::Relaxed),
        range_map_merges: HARNESS_RUNTIME_COUNTERS.range_map_merges.load(Ordering::Relaxed),
        graph_deep_eq_calls: HARNESS_RUNTIME_COUNTERS.graph_deep_eq_calls.load(Ordering::Relaxed),
        graph_query_frames: HARNESS_RUNTIME_COUNTERS.graph_query_frames.load(Ordering::Relaxed),
        graph_query_actions: HARNESS_RUNTIME_COUNTERS.graph_query_actions.load(Ordering::Relaxed),
    }
}

pub fn harness_runtime_counter_reset() {
    HARNESS_RUNTIME_COUNTERS.graph_clones.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.graph_drops.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.local_target_queries.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.tag_scans.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.materialized_set_entries.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.graph_delta_entries.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.range_map_merges.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.graph_deep_eq_calls.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.graph_query_frames.store(0, Ordering::Relaxed);
    HARNESS_RUNTIME_COUNTERS.graph_query_actions.store(0, Ordering::Relaxed);
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GraphField {
    Permissions,
    Children,
    Protectors,
    Exposed,
    Used,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GraphTarget {
    LocationGraph,
    AllocationGraph,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConjoinError {
    GraphFieldConflict { target: GraphTarget, field: GraphField, tag: BorTag, offset: Option<u64> },
    CanonicalTagConflict { tag: BorTag },
}

#[derive(Debug)]
pub struct Graph<P> {
    pub permissions: Rc<FxHashMap<BorTag, P>>,
    pub children: Rc<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    parents: Rc<FxHashMap<BorTag, BorTag>>,
    pub protectors: Rc<FxHashMap<BorTag, Protector>>,
    pub exposed: Rc<FxHashSet<BorTag>>,
    pub used: Rc<FxHashSet<BorTag>>,
    permission_tag_cache: RefCell<FxHashMap<P, Rc<FxHashSet<BorTag>>>>,
    protector_fid_cache: RefCell<FxHashMap<u64, Rc<FxHashSet<BorTag>>>>,
    local_cache: RefCell<FxHashMap<(BorTag, BorTag), bool>>,
    ancestor_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    same_tree_cache: RefCell<FxHashMap<(BorTag, BorTag), bool>>,
    root_cache: RefCell<FxHashMap<BorTag, BorTag>>,
    depth_cache: RefCell<FxHashMap<BorTag, usize>>,
}

impl<P: Clone> Clone for Graph<P> {
    fn clone(&self) -> Self {
        HARNESS_RUNTIME_COUNTERS.graph_clones.fetch_add(1, Ordering::Relaxed);
        Self {
            permissions: Rc::clone(&self.permissions),
            children: Rc::clone(&self.children),
            parents: Rc::clone(&self.parents),
            protectors: Rc::clone(&self.protectors),
            exposed: Rc::clone(&self.exposed),
            used: Rc::clone(&self.used),
            permission_tag_cache: RefCell::default(),
            protector_fid_cache: RefCell::default(),
            local_cache: RefCell::default(),
            ancestor_cache: RefCell::default(),
            same_tree_cache: RefCell::default(),
            root_cache: RefCell::default(),
            depth_cache: RefCell::default(),
        }
    }
}

impl<P> Drop for Graph<P> {
    fn drop(&mut self) {
        HARNESS_RUNTIME_COUNTERS.graph_drops.fetch_add(1, Ordering::Relaxed);
    }
}

impl<P: PartialEq> PartialEq for Graph<P> {
    fn eq(&self, other: &Self) -> bool {
        HARNESS_RUNTIME_COUNTERS.graph_deep_eq_calls.fetch_add(1, Ordering::Relaxed);
        (Rc::ptr_eq(&self.permissions, &other.permissions) || self.permissions == other.permissions)
            && (Rc::ptr_eq(&self.children, &other.children) || self.children == other.children)
            && (Rc::ptr_eq(&self.protectors, &other.protectors)
                || self.protectors == other.protectors)
            && (Rc::ptr_eq(&self.exposed, &other.exposed) || self.exposed == other.exposed)
            && (Rc::ptr_eq(&self.used, &other.used) || self.used == other.used)
    }
}

impl<P: Eq> Eq for Graph<P> {}

impl<P> Default for Graph<P> {
    fn default() -> Self {
        Self {
            permissions: Rc::new(FxHashMap::default()),
            children: Rc::new(FxHashMap::default()),
            parents: Rc::new(FxHashMap::default()),
            protectors: Rc::new(FxHashMap::default()),
            exposed: Rc::new(FxHashSet::default()),
            used: Rc::new(FxHashSet::default()),
            permission_tag_cache: RefCell::default(),
            protector_fid_cache: RefCell::default(),
            local_cache: RefCell::default(),
            ancestor_cache: RefCell::default(),
            same_tree_cache: RefCell::default(),
            root_cache: RefCell::default(),
            depth_cache: RefCell::default(),
        }
    }
}

impl<P: Clone + Eq> Graph<P> {
    pub fn permission(&self, tag: BorTag) -> Option<&P> {
        self.permissions.get(&tag)
    }

    pub fn children_of(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.children.get(&tag).map(|children| children.as_ref().clone()).unwrap_or_default()
    }

    fn parent_of(&self, child: BorTag) -> Option<BorTag> {
        self.parents.get(&child).copied()
    }

    fn parents_map(&self) -> &FxHashMap<BorTag, BorTag> {
        self.parents.as_ref()
    }

    #[cfg(test)]
    fn assert_parent_index_consistent(&self) {
        let mut expected = FxHashMap::default();
        for (&parent, children) in self.children.iter() {
            for &child in children.iter() {
                if let Some(previous) = expected.insert(child, parent) {
                    panic!(
                        "tag {child:?} appears under multiple parents: {previous:?} and {parent:?}"
                    );
                }
            }
        }
        assert_eq!(self.parents.as_ref(), &expected);
    }

    fn clear_locality_caches(&mut self) {
        self.local_cache.get_mut().clear();
        self.ancestor_cache.get_mut().clear();
        self.same_tree_cache.get_mut().clear();
        self.root_cache.get_mut().clear();
        self.depth_cache.get_mut().clear();
    }

    fn clear_permission_cache(&mut self) {
        self.permission_tag_cache.get_mut().clear();
    }

    fn clear_protector_cache(&mut self) {
        self.protector_fid_cache.get_mut().clear();
    }

    pub fn protector(&self, tag: BorTag) -> Protector {
        self.protectors.get(&tag).copied().unwrap_or(Protector::None)
    }

    pub fn is_exposed(&self, tag: BorTag) -> bool {
        self.exposed.contains(&tag)
    }

    pub fn is_used(&self, tag: BorTag) -> bool {
        self.used.contains(&tag)
    }

    pub fn in_graph(&self, tag: BorTag) -> bool {
        self.permissions.contains_key(&tag)
    }

    pub fn is_empty(&self) -> bool {
        self.permissions.is_empty()
    }

    pub fn has_no_entries(&self) -> bool {
        self.permissions.is_empty()
            && self.children.is_empty()
            && self.protectors.is_empty()
            && self.exposed.is_empty()
            && self.used.is_empty()
    }

    fn shares_all_storage_with(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.permissions, &other.permissions)
            && Rc::ptr_eq(&self.children, &other.children)
            && Rc::ptr_eq(&self.protectors, &other.protectors)
            && Rc::ptr_eq(&self.exposed, &other.exposed)
            && Rc::ptr_eq(&self.used, &other.used)
    }

    pub fn merged_with_defaults(&self, defaults: &Self) -> Self {
        if defaults.has_no_entries() {
            return self.clone();
        }

        let mut merged = self.clone();
        let mut permissions_changed = false;
        for (&tag, perm) in defaults.permissions.iter() {
            if !merged.permissions.contains_key(&tag) {
                Rc::make_mut(&mut merged.permissions).insert(tag, perm.clone());
                permissions_changed = true;
            }
        }
        if permissions_changed {
            merged.clear_permission_cache();
            merged.clear_locality_caches();
        }
        let mut children_changed = false;
        for (&tag, children) in defaults.children.iter() {
            match merged.children.get(&tag) {
                Some(existing) => {
                    if children.iter().all(|child| existing.contains(child)) {
                        continue;
                    }
                    let parents = Rc::make_mut(&mut merged.parents);
                    for &child in children.iter() {
                        if !existing.contains(&child) {
                            parents.insert(child, tag);
                        }
                    }
                    let mut merged_children = existing.as_ref().clone();
                    merged_children.extend(children.iter().copied());
                    let merged_children_map = Rc::make_mut(&mut merged.children);
                    merged_children_map.insert(tag, Rc::new(merged_children));
                    children_changed = true;
                }
                None => {
                    let parents = Rc::make_mut(&mut merged.parents);
                    for &child in children.iter() {
                        parents.insert(child, tag);
                    }
                    Rc::make_mut(&mut merged.children).insert(tag, Rc::clone(children));
                    children_changed = true;
                }
            }
        }
        for (&tag, protector) in defaults.protectors.iter() {
            if !merged.protectors.contains_key(&tag) {
                Rc::make_mut(&mut merged.protectors).insert(tag, *protector);
                merged.clear_protector_cache();
            }
        }
        for &tag in defaults.exposed.iter() {
            if !merged.exposed.contains(&tag) {
                Rc::make_mut(&mut merged.exposed).insert(tag);
            }
        }
        for &tag in defaults.used.iter() {
            if !merged.used.contains(&tag) {
                Rc::make_mut(&mut merged.used).insert(tag);
            }
        }
        if children_changed {
            merged.clear_locality_caches();
        }
        merged
    }

    pub fn without_defaults(&self, defaults: &Self) -> Self {
        if defaults.has_no_entries() {
            return self.clone();
        }

        let mut raw = Self::default();

        for (&tag, perm) in self.permissions.iter() {
            if defaults.permission(tag) != Some(perm) {
                Rc::make_mut(&mut raw.permissions).insert(tag, perm.clone());
            }
        }
        for &tag in self.children.keys().chain(defaults.children.keys()) {
            let children = self.children_of(tag);
            if let Some(default_children) = defaults.children.get(&tag) {
                if default_children.as_ref() != &children {
                    raw.set_children(tag, children);
                }
            } else if self.children.contains_key(&tag) {
                raw.set_children(tag, children);
            }
        }
        for (&tag, protector) in self.protectors.iter() {
            if defaults.protector(tag) != *protector {
                raw.set_protector(tag, *protector);
            }
        }
        for &tag in self.exposed.iter() {
            if !defaults.is_exposed(tag) {
                Rc::make_mut(&mut raw.exposed).insert(tag);
            }
        }
        for &tag in self.used.iter() {
            if !defaults.is_used(tag) {
                Rc::make_mut(&mut raw.used).insert(tag);
            }
        }

        raw
    }

    pub fn is_local_in_tree(&self, tag_ref: BorTag, tag_find: BorTag) -> bool {
        if !self.in_graph(tag_ref) || !self.in_graph(tag_find) {
            return false;
        }
        if let Some(&cached) = self.local_cache.borrow().get(&(tag_ref, tag_find)) {
            return cached;
        }
        let parents = self.parents_map();
        let mut current = tag_find;
        let mut remaining =
            self.permissions.len().saturating_add(self.children.len()).saturating_add(1);
        let found = loop {
            if !self.in_graph(current) || remaining == 0 {
                break false;
            }
            if current == tag_ref {
                break true;
            }
            remaining -= 1;
            let Some(parent) = parents.get(&current).copied() else {
                break false;
            };
            current = parent;
        };
        self.local_cache.borrow_mut().insert((tag_ref, tag_find), found);
        found
    }

    pub fn is_foreign_in_tree(&self, tag_ref: BorTag, tag_find: BorTag) -> bool {
        !self.is_local_in_tree(tag_ref, tag_find)
    }

    pub fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        if !self.in_graph(tag) {
            return None;
        }
        if let Some(&depth) = self.depth_cache.borrow().get(&tag) {
            return Some(depth);
        }

        let parents = self.parents_map();
        let mut path = Vec::new();
        let mut current = tag;
        let mut remaining =
            self.permissions.len().saturating_add(self.children.len()).saturating_add(1);
        let base_depth = loop {
            if let Some(&depth) = self.depth_cache.borrow().get(&current) {
                break depth;
            }
            if !self.in_graph(current) || remaining == 0 {
                return None;
            }
            remaining -= 1;
            path.push(current);
            let Some(parent) = parents.get(&current).copied() else {
                break 0;
            };
            current = parent;
        };

        let mut next_depth = base_depth;
        let mut cache = self.depth_cache.borrow_mut();
        for tag in path.into_iter().rev() {
            cache.insert(tag, next_depth);
            next_depth += 1;
        }
        cache.get(&tag).copied()
    }

    pub fn choose_maximal_local_candidate<I>(&self, candidates: I) -> Option<BorTag>
    where
        I: IntoIterator<Item = BorTag>,
    {
        let mut seen = FxHashSet::default();
        let mut best = None;
        let mut best_depth = 0usize;
        for candidate in candidates {
            if !seen.insert(candidate) {
                continue;
            }
            let Some(depth) = self.tag_depth(candidate) else {
                return Some(candidate);
            };
            if best.is_none() || depth > best_depth {
                best = Some(candidate);
                best_depth = depth;
            }
        }
        best
    }

    pub fn roots(&self) -> FxHashSet<BorTag> {
        let mut roots: FxHashSet<BorTag> = self.permissions.keys().copied().collect();
        for children in self.children.values() {
            for child in children.iter() {
                roots.remove(child);
            }
        }
        roots
    }

    pub fn tags_in_graph(&self) -> FxHashSet<BorTag> {
        self.permissions.keys().copied().collect()
    }

    pub fn tags_with_permission(&self, permission: &P) -> Rc<FxHashSet<BorTag>>
    where
        P: Hash,
    {
        if let Some(tags) = self.permission_tag_cache.borrow().get(permission).cloned() {
            return tags;
        }
        let mut tags = FxHashSet::default();
        tags.reserve(self.permissions.len());
        for (&tag, perm) in self.permissions.iter() {
            if perm == permission {
                tags.insert(tag);
            }
        }
        let tags = Rc::new(tags);
        self.permission_tag_cache.borrow_mut().insert(permission.clone(), Rc::clone(&tags));
        tags
    }

    pub fn tags_with_permission_outside_local(
        &self,
        source: Option<BorTag>,
        permission: &P,
    ) -> FxHashSet<BorTag>
    where
        P: Hash,
    {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let Some(local) = self.local_targets_cached(source) else {
            return FxHashSet::default();
        };
        let candidates = self.tags_with_permission(permission);
        let mut out = FxHashSet::default();
        out.reserve(candidates.len().saturating_sub(local.len()));
        for &tag in candidates.iter() {
            if !local.contains(&tag) {
                out.insert(tag);
            }
        }
        out
    }

    pub fn tags_with_protector_fid(&self, fid: u64) -> Rc<FxHashSet<BorTag>> {
        if let Some(tags) = self.protector_fid_cache.borrow().get(&fid).cloned() {
            return tags;
        }
        let mut tags = FxHashSet::default();
        tags.reserve(self.protectors.len());
        for (&tag, &protector) in self.protectors.iter() {
            if builtin_has_fid(Some(protector), fid) && self.in_graph(tag) {
                tags.insert(tag);
            }
        }
        let tags = Rc::new(tags);
        self.protector_fid_cache.borrow_mut().insert(fid, Rc::clone(&tags));
        tags
    }

    pub fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        self.exposed.iter().copied().filter(|tag| self.in_graph(*tag)).collect()
    }

    fn local_targets_cached(&self, tag: BorTag) -> Option<Rc<FxHashSet<BorTag>>> {
        if !self.in_graph(tag) {
            return None;
        }
        if let Some(targets) = self.ancestor_cache.borrow().get(&tag).cloned() {
            return Some(targets);
        }

        let mut targets = FxHashSet::default();
        let parents = self.parents_map();
        let mut current = Some(tag);
        while let Some(tag) = current {
            if !self.in_graph(tag) || !targets.insert(tag) {
                break;
            }
            current = parents.get(&tag).copied();
        }
        let targets = Rc::new(targets);
        self.ancestor_cache.borrow_mut().insert(tag, Rc::clone(&targets));
        Some(targets)
    }

    pub fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        HARNESS_RUNTIME_COUNTERS.local_target_queries.fetch_add(1, Ordering::Relaxed);
        let targets = self
            .local_targets_cached(tag)
            .map(|targets| targets.as_ref().clone())
            .unwrap_or_default();
        harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
        targets
    }

    pub fn tree_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        let Some(root) = self.root_of(tag) else {
            return FxHashSet::default();
        };

        let mut targets = FxHashSet::default();
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            if !targets.insert(current) || !self.in_graph(current) {
                continue;
            }
            if let Some(children) = self.children.get(&current) {
                stack.extend(children.iter().copied());
            }
        }
        targets
    }

    pub fn foreign_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        let Some(local) = self.local_targets_cached(tag) else {
            return FxHashSet::default();
        };
        self.tree_targets(tag).into_iter().filter(|target| !local.contains(target)).collect()
    }

    pub fn non_local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        let mut targets = self.tags_in_graph();
        if let Some(local_targets) = self.local_targets_cached(tag) {
            for &local in local_targets.iter() {
                targets.remove(&local);
            }
        }
        targets
    }

    pub fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        if !self.in_graph(tag) {
            return None;
        }
        if let Some(&root) = self.root_cache.borrow().get(&tag) {
            return Some(root);
        }
        let mut path = Vec::new();
        let mut root = tag;
        let parents = self.parents_map();
        while let Some(parent) = parents.get(&root).copied() {
            path.push(root);
            if let Some(&cached_root) = self.root_cache.borrow().get(&parent) {
                root = cached_root;
                break;
            }
            root = parent;
        }
        let mut cache = self.root_cache.borrow_mut();
        cache.insert(root, root);
        for tag in path {
            cache.insert(tag, root);
        }
        Some(root)
    }

    pub fn same_tree_in_graph(&self, tag1: BorTag, tag2: BorTag) -> bool {
        if !self.in_graph(tag1) || !self.in_graph(tag2) {
            return false;
        }
        if let Some(&cached) = self.same_tree_cache.borrow().get(&(tag1, tag2)) {
            return cached;
        }
        let same =
            self.root_of(tag1).zip(self.root_of(tag2)).is_some_and(|(left, right)| left == right);
        let mut cache = self.same_tree_cache.borrow_mut();
        cache.insert((tag1, tag2), same);
        cache.insert((tag2, tag1), same);
        same
    }

    pub fn get_leaves_in_graph(&self, tag: BorTag) -> FxHashSet<BorTag> {
        if !self.in_graph(tag) {
            return FxHashSet::default();
        }
        let mut leaves = FxHashSet::default();
        let mut stack = vec![tag];
        let mut seen = FxHashSet::default();
        while let Some(current) = stack.pop() {
            if !seen.insert(current) {
                continue;
            }
            let children = self.children.get(&current);
            if children.is_none_or(|children| children.is_empty()) {
                leaves.insert(current);
            } else if let Some(children) = children {
                stack.extend(children.iter().copied());
            }
        }
        leaves
    }

    pub fn descendant_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        if !self.in_graph(tag) {
            return FxHashSet::default();
        }

        let mut targets = FxHashSet::default();
        let mut stack = vec![tag];
        while let Some(current) = stack.pop() {
            if !targets.insert(current) || !self.in_graph(current) {
                continue;
            }
            if let Some(children) = self.children.get(&current) {
                stack.extend(children.iter().copied());
            }
        }
        targets
    }

    pub fn has_non_local_ancestor_with_permission_not(
        &self,
        source: BorTag,
        target: BorTag,
        permission: &P,
    ) -> bool {
        let Some(local_to_source) = self.local_targets_cached(source) else {
            return false;
        };
        self.has_ancestor_outside_local_with_permission_not(
            target,
            local_to_source.as_ref(),
            permission,
        )
    }

    pub fn has_ancestor_outside_local_with_permission_not(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &P,
    ) -> bool {
        let parents = self.parents_map();
        self.has_ancestor_outside_local_with_permission_not_with_parents(
            target,
            local_targets,
            permission,
            parents,
        )
    }

    fn has_ancestor_outside_local_with_permission_not_with_parents(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &P,
        parents: &FxHashMap<BorTag, BorTag>,
    ) -> bool {
        let mut current = Some(target);
        let mut remaining = self.permissions.len().saturating_add(1);
        while let Some(tag) = current {
            if remaining == 0 || !self.in_graph(tag) {
                return false;
            }
            remaining -= 1;

            if self.permission(tag).is_some_and(|perm| perm != permission)
                && !local_targets.contains(&tag)
            {
                return true;
            }

            current = parents.get(&tag).copied();
        }
        false
    }

    pub fn nonlocal_permission_conflict_targets(
        &self,
        source: Option<BorTag>,
        permission: &P,
    ) -> FxHashSet<BorTag>
    where
        P: Hash,
    {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let Some(local) = self.local_targets_cached(source) else {
            return FxHashSet::default();
        };
        let parents = self.parents_map();
        let source_has_permission = self.permission(source) == Some(permission);
        let mut out = FxHashSet::default();
        out.reserve(self.permissions.len().saturating_sub(local.len()));
        for (&tag, perm) in self.permissions.iter() {
            if local.contains(&tag) {
                continue;
            }
            if !source_has_permission
                || perm != permission
                || self.has_ancestor_outside_local_with_permission_not_with_parents(
                    tag,
                    local.as_ref(),
                    permission,
                    parents,
                )
            {
                out.insert(tag);
            }
        }
        out
    }

    pub fn add_child(
        &mut self,
        tag_parent: BorTag,
        tag_new: BorTag,
        perm: P,
        protector: Protector,
        inherit_children: bool,
    ) {
        let inherited_children =
            if inherit_children { self.children_of(tag_parent) } else { FxHashSet::default() };
        let mut parent_children = if inherit_children {
            let mut set = FxHashSet::default();
            set.insert(tag_new);
            set
        } else {
            self.children_of(tag_parent)
        };
        if !inherit_children {
            parent_children.insert(tag_new);
        }
        self.set_children(tag_parent, parent_children);
        self.set_permission(tag_new, perm);
        self.set_protector(tag_new, protector);
        self.set_exposed(tag_new, false);
        self.set_used(tag_new, false);
        self.set_children(tag_new, inherited_children);
    }

    pub fn add_root(&mut self, tag_new: BorTag, perm: P, protector: Protector) {
        self.set_permission(tag_new, perm);
        self.set_protector(tag_new, protector);
        self.set_used(tag_new, false);
        self.set_exposed(tag_new, false);
        self.set_children(tag_new, FxHashSet::default());
    }

    pub fn set_permission(&mut self, tag: BorTag, perm: P) {
        if self.permissions.get(&tag) == Some(&perm) {
            return;
        }
        let was_present = self.permissions.contains_key(&tag);
        Rc::make_mut(&mut self.permissions).insert(tag, perm);
        self.clear_permission_cache();
        if !was_present {
            self.clear_locality_caches();
        }
    }

    pub fn set_children(&mut self, tag: BorTag, children: FxHashSet<BorTag>) {
        let old_children = self.children.get(&tag).cloned();
        if old_children.as_ref().is_some_and(|old_children| old_children.as_ref() == &children)
            || (old_children.is_none() && children.is_empty())
        {
            return;
        }

        let parents = Rc::make_mut(&mut self.parents);
        if let Some(old_children) = old_children {
            for &child in old_children.iter() {
                if !children.contains(&child) && parents.get(&child) == Some(&tag) {
                    parents.remove(&child);
                }
            }
        }

        if children.is_empty() {
            Rc::make_mut(&mut self.children).remove(&tag);
        } else {
            for &child in &children {
                parents.insert(child, tag);
            }
            Rc::make_mut(&mut self.children).insert(tag, Rc::new(children));
        }
        self.clear_locality_caches();
    }

    pub fn set_protector(&mut self, tag: BorTag, protector: Protector) {
        if self.protector(tag) == protector {
            return;
        }
        if protector == Protector::None {
            Rc::make_mut(&mut self.protectors).remove(&tag);
        } else {
            Rc::make_mut(&mut self.protectors).insert(tag, protector);
        }
        self.clear_protector_cache();
    }

    pub fn set_exposed(&mut self, tag: BorTag, exposed: bool) {
        if exposed {
            Rc::make_mut(&mut self.exposed).insert(tag);
        } else {
            Rc::make_mut(&mut self.exposed).remove(&tag);
        }
    }

    pub fn set_used(&mut self, tag: BorTag, used: bool) {
        if used {
            Rc::make_mut(&mut self.used).insert(tag);
        } else {
            Rc::make_mut(&mut self.used).remove(&tag);
        }
    }
}

#[derive(Debug)]
pub struct GraphQueryIndex {
    tags: Vec<BorTag>,
    tag_indices: FxHashMap<BorTag, usize>,
    dense_tag_indices: Option<DenseTagIndex>,
    parents: Vec<Option<usize>>,
    roots: Vec<Option<BorTag>>,
    root_summary: RootSummary,
    min_root: Option<BorTag>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RootSummary {
    Empty,
    Single(BorTag),
    MultipleOrUnknown,
}

#[derive(Debug)]
pub struct DenseTagIndex {
    base: u64,
    indices: Vec<Option<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SourceRelationTargetCacheKey {
    kind: u8,
    access: crate::borrow_tracker::AccessKind,
    source: Option<BorTag>,
}

pub trait GraphRead {
    type Permission: Clone + Eq;
    type TagIter<'a>: Iterator<Item = BorTag> + 'a
    where
        Self: 'a;

    fn permission_ref(&self, tag: BorTag) -> Option<&Self::Permission>;
    fn children_set(&self, tag: BorTag) -> FxHashSet<BorTag>;
    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag>;
    fn protector_value(&self, tag: BorTag) -> Protector;
    fn is_exposed_tag(&self, tag: BorTag) -> bool;
    fn is_used_tag(&self, tag: BorTag) -> bool;
    fn tag_iter(&self) -> Self::TagIter<'_>;
    fn children_parent_tags_set(&self) -> FxHashSet<BorTag>;

    fn query_index(&self) -> Rc<GraphQueryIndex> {
        Rc::new(GraphQueryIndex::from_graph(self))
    }

    fn cached_source_relation_targets<F>(
        &self,
        _key: SourceRelationTargetCacheKey,
        build: F,
    ) -> FxHashSet<BorTag>
    where
        F: FnOnce() -> FxHashSet<BorTag>,
    {
        build()
    }

    fn tag_count_hint(&self) -> usize {
        self.tag_iter().count()
    }

    fn tags_set(&self) -> FxHashSet<BorTag> {
        self.tag_iter().collect()
    }

    fn children_is_empty(&self, tag: BorTag) -> bool {
        self.children_set(tag).is_empty()
    }

    fn children_contains_any(&self, tag: BorTag, candidates: &FxHashSet<BorTag>) -> bool {
        self.children_set(tag).iter().any(|child| candidates.contains(child))
    }

    fn in_graph(&self, tag: BorTag) -> bool {
        self.permission_ref(tag).is_some()
    }

    fn permission(&self, tag: BorTag) -> Option<Self::Permission> {
        self.permission_ref(tag).cloned()
    }

    fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        HARNESS_RUNTIME_COUNTERS.local_target_queries.fetch_add(1, Ordering::Relaxed);
        if !self.in_graph(tag) {
            return FxHashSet::default();
        }

        let mut targets = FxHashSet::default();
        let mut current = Some(tag);
        while let Some(tag) = current {
            if !self.in_graph(tag) || !targets.insert(tag) {
                break;
            }
            current = self.parent_of_tag(tag);
        }
        harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
        targets
    }

    fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        if !self.in_graph(tag) {
            return None;
        }
        let mut root = tag;
        while let Some(parent) = self.parent_of_tag(root) {
            root = parent;
        }
        Some(root)
    }

    fn same_tree_in_graph(&self, left: BorTag, right: BorTag) -> bool {
        self.root_of(left).zip(self.root_of(right)).is_some_and(|(left, right)| left == right)
    }

    fn has_tags_outside_tree(&self, source: BorTag) -> bool {
        let Some(source_root) = self.root_of(source) else {
            return true;
        };
        self.tag_iter()
            .any(|tag| self.root_of(tag) != Some(source_root))
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        if !self.in_graph(left) || !self.in_graph(right) {
            return false;
        }
        let mut current = right;
        let mut remaining = self.tag_count_hint().saturating_add(1);
        loop {
            if !self.in_graph(current) || remaining == 0 {
                return false;
            }
            if current == left {
                return true;
            }
            remaining -= 1;
            let Some(parent) = self.parent_of_tag(current) else {
                return false;
            };
            current = parent;
        }
    }

    fn tree_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        let Some(root) = self.root_of(tag) else {
            return FxHashSet::default();
        };

        let mut targets = FxHashSet::default();
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            if !targets.insert(current) || !self.in_graph(current) {
                continue;
            }
            stack.extend(self.children_set(current));
        }
        targets
    }

    fn foreign_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        let local = self.local_targets(tag);
        self.tree_targets(tag).into_iter().filter(|target| !local.contains(target)).collect()
    }

    fn non_local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        let local = self.local_targets(tag);
        self.tag_iter().filter(|target| !local.contains(target)).collect()
    }

    fn get_leaves_in_graph(&self, tag: BorTag) -> FxHashSet<BorTag> {
        if !self.in_graph(tag) {
            return FxHashSet::default();
        }
        let mut leaves = FxHashSet::default();
        let mut stack = vec![tag];
        let mut seen = FxHashSet::default();
        while let Some(current) = stack.pop() {
            if !seen.insert(current) {
                continue;
            }
            let children = self.children_set(current);
            if children.is_empty() {
                leaves.insert(current);
            } else {
                stack.extend(children);
            }
        }
        leaves
    }

    fn descendant_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        if !self.in_graph(tag) {
            return FxHashSet::default();
        }
        let mut targets = FxHashSet::default();
        let mut stack = vec![tag];
        while let Some(current) = stack.pop() {
            if !targets.insert(current) || !self.in_graph(current) {
                continue;
            }
            stack.extend(self.children_set(current));
        }
        targets
    }

    fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        self.tag_iter().filter(|tag| self.is_exposed_tag(*tag)).collect()
    }

    fn tags_with_permission_outside_local(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let local = self.local_targets(source);
        self.tag_iter()
            .filter(|tag| {
                !local.contains(tag)
                    && self.permission_ref(*tag).is_some_and(|candidate| candidate == permission)
            })
            .collect()
    }

    fn tags_with_protector_fid(&self, fid: u64) -> FxHashSet<BorTag> {
        self.tag_iter()
            .filter(|tag| builtin_has_fid(Some(self.protector_value(*tag)), fid))
            .collect()
    }

    fn has_ancestor_outside_local_with_permission_not(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &Self::Permission,
    ) -> bool {
        let mut current = Some(target);
        let mut remaining = self.tag_count_hint().saturating_add(1);
        while let Some(tag) = current {
            if remaining == 0 || !self.in_graph(tag) {
                return false;
            }
            remaining -= 1;

            if self.permission_ref(tag).is_some_and(|perm| perm != permission)
                && !local_targets.contains(&tag)
            {
                return true;
            }

            current = self.parent_of_tag(tag);
        }
        false
    }

    fn has_non_local_ancestor_with_permission_not(
        &self,
        source: BorTag,
        target: BorTag,
        permission: &Self::Permission,
    ) -> bool {
        let local = self.local_targets(source);
        self.has_ancestor_outside_local_with_permission_not(target, &local, permission)
    }

    fn nonlocal_permission_conflict_targets(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let local = self.local_targets(source);
        let source_has_permission = self.permission_ref(source) == Some(permission);
        self.tag_iter()
            .filter(|tag| {
                !local.contains(tag)
                    && (!source_has_permission
                        || self.permission_ref(*tag) != Some(permission)
                        || self.has_ancestor_outside_local_with_permission_not(
                            *tag, &local, permission,
                        ))
            })
            .collect()
    }

    fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        if !self.in_graph(tag) {
            return None;
        }
        let mut depth = 0usize;
        let mut current = tag;
        let mut remaining = self.tag_count_hint().saturating_add(1);
        while let Some(parent) = self.parent_of_tag(current) {
            if remaining == 0 || !self.in_graph(parent) {
                return None;
            }
            remaining -= 1;
            depth += 1;
            current = parent;
        }
        Some(depth)
    }

    fn choose_maximal_local_candidate<I>(&self, candidates: I) -> Option<BorTag>
    where
        I: IntoIterator<Item = BorTag>,
    {
        let mut seen = FxHashSet::default();
        let mut best = None;
        let mut best_depth = 0usize;
        for candidate in candidates {
            if !seen.insert(candidate) {
                continue;
            }
            let Some(depth) = self.tag_depth(candidate) else {
                return Some(candidate);
            };
            if best.is_none() || depth > best_depth {
                best = Some(candidate);
                best_depth = depth;
            }
        }
        best
    }
}

impl GraphQueryIndex {
    fn build_tag_lookup(tags: &[BorTag]) -> (FxHashMap<BorTag, usize>, Option<DenseTagIndex>) {
        let Some(min_tag) = tags.iter().map(|tag| tag.get()).min() else {
            return (FxHashMap::default(), None);
        };
        let Some(max_tag) = tags.iter().map(|tag| tag.get()).max() else {
            return (FxHashMap::default(), None);
        };
        let Some(span) = max_tag.checked_sub(min_tag).and_then(|span| span.checked_add(1)) else {
            let tag_indices =
                tags.iter().enumerate().map(|(idx, &tag)| (tag, idx)).collect::<FxHashMap<_, _>>();
            return (tag_indices, None);
        };
        let dense_limit = (tags.len().saturating_mul(8)).max(64) as u64;
        if span <= dense_limit && span <= 1_000_000 {
            let mut indices = vec![None; span as usize];
            for (idx, &tag) in tags.iter().enumerate() {
                indices[(tag.get() - min_tag) as usize] = Some(idx);
            }
            return (FxHashMap::default(), Some(DenseTagIndex { base: min_tag, indices }));
        }

        let tag_indices =
            tags.iter().enumerate().map(|(idx, &tag)| (tag, idx)).collect::<FxHashMap<_, _>>();
        (tag_indices, None)
    }

    fn lookup_tag_index(
        tag_indices: &FxHashMap<BorTag, usize>,
        dense_tag_indices: &Option<DenseTagIndex>,
        tag: BorTag,
    ) -> Option<usize> {
        if let Some(dense) = dense_tag_indices {
            let raw = tag.get();
            if raw >= dense.base {
                let offset = (raw - dense.base) as usize;
                if offset < dense.indices.len() {
                    return dense.indices[offset];
                }
            }
            return None;
        }
        tag_indices.get(&tag).copied()
    }

    fn index_of(&self, tag: BorTag) -> Option<usize> {
        Self::lookup_tag_index(&self.tag_indices, &self.dense_tag_indices, tag)
    }

    fn parent_of_index(&self, idx: usize) -> Option<BorTag> {
        self.parents.get(idx).and_then(|parent| parent.map(|parent_idx| self.tags[parent_idx]))
    }

    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        self.index_of(tag).and_then(|idx| self.parent_of_index(idx))
    }

    fn root_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        self.index_of(tag).and_then(|idx| self.roots[idx])
    }

    fn same_tree(&self, left: BorTag, right: BorTag) -> bool {
        self.root_of_tag(left)
            .zip(self.root_of_tag(right))
            .is_some_and(|(left, right)| left == right)
    }

    fn has_tags_outside_tree(&self, source: BorTag) -> bool {
        let Some(source_root) = self.root_of_tag(source) else {
            return true;
        };
        match self.root_summary {
            RootSummary::Empty => false,
            RootSummary::Single(root) => root != source_root,
            RootSummary::MultipleOrUnknown => self.roots.iter().any(|root| *root != Some(source_root)),
        }
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        let Some(left_idx) = self.index_of(left) else {
            return false;
        };
        let Some(mut current) = self.index_of(right) else {
            return false;
        };
        let mut remaining = self.tags.len().saturating_add(1);
        loop {
            if remaining == 0 {
                return false;
            }
            if current == left_idx {
                return true;
            }
            remaining -= 1;
            let Some(parent) = self.parents[current] else {
                return false;
            };
            current = parent;
        }
    }

    fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        let mut current = self.index_of(tag)?;
        let mut remaining = self.tags.len().saturating_add(1);
        let mut depth = 0usize;
        while let Some(parent) = self.parents[current] {
            if remaining == 0 {
                return None;
            }
            remaining -= 1;
            depth += 1;
            current = parent;
        }
        Some(depth)
    }

    fn compute_roots(tags: &[BorTag], parents: &[Option<usize>]) -> Vec<Option<BorTag>> {
        let mut roots = vec![None; tags.len()];
        let mut resolved = vec![false; tags.len()];
        for idx in 0..tags.len() {
            if resolved[idx] {
                continue;
            }
            let mut path = Vec::new();
            let mut current = idx;
            let mut remaining = tags.len().saturating_add(1);
            let root = loop {
                if remaining == 0 {
                    break None;
                }
                if resolved[current] {
                    break roots[current];
                }
                path.push(current);
                remaining -= 1;
                let Some(parent) = parents[current] else {
                    break Some(tags[current]);
                };
                current = parent;
            };
            for tag_idx in path {
                roots[tag_idx] = root;
                resolved[tag_idx] = true;
            }
        }
        roots
    }

    fn summarize_roots(roots: &[Option<BorTag>]) -> RootSummary {
        let mut single = None;
        for &root in roots {
            let Some(root) = root else {
                return RootSummary::MultipleOrUnknown;
            };
            match single {
                None => single = Some(root),
                Some(existing) if existing == root => {}
                Some(_) => return RootSummary::MultipleOrUnknown,
            }
        }
        single.map_or(RootSummary::Empty, RootSummary::Single)
    }

    fn from_graph<G: GraphRead + ?Sized>(graph: &G) -> Self {
        let tags = graph.tag_iter().collect::<Vec<_>>();
        harness_counter_add(&HARNESS_RUNTIME_COUNTERS.tag_scans, tags.len());
        let (tag_indices, dense_tag_indices) = Self::build_tag_lookup(&tags);
        let parents = tags
            .iter()
            .map(|tag| {
                graph
                    .parent_of_tag(*tag)
                    .filter(|parent| graph.permission_ref(*parent).is_some())
                    .and_then(|parent| {
                        Self::lookup_tag_index(&tag_indices, &dense_tag_indices, parent)
                    })
            })
            .collect::<Vec<_>>();
        let roots = Self::compute_roots(&tags, &parents);
        let root_summary = Self::summarize_roots(&roots);
        let min_root = roots.iter().filter_map(|root| *root).min();
        Self {
            tags,
            tag_indices,
            dense_tag_indices,
            parents,
            roots,
            root_summary,
            min_root,
        }
    }

    fn from_merged_graphs<P>(raw: &Graph<P>, defaults: &Graph<P>) -> Self {
        let tags = raw
            .permissions
            .keys()
            .copied()
            .chain(
                defaults
                    .permissions
                    .keys()
                    .filter(|tag| !raw.permissions.contains_key(tag))
                    .copied(),
            )
            .collect::<Vec<_>>();
        harness_counter_add(&HARNESS_RUNTIME_COUNTERS.tag_scans, tags.len());

        let (tag_indices, dense_tag_indices) = Self::build_tag_lookup(&tags);
        let mut parents = vec![None; tags.len()];
        for (&child, &parent) in raw.parents.iter() {
            let Some(child_idx) = Self::lookup_tag_index(&tag_indices, &dense_tag_indices, child)
            else {
                continue;
            };
            parents[child_idx] = Self::lookup_tag_index(&tag_indices, &dense_tag_indices, parent);
        }
        for (&child, &parent) in defaults.parents.iter() {
            if raw.children.get(&parent).is_some_and(|children| children.contains(&child)) {
                continue;
            }
            let Some(child_idx) = Self::lookup_tag_index(&tag_indices, &dense_tag_indices, child)
            else {
                continue;
            };
            parents[child_idx] = Self::lookup_tag_index(&tag_indices, &dense_tag_indices, parent);
        }
        let roots = Self::compute_roots(&tags, &parents);
        let root_summary = Self::summarize_roots(&roots);
        let min_root = roots.iter().filter_map(|root| *root).min();
        Self {
            tags,
            tag_indices,
            dense_tag_indices,
            parents,
            roots,
            root_summary,
            min_root,
        }
    }
}

impl<T: GraphRead + ?Sized> GraphRead for &T {
    type Permission = T::Permission;
    type TagIter<'a>
        = T::TagIter<'a>
    where
        Self: 'a;

    fn permission_ref(&self, tag: BorTag) -> Option<&Self::Permission> {
        (*self).permission_ref(tag)
    }

    fn children_set(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).children_set(tag)
    }

    fn children_is_empty(&self, tag: BorTag) -> bool {
        (*self).children_is_empty(tag)
    }

    fn children_contains_any(&self, tag: BorTag, candidates: &FxHashSet<BorTag>) -> bool {
        (*self).children_contains_any(tag, candidates)
    }

    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        (*self).parent_of_tag(tag)
    }

    fn protector_value(&self, tag: BorTag) -> Protector {
        (*self).protector_value(tag)
    }

    fn is_exposed_tag(&self, tag: BorTag) -> bool {
        (*self).is_exposed_tag(tag)
    }

    fn is_used_tag(&self, tag: BorTag) -> bool {
        (*self).is_used_tag(tag)
    }

    fn tag_iter(&self) -> Self::TagIter<'_> {
        (*self).tag_iter()
    }

    fn children_parent_tags_set(&self) -> FxHashSet<BorTag> {
        (*self).children_parent_tags_set()
    }

    fn query_index(&self) -> Rc<GraphQueryIndex> {
        (*self).query_index()
    }

    fn cached_source_relation_targets<F>(
        &self,
        key: SourceRelationTargetCacheKey,
        build: F,
    ) -> FxHashSet<BorTag>
    where
        F: FnOnce() -> FxHashSet<BorTag>,
    {
        (*self).cached_source_relation_targets(key, build)
    }

    fn tag_count_hint(&self) -> usize {
        (*self).tag_count_hint()
    }

    fn tags_set(&self) -> FxHashSet<BorTag> {
        (*self).tags_set()
    }

    fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).local_targets(tag)
    }

    fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        (*self).root_of(tag)
    }

    fn same_tree_in_graph(&self, left: BorTag, right: BorTag) -> bool {
        (*self).same_tree_in_graph(left, right)
    }

    fn has_tags_outside_tree(&self, source: BorTag) -> bool {
        (*self).has_tags_outside_tree(source)
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        (*self).is_local_in_tree(left, right)
    }

    fn tree_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).tree_targets(tag)
    }

    fn foreign_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).foreign_targets(tag)
    }

    fn non_local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).non_local_targets(tag)
    }

    fn get_leaves_in_graph(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).get_leaves_in_graph(tag)
    }

    fn descendant_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        (*self).descendant_targets(tag)
    }

    fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        (*self).exposed_tags_in_graph()
    }

    fn tags_with_protector_fid(&self, fid: u64) -> FxHashSet<BorTag> {
        (*self).tags_with_protector_fid(fid)
    }

    fn tags_with_permission_outside_local(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        (*self).tags_with_permission_outside_local(source, permission)
    }

    fn has_ancestor_outside_local_with_permission_not(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &Self::Permission,
    ) -> bool {
        (*self).has_ancestor_outside_local_with_permission_not(target, local_targets, permission)
    }

    fn has_non_local_ancestor_with_permission_not(
        &self,
        source: BorTag,
        target: BorTag,
        permission: &Self::Permission,
    ) -> bool {
        (*self).has_non_local_ancestor_with_permission_not(source, target, permission)
    }

    fn nonlocal_permission_conflict_targets(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        (*self).nonlocal_permission_conflict_targets(source, permission)
    }

    fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        (*self).tag_depth(tag)
    }

    fn choose_maximal_local_candidate<I>(&self, candidates: I) -> Option<BorTag>
    where
        I: IntoIterator<Item = BorTag>,
    {
        (*self).choose_maximal_local_candidate(candidates)
    }
}

impl<T: GraphRead + ?Sized> GraphRead for Rc<T> {
    type Permission = T::Permission;
    type TagIter<'a>
        = T::TagIter<'a>
    where
        Self: 'a;

    fn permission_ref(&self, tag: BorTag) -> Option<&Self::Permission> {
        self.as_ref().permission_ref(tag)
    }

    fn children_set(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().children_set(tag)
    }

    fn children_is_empty(&self, tag: BorTag) -> bool {
        self.as_ref().children_is_empty(tag)
    }

    fn children_contains_any(&self, tag: BorTag, candidates: &FxHashSet<BorTag>) -> bool {
        self.as_ref().children_contains_any(tag, candidates)
    }

    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        self.as_ref().parent_of_tag(tag)
    }

    fn protector_value(&self, tag: BorTag) -> Protector {
        self.as_ref().protector_value(tag)
    }

    fn is_exposed_tag(&self, tag: BorTag) -> bool {
        self.as_ref().is_exposed_tag(tag)
    }

    fn is_used_tag(&self, tag: BorTag) -> bool {
        self.as_ref().is_used_tag(tag)
    }

    fn tag_iter(&self) -> Self::TagIter<'_> {
        self.as_ref().tag_iter()
    }

    fn children_parent_tags_set(&self) -> FxHashSet<BorTag> {
        self.as_ref().children_parent_tags_set()
    }

    fn query_index(&self) -> Rc<GraphQueryIndex> {
        self.as_ref().query_index()
    }

    fn cached_source_relation_targets<F>(
        &self,
        key: SourceRelationTargetCacheKey,
        build: F,
    ) -> FxHashSet<BorTag>
    where
        F: FnOnce() -> FxHashSet<BorTag>,
    {
        self.as_ref().cached_source_relation_targets(key, build)
    }

    fn tag_count_hint(&self) -> usize {
        self.as_ref().tag_count_hint()
    }

    fn tags_set(&self) -> FxHashSet<BorTag> {
        self.as_ref().tags_set()
    }

    fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().local_targets(tag)
    }

    fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        self.as_ref().root_of(tag)
    }

    fn same_tree_in_graph(&self, left: BorTag, right: BorTag) -> bool {
        self.as_ref().same_tree_in_graph(left, right)
    }

    fn has_tags_outside_tree(&self, source: BorTag) -> bool {
        self.as_ref().has_tags_outside_tree(source)
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        self.as_ref().is_local_in_tree(left, right)
    }

    fn tree_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().tree_targets(tag)
    }

    fn foreign_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().foreign_targets(tag)
    }

    fn non_local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().non_local_targets(tag)
    }

    fn get_leaves_in_graph(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().get_leaves_in_graph(tag)
    }

    fn descendant_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.as_ref().descendant_targets(tag)
    }

    fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        self.as_ref().exposed_tags_in_graph()
    }

    fn tags_with_protector_fid(&self, fid: u64) -> FxHashSet<BorTag> {
        self.as_ref().tags_with_protector_fid(fid)
    }

    fn tags_with_permission_outside_local(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        self.as_ref().tags_with_permission_outside_local(source, permission)
    }

    fn has_ancestor_outside_local_with_permission_not(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &Self::Permission,
    ) -> bool {
        self.as_ref().has_ancestor_outside_local_with_permission_not(
            target,
            local_targets,
            permission,
        )
    }

    fn has_non_local_ancestor_with_permission_not(
        &self,
        source: BorTag,
        target: BorTag,
        permission: &Self::Permission,
    ) -> bool {
        self.as_ref().has_non_local_ancestor_with_permission_not(source, target, permission)
    }

    fn nonlocal_permission_conflict_targets(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        self.as_ref().nonlocal_permission_conflict_targets(source, permission)
    }

    fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        self.as_ref().tag_depth(tag)
    }

    fn choose_maximal_local_candidate<I>(&self, candidates: I) -> Option<BorTag>
    where
        I: IntoIterator<Item = BorTag>,
    {
        self.as_ref().choose_maximal_local_candidate(candidates)
    }
}

impl<P: Clone + Eq> GraphRead for Graph<P> {
    type Permission = P;
    type TagIter<'a>
        = std::iter::Copied<std::collections::hash_map::Keys<'a, BorTag, P>>
    where
        Self: 'a;

    fn permission_ref(&self, tag: BorTag) -> Option<&Self::Permission> {
        self.permission(tag)
    }

    fn children_set(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.children_of(tag)
    }

    fn children_is_empty(&self, tag: BorTag) -> bool {
        self.children.get(&tag).is_none_or(|children| children.is_empty())
    }

    fn children_contains_any(&self, tag: BorTag, candidates: &FxHashSet<BorTag>) -> bool {
        self.children
            .get(&tag)
            .is_some_and(|children| children.iter().any(|child| candidates.contains(child)))
    }

    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        self.parent_of(tag)
    }

    fn protector_value(&self, tag: BorTag) -> Protector {
        self.protector(tag)
    }

    fn is_exposed_tag(&self, tag: BorTag) -> bool {
        self.is_exposed(tag)
    }

    fn is_used_tag(&self, tag: BorTag) -> bool {
        self.is_used(tag)
    }

    fn tag_iter(&self) -> Self::TagIter<'_> {
        self.permissions.keys().copied()
    }

    fn children_parent_tags_set(&self) -> FxHashSet<BorTag> {
        self.children.keys().copied().collect()
    }

    fn tag_count_hint(&self) -> usize {
        self.permissions.len()
    }

    fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Graph::local_targets(self, tag)
    }

    fn tree_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Graph::tree_targets(self, tag)
    }

    fn foreign_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Graph::foreign_targets(self, tag)
    }

    fn non_local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Graph::non_local_targets(self, tag)
    }

    fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        Graph::root_of(self, tag)
    }

    fn same_tree_in_graph(&self, left: BorTag, right: BorTag) -> bool {
        Graph::same_tree_in_graph(self, left, right)
    }

    fn has_tags_outside_tree(&self, source: BorTag) -> bool {
        self.query_index().has_tags_outside_tree(source)
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        Graph::is_local_in_tree(self, left, right)
    }

    fn get_leaves_in_graph(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Graph::get_leaves_in_graph(self, tag)
    }

    fn descendant_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Graph::descendant_targets(self, tag)
    }

    fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        Graph::exposed_tags_in_graph(self)
    }

    fn tags_with_protector_fid(&self, fid: u64) -> FxHashSet<BorTag> {
        Graph::tags_with_protector_fid(self, fid).as_ref().clone()
    }

    fn tags_with_permission_outside_local(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let Some(local) = self.local_targets_cached(source) else {
            return FxHashSet::default();
        };
        self.permissions
            .iter()
            .filter_map(|(&tag, candidate)| {
                if !local.contains(&tag) && candidate == permission { Some(tag) } else { None }
            })
            .collect()
    }

    fn has_ancestor_outside_local_with_permission_not(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &Self::Permission,
    ) -> bool {
        Graph::has_ancestor_outside_local_with_permission_not(
            self,
            target,
            local_targets,
            permission,
        )
    }

    fn has_non_local_ancestor_with_permission_not(
        &self,
        source: BorTag,
        target: BorTag,
        permission: &Self::Permission,
    ) -> bool {
        Graph::has_non_local_ancestor_with_permission_not(self, source, target, permission)
    }

    fn nonlocal_permission_conflict_targets(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let Some(local) = self.local_targets_cached(source) else {
            return FxHashSet::default();
        };
        let parents = self.parents_map();
        let source_has_permission = self.permission(source) == Some(permission);
        self.permissions
            .iter()
            .filter_map(|(&tag, candidate)| {
                if local.contains(&tag) {
                    return None;
                }
                if !source_has_permission
                    || candidate != permission
                    || self.has_ancestor_outside_local_with_permission_not_with_parents(
                        tag,
                        local.as_ref(),
                        permission,
                        parents,
                    )
                {
                    Some(tag)
                } else {
                    None
                }
            })
            .collect()
    }

    fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        Graph::tag_depth(self, tag)
    }

    fn choose_maximal_local_candidate<I>(&self, candidates: I) -> Option<BorTag>
    where
        I: IntoIterator<Item = BorTag>,
    {
        Graph::choose_maximal_local_candidate(self, candidates)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MergedGraphView<'a, P> {
    raw: &'a Graph<P>,
    defaults: &'a Graph<P>,
}

impl<'a, P> MergedGraphView<'a, P> {
    pub fn new(raw: &'a Graph<P>, defaults: &'a Graph<P>) -> Self {
        Self { raw, defaults }
    }
}

impl<P: Clone + Eq> GraphRead for MergedGraphView<'_, P> {
    type Permission = P;
    type TagIter<'a>
        = Box<dyn Iterator<Item = BorTag> + 'a>
    where
        Self: 'a;

    fn permission_ref(&self, tag: BorTag) -> Option<&Self::Permission> {
        self.raw.permission(tag).or_else(|| self.defaults.permission(tag))
    }

    fn children_set(&self, tag: BorTag) -> FxHashSet<BorTag> {
        effective_children(self.raw, self.defaults, tag)
    }

    fn children_is_empty(&self, tag: BorTag) -> bool {
        self.raw.children.get(&tag).is_none_or(|children| children.is_empty())
            && self.defaults.children.get(&tag).is_none_or(|children| children.is_empty())
    }

    fn children_contains_any(&self, tag: BorTag, candidates: &FxHashSet<BorTag>) -> bool {
        self.raw
            .children
            .get(&tag)
            .is_some_and(|children| children.iter().any(|child| candidates.contains(child)))
            || self
                .defaults
                .children
                .get(&tag)
                .is_some_and(|children| children.iter().any(|child| candidates.contains(child)))
    }

    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        match (self.raw.parent_of(tag), self.defaults.parent_of(tag)) {
            (Some(_), Some(default_parent))
                if !self
                    .raw
                    .children
                    .get(&default_parent)
                    .is_some_and(|children| children.contains(&tag)) =>
                Some(default_parent),
            (Some(raw_parent), _) => Some(raw_parent),
            (None, default_parent) => default_parent,
        }
    }

    fn protector_value(&self, tag: BorTag) -> Protector {
        self.raw
            .protectors
            .get(&tag)
            .copied()
            .or_else(|| self.defaults.protectors.get(&tag).copied())
            .unwrap_or(Protector::None)
    }

    fn is_exposed_tag(&self, tag: BorTag) -> bool {
        self.raw.is_exposed(tag) || self.defaults.is_exposed(tag)
    }

    fn is_used_tag(&self, tag: BorTag) -> bool {
        self.raw.is_used(tag) || self.defaults.is_used(tag)
    }

    fn tag_iter(&self) -> Self::TagIter<'_> {
        Box::new(
            self.raw.permissions.keys().copied().chain(
                self.defaults
                    .permissions
                    .keys()
                    .filter(|tag| !self.raw.permissions.contains_key(tag))
                    .copied(),
            ),
        )
    }

    fn tags_set(&self) -> FxHashSet<BorTag> {
        let mut tags = self.raw.tags_in_graph();
        tags.extend(self.defaults.permissions.keys().copied());
        tags
    }

    fn tags_with_protector_fid(&self, fid: u64) -> FxHashSet<BorTag> {
        let mut tags = FxHashSet::default();
        tags.reserve(self.raw.protectors.len().saturating_add(self.defaults.protectors.len()));
        for (&tag, &protector) in self.raw.protectors.iter() {
            if builtin_has_fid(Some(protector), fid) && self.permission_ref(tag).is_some() {
                tags.insert(tag);
            }
        }
        for (&tag, &protector) in self.defaults.protectors.iter() {
            if self.raw.protectors.contains_key(&tag) {
                continue;
            }
            if builtin_has_fid(Some(protector), fid) && self.permission_ref(tag).is_some() {
                tags.insert(tag);
            }
        }
        tags
    }

    fn children_parent_tags_set(&self) -> FxHashSet<BorTag> {
        let mut tags = self.raw.children.keys().copied().collect::<FxHashSet<_>>();
        tags.extend(self.defaults.children.keys().copied());
        tags
    }

    fn tag_count_hint(&self) -> usize {
        self.raw.permissions.len() + self.defaults.permissions.len()
    }

    fn query_index(&self) -> Rc<GraphQueryIndex> {
        Rc::new(GraphQueryIndex::from_merged_graphs(self.raw, self.defaults))
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        if !self.in_graph(left) || !self.in_graph(right) {
            return false;
        }
        let mut current = right;
        let mut remaining = self.tag_count_hint().saturating_add(1);
        loop {
            if !self.in_graph(current) || remaining == 0 {
                return false;
            }
            if current == left {
                return true;
            }
            remaining -= 1;
            let Some(parent) = self.parent_of_tag(current) else {
                return false;
            };
            current = parent;
        }
    }
}

pub struct CachedGraphRead<'a, G: GraphRead + ?Sized> {
    inner: &'a G,
    permission_cache: RefCell<FxHashMap<BorTag, Option<G::Permission>>>,
    protector_cache: RefCell<FxHashMap<BorTag, Protector>>,
    exposed_cache: RefCell<FxHashMap<BorTag, bool>>,
    used_cache: RefCell<FxHashMap<BorTag, bool>>,
    parent_cache: RefCell<FxHashMap<BorTag, Option<BorTag>>>,
    children_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    children_parent_tags_cache: RefCell<Option<Rc<FxHashSet<BorTag>>>>,
    tag_vec_cache: RefCell<Option<Rc<Vec<BorTag>>>>,
    tag_set_cache: RefCell<Option<Rc<FxHashSet<BorTag>>>>,
    query_index_cache: RefCell<Option<Rc<GraphQueryIndex>>>,
    dense_permission_cache: RefCell<Option<Vec<Option<Option<G::Permission>>>>>,
    dense_protector_cache: RefCell<Option<Vec<Option<Protector>>>>,
    dense_exposed_cache: RefCell<Option<Vec<Option<bool>>>>,
    dense_used_cache: RefCell<Option<Vec<Option<bool>>>>,
    source_relation_targets_cache:
        RefCell<FxHashMap<SourceRelationTargetCacheKey, Rc<FxHashSet<BorTag>>>>,
    exposed_tags_cache: RefCell<Option<Rc<FxHashSet<BorTag>>>>,
    protector_fid_tags_cache: RefCell<FxHashMap<u64, Rc<FxHashSet<BorTag>>>>,
    local_targets_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    tree_targets_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    foreign_targets_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    non_local_targets_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    leaves_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    descendant_targets_cache: RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
    root_cache: RefCell<FxHashMap<BorTag, Option<BorTag>>>,
    same_tree_cache: RefCell<FxHashMap<(BorTag, BorTag), bool>>,
    is_local_cache: RefCell<FxHashMap<(BorTag, BorTag), bool>>,
    depth_cache: RefCell<FxHashMap<BorTag, Option<usize>>>,
}

impl<'a, G: GraphRead + ?Sized> CachedGraphRead<'a, G> {
    pub fn new(inner: &'a G) -> Self {
        Self {
            inner,
            permission_cache: RefCell::default(),
            protector_cache: RefCell::default(),
            exposed_cache: RefCell::default(),
            used_cache: RefCell::default(),
            parent_cache: RefCell::default(),
            children_cache: RefCell::default(),
            children_parent_tags_cache: RefCell::default(),
            tag_vec_cache: RefCell::default(),
            tag_set_cache: RefCell::default(),
            query_index_cache: RefCell::default(),
            dense_permission_cache: RefCell::default(),
            dense_protector_cache: RefCell::default(),
            dense_exposed_cache: RefCell::default(),
            dense_used_cache: RefCell::default(),
            source_relation_targets_cache: RefCell::default(),
            exposed_tags_cache: RefCell::default(),
            protector_fid_tags_cache: RefCell::default(),
            local_targets_cache: RefCell::default(),
            tree_targets_cache: RefCell::default(),
            foreign_targets_cache: RefCell::default(),
            non_local_targets_cache: RefCell::default(),
            leaves_cache: RefCell::default(),
            descendant_targets_cache: RefCell::default(),
            root_cache: RefCell::default(),
            same_tree_cache: RefCell::default(),
            is_local_cache: RefCell::default(),
            depth_cache: RefCell::default(),
        }
    }

    pub fn new_with_index(inner: &'a G, index: Rc<GraphQueryIndex>) -> Self {
        let cached = Self::new(inner);
        *cached.query_index_cache.borrow_mut() = Some(index);
        cached
    }

    pub fn as_ref(&self) -> &'a G {
        self.inner
    }

    fn cached_tags_vec(&self) -> Rc<Vec<BorTag>> {
        if let Some(tags) = self.tag_vec_cache.borrow().clone() {
            return tags;
        }
        let tags = Rc::new(self.inner.tag_iter().collect::<Vec<_>>());
        *self.tag_vec_cache.borrow_mut() = Some(Rc::clone(&tags));
        tags
    }

    fn cached_tags_set(&self) -> Rc<FxHashSet<BorTag>> {
        if let Some(tags) = self.tag_set_cache.borrow().clone() {
            return tags;
        }
        let tags = Rc::new(self.cached_tags_vec().iter().copied().collect::<FxHashSet<_>>());
        *self.tag_set_cache.borrow_mut() = Some(Rc::clone(&tags));
        tags
    }

    fn cached_set_for(
        cache: &RefCell<FxHashMap<BorTag, Rc<FxHashSet<BorTag>>>>,
        tag: BorTag,
        build: impl FnOnce() -> FxHashSet<BorTag>,
    ) -> FxHashSet<BorTag> {
        if let Some(tags) = cache.borrow().get(&tag).cloned() {
            return tags.as_ref().clone();
        }
        let tags = Rc::new(build());
        cache.borrow_mut().insert(tag, Rc::clone(&tags));
        tags.as_ref().clone()
    }

    fn cached_index_lookup(&self, tag: BorTag) -> Option<(usize, usize)> {
        let index = self.query_index_cache.borrow();
        let index = index.as_ref()?;
        let idx = index.index_of(tag)?;
        Some((idx, index.tags.len()))
    }

    fn cached_index_contains(&self, tag: BorTag) -> Option<bool> {
        self.query_index_cache.borrow().as_ref().map(|index| index.index_of(tag).is_some())
    }
}

impl<G: GraphRead + ?Sized> GraphRead for CachedGraphRead<'_, G> {
    type Permission = G::Permission;
    type TagIter<'a>
        = std::vec::IntoIter<BorTag>
    where
        Self: 'a;

    fn permission_ref(&self, tag: BorTag) -> Option<&Self::Permission> {
        self.inner.permission_ref(tag)
    }

    fn permission(&self, tag: BorTag) -> Option<Self::Permission> {
        if let Some((idx, index_len)) = self.cached_index_lookup(tag) {
            if let Some(values) = self.dense_permission_cache.borrow().as_ref() {
                if let Some(permission) = values[idx].clone() {
                    return permission;
                }
            }
            let permission = self.inner.permission(tag);
            let mut cache = self.dense_permission_cache.borrow_mut();
            let values = cache.get_or_insert_with(|| vec![None; index_len]);
            values[idx] = Some(permission.clone());
            return permission;
        }
        if let Some(permission) = self.permission_cache.borrow().get(&tag).cloned() {
            return permission;
        }
        let permission = self.inner.permission(tag);
        self.permission_cache.borrow_mut().insert(tag, permission.clone());
        permission
    }

    fn children_set(&self, tag: BorTag) -> FxHashSet<BorTag> {
        if let Some(children) = self.children_cache.borrow().get(&tag).cloned() {
            return children.as_ref().clone();
        }
        let children = Rc::new(self.inner.children_set(tag));
        self.children_cache.borrow_mut().insert(tag, Rc::clone(&children));
        children.as_ref().clone()
    }

    fn children_is_empty(&self, tag: BorTag) -> bool {
        self.children_set(tag).is_empty()
    }

    fn children_contains_any(&self, tag: BorTag, candidates: &FxHashSet<BorTag>) -> bool {
        self.children_set(tag).iter().any(|child| candidates.contains(child))
    }

    fn parent_of_tag(&self, tag: BorTag) -> Option<BorTag> {
        if let Some(parent) = self.parent_cache.borrow().get(&tag).copied() {
            return parent;
        }
        if let Some(index) = self.query_index_cache.borrow().as_ref() {
            if let Some(idx) = index.index_of(tag) {
                let parent = index.parent_of_index(idx);
                self.parent_cache.borrow_mut().insert(tag, parent);
                return parent;
            }
        }
        let parent = self.inner.parent_of_tag(tag);
        self.parent_cache.borrow_mut().insert(tag, parent);
        parent
    }

    fn protector_value(&self, tag: BorTag) -> Protector {
        if let Some((idx, index_len)) = self.cached_index_lookup(tag) {
            if let Some(values) = self.dense_protector_cache.borrow().as_ref() {
                if let Some(protector) = values[idx] {
                    return protector;
                }
            }
            let protector = self.inner.protector_value(tag);
            let mut cache = self.dense_protector_cache.borrow_mut();
            let values = cache.get_or_insert_with(|| vec![None; index_len]);
            values[idx] = Some(protector);
            return protector;
        }
        if let Some(protector) = self.protector_cache.borrow().get(&tag).copied() {
            return protector;
        }
        let protector = self.inner.protector_value(tag);
        self.protector_cache.borrow_mut().insert(tag, protector);
        protector
    }

    fn is_exposed_tag(&self, tag: BorTag) -> bool {
        if let Some((idx, index_len)) = self.cached_index_lookup(tag) {
            if let Some(values) = self.dense_exposed_cache.borrow().as_ref() {
                if let Some(exposed) = values[idx] {
                    return exposed;
                }
            }
            let exposed = self.inner.is_exposed_tag(tag);
            let mut cache = self.dense_exposed_cache.borrow_mut();
            let values = cache.get_or_insert_with(|| vec![None; index_len]);
            values[idx] = Some(exposed);
            return exposed;
        }
        if let Some(exposed) = self.exposed_cache.borrow().get(&tag).copied() {
            return exposed;
        }
        let exposed = self.inner.is_exposed_tag(tag);
        self.exposed_cache.borrow_mut().insert(tag, exposed);
        exposed
    }

    fn is_used_tag(&self, tag: BorTag) -> bool {
        if let Some((idx, index_len)) = self.cached_index_lookup(tag) {
            if let Some(values) = self.dense_used_cache.borrow().as_ref() {
                if let Some(used) = values[idx] {
                    return used;
                }
            }
            let used = self.inner.is_used_tag(tag);
            let mut cache = self.dense_used_cache.borrow_mut();
            let values = cache.get_or_insert_with(|| vec![None; index_len]);
            values[idx] = Some(used);
            return used;
        }
        if let Some(used) = self.used_cache.borrow().get(&tag).copied() {
            return used;
        }
        let used = self.inner.is_used_tag(tag);
        self.used_cache.borrow_mut().insert(tag, used);
        used
    }

    fn tag_iter(&self) -> Self::TagIter<'_> {
        self.cached_tags_vec().as_ref().clone().into_iter()
    }

    fn children_parent_tags_set(&self) -> FxHashSet<BorTag> {
        if let Some(tags) = self.children_parent_tags_cache.borrow().clone() {
            return tags.as_ref().clone();
        }
        let tags = Rc::new(self.inner.children_parent_tags_set());
        *self.children_parent_tags_cache.borrow_mut() = Some(Rc::clone(&tags));
        tags.as_ref().clone()
    }

    fn query_index(&self) -> Rc<GraphQueryIndex> {
        if let Some(index) = self.query_index_cache.borrow().clone() {
            return index;
        }
        let index = self.inner.query_index();
        *self.query_index_cache.borrow_mut() = Some(Rc::clone(&index));
        index
    }

    fn cached_source_relation_targets<F>(
        &self,
        key: SourceRelationTargetCacheKey,
        build: F,
    ) -> FxHashSet<BorTag>
    where
        F: FnOnce() -> FxHashSet<BorTag>,
    {
        if let Some(targets) = self.source_relation_targets_cache.borrow().get(&key).cloned() {
            return targets.as_ref().clone();
        }
        let targets = Rc::new(build());
        self.source_relation_targets_cache.borrow_mut().insert(key, Rc::clone(&targets));
        targets.as_ref().clone()
    }

    fn tag_count_hint(&self) -> usize {
        self.cached_tags_vec().len()
    }

    fn tags_set(&self) -> FxHashSet<BorTag> {
        self.cached_tags_set().as_ref().clone()
    }

    fn in_graph(&self, tag: BorTag) -> bool {
        if let Some(contains) = self.cached_index_contains(tag) {
            return contains;
        }
        self.permission(tag).is_some()
    }

    fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Self::cached_set_for(&self.local_targets_cache, tag, || {
            HARNESS_RUNTIME_COUNTERS.local_target_queries.fetch_add(1, Ordering::Relaxed);
            let index = self.query_index();
            let Some(mut current) = index.index_of(tag) else {
                return FxHashSet::default();
            };
            let mut targets = FxHashSet::default();
            let mut remaining = index.tags.len().saturating_add(1);
            loop {
                if remaining == 0 || !targets.insert(index.tags[current]) {
                    break;
                }
                remaining -= 1;
                let Some(parent) = index.parents[current] else {
                    break;
                };
                current = parent;
            }
            harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
            targets
        })
    }

    fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        if let Some(root) = self.root_cache.borrow().get(&tag).copied() {
            return root;
        }
        let root = self.query_index().root_of_tag(tag);
        self.root_cache.borrow_mut().insert(tag, root);
        root
    }

    fn same_tree_in_graph(&self, left: BorTag, right: BorTag) -> bool {
        self.query_index().same_tree(left, right)
    }

    fn has_tags_outside_tree(&self, source: BorTag) -> bool {
        self.query_index().has_tags_outside_tree(source)
    }

    fn is_local_in_tree(&self, left: BorTag, right: BorTag) -> bool {
        self.query_index().is_local_in_tree(left, right)
    }

    fn tree_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Self::cached_set_for(&self.tree_targets_cache, tag, || {
            let index = self.query_index();
            let Some(source_idx) = index.index_of(tag) else {
                return FxHashSet::default();
            };
            let Some(root) = index.roots[source_idx] else {
                return FxHashSet::default();
            };
            index
                .tags
                .iter()
                .enumerate()
                .filter_map(|(idx, &target)| (index.roots[idx] == Some(root)).then_some(target))
                .collect()
        })
    }

    fn foreign_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Self::cached_set_for(&self.foreign_targets_cache, tag, || {
            let index = self.query_index();
            let Some(mut current) = index.index_of(tag) else {
                return FxHashSet::default();
            };
            let Some(root) = index.roots[current] else {
                return FxHashSet::default();
            };
            let mut local_marks = vec![false; index.tags.len()];
            let mut remaining = index.tags.len().saturating_add(1);
            loop {
                if remaining == 0 || local_marks[current] {
                    break;
                }
                remaining -= 1;
                local_marks[current] = true;
                let Some(parent) = index.parents[current] else {
                    break;
                };
                current = parent;
            }
            index
                .tags
                .iter()
                .enumerate()
                .filter_map(|(idx, &target)| {
                    (index.roots[idx] == Some(root) && !local_marks[idx]).then_some(target)
                })
                .collect()
        })
    }

    fn non_local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Self::cached_set_for(&self.non_local_targets_cache, tag, || {
            let index = self.query_index();
            let Some(mut current) = index.index_of(tag) else {
                return index.tags.iter().copied().collect();
            };
            let mut local_marks = vec![false; index.tags.len()];
            let mut remaining = index.tags.len().saturating_add(1);
            loop {
                if remaining == 0 || local_marks[current] {
                    break;
                }
                remaining -= 1;
                local_marks[current] = true;
                let Some(parent) = index.parents[current] else {
                    break;
                };
                current = parent;
            }
            index
                .tags
                .iter()
                .enumerate()
                .filter_map(|(idx, &target)| (!local_marks[idx]).then_some(target))
                .collect()
        })
    }

    fn get_leaves_in_graph(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Self::cached_set_for(&self.leaves_cache, tag, || {
            if !self.in_graph(tag) {
                return FxHashSet::default();
            }
            let mut leaves = FxHashSet::default();
            let mut stack = vec![tag];
            let mut seen = FxHashSet::default();
            while let Some(current) = stack.pop() {
                if !seen.insert(current) {
                    continue;
                }
                let children = self.children_set(current);
                if children.is_empty() {
                    leaves.insert(current);
                } else {
                    stack.extend(children);
                }
            }
            leaves
        })
    }

    fn descendant_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        Self::cached_set_for(&self.descendant_targets_cache, tag, || {
            if !self.in_graph(tag) {
                return FxHashSet::default();
            }
            let mut targets = FxHashSet::default();
            let mut stack = vec![tag];
            while let Some(current) = stack.pop() {
                if !targets.insert(current) || !self.in_graph(current) {
                    continue;
                }
                stack.extend(self.children_set(current));
            }
            targets
        })
    }

    fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        if let Some(tags) = self.exposed_tags_cache.borrow().clone() {
            return tags.as_ref().clone();
        }
        let tags = Rc::new(self.tag_iter().filter(|tag| self.is_exposed_tag(*tag)).collect());
        *self.exposed_tags_cache.borrow_mut() = Some(Rc::clone(&tags));
        tags.as_ref().clone()
    }

    fn tags_with_protector_fid(&self, fid: u64) -> FxHashSet<BorTag> {
        if let Some(tags) = self.protector_fid_tags_cache.borrow().get(&fid).cloned() {
            return tags.as_ref().clone();
        }
        let tags = Rc::new(self.inner.tags_with_protector_fid(fid));
        self.protector_fid_tags_cache.borrow_mut().insert(fid, Rc::clone(&tags));
        tags.as_ref().clone()
    }

    fn tags_with_permission_outside_local(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let local = self.local_targets(source);
        self.tag_iter()
            .filter(|tag| {
                !local.contains(tag)
                    && self
                        .permission(*tag)
                        .as_ref()
                        .is_some_and(|candidate| candidate == permission)
            })
            .collect()
    }

    fn has_ancestor_outside_local_with_permission_not(
        &self,
        target: BorTag,
        local_targets: &FxHashSet<BorTag>,
        permission: &Self::Permission,
    ) -> bool {
        let mut current = Some(target);
        let mut remaining = self.tag_count_hint().saturating_add(1);
        while let Some(tag) = current {
            if remaining == 0 || !self.in_graph(tag) {
                return false;
            }
            remaining -= 1;
            if !local_targets.contains(&tag)
                && self.permission(tag).as_ref().is_some_and(|perm| perm != permission)
            {
                return true;
            }
            current = self.parent_of_tag(tag);
        }
        false
    }

    fn has_non_local_ancestor_with_permission_not(
        &self,
        source: BorTag,
        target: BorTag,
        permission: &Self::Permission,
    ) -> bool {
        let local = self.local_targets(source);
        self.has_ancestor_outside_local_with_permission_not(target, &local, permission)
    }

    fn nonlocal_permission_conflict_targets(
        &self,
        source: Option<BorTag>,
        permission: &Self::Permission,
    ) -> FxHashSet<BorTag> {
        let Some(source) = source.filter(|source| self.in_graph(*source)) else {
            return FxHashSet::default();
        };
        let local = self.local_targets(source);
        let source_has_permission = self.permission(source).as_ref() == Some(permission);
        self.tag_iter()
            .filter(|tag| {
                !local.contains(tag)
                    && (!source_has_permission
                        || self.permission(*tag).as_ref() != Some(permission)
                        || self.has_ancestor_outside_local_with_permission_not(
                            *tag, &local, permission,
                        ))
            })
            .collect()
    }

    fn tag_depth(&self, tag: BorTag) -> Option<usize> {
        if let Some(depth) = self.depth_cache.borrow().get(&tag).copied() {
            return depth;
        }
        let depth = self.query_index().tag_depth(tag);
        self.depth_cache.borrow_mut().insert(tag, depth);
        depth
    }
}

pub(crate) fn harness_debug_enabled() -> bool {
    std::env::var_os("HARNESS_DEBUG").is_some()
        || std::env::var_os("BORROW_HARNESS_DEBUG").is_some()
}

fn effective_children<P>(
    raw_graph: &Graph<P>,
    default_graph: &Graph<P>,
    tag: BorTag,
) -> FxHashSet<BorTag> {
    let mut children =
        raw_graph.children.get(&tag).map(|children| children.as_ref().clone()).unwrap_or_default();
    if let Some(default_children) = default_graph.children.get(&tag) {
        children.extend(default_children.iter().copied());
    }
    children
}

fn harness_profile_enabled() -> bool {
    std::env::var_os("HARNESS_PROFILE").is_some()
        || std::env::var_os("BORROW_HARNESS_PROFILE").is_some()
}

fn harness_profile_verbose() -> bool {
    std::env::var_os("HARNESS_PROFILE_VERBOSE").is_some()
        || std::env::var_os("BORROW_HARNESS_PROFILE_VERBOSE").is_some()
}

fn harness_profile_threshold() -> Duration {
    std::env::var("HARNESS_PROFILE_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_millis)
        .unwrap_or_else(|| Duration::from_millis(5))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphDelta<P> {
    pub permissions: FxHashMap<BorTag, Option<P>>,
    pub children: FxHashMap<BorTag, FxHashSet<BorTag>>,
    pub protectors: FxHashMap<BorTag, Protector>,
    pub exposed: FxHashMap<BorTag, bool>,
    pub used: FxHashMap<BorTag, bool>,
}

impl<P> Default for GraphDelta<P> {
    fn default() -> Self {
        Self {
            permissions: FxHashMap::default(),
            children: FxHashMap::default(),
            protectors: FxHashMap::default(),
            exposed: FxHashMap::default(),
            used: FxHashMap::default(),
        }
    }
}

impl<P: Clone + Eq> GraphDelta<P> {
    pub fn is_empty(&self) -> bool {
        self.permissions.is_empty()
            && self.children.is_empty()
            && self.protectors.is_empty()
            && self.exposed.is_empty()
            && self.used.is_empty()
    }

    fn affects_topology(&self, old_graph: &Graph<P>) -> bool {
        if !self.children.is_empty() {
            return true;
        }
        self.permissions
            .iter()
            .any(|(&tag, perm)| old_graph.permission(tag).is_some() != perm.is_some())
    }

    fn affects_topology_with_defaults(
        &self,
        raw_old_graph: &Graph<P>,
        default_graph: &Graph<P>,
    ) -> bool {
        if !self.children.is_empty() {
            return true;
        }
        self.permissions.iter().any(|(&tag, perm)| {
            let old_present =
                raw_old_graph.permission(tag).is_some() || default_graph.permission(tag).is_some();
            let new_present = perm.is_some() || default_graph.permission(tag).is_some();
            old_present != new_present
        })
    }

    pub fn set_permission<T: Into<Option<P>>>(
        &mut self,
        tag: BorTag,
        perm: T,
        target: GraphTarget,
        offset: Option<u64>,
    ) -> Result<(), ConjoinError> {
        let perm = perm.into();
        insert_or_agree(
            &mut self.permissions,
            tag,
            perm,
            ConjoinError::GraphFieldConflict {
                target,
                field: GraphField::Permissions,
                tag,
                offset,
            },
        )
    }

    pub fn set_permission_unchecked<T: Into<Option<P>>>(&mut self, tag: BorTag, perm: T) {
        self.permissions.insert(tag, perm.into());
    }

    pub fn set_children<I, T>(
        &mut self,
        tag: BorTag,
        children: I,
        target: GraphTarget,
        offset: Option<u64>,
    ) -> Result<(), ConjoinError>
    where
        I: IntoIterator<Item = T>,
        T: IntoMaybeTag,
    {
        let children =
            children.into_iter().filter_map(IntoMaybeTag::into_maybe_tag).collect::<FxHashSet<_>>();
        insert_or_agree(
            &mut self.children,
            tag,
            children,
            ConjoinError::GraphFieldConflict { target, field: GraphField::Children, tag, offset },
        )
    }

    pub fn set_children_unchecked<I, T>(&mut self, tag: BorTag, children: I)
    where
        I: IntoIterator<Item = T>,
        T: IntoMaybeTag,
    {
        let children =
            children.into_iter().filter_map(IntoMaybeTag::into_maybe_tag).collect::<FxHashSet<_>>();
        self.children.insert(tag, children);
    }

    pub fn set_protector(
        &mut self,
        tag: BorTag,
        protector: Protector,
        target: GraphTarget,
        offset: Option<u64>,
    ) -> Result<(), ConjoinError> {
        insert_or_agree(
            &mut self.protectors,
            tag,
            protector,
            ConjoinError::GraphFieldConflict { target, field: GraphField::Protectors, tag, offset },
        )
    }

    pub fn set_protector_unchecked(&mut self, tag: BorTag, protector: Protector) {
        self.protectors.insert(tag, protector);
    }

    pub fn set_exposed(
        &mut self,
        tag: BorTag,
        exposed: bool,
        target: GraphTarget,
        offset: Option<u64>,
    ) -> Result<(), ConjoinError> {
        insert_or_agree(
            &mut self.exposed,
            tag,
            exposed,
            ConjoinError::GraphFieldConflict { target, field: GraphField::Exposed, tag, offset },
        )
    }

    pub fn set_exposed_unchecked(&mut self, tag: BorTag, exposed: bool) {
        self.exposed.insert(tag, exposed);
    }

    pub fn set_used(
        &mut self,
        tag: BorTag,
        used: bool,
        target: GraphTarget,
        offset: Option<u64>,
    ) -> Result<(), ConjoinError> {
        insert_or_agree(
            &mut self.used,
            tag,
            used,
            ConjoinError::GraphFieldConflict { target, field: GraphField::Used, tag, offset },
        )
    }

    pub fn set_used_unchecked(&mut self, tag: BorTag, used: bool) {
        self.used.insert(tag, used);
    }

    pub fn apply_to(&self, graph: &mut Graph<P>) {
        for (&tag, perm) in &self.permissions {
            if let Some(perm) = perm {
                graph.set_permission(tag, perm.clone());
            } else {
                if Rc::make_mut(&mut graph.permissions).remove(&tag).is_some() {
                    graph.clear_permission_cache();
                    graph.clear_locality_caches();
                }
            }
        }
        for (&tag, children) in &self.children {
            graph.set_children(tag, children.clone());
        }
        for (&tag, &protector) in &self.protectors {
            graph.set_protector(tag, protector);
        }
        for (&tag, &exposed) in &self.exposed {
            graph.set_exposed(tag, exposed);
        }
        for (&tag, &used) in &self.used {
            graph.set_used(tag, used);
        }
    }

    pub fn without_noops(&self, old_graph: &Graph<P>) -> Self {
        let mut normalized = Self::default();
        for (&tag, perm) in &self.permissions {
            let old_perm = old_graph.permission(tag).cloned();
            if old_perm != *perm {
                normalized.permissions.insert(tag, perm.clone());
            }
        }
        for (&tag, children) in &self.children {
            let children_changed = match old_graph.children.get(&tag) {
                Some(old_children) => old_children.as_ref() != children,
                None => !children.is_empty(),
            };
            if children_changed {
                normalized.children.insert(tag, children.clone());
            }
        }
        for (&tag, protector) in &self.protectors {
            if old_graph.protector(tag) != *protector {
                normalized.protectors.insert(tag, *protector);
            }
        }
        for (&tag, exposed) in &self.exposed {
            if old_graph.is_exposed(tag) != *exposed {
                normalized.exposed.insert(tag, *exposed);
            }
        }
        for (&tag, used) in &self.used {
            if old_graph.is_used(tag) != *used {
                normalized.used.insert(tag, *used);
            }
        }
        normalized
    }

    pub fn into_without_noops(self, old_graph: &Graph<P>) -> Self {
        let mut normalized = Self::default();
        for (tag, perm) in self.permissions {
            let changed = match (&perm, old_graph.permission(tag)) {
                (Some(new_perm), Some(old_perm)) => new_perm != old_perm,
                (None, None) => false,
                _ => true,
            };
            if changed {
                normalized.permissions.insert(tag, perm);
            }
        }
        for (tag, children) in self.children {
            let children_changed = match old_graph.children.get(&tag) {
                Some(old_children) => old_children.as_ref() != &children,
                None => !children.is_empty(),
            };
            if children_changed {
                normalized.children.insert(tag, children);
            }
        }
        for (tag, protector) in self.protectors {
            if old_graph.protector(tag) != protector {
                normalized.protectors.insert(tag, protector);
            }
        }
        for (tag, exposed) in self.exposed {
            if old_graph.is_exposed(tag) != exposed {
                normalized.exposed.insert(tag, exposed);
            }
        }
        for (tag, used) in self.used {
            if old_graph.is_used(tag) != used {
                normalized.used.insert(tag, used);
            }
        }
        normalized
    }

    pub fn without_noops_with_defaults(
        &self,
        raw_old_graph: &Graph<P>,
        default_graph: &Graph<P>,
    ) -> Self {
        if default_graph.has_no_entries() {
            return self.without_noops(raw_old_graph);
        }

        let mut normalized = Self::default();
        for (&tag, perm) in &self.permissions {
            let old_perm =
                raw_old_graph.permission(tag).or_else(|| default_graph.permission(tag)).cloned();
            if old_perm != *perm {
                normalized.permissions.insert(tag, perm.clone());
            }
        }
        for (&tag, children) in &self.children {
            if effective_children(raw_old_graph, default_graph, tag) != *children {
                normalized.children.insert(tag, children.clone());
            }
        }
        for (&tag, protector) in &self.protectors {
            let old_protector = raw_old_graph
                .protectors
                .get(&tag)
                .copied()
                .or_else(|| default_graph.protectors.get(&tag).copied())
                .unwrap_or(Protector::None);
            if old_protector != *protector {
                normalized.protectors.insert(tag, *protector);
            }
        }
        for (&tag, exposed) in &self.exposed {
            let old_exposed = raw_old_graph.is_exposed(tag) || default_graph.is_exposed(tag);
            if old_exposed != *exposed {
                normalized.exposed.insert(tag, *exposed);
            }
        }
        for (&tag, used) in &self.used {
            let old_used = raw_old_graph.is_used(tag) || default_graph.is_used(tag);
            if old_used != *used {
                normalized.used.insert(tag, *used);
            }
        }
        normalized
    }

    pub fn into_without_noops_with_defaults(
        self,
        raw_old_graph: &Graph<P>,
        default_graph: &Graph<P>,
    ) -> Self {
        if default_graph.has_no_entries() {
            return self.into_without_noops(raw_old_graph);
        }

        let mut normalized = Self::default();
        for (tag, perm) in self.permissions {
            let old_perm = raw_old_graph.permission(tag).or_else(|| default_graph.permission(tag));
            let changed = match (&perm, old_perm) {
                (Some(new_perm), Some(old_perm)) => new_perm != old_perm,
                (None, None) => false,
                _ => true,
            };
            if changed {
                normalized.permissions.insert(tag, perm);
            }
        }
        for (tag, children) in self.children {
            if effective_children(raw_old_graph, default_graph, tag) != children {
                normalized.children.insert(tag, children);
            }
        }
        for (tag, protector) in self.protectors {
            let old_protector = raw_old_graph
                .protectors
                .get(&tag)
                .copied()
                .or_else(|| default_graph.protectors.get(&tag).copied())
                .unwrap_or(Protector::None);
            if old_protector != protector {
                normalized.protectors.insert(tag, protector);
            }
        }
        for (tag, exposed) in self.exposed {
            let old_exposed = raw_old_graph.is_exposed(tag) || default_graph.is_exposed(tag);
            if old_exposed != exposed {
                normalized.exposed.insert(tag, exposed);
            }
        }
        for (tag, used) in self.used {
            let old_used = raw_old_graph.is_used(tag) || default_graph.is_used(tag);
            if old_used != used {
                normalized.used.insert(tag, used);
            }
        }
        normalized
    }

    fn merge_with(
        &mut self,
        other: &Self,
        target: GraphTarget,
        offset: Option<u64>,
    ) -> Result<(), ConjoinError> {
        for (&tag, perm) in &other.permissions {
            self.set_permission(tag, perm.clone(), target, offset)?;
        }
        for (&tag, children) in &other.children {
            self.set_children(tag, children.clone(), target, offset)?;
        }
        for (&tag, &protector) in &other.protectors {
            self.set_protector(tag, protector, target, offset)?;
        }
        for (&tag, &exposed) in &other.exposed {
            self.set_exposed(tag, exposed, target, offset)?;
        }
        for (&tag, &used) in &other.used {
            self.set_used(tag, used, target, offset)?;
        }
        Ok(())
    }

    fn merge_unchecked(&mut self, other: &Self) {
        for (&tag, perm) in &other.permissions {
            self.set_permission_unchecked(tag, perm.clone());
        }
        for (&tag, children) in &other.children {
            self.set_children_unchecked(tag, children.clone());
        }
        for (&tag, &protector) in &other.protectors {
            self.set_protector_unchecked(tag, protector);
        }
        for (&tag, &exposed) in &other.exposed {
            self.set_exposed_unchecked(tag, exposed);
        }
        for (&tag, &used) in &other.used {
            self.set_used_unchecked(tag, used);
        }
    }
}

fn graph_delta_len<P>(delta: &GraphDelta<P>) -> usize {
    delta.permissions.len()
        + delta.children.len()
        + delta.protectors.len()
        + delta.exposed.len()
        + delta.used.len()
}

struct GraphQueryFrame<'a, G: GraphRead + ?Sized> {
    graph: &'a G,
    index: Rc<GraphQueryIndex>,
    children_parent_tags: Option<Vec<BorTag>>,
    local_marks: Option<Vec<u32>>,
    action_marks: Option<Vec<u32>>,
    epoch: u32,
}

struct SourceRelationFacts {
    total_sources: usize,
    local_source_counts: Vec<usize>,
}

impl<'a, G: GraphRead + ?Sized> GraphQueryFrame<'a, G> {
    fn new(graph: &'a G) -> Self {
        let index = graph.query_index();
        HARNESS_RUNTIME_COUNTERS.graph_query_frames.fetch_add(1, Ordering::Relaxed);

        Self {
            graph,
            index,
            children_parent_tags: None,
            local_marks: None,
            action_marks: None,
            epoch: 1,
        }
    }

    fn next_epoch(&mut self) -> u32 {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            if let Some(local_marks) = &mut self.local_marks {
                local_marks.fill(0);
            }
            if let Some(action_marks) = &mut self.action_marks {
                action_marks.fill(0);
            }
            self.epoch = 1;
        }
        self.epoch
    }

    fn local_marks_mut(&mut self) -> &mut Vec<u32> {
        self.local_marks.get_or_insert_with(|| vec![0; self.index.tags.len()])
    }

    fn action_marks_mut(&mut self) -> &mut Vec<u32> {
        self.action_marks.get_or_insert_with(|| vec![0; self.index.tags.len()])
    }

    fn index_of(&self, tag: BorTag) -> Option<usize> {
        self.index.index_of(tag)
    }

    fn tag_iter(&self) -> impl Iterator<Item = BorTag> + '_ {
        self.index.tags.iter().copied()
    }

    fn root_of_cached(&self, tag: Option<BorTag>) -> Option<BorTag> {
        tag.and_then(|tag| self.index_of(tag)).and_then(|idx| self.index.roots[idx])
    }

    fn same_tree_cached(&self, left: Option<BorTag>, right: Option<BorTag>) -> bool {
        self.root_of_cached(left)
            .zip(self.root_of_cached(right))
            .is_some_and(|(left, right)| left == right)
    }

    fn has_lower_root_than(&self, tag: Option<BorTag>) -> bool {
        self.root_of_cached(tag)
            .zip(self.index.min_root)
            .is_some_and(|(root, min_root)| min_root < root)
    }

    fn root_lt_tag(&self, source: Option<BorTag>, tag: Option<BorTag>) -> bool {
        self.root_of_cached(source).zip(tag).is_some_and(|(root, tag)| root < tag)
    }

    fn source_relation_facts<F>(&self, mut is_source: F) -> SourceRelationFacts
    where
        F: FnMut(BorTag) -> bool,
    {
        let mut local_source_counts = vec![0; self.index.tags.len()];
        let mut total_sources = 0usize;

        for source_idx in 0..self.index.tags.len() {
            let source = self.index.tags[source_idx];
            if !is_source(source) {
                continue;
            }
            total_sources += 1;

            let mut current = source_idx;
            let mut remaining = self.index.tags.len().saturating_add(1);
            loop {
                if remaining == 0 {
                    break;
                }
                remaining -= 1;
                local_source_counts[current] += 1;
                let Some(parent) = self.index.parents[current] else {
                    break;
                };
                current = parent;
            }
        }

        SourceRelationFacts { total_sources, local_source_counts }
    }

    fn mark_local_targets(&mut self, source: Option<BorTag>) -> Option<u32> {
        let source = source?;
        self.graph.permission_ref(source)?;
        let mut current = self.index_of(source)?;
        let epoch = self.next_epoch();
        let mut remaining = self.index.tags.len().saturating_add(1);
        loop {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            let already_marked = {
                let local_marks = self.local_marks_mut();
                if local_marks[current] == epoch {
                    true
                } else {
                    local_marks[current] = epoch;
                    false
                }
            };
            if already_marked {
                break;
            }
            let Some(parent) = self.index.parents[current] else {
                break;
            };
            current = parent;
        }
        Some(epoch)
    }

    fn mark_action(&mut self, idx: usize, epoch: u32) {
        self.action_marks_mut()[idx] = epoch;
    }

    fn action_marked(&self, tag: BorTag, epoch: u32) -> bool {
        let Some(action_marks) = &self.action_marks else {
            return false;
        };
        self.index_of(tag).is_some_and(|idx| action_marks[idx] == epoch)
    }

    fn has_ancestor_outside_local_with_permission_not(
        &self,
        mut idx: usize,
        local_epoch: u32,
        permission: &G::Permission,
    ) -> bool {
        let mut remaining = self.index.tags.len().saturating_add(1);
        loop {
            if remaining == 0 {
                return false;
            }
            remaining -= 1;
            let tag = self.index.tags[idx];
            let is_local = self
                .local_marks
                .as_ref()
                .is_some_and(|local_marks| local_marks[idx] == local_epoch);
            if !is_local
                && self.graph.permission_ref(tag).is_some_and(|perm| perm != permission)
            {
                return true;
            }
            let Some(parent) = self.index.parents[idx] else {
                return false;
            };
            idx = parent;
        }
    }

    fn mark_permission_outside_local(
        &mut self,
        source: Option<BorTag>,
        permission: &G::Permission,
    ) -> Option<u32> {
        let local_epoch = self.mark_local_targets(source)?;
        let action_epoch = self.next_epoch();
        for idx in 0..self.index.tags.len() {
            let is_local = self
                .local_marks
                .as_ref()
                .is_some_and(|local_marks| local_marks[idx] == local_epoch);
            if is_local {
                continue;
            }
            let tag = self.index.tags[idx];
            if self.graph.permission_ref(tag).is_some_and(|candidate| candidate == permission) {
                self.mark_action(idx, action_epoch);
            }
        }
        Some(action_epoch)
    }

    fn mark_nonlocal_permission_conflicts(
        &mut self,
        source: Option<BorTag>,
        permission: &G::Permission,
    ) -> Option<u32> {
        let source = source?;
        let local_epoch = self.mark_local_targets(Some(source))?;
        let source_has_permission = self.graph.permission_ref(source) == Some(permission);
        let action_epoch = self.next_epoch();
        for idx in 0..self.index.tags.len() {
            let is_local = self
                .local_marks
                .as_ref()
                .is_some_and(|local_marks| local_marks[idx] == local_epoch);
            if is_local {
                continue;
            }
            let tag = self.index.tags[idx];
            let Some(tag_permission) = self.graph.permission_ref(tag) else {
                continue;
            };
            if !source_has_permission
                || tag_permission != permission
                || self.has_ancestor_outside_local_with_permission_not(idx, local_epoch, permission)
            {
                self.mark_action(idx, action_epoch);
            }
        }
        Some(action_epoch)
    }

    fn marked_tags(&self, epoch: u32) -> impl Iterator<Item = BorTag> + '_ {
        self.marked_indices(epoch).map(|idx| self.index.tags[idx])
    }

    fn marked_indices(&self, epoch: u32) -> impl Iterator<Item = usize> + '_ {
        self.action_marks
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .enumerate()
            .filter_map(move |(idx, mark)| (*mark == epoch).then_some(idx))
    }

    fn marked_count(&self, epoch: u32) -> usize {
        self.action_marks
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|&&mark| mark == epoch)
            .count()
    }

    fn permission_delta_for_marked<P, R>(
        &self,
        epoch: u32,
        result: &mut R,
        new_permission: P,
    ) -> GraphDelta<P>
    where
        P: Clone + Eq,
        R: UbFlag,
        G: GraphRead<Permission = P>,
    {
        let mut delta = GraphDelta::default();
        for tag in self.marked_tags(epoch) {
            if self.graph.protector_value(tag) != Protector::None {
                result.raise_ub();
            }
            if self.graph.permission_ref(tag) != Some(&new_permission) {
                delta.set_permission_unchecked(tag, Some(new_permission.clone()));
            }
        }
        delta
    }

    fn removed_delta_for_marked<P, R>(&mut self, epoch: u32, result: &mut R) -> GraphDelta<P>
    where
        P: Clone + Eq,
        R: UbFlag,
        G: GraphRead<Permission = P>,
    {
        let mut delta = GraphDelta::default();
        for tag in self.marked_tags(epoch) {
            if self.graph.protector_value(tag) != Protector::None {
                result.raise_ub();
            }
            if self.graph.permission_ref(tag).is_some() {
                delta.set_permission_unchecked(tag, None);
            }
            if !self.graph.children_is_empty(tag) {
                delta.set_children_unchecked(tag, FxHashSet::<BorTag>::default());
            }
            if self.graph.protector_value(tag) != Protector::None {
                delta.set_protector_unchecked(tag, Protector::None);
            }
            if self.graph.is_exposed_tag(tag) {
                delta.set_exposed_unchecked(tag, false);
            }
            if self.graph.is_used_tag(tag) {
                delta.set_used_unchecked(tag, false);
            }
        }

        if self.children_parent_tags.is_none() {
            self.children_parent_tags =
                Some(self.graph.children_parent_tags_set().into_iter().collect());
        }
        let children_parent_tags =
            self.children_parent_tags.as_ref().expect("child parent tags cached");
        for &parent in children_parent_tags {
            if self.action_marked(parent, epoch) {
                continue;
            }
            let children = self.graph.children_set(parent);
            let mut found_removed_child = false;
            let mut pruned = FxHashSet::default();
            pruned.reserve(children.len());
            for &child in &children {
                if self.action_marked(child, epoch) {
                    found_removed_child = true;
                } else {
                    pruned.insert(child);
                }
            }
            if found_removed_child {
                delta.set_children_unchecked(parent, pruned);
            }
        }
        delta
    }
}

impl SourceRelationFacts {
    fn local_source_count<G: GraphRead + ?Sized>(
        &self,
        frame: &GraphQueryFrame<'_, G>,
        target: Option<BorTag>,
    ) -> usize {
        target
            .and_then(|target| frame.index_of(target))
            .map(|idx| self.local_source_counts[idx])
            .unwrap_or(0)
    }

    fn has_local_source<G: GraphRead + ?Sized>(
        &self,
        frame: &GraphQueryFrame<'_, G>,
        target: Option<BorTag>,
    ) -> bool {
        self.local_source_count(frame, target) > 0
    }

    fn has_nonlocal_source<G: GraphRead + ?Sized>(
        &self,
        frame: &GraphQueryFrame<'_, G>,
        target: Option<BorTag>,
    ) -> bool {
        self.total_sources > self.local_source_count(frame, target)
    }
}

fn builtin_source_relation_targets<G, FS, FT>(
    graph: &G,
    mut is_source: FS,
    mut include_target: FT,
) -> FxHashSet<BorTag>
where
    G: GraphRead + ?Sized,
    FS: FnMut(BorTag, &G) -> bool,
    FT: FnMut(BorTag, &G, &GraphQueryFrame<'_, G>, &SourceRelationFacts) -> bool,
{
    let frame = GraphQueryFrame::new(graph);
    let facts = frame.source_relation_facts(|source| is_source(source, graph));
    let targets = frame
        .tag_iter()
        .filter(|target| include_target(*target, graph, &frame, &facts))
        .collect::<FxHashSet<_>>();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
    targets
}

fn builtin_source_relation_any_graph_tag<G, FS, FT>(
    graph: &G,
    mut is_source: FS,
    mut include_target: FT,
) -> bool
where
    G: GraphRead + ?Sized,
    FS: FnMut(BorTag, &G) -> bool,
    FT: FnMut(BorTag, &G, &GraphQueryFrame<'_, G>, &SourceRelationFacts) -> bool,
{
    let frame = GraphQueryFrame::new(graph);
    let facts = frame.source_relation_facts(|source| is_source(source, graph));
    frame.tag_iter().any(|target| include_target(target, graph, &frame, &facts))
}

pub fn permission_outside_local_delta_graph_unchecked<P, R>(
    result: &mut R,
    graph: &Graph<P>,
    source: Option<BorTag>,
    match_permission: &P,
    new_permission: P,
) -> GraphDelta<P>
where
    P: Clone + Eq + Hash,
    R: UbFlag,
{
    let Some(source) = source else {
        return GraphDelta::default();
    };
    let Some(local) = graph.local_targets_cached(source) else {
        return GraphDelta::default();
    };
    HARNESS_RUNTIME_COUNTERS.local_target_queries.fetch_add(1, Ordering::Relaxed);

    let candidates = graph.tags_with_permission(match_permission);
    let mut delta = GraphDelta::default();
    let mut changed = false;
    for &tag in candidates.iter() {
        if local.contains(&tag) {
            continue;
        }
        if graph.protector(tag) != Protector::None {
            result.raise_ub();
        }
        if graph.permission(tag) != Some(&new_permission) {
            delta.set_permission_unchecked(tag, Some(new_permission.clone()));
            changed = true;
        }
    }
    if !changed {
        return GraphDelta::default();
    }
    HARNESS_RUNTIME_COUNTERS.graph_query_actions.fetch_add(1, Ordering::Relaxed);
    delta
}

pub fn push_permission_outside_local_delta_graph_unchecked<P, Ctx>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    graph: &Graph<P>,
    source: Option<BorTag>,
    match_permission: &P,
    new_permission: P,
    state: &AllocationState<P>,
) where
    P: Clone + Eq + Hash,
    Ctx: ContextGraphRange,
{
    let delta = permission_outside_local_delta_graph_unchecked(
        result,
        graph,
        source,
        match_permission,
        new_permission,
    );
    push_context_graph_delta_unchecked(result, ctx, delta, state);
}

pub fn nonlocal_permission_conflict_removals_delta_graph_unchecked<P, R>(
    result: &mut R,
    graph: &Graph<P>,
    source: Option<BorTag>,
    permission: &P,
) -> GraphDelta<P>
where
    P: Clone + Eq,
    R: UbFlag,
{
    let Some(source) = source else {
        return GraphDelta::default();
    };
    let Some(local) = graph.local_targets_cached(source) else {
        return GraphDelta::default();
    };
    HARNESS_RUNTIME_COUNTERS.local_target_queries.fetch_add(1, Ordering::Relaxed);

    let parents = graph.parents_map();
    let source_has_permission = graph.permission(source) == Some(permission);
    let mut marked = FxHashSet::default();
    let mut removed = Vec::new();
    for (&tag, tag_permission) in graph.permissions.iter() {
        if local.contains(&tag) {
            continue;
        }
        if !source_has_permission
            || tag_permission != permission
            || graph.has_ancestor_outside_local_with_permission_not_with_parents(
                tag,
                local.as_ref(),
                permission,
                parents,
            )
        {
            marked.insert(tag);
            removed.push(tag);
        }
    }
    if removed.is_empty() {
        return GraphDelta::default();
    }
    HARNESS_RUNTIME_COUNTERS.graph_query_actions.fetch_add(1, Ordering::Relaxed);

    let mut delta = GraphDelta::default();
    for tag in removed {
        if graph.protector(tag) != Protector::None {
            result.raise_ub();
        }
        if graph.permission(tag).is_some() {
            delta.set_permission_unchecked(tag, None);
        }
        if graph.children.get(&tag).is_some_and(|children| !children.is_empty()) {
            delta.set_children_unchecked(tag, FxHashSet::<BorTag>::default());
        }
        if graph.protector(tag) != Protector::None {
            delta.set_protector_unchecked(tag, Protector::None);
        }
        if graph.is_exposed(tag) {
            delta.set_exposed_unchecked(tag, false);
        }
        if graph.is_used(tag) {
            delta.set_used_unchecked(tag, false);
        }
    }

    for (&parent, children) in graph.children.iter() {
        if marked.contains(&parent) {
            continue;
        }
        let mut found_removed_child = false;
        let mut pruned = FxHashSet::default();
        pruned.reserve(children.len());
        for &child in children.iter() {
            if marked.contains(&child) {
                found_removed_child = true;
            } else {
                pruned.insert(child);
            }
        }
        if found_removed_child {
            delta.set_children_unchecked(parent, pruned);
        }
    }
    delta
}

pub fn push_nonlocal_permission_conflict_removals_graph_unchecked<P, Ctx>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    graph: &Graph<P>,
    source: Option<BorTag>,
    permission: &P,
    state: &AllocationState<P>,
) where
    P: Clone + Eq,
    Ctx: ContextGraphRange,
{
    let delta = nonlocal_permission_conflict_removals_delta_graph_unchecked(
        result, graph, source, permission,
    );
    push_context_graph_delta_unchecked(result, ctx, delta, state);
}

fn streaming_local_targets<G: GraphRead + ?Sized>(
    graph: &G,
    source: Option<BorTag>,
) -> Option<FxHashSet<BorTag>> {
    let source = source?;
    graph.permission_ref(source)?;
    let local = graph.local_targets(source);
    Some(local)
}

pub fn permission_outside_local_delta_unchecked<P, G, R>(
    result: &mut R,
    graph: &G,
    source: Option<BorTag>,
    match_permission: &P,
    new_permission: P,
) -> GraphDelta<P>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
    R: UbFlag,
{
    let mut frame = GraphQueryFrame::new(graph);
    let Some(epoch) = frame.mark_permission_outside_local(source, match_permission) else {
        return GraphDelta::default();
    };
    if frame.marked_count(epoch) == 0 {
        return GraphDelta::default();
    }
    HARNESS_RUNTIME_COUNTERS.graph_query_actions.fetch_add(1, Ordering::Relaxed);
    frame.permission_delta_for_marked(epoch, result, new_permission)
}

pub fn push_permission_outside_local_delta_unchecked<P, Ctx, G>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    graph: &G,
    source: Option<BorTag>,
    match_permission: &P,
    new_permission: P,
    state: &AllocationState<P>,
) where
    P: Clone + Eq,
    Ctx: ContextGraphRange,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta = permission_outside_local_delta_unchecked(
        result,
        graph,
        source,
        match_permission,
        new_permission,
    );
    push_context_graph_delta_unchecked(result, ctx, delta, state);
}

pub fn push_permission_outside_local_range_delta_unchecked<P, G>(
    result: &mut ScopedRuleResult<P>,
    range: std::ops::Range<u64>,
    graph: &G,
    source: Option<BorTag>,
    match_permission: &P,
    new_permission: P,
) where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta = permission_outside_local_delta_unchecked(
        result,
        graph,
        source,
        match_permission,
        new_permission,
    );
    push_graph_range_delta_unchecked(result, range, delta);
}

pub fn nonlocal_permission_conflict_removals_delta_unchecked<P, G, R>(
    result: &mut R,
    graph: &G,
    source: Option<BorTag>,
    permission: &P,
) -> GraphDelta<P>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
    R: UbFlag,
{
    let mut frame = GraphQueryFrame::new(graph);
    let Some(epoch) = frame.mark_nonlocal_permission_conflicts(source, permission) else {
        return GraphDelta::default();
    };
    if frame.marked_count(epoch) == 0 {
        return GraphDelta::default();
    }
    HARNESS_RUNTIME_COUNTERS.graph_query_actions.fetch_add(1, Ordering::Relaxed);
    frame.removed_delta_for_marked(epoch, result)
}

pub fn push_nonlocal_permission_conflict_removals_unchecked<P, Ctx, G>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    graph: &G,
    source: Option<BorTag>,
    permission: &P,
    state: &AllocationState<P>,
) where
    P: Clone + Eq,
    Ctx: ContextGraphRange,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta =
        nonlocal_permission_conflict_removals_delta_unchecked(result, graph, source, permission);
    push_context_graph_delta_unchecked(result, ctx, delta, state);
}

pub fn push_nonlocal_permission_conflict_removals_range_unchecked<P, G>(
    result: &mut ScopedRuleResult<P>,
    range: std::ops::Range<u64>,
    graph: &G,
    source: Option<BorTag>,
    permission: &P,
) where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta =
        nonlocal_permission_conflict_removals_delta_unchecked(result, graph, source, permission);
    push_graph_range_delta_unchecked(result, range, delta);
}

fn scoped_result_len<P>(result: &ScopedRuleResult<P>) -> usize {
    result.graph_ranges.iter().map(|(_, delta)| graph_delta_len(delta)).sum::<usize>()
        + graph_delta_len(&result.alloc_graph)
        + result.tag_canon.len()
        + usize::from(result.retag_returns_fresh)
}

pub type CanonicalTagMap = FxHashMap<BorTag, BorTag>;
pub type CanonicalTagDelta = FxHashMap<BorTag, Option<BorTag>>;

#[derive(Clone, Copy, Debug)]
pub struct CanonicalTagView<'a> {
    map: &'a CanonicalTagMap,
}

impl<'a> CanonicalTagView<'a> {
    pub fn new(map: &'a CanonicalTagMap) -> Self {
        Self { map }
    }

    pub fn get(&self, tag: BorTag) -> Option<BorTag> {
        self.map.get(&tag).copied()
    }
}

pub trait CanonicalTagLookup {
    fn canon_get(&self, tag: BorTag) -> Option<BorTag>;
}

impl CanonicalTagLookup for CanonicalTagMap {
    fn canon_get(&self, tag: BorTag) -> Option<BorTag> {
        self.get(&tag).copied()
    }
}

impl CanonicalTagLookup for &CanonicalTagMap {
    fn canon_get(&self, tag: BorTag) -> Option<BorTag> {
        self.get(&tag).copied()
    }
}

impl CanonicalTagLookup for CanonicalTagView<'_> {
    fn canon_get(&self, tag: BorTag) -> Option<BorTag> {
        self.get(tag)
    }
}

impl CanonicalTagLookup for &CanonicalTagView<'_> {
    fn canon_get(&self, tag: BorTag) -> Option<BorTag> {
        self.get(tag)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DualRuleResult<P> {
    pub ub: bool,
    pub graph: GraphDelta<P>,
    pub alloc_graph: GraphDelta<P>,
    pub tag_canon: CanonicalTagDelta,
}

impl<P> Default for DualRuleResult<P> {
    fn default() -> Self {
        Self {
            ub: false,
            graph: GraphDelta::default(),
            alloc_graph: GraphDelta::default(),
            tag_canon: FxHashMap::default(),
        }
    }
}

impl<P: Clone + Eq> DualRuleResult<P> {
    pub fn set_tag_canon(
        &mut self,
        tag: BorTag,
        target: Option<BorTag>,
    ) -> Result<(), ConjoinError> {
        insert_or_agree(
            &mut self.tag_canon,
            tag,
            target,
            ConjoinError::CanonicalTagConflict { tag },
        )
    }
}

#[derive(Clone, Debug)]
pub struct ScopedRuleResult<P> {
    pub ub: bool,
    pub graph_ranges: Vec<(AllocRange, GraphDelta<P>)>,
    pub alloc_graph: GraphDelta<P>,
    pub tag_canon: CanonicalTagDelta,
    pub retag_returns_fresh: bool,
}

impl<P> Default for ScopedRuleResult<P> {
    fn default() -> Self {
        Self {
            ub: false,
            graph_ranges: Vec::new(),
            alloc_graph: GraphDelta::default(),
            tag_canon: FxHashMap::default(),
            retag_returns_fresh: false,
        }
    }
}

pub trait UbFlag {
    fn raise_ub(&mut self);
}

impl<P> UbFlag for ScopedRuleResult<P> {
    fn raise_ub(&mut self) {
        self.ub = true;
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScopedInPlaceResult {
    pub ub: bool,
    pub tag_canon: CanonicalTagDelta,
    pub tag_canon_changed: bool,
    pub allocation_changed: bool,
    pub retag_returns_fresh: bool,
}

impl UbFlag for ScopedInPlaceResult {
    fn raise_ub(&mut self) {
        self.ub = true;
    }
}

impl<P: Clone + Eq> ScopedRuleResult<P> {
    pub fn push_graph_range(&mut self, range: AllocRange, delta: GraphDelta<P>) {
        self.graph_ranges.push((range, delta));
    }

    pub fn set_tag_canon(
        &mut self,
        tag: BorTag,
        target: Option<BorTag>,
    ) -> Result<(), ConjoinError> {
        insert_or_agree(
            &mut self.tag_canon,
            tag,
            target,
            ConjoinError::CanonicalTagConflict { tag },
        )
    }

    pub fn set_tag_canon_unchecked(&mut self, tag: BorTag, target: Option<BorTag>) {
        self.tag_canon.insert(tag, target);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DualConjoinOutput<P> {
    pub ub: bool,
    pub graph: Graph<P>,
    pub alloc_graph: Graph<P>,
    pub tag_canon: CanonicalTagDelta,
    pub tag_canon_changed: bool,
}

#[derive(Clone, Debug)]
pub struct ScopedConjoinOutput<P> {
    pub ub: bool,
    pub graphs: Option<DedupRangeMap<Graph<P>>>,
    pub alloc_graph: Option<Graph<P>>,
    pub graph_deltas: DedupRangeMap<GraphDelta<P>>,
    pub alloc_graph_delta: GraphDelta<P>,
    pub tag_canon: CanonicalTagDelta,
    pub tag_canon_changed: bool,
    pub retag_returns_fresh: bool,
}

pub fn conjoin_dual_graph_rules<P, C>(
    old_graph: &Graph<P>,
    old_alloc_graph: &Graph<P>,
    old_tag_canon: &C,
    results: impl IntoIterator<Item = DualRuleResult<P>>,
) -> Result<DualConjoinOutput<P>, ConjoinError>
where
    P: Clone + Eq,
    C: CanonicalTagLookup + ?Sized,
{
    let mut any_ub = false;
    let mut graph_delta = GraphDelta::default();
    let mut alloc_graph_delta = GraphDelta::default();
    let mut canon_delta: CanonicalTagDelta = FxHashMap::default();

    for result in results {
        any_ub |= result.ub;
        let graph = result.graph.into_without_noops(old_graph);
        let alloc_graph = result.alloc_graph.into_without_noops(old_alloc_graph);
        let tag_canon = normalize_canon_delta(old_tag_canon, &result.tag_canon);
        graph_delta.merge_with(&graph, GraphTarget::LocationGraph, None)?;
        alloc_graph_delta.merge_with(&alloc_graph, GraphTarget::AllocationGraph, None)?;
        merge_canon_delta(&mut canon_delta, &tag_canon)?;
    }

    if any_ub {
        return Ok(DualConjoinOutput {
            ub: true,
            graph: old_graph.clone(),
            alloc_graph: old_alloc_graph.clone(),
            tag_canon: FxHashMap::default(),
            tag_canon_changed: false,
        });
    }

    let mut graph = old_graph.clone();
    let mut alloc_graph = old_alloc_graph.clone();
    graph_delta.apply_to(&mut graph);
    alloc_graph_delta.apply_to(&mut alloc_graph);
    let (tag_canon, tag_canon_changed) =
        if canon_delta.is_empty() { (FxHashMap::default(), false) } else { (canon_delta, true) };

    Ok(DualConjoinOutput { ub: false, graph, alloc_graph, tag_canon, tag_canon_changed })
}

pub fn conjoin_scoped_loc_graph_alloc_rules<P, C>(
    old_graphs: &DedupRangeMap<Graph<P>>,
    scope: AllocRange,
    old_alloc_graph: &Graph<P>,
    old_tag_canon: &C,
    results: impl IntoIterator<Item = ScopedRuleResult<P>>,
) -> Result<ScopedConjoinOutput<P>, ConjoinError>
where
    P: Clone + Eq,
    C: CanonicalTagLookup + ?Sized,
{
    let mut any_ub = false;
    let mut location_deltas = DedupRangeMap::new(old_graphs.size(), GraphDelta::<P>::default());
    let mut alloc_graph_delta = GraphDelta::default();
    let mut canon_delta: CanonicalTagDelta = FxHashMap::default();
    let mut retag_returns_fresh = false;
    let mut location_graphs_changed = false;

    for result in results {
        any_ub |= result.ub;
        retag_returns_fresh |= result.retag_returns_fresh;
        for (range, delta) in result.graph_ranges {
            debug_assert!(range_in_scope(range, scope));
            for (seg_range, seg_delta) in location_deltas.iter_mut(range.start, range.size) {
                let raw_old_graph = old_graphs
                    .iter(Size::from_bytes(seg_range.start), Size::from_bytes(1))
                    .next()
                    .map(|(_, graph)| graph)
                    .expect("missing old graph segment");
                let delta = delta.without_noops_with_defaults(raw_old_graph, old_alloc_graph);
                location_graphs_changed |= !delta.is_empty();
                seg_delta.merge_with(&delta, GraphTarget::LocationGraph, Some(seg_range.start))?;
            }
        }
        let alloc_graph = result.alloc_graph.into_without_noops(old_alloc_graph);
        let tag_canon = normalize_canon_delta(old_tag_canon, &result.tag_canon);
        alloc_graph_delta.merge_with(&alloc_graph, GraphTarget::AllocationGraph, None)?;
        merge_canon_delta(&mut canon_delta, &tag_canon)?;
    }

    if any_ub {
        return Ok(ScopedConjoinOutput {
            ub: true,
            graphs: None,
            alloc_graph: None,
            graph_deltas: DedupRangeMap::new(old_graphs.size(), GraphDelta::default()),
            alloc_graph_delta: GraphDelta::default(),
            tag_canon: FxHashMap::default(),
            tag_canon_changed: false,
            retag_returns_fresh: false,
        });
    }

    let graphs = if location_graphs_changed {
        let mut graphs = old_graphs.clone();
        for (range, delta) in location_deltas.iter_all() {
            if delta.is_empty() {
                continue;
            }
            let range = alloc_range_from_range(&range);
            for (_, graph) in graphs.iter_mut(range.start, range.size) {
                delta.apply_to(graph);
            }
        }
        HARNESS_RUNTIME_COUNTERS.range_map_merges.fetch_add(1, Ordering::Relaxed);
        graphs.merge_adjacent_thorough();
        Some(graphs)
    } else {
        None
    };

    let alloc_graph = if alloc_graph_delta.is_empty() {
        None
    } else {
        let mut alloc_graph = old_alloc_graph.clone();
        alloc_graph_delta.apply_to(&mut alloc_graph);
        Some(alloc_graph)
    };

    let (tag_canon, tag_canon_changed) =
        if canon_delta.is_empty() { (FxHashMap::default(), false) } else { (canon_delta, true) };

    Ok(ScopedConjoinOutput {
        ub: false,
        graphs,
        alloc_graph,
        graph_deltas: location_deltas,
        alloc_graph_delta,
        tag_canon,
        tag_canon_changed,
        retag_returns_fresh,
    })
}

pub fn conjoin_scoped_loc_graph_alloc_rules_unchecked<P, C>(
    old_graphs: &DedupRangeMap<Graph<P>>,
    scope: AllocRange,
    old_alloc_graph: &Graph<P>,
    old_tag_canon: &C,
    results: impl IntoIterator<Item = ScopedRuleResult<P>>,
) -> ScopedConjoinOutput<P>
where
    P: Clone + Eq,
    C: CanonicalTagLookup + ?Sized,
{
    let mut any_ub = false;
    let mut location_deltas = DedupRangeMap::new(old_graphs.size(), GraphDelta::<P>::default());
    let mut alloc_graph_delta = GraphDelta::default();
    let mut canon_delta: CanonicalTagDelta = FxHashMap::default();
    let mut retag_returns_fresh = false;
    let mut location_graphs_changed = false;

    for result in results {
        any_ub |= result.ub;
        retag_returns_fresh |= result.retag_returns_fresh;
        for (range, delta) in result.graph_ranges {
            debug_assert!(range_in_scope(range, scope));
            for (seg_range, seg_delta) in location_deltas.iter_mut(range.start, range.size) {
                let raw_old_graph = old_graphs
                    .iter(Size::from_bytes(seg_range.start), Size::from_bytes(1))
                    .next()
                    .map(|(_, graph)| graph)
                    .expect("missing old graph segment");
                let delta = delta.without_noops_with_defaults(raw_old_graph, old_alloc_graph);
                location_graphs_changed |= !delta.is_empty();
                seg_delta.merge_unchecked(&delta);
            }
        }
        let alloc_graph = result.alloc_graph.into_without_noops(old_alloc_graph);
        let tag_canon = normalize_canon_delta(old_tag_canon, &result.tag_canon);
        alloc_graph_delta.merge_unchecked(&alloc_graph);
        merge_canon_delta_unchecked(&mut canon_delta, &tag_canon);
    }

    if any_ub {
        return ScopedConjoinOutput {
            ub: true,
            graphs: None,
            alloc_graph: None,
            graph_deltas: DedupRangeMap::new(old_graphs.size(), GraphDelta::default()),
            alloc_graph_delta: GraphDelta::default(),
            tag_canon: FxHashMap::default(),
            tag_canon_changed: false,
            retag_returns_fresh: false,
        };
    }

    let graphs = if location_graphs_changed {
        let mut graphs = old_graphs.clone();
        for (range, delta) in location_deltas.iter_all() {
            if delta.is_empty() {
                continue;
            }
            let range = alloc_range_from_range(&range);
            for (_, graph) in graphs.iter_mut(range.start, range.size) {
                delta.apply_to(graph);
            }
        }
        HARNESS_RUNTIME_COUNTERS.range_map_merges.fetch_add(1, Ordering::Relaxed);
        graphs.merge_adjacent_thorough();
        Some(graphs)
    } else {
        None
    };

    let alloc_graph = if alloc_graph_delta.is_empty() {
        None
    } else {
        let mut alloc_graph = old_alloc_graph.clone();
        alloc_graph_delta.apply_to(&mut alloc_graph);
        Some(alloc_graph)
    };

    let (tag_canon, tag_canon_changed) =
        if canon_delta.is_empty() { (FxHashMap::default(), false) } else { (canon_delta, true) };

    ScopedConjoinOutput {
        ub: false,
        graphs,
        alloc_graph,
        graph_deltas: location_deltas,
        alloc_graph_delta,
        tag_canon,
        tag_canon_changed,
        retag_returns_fresh,
    }
}

#[derive(Debug)]
pub struct AllocationState<P> {
    pub graph: Graph<P>,
    pub locs: DedupRangeMap<Graph<P>>,
    pub tags: Rc<FxHashSet<BorTag>>,
    tag_counts: Rc<FxHashMap<BorTag, usize>>,
    merged_graph_cache: RefCell<FxHashMap<u64, Rc<Graph<P>>>>,
    merged_default_graph_cache: RefCell<Option<Rc<Graph<P>>>>,
    merged_graph_index_cache: RefCell<FxHashMap<u64, Rc<GraphQueryIndex>>>,
    merged_graph_shape_index_cache:
        RefCell<FxHashMap<MergedGraphIndexCacheKey, Rc<GraphQueryIndex>>>,
    merged_default_graph_index_cache: RefCell<Option<Rc<GraphQueryIndex>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct MergedGraphIndexCacheKey {
    raw_permissions: usize,
    raw_children: usize,
    raw_parents: usize,
    default_permissions: usize,
    default_children: usize,
    default_parents: usize,
}

impl MergedGraphIndexCacheKey {
    fn new<P>(raw: &Graph<P>, defaults: &Graph<P>) -> Self {
        Self {
            raw_permissions: Rc::as_ptr(&raw.permissions) as usize,
            raw_children: Rc::as_ptr(&raw.children) as usize,
            raw_parents: Rc::as_ptr(&raw.parents) as usize,
            default_permissions: Rc::as_ptr(&defaults.permissions) as usize,
            default_children: Rc::as_ptr(&defaults.children) as usize,
            default_parents: Rc::as_ptr(&defaults.parents) as usize,
        }
    }
}

impl<P: Clone + Eq> AllocationState<P> {
    pub fn new(size: Size) -> Self {
        Self {
            graph: Graph::default(),
            locs: DedupRangeMap::new(size, Graph::default()),
            tags: Rc::new(FxHashSet::default()),
            tag_counts: Rc::new(FxHashMap::default()),
            merged_graph_cache: RefCell::new(FxHashMap::default()),
            merged_default_graph_cache: RefCell::new(None),
            merged_graph_index_cache: RefCell::new(FxHashMap::default()),
            merged_graph_shape_index_cache: RefCell::new(FxHashMap::default()),
            merged_default_graph_index_cache: RefCell::new(None),
        }
    }

    pub fn tags_snapshot(&self) -> TagSetView<'_> {
        TagSetView(self.tags.as_ref())
    }

    pub fn merged_graph_at(&self, offset: Size) -> Rc<Graph<P>> {
        let raw_graph = self.locs.iter(offset, Size::from_bytes(1)).next();
        if let Some((range, raw_graph)) = raw_graph {
            self.merged_graph_for_segment(range.start, raw_graph)
        } else {
            let key = offset.bytes();
            if let Some(graph) = self.merged_graph_cache.borrow().get(&key).cloned() {
                return graph;
            }
            let graph = self.merged_default_graph();
            self.merged_graph_cache.borrow_mut().insert(key, Rc::clone(&graph));
            graph
        }
    }

    pub fn merged_graph_for_segment(&self, start: u64, raw_graph: &Graph<P>) -> Rc<Graph<P>> {
        if let Some(graph) = self.merged_graph_cache.borrow().get(&start).cloned() {
            return graph;
        }

        let graph = self.merge_raw_graph(raw_graph);
        self.merged_graph_cache.borrow_mut().insert(start, Rc::clone(&graph));
        graph
    }

    pub fn merged_graph_index_at(&self, offset: Size) -> Rc<GraphQueryIndex> {
        let raw_graph = self.locs.iter(offset, Size::from_bytes(1)).next();
        if let Some((range, raw_graph)) = raw_graph {
            self.merged_graph_index_for_segment(range.start, raw_graph)
        } else {
            let key = offset.bytes();
            if let Some(index) = self.merged_graph_index_cache.borrow().get(&key).cloned() {
                return index;
            }
            let index = self.merged_default_graph_index();
            self.merged_graph_index_cache.borrow_mut().insert(key, Rc::clone(&index));
            index
        }
    }

    pub fn merged_graph_index_for_segment(
        &self,
        start: u64,
        raw_graph: &Graph<P>,
    ) -> Rc<GraphQueryIndex> {
        if let Some(index) = self.merged_graph_index_cache.borrow().get(&start).cloned() {
            return index;
        }

        let shape_key = MergedGraphIndexCacheKey::new(raw_graph, &self.graph);
        if let Some(index) = self.merged_graph_shape_index_cache.borrow().get(&shape_key).cloned() {
            self.merged_graph_index_cache.borrow_mut().insert(start, Rc::clone(&index));
            return index;
        }

        let index = if self.graph.has_no_entries() {
            Rc::new(GraphQueryIndex::from_graph(raw_graph))
        } else if raw_graph.has_no_entries() {
            self.merged_default_graph_index()
        } else {
            Rc::new(GraphQueryIndex::from_merged_graphs(raw_graph, &self.graph))
        };
        if !raw_graph.has_no_entries() {
            self.merged_graph_shape_index_cache
                .borrow_mut()
                .insert(shape_key, Rc::clone(&index));
        }
        self.merged_graph_index_cache.borrow_mut().insert(start, Rc::clone(&index));
        index
    }

    pub fn merged_graph_view_at(&self, offset: Size) -> MergedGraphView<'_, P> {
        let raw_graph = self
            .locs
            .iter(offset, Size::from_bytes(1))
            .next()
            .map(|(_, graph)| graph)
            .unwrap_or(&self.graph);
        self.merged_graph_view_for_segment(raw_graph)
    }

    pub fn merged_graph_view_for_segment<'a>(
        &'a self,
        raw_graph: &'a Graph<P>,
    ) -> MergedGraphView<'a, P> {
        MergedGraphView::new(raw_graph, &self.graph)
    }

    pub fn alloc_graph_view(&self) -> MergedGraphView<'_, P> {
        MergedGraphView::new(&self.graph, &self.graph)
    }

    pub fn alloc_graph_index(&self) -> Rc<GraphQueryIndex> {
        self.merged_default_graph_index()
    }

    fn merge_raw_graph(&self, raw_graph: &Graph<P>) -> Rc<Graph<P>> {
        if self.graph.has_no_entries() {
            Rc::new(raw_graph.clone())
        } else if raw_graph.has_no_entries() {
            self.merged_default_graph()
        } else {
            Rc::new(raw_graph.merged_with_defaults(&self.graph))
        }
    }

    fn merged_default_graph(&self) -> Rc<Graph<P>> {
        if let Some(graph) = self.merged_default_graph_cache.borrow().clone() {
            return graph;
        }
        let graph = Rc::new(self.graph.clone());
        *self.merged_default_graph_cache.borrow_mut() = Some(Rc::clone(&graph));
        graph
    }

    fn merged_default_graph_index(&self) -> Rc<GraphQueryIndex> {
        if let Some(index) = self.merged_default_graph_index_cache.borrow().clone() {
            return index;
        }
        let index = Rc::new(GraphQueryIndex::from_graph(&self.graph));
        *self.merged_default_graph_index_cache.borrow_mut() = Some(Rc::clone(&index));
        index
    }

    fn clear_merged_graph_cache(&mut self) {
        self.merged_graph_cache.get_mut().clear();
        *self.merged_default_graph_cache.get_mut() = None;
        self.merged_graph_index_cache.get_mut().clear();
        self.merged_graph_shape_index_cache.get_mut().clear();
        *self.merged_default_graph_index_cache.get_mut() = None;
    }

    fn clear_merged_graph_value_cache(&mut self) {
        self.merged_graph_cache.get_mut().clear();
        *self.merged_default_graph_cache.get_mut() = None;
    }

    fn clear_location_merged_graph_value_cache(&mut self) {
        self.merged_graph_cache.get_mut().clear();
    }

    fn clear_location_merged_graph_index_cache(&mut self) {
        self.merged_graph_index_cache.get_mut().clear();
        self.merged_graph_shape_index_cache.get_mut().clear();
    }

    fn clear_merged_graph_index_cache(&mut self) {
        self.merged_graph_index_cache.get_mut().clear();
        self.merged_graph_shape_index_cache.get_mut().clear();
        *self.merged_default_graph_index_cache.get_mut() = None;
    }
}

impl<P: Clone> Clone for AllocationState<P> {
    fn clone(&self) -> Self {
        Self {
            graph: self.graph.clone(),
            locs: self.locs.clone(),
            tags: Rc::clone(&self.tags),
            tag_counts: Rc::clone(&self.tag_counts),
            merged_graph_cache: RefCell::new(self.merged_graph_cache.borrow().clone()),
            merged_default_graph_cache: RefCell::new(
                self.merged_default_graph_cache.borrow().clone(),
            ),
            merged_graph_index_cache: RefCell::new(self.merged_graph_index_cache.borrow().clone()),
            merged_graph_shape_index_cache: RefCell::new(
                self.merged_graph_shape_index_cache.borrow().clone(),
            ),
            merged_default_graph_index_cache: RefCell::new(
                self.merged_default_graph_index_cache.borrow().clone(),
            ),
        }
    }
}

fn collect_graph_tags<P>(graph: &Graph<P>, tags: &mut FxHashSet<BorTag>) {
    tags.extend(graph.permissions.keys().copied());
    tags.extend(
        graph.children.iter().filter_map(|(&tag, children)| (!children.is_empty()).then_some(tag)),
    );
    tags.extend(graph.protectors.keys().copied());
    tags.extend(graph.exposed.iter().copied());
    tags.extend(graph.used.iter().copied());
}

fn collect_graph_tag_counts<P>(graph: &Graph<P>, counts: &mut FxHashMap<BorTag, usize>) {
    for tag in graph.permissions.keys() {
        *counts.entry(*tag).or_default() += 1;
    }
    for (tag, children) in graph.children.iter() {
        if !children.is_empty() {
            *counts.entry(*tag).or_default() += 1;
        }
    }
    for tag in graph.protectors.keys() {
        *counts.entry(*tag).or_default() += 1;
    }
    for tag in graph.exposed.iter() {
        *counts.entry(*tag).or_default() += 1;
    }
    for tag in graph.used.iter() {
        *counts.entry(*tag).or_default() += 1;
    }
}

fn collect_allocation_tags<P>(
    graph: &Graph<P>,
    locs: &DedupRangeMap<Graph<P>>,
) -> FxHashSet<BorTag> {
    let mut tags = FxHashSet::default();
    collect_graph_tags(graph, &mut tags);
    for (_, graph) in locs.iter_all() {
        collect_graph_tags(graph, &mut tags);
    }
    tags
}

fn collect_allocation_tag_counts<P>(
    graph: &Graph<P>,
    locs: &DedupRangeMap<Graph<P>>,
) -> FxHashMap<BorTag, usize> {
    let mut counts = FxHashMap::default();
    collect_graph_tag_counts(graph, &mut counts);
    for (_, graph) in locs.iter_all() {
        collect_graph_tag_counts(graph, &mut counts);
    }
    counts
}

fn collect_graph_provenance_roots<P>(graph: &Graph<P>, tags: &mut FxHashSet<BorTag>) {
    let mut roots: FxHashSet<BorTag> = graph.permissions.keys().copied().collect();
    for children in graph.children.values() {
        for child in children.iter() {
            roots.remove(child);
        }
    }
    tags.extend(roots);
    tags.extend(graph.exposed.iter().copied());
    tags.extend(
        graph
            .protectors
            .iter()
            .filter_map(|(&tag, &protector)| (protector != Protector::None).then_some(tag)),
    );
}

fn collect_allocation_provenance_roots<P>(
    graph: &Graph<P>,
    locs: &DedupRangeMap<Graph<P>>,
) -> FxHashSet<BorTag> {
    let mut tags = FxHashSet::default();
    collect_graph_provenance_roots(graph, &mut tags);
    for (_, graph) in locs.iter_all() {
        collect_graph_provenance_roots(graph, &mut tags);
    }
    tags
}

fn graph_has_tag_record<P>(graph: &Graph<P>, tag: BorTag) -> bool {
    graph.permissions.contains_key(&tag)
        || graph.children.get(&tag).is_some_and(|children| !children.is_empty())
        || graph.protectors.contains_key(&tag)
        || graph.exposed.contains(&tag)
        || graph.used.contains(&tag)
}

fn graph_retained_tags<P>(graph: &Graph<P>, live_tags: &FxHashSet<BorTag>) -> FxHashSet<BorTag> {
    let mut retained = FxHashSet::default();

    for &tag in graph.permissions.keys() {
        if live_tags.contains(&tag) || !graph.parents.contains_key(&tag) {
            retained.insert(tag);
        }
    }

    for (&tag, children) in graph.children.iter() {
        if !children.is_empty() && live_tags.contains(&tag) {
            retained.insert(tag);
        }
    }

    retained.extend(graph.protectors.keys().copied().filter(|tag| live_tags.contains(tag)));
    retained.extend(graph.exposed.iter().copied().filter(|tag| live_tags.contains(tag)));
    retained.extend(graph.used.iter().copied().filter(|tag| live_tags.contains(tag)));

    retained.extend(graph.exposed.iter().copied());
    retained.extend(graph.used.iter().copied());
    retained.extend(
        graph
            .protectors
            .iter()
            .filter_map(|(&tag, &protector)| (protector != Protector::None).then_some(tag)),
    );

    let parents = graph.parents.as_ref();
    let seeds = retained.iter().copied().collect::<Vec<_>>();
    for seed in seeds {
        let mut current = seed;
        while let Some(parent) = parents.get(&current).copied() {
            if !retained.insert(parent) {
                break;
            }
            current = parent;
        }
    }
    retained
}

#[derive(Clone, Copy, Debug)]
pub struct TagSetView<'a>(&'a FxHashSet<BorTag>);

impl<'a> TagSetView<'a> {
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl<'a> IntoIterator for TagSetView<'a> {
    type Item = BorTag;
    type IntoIter = std::iter::Copied<std::collections::hash_set::Iter<'a, BorTag>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().copied()
    }
}

impl PartialEq<FxHashSet<BorTag>> for TagSetView<'_> {
    fn eq(&self, other: &FxHashSet<BorTag>) -> bool {
        self.0 == other
    }
}

impl<P: Clone + Eq> AllocationState<P> {
    fn with_parts(graph: Graph<P>, locs: DedupRangeMap<Graph<P>>) -> Self {
        let tag_counts = collect_allocation_tag_counts(&graph, &locs);
        let tags = tag_counts.keys().copied().collect();
        Self {
            graph,
            locs,
            tags: Rc::new(tags),
            tag_counts: Rc::new(tag_counts),
            merged_graph_cache: RefCell::new(FxHashMap::default()),
            merged_default_graph_cache: RefCell::new(None),
            merged_graph_index_cache: RefCell::new(FxHashMap::default()),
            merged_graph_shape_index_cache: RefCell::new(FxHashMap::default()),
            merged_default_graph_index_cache: RefCell::new(None),
        }
    }

    fn preserved_merged_graph_caches(
        &self,
        graph_deltas: &DedupRangeMap<GraphDelta<P>>,
        alloc_graph_delta: &GraphDelta<P>,
    ) -> (
        FxHashMap<u64, Rc<Graph<P>>>,
        Option<Rc<Graph<P>>>,
        FxHashMap<u64, Rc<GraphQueryIndex>>,
        Option<Rc<GraphQueryIndex>>,
    ) {
        let alloc_graph_changed = !alloc_graph_delta.is_empty();
        let alloc_graph_topology_changed = alloc_graph_delta.affects_topology(&self.graph);

        let graph_delta_size = graph_deltas.size().bytes();
        let mut merged_graph_cache = FxHashMap::default();
        if !alloc_graph_changed {
            for (&offset, graph) in self.merged_graph_cache.borrow().iter() {
                let location_changed = offset < graph_delta_size
                    && graph_deltas
                        .iter(Size::from_bytes(offset), Size::from_bytes(1))
                        .any(|(_, delta)| !delta.is_empty());
                if !location_changed {
                    merged_graph_cache.insert(offset, Rc::clone(graph));
                }
            }
        }
        let mut merged_graph_index_cache = FxHashMap::default();
        if !alloc_graph_topology_changed {
            for (&offset, index) in self.merged_graph_index_cache.borrow().iter() {
                let location_topology_changed = offset < graph_delta_size
                    && graph_deltas.iter(Size::from_bytes(offset), Size::from_bytes(1)).any(
                        |(range, delta)| {
                            if delta.is_empty() {
                                return false;
                            }
                            let start = Size::from_bytes(range.start);
                            let raw_old_graph = self
                                .locs
                                .iter(start, Size::from_bytes(1))
                                .next()
                                .map(|(_, graph)| graph)
                                .expect("missing old graph segment");
                            delta.affects_topology_with_defaults(raw_old_graph, &self.graph)
                        },
                    );
                if !location_topology_changed {
                    merged_graph_index_cache.insert(offset, Rc::clone(index));
                }
            }
        }
        let merged_default_graph_cache = if alloc_graph_changed {
            None
        } else {
            self.merged_default_graph_cache.borrow().clone()
        };
        let merged_default_graph_index_cache = if alloc_graph_topology_changed {
            None
        } else {
            self.merged_default_graph_index_cache.borrow().clone()
        };
        (
            merged_graph_cache,
            merged_default_graph_cache,
            merged_graph_index_cache,
            merged_default_graph_index_cache,
        )
    }

    fn with_scoped_output(base: &Self, output: ScopedConjoinOutput<P>) -> Self {
        let ScopedConjoinOutput { graphs, alloc_graph, graph_deltas, alloc_graph_delta, .. } =
            output;
        if graphs.is_none() && alloc_graph.is_none() {
            return base.clone();
        }
        let (
            merged_graph_cache,
            merged_default_graph_cache,
            merged_graph_index_cache,
            merged_default_graph_index_cache,
        ) = base.preserved_merged_graph_caches(&graph_deltas, &alloc_graph_delta);
        let mut state = Self {
            graph: alloc_graph.unwrap_or_else(|| base.graph.clone()),
            locs: graphs.unwrap_or_else(|| base.locs.clone()),
            tags: Rc::clone(&base.tags),
            tag_counts: Rc::clone(&base.tag_counts),
            merged_graph_cache: RefCell::new(merged_graph_cache),
            merged_default_graph_cache: RefCell::new(merged_default_graph_cache),
            merged_graph_index_cache: RefCell::new(merged_graph_index_cache),
            merged_graph_shape_index_cache: RefCell::new(FxHashMap::default()),
            merged_default_graph_index_cache: RefCell::new(merged_default_graph_index_cache),
        };
        state.apply_delta_to_tag_counts(&base.graph, &alloc_graph_delta);
        for (range, delta) in graph_deltas.iter_all() {
            if delta.is_empty() {
                continue;
            }
            let start = Size::from_bytes(range.start);
            let size = Size::from_bytes(range.end.saturating_sub(range.start));
            for (_, old_graph) in base.locs.iter(start, size) {
                state.apply_delta_to_tag_counts(old_graph, delta);
            }
        }
        state
    }

    pub fn apply_graph_delta_in_place_unchecked(
        &mut self,
        range: AllocRange,
        delta: &GraphDelta<P>,
    ) -> bool {
        if delta.is_empty() || range.size == Size::ZERO {
            return false;
        }

        let mut adjustments = Vec::new();
        let mut changed = false;
        let mut topology_changed = false;
        let default_graph = &self.graph;
        for (_, raw_graph) in self.locs.iter_mut_no_merge(range.start, range.size) {
            let normalized = delta.without_noops_with_defaults(raw_graph, default_graph);
            if normalized.is_empty() {
                continue;
            }
            topology_changed |= normalized.affects_topology_with_defaults(raw_graph, default_graph);
            collect_tag_presence_adjustments(raw_graph, &normalized, &mut adjustments);
            normalized.apply_to(raw_graph);
            changed = true;
        }

        if changed {
            for (tag, old_present, new_present) in adjustments {
                self.adjust_tag_presence(tag, old_present, new_present);
            }
            HARNESS_RUNTIME_COUNTERS.range_map_merges.fetch_add(1, Ordering::Relaxed);
            self.locs.merge_adjacent_thorough_by(Graph::shares_all_storage_with);
            self.clear_location_merged_graph_value_cache();
            if topology_changed {
                self.clear_location_merged_graph_index_cache();
            }
        }
        changed
    }

    pub fn apply_alloc_graph_delta_in_place_unchecked(&mut self, delta: &GraphDelta<P>) -> bool {
        let normalized = delta.without_noops(&self.graph);
        if normalized.is_empty() {
            return false;
        }
        let topology_changed = normalized.affects_topology(&self.graph);
        let mut adjustments = Vec::new();
        collect_tag_presence_adjustments(&self.graph, &normalized, &mut adjustments);
        normalized.apply_to(&mut self.graph);
        for (tag, old_present, new_present) in adjustments {
            self.adjust_tag_presence(tag, old_present, new_present);
        }
        self.clear_merged_graph_value_cache();
        if topology_changed {
            self.clear_merged_graph_index_cache();
        }
        true
    }

    fn apply_delta_to_tag_counts(&mut self, old_graph: &Graph<P>, delta: &GraphDelta<P>) {
        for (&tag, perm) in &delta.permissions {
            self.adjust_tag_presence(tag, old_graph.permissions.contains_key(&tag), perm.is_some());
        }
        for (&tag, children) in &delta.children {
            self.adjust_tag_presence(
                tag,
                old_graph.children.get(&tag).is_some_and(|children| !children.is_empty()),
                !children.is_empty(),
            );
        }
        for (&tag, &protector) in &delta.protectors {
            self.adjust_tag_presence(
                tag,
                old_graph.protectors.contains_key(&tag),
                protector != Protector::None,
            );
        }
        for (&tag, &exposed) in &delta.exposed {
            self.adjust_tag_presence(tag, old_graph.exposed.contains(&tag), exposed);
        }
        for (&tag, &used) in &delta.used {
            self.adjust_tag_presence(tag, old_graph.used.contains(&tag), used);
        }
    }

    fn adjust_tag_presence(&mut self, tag: BorTag, old_present: bool, new_present: bool) {
        match (old_present, new_present) {
            (false, true) => {
                self.increment_tag_count(tag, 1);
            }
            (true, false) => {
                let tag_counts = Rc::make_mut(&mut self.tag_counts);
                if let Some(count) = tag_counts.get_mut(&tag) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        tag_counts.remove(&tag);
                        Rc::make_mut(&mut self.tags).remove(&tag);
                    }
                }
            }
            _ => {}
        }
    }

    fn increment_tag_count(&mut self, tag: BorTag, amount: usize) {
        if amount == 0 {
            return;
        }
        *Rc::make_mut(&mut self.tag_counts).entry(tag).or_default() += amount;
        Rc::make_mut(&mut self.tags).insert(tag);
    }

    fn rebuild_tag_index(&mut self) {
        let tag_counts = collect_allocation_tag_counts(&self.graph, &self.locs);
        let tags = tag_counts.keys().copied().collect();
        self.tag_counts = Rc::new(tag_counts);
        self.tags = Rc::new(tags);
    }
}

fn collect_tag_presence_adjustments<P>(
    old_graph: &Graph<P>,
    delta: &GraphDelta<P>,
    out: &mut Vec<(BorTag, bool, bool)>,
) {
    for (&tag, perm) in &delta.permissions {
        out.push((tag, old_graph.permissions.contains_key(&tag), perm.is_some()));
    }
    for (&tag, children) in &delta.children {
        out.push((
            tag,
            old_graph.children.get(&tag).is_some_and(|children| !children.is_empty()),
            !children.is_empty(),
        ));
    }
    for (&tag, &protector) in &delta.protectors {
        out.push((tag, old_graph.protectors.contains_key(&tag), protector != Protector::None));
    }
    for (&tag, &exposed) in &delta.exposed {
        out.push((tag, old_graph.exposed.contains(&tag), exposed));
    }
    for (&tag, &used) in &delta.used {
        out.push((tag, old_graph.used.contains(&tag), used));
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ScopedGraphView<'a, P> {
    state: &'a AllocationState<P>,
}

impl<'a, P: Clone + Eq> ScopedGraphView<'a, P> {
    pub fn new(state: &'a AllocationState<P>) -> Self {
        Self { state }
    }

    pub fn graph_at(&self, offset: u64) -> MergedGraphView<'a, P> {
        self.state.merged_graph_view_at(Size::from_bytes(offset))
    }
}

#[derive(Clone, Debug)]
pub struct HarnessState<P> {
    pub alloc_graphs: FxHashMap<AllocId, AllocationState<P>>,
    pub tag_alloc: FxHashMap<BorTag, AllocId>,
    pub tag_canon: CanonicalTagMap,
}

impl<P> Default for HarnessState<P> {
    fn default() -> Self {
        Self {
            alloc_graphs: FxHashMap::default(),
            tag_alloc: FxHashMap::default(),
            tag_canon: FxHashMap::default(),
        }
    }
}

impl<P: Clone + Eq> HarnessState<P> {
    pub fn new_allocation(&mut self, alloc_id: AllocId, size: Size) {
        self.alloc_graphs.insert(alloc_id, AllocationState::new(size));
    }

    pub fn allocation(&self, alloc_id: AllocId) -> Option<&AllocationState<P>> {
        self.alloc_graphs.get(&alloc_id)
    }

    pub fn allocation_mut(&mut self, alloc_id: AllocId) -> Option<&mut AllocationState<P>> {
        self.alloc_graphs.get_mut(&alloc_id)
    }

    pub fn alloc_graph_at(&self, alloc_id: AllocId) -> Option<&Graph<P>> {
        self.alloc_graphs.get(&alloc_id).map(|state| &state.graph)
    }

    pub fn raw_graph_at(&self, alloc_id: AllocId, offset: Size) -> Option<&Graph<P>> {
        self.alloc_graphs
            .get(&alloc_id)
            .and_then(|state| state.locs.iter(offset, Size::from_bytes(1)).next().map(|(_, g)| g))
    }

    pub fn graph_at(&self, alloc_id: AllocId, offset: Size) -> Option<Graph<P>> {
        let state = self.alloc_graphs.get(&alloc_id)?;
        let raw = state.locs.iter(offset, Size::from_bytes(1)).next()?.1;
        Some(raw.merged_with_defaults(&state.graph))
    }

    pub fn resolve_tag(&self, mut tag: BorTag) -> BorTag {
        while let Some(&next) = self.tag_canon.get(&tag) {
            if next == tag {
                break;
            }
            tag = next;
        }
        tag
    }

    pub fn tag_alloc_of(&self, tag: BorTag) -> Option<AllocId> {
        self.tag_alloc.get(&tag).copied()
    }

    pub fn tag_locs(&self, tag: BorTag) -> Vec<std::ops::Range<u64>> {
        let Some(alloc_id) = self.tag_alloc_of(tag) else {
            return Vec::new();
        };
        self.alloc_graphs
            .get(&alloc_id)
            .map(|state| {
                state
                    .locs
                    .iter_all()
                    .filter_map(|(range, graph)| graph.in_graph(tag).then_some(range))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn source_alloc_for_access(
        &self,
        loc_alloc: Option<AllocId>,
        tag: Option<BorTag>,
        alloc_hint: Option<AllocId>,
    ) -> Option<AllocId> {
        alloc_hint.or_else(|| tag.and_then(|tag| self.tag_alloc_of(tag))).or(loc_alloc)
    }

    pub fn source_alloc_for_retag(
        &self,
        loc_alloc: Option<AllocId>,
        tag_old: Option<BorTag>,
        alloc_hint: Option<AllocId>,
    ) -> Option<AllocId> {
        alloc_hint.or_else(|| tag_old.and_then(|tag| self.tag_alloc_of(tag))).or(loc_alloc)
    }
}

fn alloc_range_from_range(range: &std::ops::Range<u64>) -> AllocRange {
    AllocRange {
        start: Size::from_bytes(range.start),
        size: Size::from_bytes(range.end - range.start),
    }
}

fn range_in_scope(range: AllocRange, scope: AllocRange) -> bool {
    let range_start = range.start.bytes();
    let range_end = range.start.bytes() + range.size.bytes();
    let scope_start = scope.start.bytes();
    let scope_end = scope.start.bytes() + scope.size.bytes();
    range_start >= scope_start && range_end <= scope_end
}

fn insert_or_agree<K, V>(
    map: &mut FxHashMap<K, V>,
    key: K,
    value: V,
    err: ConjoinError,
) -> Result<(), ConjoinError>
where
    K: Eq + std::hash::Hash,
    V: Eq,
{
    if let Some(existing) = map.get(&key) {
        if existing == &value {
            return Ok(());
        }
        return Err(err);
    }
    map.insert(key, value);
    Ok(())
}

fn merge_canon_delta(
    into: &mut CanonicalTagDelta,
    other: &CanonicalTagDelta,
) -> Result<(), ConjoinError> {
    for (&tag, &target) in other {
        insert_or_agree(into, tag, target, ConjoinError::CanonicalTagConflict { tag })?;
    }
    Ok(())
}

fn merge_canon_delta_unchecked(into: &mut CanonicalTagDelta, other: &CanonicalTagDelta) {
    for (&tag, &target) in other {
        into.insert(tag, target);
    }
}

fn normalize_canon_delta<C: CanonicalTagLookup + ?Sized>(
    old_tag_canon: &C,
    delta: &CanonicalTagDelta,
) -> CanonicalTagDelta {
    delta
        .iter()
        .filter_map(|(&tag, &target)| {
            let old = old_tag_canon.canon_get(tag);
            (old != target).then_some((tag, target))
        })
        .collect()
}

fn apply_canon_delta_to_global(global: &mut GlobalStateInner, delta: &CanonicalTagDelta) {
    for (&tag, &target) in delta {
        match target {
            Some(target) => {
                global.harness_set_tag_canon(tag, target);
            }
            None => {
                global.harness_remove_tag_canon(tag);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum GeneratedValue {
    Bool(bool),
    Int(i64),
    Str(String),
    None,
}

#[derive(Clone, Copy, Debug)]
pub enum GeneratedBinaryOp {
    And,
    Or,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    Add,
    Sub,
    Union,
    Intersect,
    Diff,
}

pub fn generated_not(value: GeneratedValue) -> GeneratedValue {
    match value {
        GeneratedValue::Bool(v) => GeneratedValue::Bool(!v),
        _ => GeneratedValue::None,
    }
}

pub fn generated_neg(value: GeneratedValue) -> GeneratedValue {
    match value {
        GeneratedValue::Int(v) => GeneratedValue::Int(-v),
        _ => GeneratedValue::None,
    }
}

pub fn generated_binop(
    left: GeneratedValue,
    op: GeneratedBinaryOp,
    right: GeneratedValue,
) -> GeneratedValue {
    match (left, op, right) {
        (GeneratedValue::Bool(l), GeneratedBinaryOp::And, GeneratedValue::Bool(r)) =>
            GeneratedValue::Bool(l && r),
        (GeneratedValue::Bool(l), GeneratedBinaryOp::Or, GeneratedValue::Bool(r)) =>
            GeneratedValue::Bool(l || r),
        (GeneratedValue::Int(l), GeneratedBinaryOp::Eq, GeneratedValue::Int(r)) =>
            GeneratedValue::Bool(l == r),
        (GeneratedValue::Int(l), GeneratedBinaryOp::Ne, GeneratedValue::Int(r)) =>
            GeneratedValue::Bool(l != r),
        (GeneratedValue::Bool(l), GeneratedBinaryOp::Eq, GeneratedValue::Bool(r)) =>
            GeneratedValue::Bool(l == r),
        (GeneratedValue::Bool(l), GeneratedBinaryOp::Ne, GeneratedValue::Bool(r)) =>
            GeneratedValue::Bool(l != r),
        _ => GeneratedValue::None,
    }
}

pub fn generated_truthy(value: GeneratedValue) -> bool {
    matches!(value, GeneratedValue::Bool(true))
}

pub fn generated_field(_value: GeneratedValue, _field: &str) -> GeneratedValue {
    GeneratedValue::None
}

pub fn generated_index(_value: GeneratedValue, _index: GeneratedValue) -> GeneratedValue {
    GeneratedValue::None
}

pub fn generated_set(_values: Vec<GeneratedValue>) -> GeneratedValue {
    GeneratedValue::None
}

pub fn generated_set_comprehension<F>(_source: GeneratedValue, _f: F) -> GeneratedValue
where
    F: FnMut(GeneratedValue) -> GeneratedValue,
{
    GeneratedValue::None
}

pub fn generated_exists<F>(_source: GeneratedValue, _f: F) -> GeneratedValue
where
    F: FnMut(GeneratedValue) -> GeneratedValue,
{
    GeneratedValue::Bool(false)
}

pub fn generated_choose<F>(_source: GeneratedValue, _f: F) -> GeneratedValue
where
    F: FnMut(GeneratedValue) -> GeneratedValue,
{
    GeneratedValue::None
}

pub trait IntoGeneratedSetItem<T> {
    fn into_generated_set_item(self) -> Option<T>;
}

impl<T> IntoGeneratedSetItem<T> for T {
    fn into_generated_set_item(self) -> Option<T> {
        Some(self)
    }
}

impl<T> IntoGeneratedSetItem<T> for Option<T> {
    fn into_generated_set_item(self) -> Option<T> {
        self
    }
}

pub trait GeneratedContains<L> {
    fn generated_contains(&self, left: L) -> bool;
}

impl<T: Eq + std::hash::Hash> GeneratedContains<T> for FxHashSet<T> {
    fn generated_contains(&self, left: T) -> bool {
        self.contains(&left)
    }
}

impl<L, R> GeneratedContains<L> for &R
where
    R: GeneratedContains<L> + ?Sized,
{
    fn generated_contains(&self, left: L) -> bool {
        (*self).generated_contains(left)
    }
}

impl<T: Eq + std::hash::Hash> GeneratedContains<Option<T>> for FxHashSet<T> {
    fn generated_contains(&self, left: Option<T>) -> bool {
        left.is_some_and(|left| self.contains(&left))
    }
}

impl<T: Eq + std::hash::Hash> GeneratedContains<T> for FxHashSet<Option<T>> {
    fn generated_contains(&self, left: T) -> bool {
        self.contains(&Some(left))
    }
}

pub fn generated_in<L, R>(left: L, right: &R) -> bool
where
    R: GeneratedContains<L>,
{
    right.generated_contains(left)
}

pub fn generated_set_union<T, U>(left: FxHashSet<T>, right: FxHashSet<U>) -> FxHashSet<T>
where
    T: Eq + std::hash::Hash,
    U: IntoGeneratedSetItem<T>,
{
    let mut out = left;
    out.extend(right.into_iter().filter_map(IntoGeneratedSetItem::into_generated_set_item));
    out
}

pub fn generated_set_intersect<T: Eq + std::hash::Hash + Clone>(
    mut left: FxHashSet<T>,
    right: &FxHashSet<T>,
) -> FxHashSet<T> {
    left.retain(|item| right.contains(item));
    left
}

pub fn generated_set_diff<T: Eq + std::hash::Hash>(
    mut left: FxHashSet<T>,
    right: &FxHashSet<T>,
) -> FxHashSet<T> {
    left.retain(|item| !right.contains(item));
    left
}

pub trait IntoTagCanonTarget {
    fn into_tag_canon_target(self) -> Option<BorTag>;
}

impl IntoTagCanonTarget for BorTag {
    fn into_tag_canon_target(self) -> Option<BorTag> {
        Some(self)
    }
}

impl IntoTagCanonTarget for Option<BorTag> {
    fn into_tag_canon_target(self) -> Option<BorTag> {
        self
    }
}

pub trait IntoPermissionValue<P> {
    fn into_permission_value(self) -> P;
}

impl<P> IntoPermissionValue<P> for P {
    fn into_permission_value(self) -> P {
        self
    }
}

impl<P> IntoPermissionValue<P> for Option<P> {
    fn into_permission_value(self) -> P {
        self.expect("permission update value must be present")
    }
}

pub trait IntoMaybeTag {
    fn into_maybe_tag(self) -> Option<BorTag>;
}

impl IntoMaybeTag for BorTag {
    fn into_maybe_tag(self) -> Option<BorTag> {
        Some(self)
    }
}

impl IntoMaybeTag for Option<BorTag> {
    fn into_maybe_tag(self) -> Option<BorTag> {
        self
    }
}

pub fn builtin_in_graph<G: GraphRead + ?Sized>(graph: &G, tag: Option<BorTag>) -> bool {
    tag.is_some_and(|tag| graph.in_graph(tag))
}

pub fn builtin_perm<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> Option<G::Permission> {
    tag.and_then(|tag| graph.permission(tag))
}

pub fn builtin_protector<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> Option<Protector> {
    tag.and_then(|tag| {
        match graph.protector_value(tag) {
            Protector::None => None,
            protector => Some(protector),
        }
    })
}

pub fn builtin_exposed<G: GraphRead + ?Sized>(graph: &G, tag: Option<BorTag>) -> bool {
    tag.is_some_and(|tag| graph.is_exposed_tag(tag))
}

pub fn builtin_used<G: GraphRead + ?Sized>(graph: &G, tag: Option<BorTag>) -> bool {
    tag.is_some_and(|tag| graph.is_used_tag(tag))
}

pub fn builtin_children<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.children_set(tag)).unwrap_or_default()
}

pub fn builtin_tag_set(tag: Option<BorTag>) -> FxHashSet<BorTag> {
    tag.into_iter().collect()
}

pub fn builtin_same_tree<G: GraphRead + ?Sized>(
    graph: &G,
    left: Option<BorTag>,
    right: Option<BorTag>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => graph.same_tree_in_graph(left, right),
        _ => false,
    }
}

pub fn builtin_root<G: GraphRead + ?Sized>(graph: &G, tag: Option<BorTag>) -> Option<BorTag> {
    tag.and_then(|tag| graph.root_of(tag))
}

pub fn builtin_tag_lt(left: Option<BorTag>, right: Option<BorTag>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left < right,
        _ => false,
    }
}

pub fn builtin_get_leaves<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.get_leaves_in_graph(tag)).unwrap_or_default()
}

pub fn builtin_graph_tags<G: GraphRead + ?Sized>(graph: &G) -> FxHashSet<BorTag> {
    let tags = graph.tags_set();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_graph_tag_iter<G: GraphRead + ?Sized>(graph: &G) -> impl Iterator<Item = BorTag> {
    graph.tag_iter()
}

pub fn builtin_exposed_tags<G: GraphRead + ?Sized>(graph: &G) -> FxHashSet<BorTag> {
    let tags = graph.exposed_tags_in_graph();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_exposed_tag_iter<G: GraphRead + ?Sized>(graph: &G) -> impl Iterator<Item = BorTag> {
    graph.tag_iter().filter(|tag| graph.is_exposed_tag(*tag))
}

pub fn builtin_local_targets<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.local_targets(tag)).unwrap_or_default()
}

pub fn builtin_foreign_targets<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    let tags = tag.map(|tag| graph.foreign_targets(tag)).unwrap_or_default();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_non_local_targets<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    let tags = tag.map(|tag| graph.non_local_targets(tag)).unwrap_or_default();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_tree_targets<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    let tags = tag.map(|tag| graph.tree_targets(tag)).unwrap_or_default();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_descendant_targets<G: GraphRead + ?Sized>(
    graph: &G,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    let tags = tag.map(|tag| graph.descendant_targets(tag)).unwrap_or_default();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_tags_with_protector_fid<G: GraphRead + ?Sized>(
    graph: &G,
    fid: u64,
) -> FxHashSet<BorTag> {
    let tags = graph.tags_with_protector_fid(fid);
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_tags_with_permission_outside_local<G: GraphRead + ?Sized>(
    graph: &G,
    source: Option<BorTag>,
    permission: &G::Permission,
) -> FxHashSet<BorTag> {
    let tags = graph.tags_with_permission_outside_local(source, permission);
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_nonlocal_permission_conflict_targets<G: GraphRead + ?Sized>(
    graph: &G,
    source: Option<BorTag>,
    permission: &G::Permission,
) -> FxHashSet<BorTag> {
    let tags = graph.nonlocal_permission_conflict_targets(source, permission);
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, tags.len());
    tags
}

pub fn builtin_has_non_local_ancestor_with_permission_not<G: GraphRead + ?Sized>(
    graph: &G,
    source: Option<BorTag>,
    target: Option<BorTag>,
    permission: &G::Permission,
) -> bool {
    match (source, target) {
        (Some(source), Some(target)) =>
            graph.has_non_local_ancestor_with_permission_not(source, target, permission),
        _ => false,
    }
}

pub fn builtin_is_local<G: GraphRead + ?Sized>(
    graph: &G,
    left: Option<BorTag>,
    right: Option<BorTag>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => graph.is_local_in_tree(left, right),
        _ => false,
    }
}

pub fn builtin_choose_maximal_local_candidate<G, I>(graph: &G, candidates: I) -> Option<BorTag>
where
    G: GraphRead + ?Sized,
    I: IntoIterator<Item = BorTag>,
{
    graph.choose_maximal_local_candidate(candidates)
}

pub fn builtin_is_foreign<G: GraphRead + ?Sized>(
    graph: &G,
    left: Option<BorTag>,
    right: Option<BorTag>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => !graph.is_local_in_tree(left, right),
        _ => false,
    }
}

pub fn builtin_is_protected(protector: Option<Protector>) -> bool {
    protector.is_some()
}

pub fn builtin_has_fid(protector: Option<Protector>, fid: u64) -> bool {
    matches!(protector, Some(Protector::Strong(p)) if p == fid)
        || matches!(protector, Some(Protector::Weak(p)) if p == fid)
}

pub fn builtin_is_strong(protector: Option<Protector>) -> bool {
    matches!(protector, Some(Protector::Strong(_)))
}

pub fn builtin_is_weak(protector: Option<Protector>) -> bool {
    matches!(protector, Some(Protector::Weak(_)))
}

pub fn builtin_resolve_tag(global: &GlobalStateInner, tag: Option<BorTag>) -> Option<BorTag> {
    tag.map(|tag| global.resolve_tag(tag))
}

pub fn builtin_tag_canon_get<T: CanonicalTagLookup>(
    tag_canon: T,
    tag: Option<BorTag>,
) -> Option<BorTag> {
    tag.and_then(|tag| tag_canon.canon_get(tag))
}

pub fn builtin_tag_alloc_of(global: &GlobalStateInner, tag: Option<BorTag>) -> Option<AllocId> {
    tag.and_then(|tag| global.harness_tag_alloc_of(tag))
}

pub fn builtin_tag_locs<P: Clone + Eq>(
    state: &AllocationState<P>,
    alloc: Option<AllocId>,
    global: &GlobalStateInner,
    tag: Option<BorTag>,
) -> FxHashSet<u64> {
    tag.and_then(|tag| global.harness_tag_alloc_of(tag))
        .filter(|alloc_id| alloc == Some(*alloc_id))
        .map(|_| state.locs.iter_all().map(|(range, _)| range.start).collect())
        .unwrap_or_default()
}

pub fn builtin_tag_protector<P: Clone + Eq>(
    state: &AllocationState<P>,
    tag: Option<BorTag>,
) -> Option<Protector> {
    let tag = tag?;
    if let Some(protector) = state.graph.protectors.get(&tag).copied() {
        if protector != Protector::None {
            return Some(protector);
        }
    }
    for (_, graph) in state.locs.iter_all() {
        if let Some(protector) = graph.protectors.get(&tag).copied() {
            if protector != Protector::None {
                return Some(protector);
            }
        }
    }
    None
}

pub fn builtin_tag_permission<P: Clone + Eq>(
    state: &AllocationState<P>,
    tag: Option<BorTag>,
) -> Option<P> {
    let tag = tag?;
    if let Some(permission) = state.graph.permissions.get(&tag).cloned() {
        return Some(permission);
    }
    for (_, graph) in state.locs.iter_all() {
        if let Some(permission) = graph.permissions.get(&tag).cloned() {
            return Some(permission);
        }
    }
    None
}

pub fn builtin_strong(fid: u64) -> Option<Protector> {
    Some(Protector::Strong(fid))
}

pub fn builtin_weak(fid: u64) -> Option<Protector> {
    Some(Protector::Weak(fid))
}

#[path = "harness_generated.rs"]
pub mod generated;

pub type RuntimePermission = generated::Permission;
pub type AllocState = AllocationState<RuntimePermission>;

#[derive(Copy, Clone, Debug)]
pub struct AccessCtx {
    pub alloc_id: AllocId,
    pub access_kind: crate::borrow_tracker::AccessKind,
    pub provenance: ProvenanceExtra,
    pub semantic_tag: Option<BorTag>,
    pub source_is_wildcard: bool,
    pub range: AllocRange,
}

#[derive(Copy, Clone, Debug)]
pub struct RetagCtx {
    pub alloc_id: Option<AllocId>,
    pub parent_provenance: ProvenanceExtra,
    pub semantic_parent_tag: Option<BorTag>,
    pub source_is_wildcard: bool,
    pub new_tag: BorTag,
    pub range: Option<AllocRange>,
    pub im_kind: IMKind,
    pub outside_im_kind: IMKind,
    pub protector: Option<Protector>,
    pub kind: PointerType,
    pub pointee_is_unpin: bool,
    pub retag_is_box: bool,
    pub source_is_raw_ptr: bool,
    pub is_protect_place: bool,
    pub is_zero_sized: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct AllocCtx {
    pub alloc_id: AllocId,
    pub root_tag: BorTag,
    pub alloc_size: Size,
    pub kind: BorrowAllocKind,
}

#[derive(Copy, Clone, Debug)]
pub struct DeallocCtx {
    pub alloc_id: AllocId,
    pub provenance: ProvenanceExtra,
    pub semantic_tag: Option<BorTag>,
    pub source_is_wildcard: bool,
    pub size: Size,
}

#[derive(Copy, Clone, Debug)]
pub struct FnEndCtx {
    pub alloc_id: AllocId,
    pub tag: BorTag,
    pub function_id: u64,
}

#[derive(Copy, Clone, Debug)]
pub struct ExposeCtx {
    pub alloc_id: AllocId,
    pub tag: BorTag,
}

pub type StaticRule<P, Ctx> = fn(&Ctx, &AllocationState<P>, &GlobalStateInner) -> bool;
pub type DualRule<P, Ctx> =
    fn(&Ctx, &AllocationState<P>, &GlobalStateInner) -> Result<DualRuleResult<P>, ConjoinError>;
pub type ScopedRule<P, Ctx> =
    fn(&Ctx, &AllocationState<P>, &GlobalStateInner) -> Result<ScopedRuleResult<P>, ConjoinError>;
pub type ScopedRuleBlock<P, Ctx> = fn(
    &Ctx,
    &AllocationState<P>,
    &GlobalStateInner,
) -> Result<Vec<ScopedRuleResult<P>>, ConjoinError>;
pub type ScopedInPlaceBlock<P, Ctx> = fn(
    &Ctx,
    &mut AllocationState<P>,
    &GlobalStateInner,
) -> Result<ScopedInPlaceResult, ConjoinError>;

pub trait ContextGraphRange {
    fn graph_update_range(&self) -> Option<AllocRange>;
}

impl ContextGraphRange for AccessCtx {
    fn graph_update_range(&self) -> Option<AllocRange> {
        Some(self.range)
    }
}

impl ContextGraphRange for RetagCtx {
    fn graph_update_range(&self) -> Option<AllocRange> {
        self.range
    }
}

impl ContextGraphRange for AllocCtx {
    fn graph_update_range(&self) -> Option<AllocRange> {
        (self.alloc_size != Size::ZERO).then_some(alloc_range(Size::ZERO, self.alloc_size))
    }
}

impl ContextGraphRange for DeallocCtx {
    fn graph_update_range(&self) -> Option<AllocRange> {
        (self.size != Size::ZERO).then_some(alloc_range(Size::ZERO, self.size))
    }
}

impl ContextGraphRange for FnEndCtx {
    fn graph_update_range(&self) -> Option<AllocRange> {
        None
    }
}

impl ContextGraphRange for ExposeCtx {
    fn graph_update_range(&self) -> Option<AllocRange> {
        None
    }
}

fn push_or_merge_graph_range<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    range: AllocRange,
    delta: GraphDelta<P>,
) -> Result<(), ConjoinError> {
    if delta.is_empty() || range.size == Size::ZERO {
        return Ok(());
    }
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.graph_delta_entries, graph_delta_len(&delta));

    if let Some((last_range, last_delta)) = result.graph_ranges.last_mut() {
        if last_range.start == range.start && last_range.size == range.size {
            last_delta.merge_with(&delta, GraphTarget::LocationGraph, Some(range.start.bytes()))?;
            return Ok(());
        }
    }

    result.push_graph_range(range, delta);
    Ok(())
}

fn push_or_merge_graph_range_unchecked<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    range: AllocRange,
    delta: GraphDelta<P>,
) {
    if delta.is_empty() || range.size == Size::ZERO {
        return;
    }
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.graph_delta_entries, graph_delta_len(&delta));

    if let Some((last_range, last_delta)) = result.graph_ranges.last_mut() {
        if last_range.start == range.start && last_range.size == range.size {
            last_delta.merge_unchecked(&delta);
            return;
        }
    }

    result.push_graph_range(range, delta);
}

pub fn push_context_graph_delta<P: Clone + Eq, Ctx: ContextGraphRange>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    delta: GraphDelta<P>,
    _alloc: &AllocationState<P>,
) -> Result<(), ConjoinError> {
    if let Some(range) = ctx.graph_update_range() {
        push_or_merge_graph_range(result, range, delta)?;
    }
    Ok(())
}

pub fn push_context_graph_delta_unchecked<P: Clone + Eq, Ctx: ContextGraphRange>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    delta: GraphDelta<P>,
    _alloc: &AllocationState<P>,
) {
    if let Some(range) = ctx.graph_update_range() {
        push_or_merge_graph_range_unchecked(result, range, delta);
    }
}

pub fn permission_delta_checked_protectors<P, G, I, T, U>(
    result: &mut ScopedRuleResult<P>,
    graph: &G,
    tags: I,
    permission: U,
    target: GraphTarget,
    offset: Option<u64>,
) -> Result<GraphDelta<P>, ConjoinError>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
    I: IntoIterator<Item = T>,
    T: IntoMaybeTag,
    U: Clone + Into<Option<P>>,
{
    let mut delta = GraphDelta::default();
    for tag in tags {
        let tag = tag.into_maybe_tag().expect("graph/tag update key must be concrete");
        if graph.protector_value(tag) != Protector::None {
            result.ub = true;
        }
        delta.set_permission(tag, permission.clone(), target, offset)?;
    }
    Ok(delta)
}

pub fn permission_delta_checked_protectors_unchecked<P, G, I, T, U>(
    result: &mut ScopedRuleResult<P>,
    graph: &G,
    tags: I,
    permission: U,
    _target: GraphTarget,
    _offset: Option<u64>,
) -> GraphDelta<P>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
    I: IntoIterator<Item = T>,
    T: IntoMaybeTag,
    U: Clone + Into<Option<P>>,
{
    let mut delta = GraphDelta::default();
    for tag in tags {
        let tag = tag.into_maybe_tag().expect("graph/tag update key must be concrete");
        if graph.protector_value(tag) != Protector::None {
            result.ub = true;
        }
        delta.set_permission_unchecked(tag, permission.clone());
    }
    delta
}

pub fn push_removed_tags_graph_delta<P, Ctx, G>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    graph: &G,
    removals: &FxHashSet<BorTag>,
    state: &AllocationState<P>,
) -> Result<(), ConjoinError>
where
    P: Clone + Eq,
    Ctx: ContextGraphRange,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta = removed_tags_graph_delta(graph, removals)?;
    push_context_graph_delta(result, ctx, delta, state)
}

pub fn push_removed_tags_graph_delta_unchecked<P, Ctx, G>(
    result: &mut ScopedRuleResult<P>,
    ctx: &Ctx,
    graph: &G,
    removals: &FxHashSet<BorTag>,
    state: &AllocationState<P>,
) where
    P: Clone + Eq,
    Ctx: ContextGraphRange,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta = removed_tags_graph_delta_unchecked(graph, removals);
    push_context_graph_delta_unchecked(result, ctx, delta, state)
}

pub fn push_removed_tags_graph_range_delta<P, G>(
    result: &mut ScopedRuleResult<P>,
    range: std::ops::Range<u64>,
    graph: &G,
    removals: &FxHashSet<BorTag>,
) -> Result<(), ConjoinError>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta = removed_tags_graph_delta(graph, removals)?;
    push_graph_range_delta(result, range, delta)
}

pub fn push_removed_tags_graph_range_delta_unchecked<P, G>(
    result: &mut ScopedRuleResult<P>,
    range: std::ops::Range<u64>,
    graph: &G,
    removals: &FxHashSet<BorTag>,
) where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
{
    let delta = removed_tags_graph_delta_unchecked(graph, removals);
    push_graph_range_delta_unchecked(result, range, delta)
}

fn removed_tags_graph_delta<P, G>(
    graph: &G,
    removals: &FxHashSet<BorTag>,
) -> Result<GraphDelta<P>, ConjoinError>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
{
    if removals.is_empty() {
        return Ok(GraphDelta::default());
    }

    let mut delta = GraphDelta::default();
    for &tag in removals {
        if graph.permission(tag).is_some() {
            delta.set_permission(tag, None, GraphTarget::LocationGraph, None)?;
        }
        if !graph.children_is_empty(tag) {
            delta.set_children(
                tag,
                FxHashSet::<BorTag>::default(),
                GraphTarget::LocationGraph,
                None,
            )?;
        }
        if graph.protector_value(tag) != Protector::None {
            delta.set_protector(tag, Protector::None, GraphTarget::LocationGraph, None)?;
        }
        if graph.is_exposed_tag(tag) {
            delta.set_exposed(tag, false, GraphTarget::LocationGraph, None)?;
        }
        if graph.is_used_tag(tag) {
            delta.set_used(tag, false, GraphTarget::LocationGraph, None)?;
        }
    }

    for tag in graph.children_parent_tags_set() {
        if removals.contains(&tag) || !graph.children_contains_any(tag, removals) {
            continue;
        }
        let children = graph.children_set(tag);
        let pruned = children
            .iter()
            .copied()
            .filter(|child| !removals.contains(child))
            .collect::<FxHashSet<_>>();
        if pruned != children {
            delta.set_children(tag, pruned, GraphTarget::LocationGraph, None)?;
        }
    }

    Ok(delta)
}

fn removed_tags_graph_delta_unchecked<P, G>(
    graph: &G,
    removals: &FxHashSet<BorTag>,
) -> GraphDelta<P>
where
    P: Clone + Eq,
    G: GraphRead<Permission = P> + ?Sized,
{
    if removals.is_empty() {
        return GraphDelta::default();
    }

    let mut delta = GraphDelta::default();
    for &tag in removals {
        if graph.permission(tag).is_some() {
            delta.set_permission_unchecked(tag, None);
        }
        if !graph.children_is_empty(tag) {
            delta.set_children_unchecked(tag, FxHashSet::<BorTag>::default());
        }
        if graph.protector_value(tag) != Protector::None {
            delta.set_protector_unchecked(tag, Protector::None);
        }
        if graph.is_exposed_tag(tag) {
            delta.set_exposed_unchecked(tag, false);
        }
        if graph.is_used_tag(tag) {
            delta.set_used_unchecked(tag, false);
        }
    }

    for tag in graph.children_parent_tags_set() {
        if removals.contains(&tag) || !graph.children_contains_any(tag, removals) {
            continue;
        }
        let children = graph.children_set(tag);
        let pruned = children
            .iter()
            .copied()
            .filter(|child| !removals.contains(child))
            .collect::<FxHashSet<_>>();
        if pruned != children {
            delta.set_children_unchecked(tag, pruned);
        }
    }

    delta
}

pub trait IntoLocationOffset {
    fn into_offset_bytes(self) -> u64;
}

impl IntoLocationOffset for u64 {
    fn into_offset_bytes(self) -> u64 {
        self
    }
}

impl IntoLocationOffset for Size {
    fn into_offset_bytes(self) -> u64 {
        self.bytes()
    }
}

pub fn push_single_graph_delta<P: Clone + Eq, L: IntoLocationOffset>(
    result: &mut ScopedRuleResult<P>,
    loc: L,
    delta: GraphDelta<P>,
) -> Result<(), ConjoinError> {
    push_or_merge_graph_range(
        result,
        alloc_range(Size::from_bytes(loc.into_offset_bytes()), Size::from_bytes(1)),
        delta,
    )
}

pub fn push_graph_range_delta<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    range: std::ops::Range<u64>,
    delta: GraphDelta<P>,
) -> Result<(), ConjoinError> {
    let size = range.end.saturating_sub(range.start);
    if !delta.is_empty() && size != 0 {
        push_or_merge_graph_range(
            result,
            alloc_range(Size::from_bytes(range.start), Size::from_bytes(size)),
            delta,
        )?;
    }
    Ok(())
}

pub fn push_graph_range_delta_unchecked<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    range: std::ops::Range<u64>,
    delta: GraphDelta<P>,
) {
    let size = range.end.saturating_sub(range.start);
    if !delta.is_empty() && size != 0 {
        push_or_merge_graph_range_unchecked(
            result,
            alloc_range(Size::from_bytes(range.start), Size::from_bytes(size)),
            delta,
        );
    }
}

pub fn push_fn_end_location_protector_clear_for_tag<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    state: &AllocationState<P>,
    tag: BorTag,
    function_id: u64,
) -> Result<(), ConjoinError> {
    for (range, graph) in state.locs.iter_all() {
        let Some(protector) = graph.protectors.get(&tag).copied() else {
            continue;
        };
        if !builtin_has_fid(Some(protector), function_id) {
            continue;
        }
        let mut delta = GraphDelta::default();
        delta.set_protector(tag, Protector::None, GraphTarget::LocationGraph, None)?;
        push_graph_range_delta(result, range, delta)?;
    }
    Ok(())
}

pub fn push_fn_end_location_protector_clear_for_tag_unchecked<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    state: &AllocationState<P>,
    tag: BorTag,
    function_id: u64,
) {
    for (range, graph) in state.locs.iter_all() {
        let Some(protector) = graph.protectors.get(&tag).copied() else {
            continue;
        };
        if !builtin_has_fid(Some(protector), function_id) {
            continue;
        }
        let mut delta = GraphDelta::default();
        delta.set_protector_unchecked(tag, Protector::None);
        push_graph_range_delta_unchecked(result, range, delta);
    }
}

pub fn push_fn_end_alloc_protector_clear_for_tag<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    state: &AllocationState<P>,
    tag: BorTag,
    function_id: u64,
) -> Result<(), ConjoinError> {
    let protector = state.graph.protector(tag);
    if builtin_has_fid(Some(protector), function_id) {
        result.alloc_graph.set_protector(
            tag,
            Protector::None,
            GraphTarget::AllocationGraph,
            None,
        )?;
    }
    Ok(())
}

pub fn push_fn_end_alloc_protector_clear_for_tag_unchecked<P: Clone + Eq>(
    result: &mut ScopedRuleResult<P>,
    state: &AllocationState<P>,
    tag: BorTag,
    function_id: u64,
) {
    let protector = state.graph.protector(tag);
    if builtin_has_fid(Some(protector), function_id) {
        result.alloc_graph.set_protector_unchecked(tag, Protector::None);
    }
}

impl AllocationState<RuntimePermission> {
    pub fn new_allocation(
        id: AllocId,
        size: Size,
        state: &mut GlobalStateInner,
        kind: MemoryKind,
        machine: &MiriMachine<'_>,
    ) -> Self {
        let root = state.root_ptr_tag(id, machine);
        let mut alloc = Self::new(size);
        let ctx = AllocCtx { alloc_id: id, root_tag: root, alloc_size: size, kind: kind.into() };
        let static_ok = generated::ALLOC_STATIC.iter().all(|rule| rule(&ctx, &alloc, state));
        assert!(static_ok, "borrow harness alloc static rules rejected allocation creation");
        let scope = alloc_range(Size::ZERO, size);
        if !generated::ALLOC_EFFECT.is_empty() {
            let effect = conjoin_scoped_phase(
                &alloc,
                &ctx,
                scope,
                state,
                generated::ALLOC_EFFECT,
                generated::ALLOC_EFFECT_BLOCK,
            );
            assert!(!effect.ub, "borrow harness alloc effect rules raised UB");
            if effect.tag_canon_changed {
                apply_canon_delta_to_global(state, &effect.tag_canon);
            }
            if scoped_output_changes_allocation(&effect) {
                alloc = allocation_from_scoped(&alloc, effect);
            }
        }
        let creation = conjoin_scoped_phase(
            &alloc,
            &ctx,
            scope,
            state,
            generated::ALLOC_CREATION,
            generated::ALLOC_CREATION_BLOCK,
        );
        assert!(!creation.ub, "borrow harness alloc creation rules raised UB");
        if creation.tag_canon_changed {
            apply_canon_delta_to_global(state, &creation.tag_canon);
        }
        if scoped_output_changes_allocation(&creation) {
            alloc = allocation_from_scoped(&alloc, creation);
        }
        state.harness_record_tag_alloc(root, id);
        state.harness_set_tag_canon(root, root);
        alloc
    }

    pub fn before_memory_read<'tcx>(
        &mut self,
        alloc_id: AllocId,
        tag: ProvenanceExtra,
        range: AllocRange,
        machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        if self.tags_snapshot().is_empty() {
            return interp_ok(());
        }
        trace!(
            "borrow harness read access with tag {:?}: {:?}, size {}",
            tag,
            interpret::Pointer::new(alloc_id, range.start),
            range.size.bytes()
        );
        let global = machine.borrow_tracker.as_ref().unwrap().borrow();
        let semantic_tag = match tag {
            ProvenanceExtra::Concrete(tag) => Some(global.resolve_tag(tag)),
            ProvenanceExtra::Wildcard => None,
        };
        let ctx = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Read,
            provenance: tag,
            semantic_tag,
            source_is_wildcard: matches!(tag, ProvenanceExtra::Wildcard),
            range,
        };
        if harness_debug_enabled() {
            eprintln!(
                "[harness read pre] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} wildcard={} range={range:?} locs={:?} alloc_graph={:?}",
                ctx.source_is_wildcard,
                self.locs
                    .iter(range.start, range.size)
                    .map(|(seg, graph)| {
                        format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                    })
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        let contexts = split_access_contexts(self, ctx);
        if let Some((idx, _)) = contexts.iter().find_map(|ctx| {
            generated::ACCESS_STATIC.iter().enumerate().find(|(_, rule)| !rule(ctx, self, &global))
        }) {
            throw_ub_format!(
                "borrow harness access static rule violation: idx={}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                idx,
                alloc_id,
                tag,
                semantic_tag,
                range,
                self.graph,
                self.locs
                    .iter(range.start, range.size)
                    .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                    .collect::<Vec<_>>(),
            );
        }
        drop(global);
        for ctx in contexts {
            let global = machine.borrow_tracker.as_ref().unwrap().borrow();
            if generated::ACCESS_CREATION.is_empty()
                && generated::ACCESS_EFFECT_IN_PLACE_BLOCK.is_some()
            {
                if let Some(effect_block) = generated::ACCESS_EFFECT_IN_PLACE_BLOCK {
                    let effect = effect_block(&ctx, self, &global).unwrap_or_else(|err| {
                        panic!("borrow harness access in-place rule conflict: err={err:?}")
                    });
                    if effect.ub {
                        let failing = generated::ACCESS_EFFECT
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, rule)| {
                                let result = rule(&ctx, self, &global).unwrap_or_else(|err| {
                                    panic!(
                                        "borrow harness access rule conflict: idx={idx}, err={err:?}"
                                    )
                                });
                                result.ub.then_some(idx)
                            })
                            .collect::<Vec<_>>();
                        throw_ub_format!(
                            "borrow harness access effect rule violation: rules={:?}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                            failing,
                            alloc_id,
                            tag,
                            semantic_tag,
                            ctx.range,
                            self.graph,
                            self.locs
                                .iter(ctx.range.start, ctx.range.size)
                                .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                                .collect::<Vec<_>>(),
                        );
                    }
                    let tag_canon_changed = effect.tag_canon_changed;
                    let tag_canon = effect.tag_canon;
                    drop(global);
                    if tag_canon_changed {
                        let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
                        apply_canon_delta_to_global(&mut global, &tag_canon);
                    }
                    if harness_debug_enabled() {
                        eprintln!(
                            "[harness read post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                            ctx.range,
                            self.locs
                                .iter(ctx.range.start, ctx.range.size)
                                .map(|(seg, graph)| {
                                    format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                                })
                                .collect::<Vec<_>>(),
                            self.graph,
                        );
                    }
                    continue;
                }
                let effect = conjoin_scoped_phase_in_place(
                    self,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_EFFECT,
                    generated::ACCESS_EFFECT_BLOCK,
                );
                if effect.ub {
                    let failing = generated::ACCESS_EFFECT
                        .iter()
                        .enumerate()
                        .filter_map(|(idx, rule)| {
                            let result = rule(&ctx, self, &global).unwrap_or_else(|err| {
                                panic!(
                                    "borrow harness access rule conflict: idx={idx}, err={err:?}"
                                )
                            });
                            result.ub.then_some(idx)
                        })
                        .collect::<Vec<_>>();
                    throw_ub_format!(
                        "borrow harness access effect rule violation: rules={:?}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                        failing,
                        alloc_id,
                        tag,
                        semantic_tag,
                        ctx.range,
                        self.graph,
                        self.locs
                            .iter(ctx.range.start, ctx.range.size)
                            .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                            .collect::<Vec<_>>(),
                    );
                }
                let tag_canon_changed = effect.tag_canon_changed;
                let tag_canon = effect.tag_canon;
                drop(global);
                if tag_canon_changed {
                    let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
                    apply_canon_delta_to_global(&mut global, &tag_canon);
                }
                if harness_debug_enabled() {
                    eprintln!(
                        "[harness read post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                        ctx.range,
                        self.locs
                            .iter(ctx.range.start, ctx.range.size)
                            .map(|(seg, graph)| {
                                format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                            })
                            .collect::<Vec<_>>(),
                        self.graph,
                    );
                }
                continue;
            }
            let effect = conjoin_scoped_phase(
                self,
                &ctx,
                ctx.range,
                &global,
                generated::ACCESS_EFFECT,
                generated::ACCESS_EFFECT_BLOCK,
            );
            if effect.ub {
                let failing = generated::ACCESS_EFFECT
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, rule)| {
                        let result = rule(&ctx, self, &global).unwrap_or_else(|err| {
                            panic!("borrow harness access rule conflict: idx={idx}, err={err:?}")
                        });
                        result.ub.then_some(idx)
                    })
                    .collect::<Vec<_>>();
                throw_ub_format!(
                    "borrow harness access effect rule violation: rules={:?}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                    failing,
                    alloc_id,
                    tag,
                    semantic_tag,
                    ctx.range,
                    self.graph,
                    self.locs
                        .iter(ctx.range.start, ctx.range.size)
                        .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                        .collect::<Vec<_>>(),
                );
            }
            let final_state = if generated::ACCESS_CREATION.is_empty() {
                effect
            } else if scoped_output_changes_allocation(&effect) {
                let effect_state = allocation_from_scoped(self, effect);
                let creation = conjoin_scoped_phase(
                    &effect_state,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_CREATION,
                    generated::ACCESS_CREATION_BLOCK,
                );
                if creation.ub {
                    throw_ub_format!("borrow harness access creation rule violation");
                }
                creation
            } else {
                let creation = conjoin_scoped_phase(
                    self,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_CREATION,
                    generated::ACCESS_CREATION_BLOCK,
                );
                if creation.ub {
                    throw_ub_format!("borrow harness access creation rule violation");
                }
                creation
            };
            drop(global);
            let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
            if final_state.tag_canon_changed {
                apply_canon_delta_to_global(&mut global, &final_state.tag_canon);
            }
            if scoped_output_changes_allocation(&final_state) {
                let next = allocation_from_scoped(self, final_state);
                *self = next;
            }
            if harness_debug_enabled() {
                eprintln!(
                    "[harness read post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                    ctx.range,
                    self.locs
                        .iter(ctx.range.start, ctx.range.size)
                        .map(|(seg, graph)| {
                            format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                        })
                        .collect::<Vec<_>>(),
                    self.graph,
                );
            }
        }
        interp_ok(())
    }

    pub fn before_memory_write<'tcx>(
        &mut self,
        alloc_id: AllocId,
        tag: ProvenanceExtra,
        range: AllocRange,
        machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        if self.tags_snapshot().is_empty() {
            return interp_ok(());
        }
        trace!(
            "borrow harness write access with tag {:?}: {:?}, size {}",
            tag,
            interpret::Pointer::new(alloc_id, range.start),
            range.size.bytes()
        );
        let global = machine.borrow_tracker.as_ref().unwrap().borrow();
        let semantic_tag = match tag {
            ProvenanceExtra::Concrete(tag) => Some(global.resolve_tag(tag)),
            ProvenanceExtra::Wildcard => None,
        };
        let ctx = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Write,
            provenance: tag,
            semantic_tag,
            source_is_wildcard: matches!(tag, ProvenanceExtra::Wildcard),
            range,
        };
        if harness_debug_enabled() {
            eprintln!(
                "[harness write pre] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} wildcard={} range={range:?} locs={:?} alloc_graph={:?}",
                ctx.source_is_wildcard,
                self.locs
                    .iter(range.start, range.size)
                    .map(|(seg, graph)| {
                        format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                    })
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        let contexts = split_access_contexts(self, ctx);
        if let Some((idx, _)) = contexts.iter().find_map(|ctx| {
            generated::ACCESS_STATIC.iter().enumerate().find(|(_, rule)| !rule(ctx, self, &global))
        }) {
            throw_ub_format!(
                "borrow harness access static rule violation: idx={}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                idx,
                alloc_id,
                tag,
                semantic_tag,
                range,
                self.graph,
                self.locs
                    .iter(range.start, range.size)
                    .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                    .collect::<Vec<_>>(),
            );
        }
        drop(global);
        for ctx in contexts {
            let global = machine.borrow_tracker.as_ref().unwrap().borrow();
            if generated::ACCESS_CREATION.is_empty()
                && generated::ACCESS_EFFECT_IN_PLACE_BLOCK.is_some()
            {
                if let Some(effect_block) = generated::ACCESS_EFFECT_IN_PLACE_BLOCK {
                    let effect = effect_block(&ctx, self, &global).unwrap_or_else(|err| {
                        panic!("borrow harness access in-place rule conflict: err={err:?}")
                    });
                    if effect.ub {
                        let failing = generated::ACCESS_EFFECT
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, rule)| {
                                let result = rule(&ctx, self, &global).unwrap_or_else(|err| {
                                    panic!(
                                        "borrow harness access rule conflict: idx={idx}, err={err:?}"
                                    )
                                });
                                result.ub.then_some(idx)
                            })
                            .collect::<Vec<_>>();
                        throw_ub_format!(
                            "borrow harness access effect rule violation: rules={:?}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                            failing,
                            alloc_id,
                            tag,
                            semantic_tag,
                            ctx.range,
                            self.graph,
                            self.locs
                                .iter(ctx.range.start, ctx.range.size)
                                .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                                .collect::<Vec<_>>(),
                        );
                    }
                    let tag_canon_changed = effect.tag_canon_changed;
                    let tag_canon = effect.tag_canon;
                    drop(global);
                    if tag_canon_changed {
                        let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
                        apply_canon_delta_to_global(&mut global, &tag_canon);
                    }
                    if harness_debug_enabled() {
                        eprintln!(
                            "[harness write post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                            ctx.range,
                            self.locs
                                .iter(ctx.range.start, ctx.range.size)
                                .map(|(seg, graph)| {
                                    format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                                })
                                .collect::<Vec<_>>(),
                            self.graph,
                        );
                    }
                    continue;
                }
                let effect = conjoin_scoped_phase_in_place(
                    self,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_EFFECT,
                    generated::ACCESS_EFFECT_BLOCK,
                );
                if effect.ub {
                    let failing = generated::ACCESS_EFFECT
                        .iter()
                        .enumerate()
                        .filter_map(|(idx, rule)| {
                            let result = rule(&ctx, self, &global).unwrap_or_else(|err| {
                                panic!(
                                    "borrow harness access rule conflict: idx={idx}, err={err:?}"
                                )
                            });
                            result.ub.then_some(idx)
                        })
                        .collect::<Vec<_>>();
                    throw_ub_format!(
                        "borrow harness access effect rule violation: rules={:?}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                        failing,
                        alloc_id,
                        tag,
                        semantic_tag,
                        ctx.range,
                        self.graph,
                        self.locs
                            .iter(ctx.range.start, ctx.range.size)
                            .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                            .collect::<Vec<_>>(),
                    );
                }
                let tag_canon_changed = effect.tag_canon_changed;
                let tag_canon = effect.tag_canon;
                drop(global);
                if tag_canon_changed {
                    let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
                    apply_canon_delta_to_global(&mut global, &tag_canon);
                }
                if harness_debug_enabled() {
                    eprintln!(
                        "[harness write post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                        ctx.range,
                        self.locs
                            .iter(ctx.range.start, ctx.range.size)
                            .map(|(seg, graph)| {
                                format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                            })
                            .collect::<Vec<_>>(),
                        self.graph,
                    );
                }
                continue;
            }
            let effect = conjoin_scoped_phase(
                self,
                &ctx,
                ctx.range,
                &global,
                generated::ACCESS_EFFECT,
                generated::ACCESS_EFFECT_BLOCK,
            );
            if effect.ub {
                let failing = generated::ACCESS_EFFECT
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, rule)| {
                        let result = rule(&ctx, self, &global).unwrap_or_else(|err| {
                            panic!("borrow harness access rule conflict: idx={idx}, err={err:?}")
                        });
                        result.ub.then_some(idx)
                    })
                    .collect::<Vec<_>>();
                throw_ub_format!(
                    "borrow harness access effect rule violation: rules={:?}, alloc={:?}, prov={:?}, semantic_tag={:?}, range={:?}, alloc_graph={:?}, loc_graphs={:?}",
                    failing,
                    alloc_id,
                    tag,
                    semantic_tag,
                    ctx.range,
                    self.graph,
                    self.locs
                        .iter(ctx.range.start, ctx.range.size)
                        .map(|(seg, graph)| format!("{seg:?}:{graph:?}"))
                        .collect::<Vec<_>>(),
                );
            }
            let final_state = if generated::ACCESS_CREATION.is_empty() {
                effect
            } else if scoped_output_changes_allocation(&effect) {
                let effect_state = allocation_from_scoped(self, effect);
                let creation = conjoin_scoped_phase(
                    &effect_state,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_CREATION,
                    generated::ACCESS_CREATION_BLOCK,
                );
                if creation.ub {
                    throw_ub_format!("borrow harness access creation rule violation");
                }
                creation
            } else {
                let creation = conjoin_scoped_phase(
                    self,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_CREATION,
                    generated::ACCESS_CREATION_BLOCK,
                );
                if creation.ub {
                    throw_ub_format!("borrow harness access creation rule violation");
                }
                creation
            };
            drop(global);
            let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
            if final_state.tag_canon_changed {
                apply_canon_delta_to_global(&mut global, &final_state.tag_canon);
            }
            if scoped_output_changes_allocation(&final_state) {
                let next = allocation_from_scoped(self, final_state);
                *self = next;
            }
            if harness_debug_enabled() {
                eprintln!(
                    "[harness write post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                    ctx.range,
                    self.locs
                        .iter(ctx.range.start, ctx.range.size)
                        .map(|(seg, graph)| {
                            format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                        })
                        .collect::<Vec<_>>(),
                    self.graph,
                );
            }
        }
        interp_ok(())
    }

    pub fn before_memory_deallocation<'tcx>(
        &mut self,
        alloc_id: AllocId,
        tag: ProvenanceExtra,
        size: Size,
        machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        trace!(
            "borrow harness deallocation with tag {:?}: {:?}, size {}",
            tag,
            alloc_id,
            size.bytes()
        );
        let global_ref = machine.borrow_tracker.as_ref().unwrap().borrow();
        let semantic_tag = match tag {
            ProvenanceExtra::Concrete(tag) => Some(global_ref.resolve_tag(tag)),
            ProvenanceExtra::Wildcard => None,
        };
        let ctx = DeallocCtx {
            alloc_id,
            provenance: tag,
            semantic_tag,
            source_is_wildcard: matches!(tag, ProvenanceExtra::Wildcard),
            size,
        };
        let scope = alloc_range(Size::ZERO, size);
        if generated::DEALLOC_STATIC.iter().any(|rule| !rule(&ctx, self, &global_ref)) {
            throw_ub_format!("borrow harness dealloc static rule violation");
        }
        let effect = conjoin_scoped_phase_in_place(
            self,
            &ctx,
            scope,
            &global_ref,
            generated::DEALLOC_EFFECT,
            generated::DEALLOC_EFFECT_BLOCK,
        );
        if effect.ub {
            throw_ub_format!(
                "borrow harness dealloc effect rule violation: alloc={:?}, prov={:?}, semantic_tag={:?}, wildcard={}, size={}, alloc_graph={:?}, touched={:?}",
                alloc_id,
                tag,
                semantic_tag,
                matches!(tag, ProvenanceExtra::Wildcard),
                size.bytes(),
                self.graph,
                self.locs
                    .iter(Size::ZERO, size)
                    .map(|(range, graph)| format!("{range:?}:{graph:?}"))
                    .collect::<Vec<_>>(),
            );
        }
        let mut tag_canon = effect.tag_canon;
        let mut tag_canon_changed = effect.tag_canon_changed;
        if !generated::DEALLOC_CREATION.is_empty() {
            let creation = conjoin_scoped_phase_in_place(
                self,
                &ctx,
                scope,
                &global_ref,
                generated::DEALLOC_CREATION,
                generated::DEALLOC_CREATION_BLOCK,
            );
            if creation.ub {
                throw_ub_format!(
                    "borrow harness dealloc creation rule violation: alloc={:?}, prov={:?}, semantic_tag={:?}, wildcard={}, size={}, alloc_graph={:?}, touched={:?}",
                    alloc_id,
                    tag,
                    semantic_tag,
                    matches!(tag, ProvenanceExtra::Wildcard),
                    size.bytes(),
                    self.graph,
                    self.locs
                        .iter(Size::ZERO, size)
                        .map(|(range, graph)| format!("{range:?}:{graph:?}"))
                        .collect::<Vec<_>>(),
                );
            }
            if creation.tag_canon_changed {
                merge_canon_delta_unchecked(&mut tag_canon, &creation.tag_canon);
                tag_canon_changed = true;
            }
        }
        drop(global_ref);
        if let Some(global) = &machine.borrow_tracker {
            let mut global = global.borrow_mut();
            if tag_canon_changed {
                apply_canon_delta_to_global(&mut global, &tag_canon);
            }
            global.harness_remove_allocation_tags(alloc_id);
            return interp_ok(());
        }
        interp_ok(())
    }

    pub fn release_protector<'tcx>(
        &mut self,
        _machine: &MiriMachine<'tcx>,
        global: &GlobalState,
        tag: BorTag,
        alloc_id: AllocId,
        function_id: u64,
    ) -> InterpResult<'tcx> {
        let global_ref = global.borrow();
        let ctx = FnEndCtx { alloc_id, tag, function_id };
        let scope = alloc_range(Size::ZERO, self.locs.size());
        if harness_debug_enabled() {
            eprintln!(
                "[harness fnend pre] alloc={alloc_id:?} tag={tag:?} fid={function_id} scope={scope:?} locs={:?} alloc_graph={:?}",
                self.locs
                    .iter(scope.start, scope.size)
                    .map(|(seg, graph)| {
                        format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                    })
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        if generated::FN_END_STATIC.iter().any(|rule| !rule(&ctx, self, &global_ref)) {
            throw_ub_format!("borrow harness fn-end static rule violation");
        }
        let effect = conjoin_scoped_phase_in_place(
            self,
            &ctx,
            scope,
            &global_ref,
            generated::FN_END_EFFECT,
            generated::FN_END_EFFECT_BLOCK,
        );
        if effect.ub {
            throw_ub_format!("borrow harness fn-end effect rule violation");
        }
        let mut tag_canon = effect.tag_canon;
        let mut tag_canon_changed = effect.tag_canon_changed;
        if !generated::FN_END_CREATION.is_empty() {
            let creation = conjoin_scoped_phase_in_place(
                self,
                &ctx,
                scope,
                &global_ref,
                generated::FN_END_CREATION,
                generated::FN_END_CREATION_BLOCK,
            );
            if creation.ub {
                throw_ub_format!("borrow harness fn-end creation rule violation");
            }
            if creation.tag_canon_changed {
                merge_canon_delta_unchecked(&mut tag_canon, &creation.tag_canon);
                tag_canon_changed = true;
            }
        }
        drop(global_ref);
        let mut global = global.borrow_mut();
        if tag_canon_changed {
            apply_canon_delta_to_global(&mut global, &tag_canon);
        }
        if harness_debug_enabled() {
            eprintln!(
                "[harness fnend post] alloc={alloc_id:?} tag={tag:?} fid={function_id} locs={:?} alloc_graph={:?}",
                self.locs
                    .iter(scope.start, scope.size)
                    .map(|(seg, graph)| {
                        format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph))
                    })
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        interp_ok(())
    }

    pub fn expose_tag(&mut self, tag: BorTag) {
        let mut added_exposed_entries = usize::from(!self.graph.exposed.contains(&tag));
        self.graph.set_exposed(tag, true);
        for (_, graph) in self.locs.iter_mut_all() {
            if graph.in_graph(tag) {
                added_exposed_entries += usize::from(!graph.exposed.contains(&tag));
                graph.set_exposed(tag, true);
            }
        }
        self.increment_tag_count(tag, added_exposed_entries);
        self.clear_merged_graph_value_cache();
    }

    pub fn remove_unreachable_tags(&mut self, live_tags: &FxHashSet<BorTag>) {
        let retained = graph_retained_tags(&self.graph, live_tags);
        prune_graph(&mut self.graph, &retained);
        for (_, graph) in self.locs.iter_mut_all() {
            let retained = graph_retained_tags(graph, live_tags);
            prune_graph(graph, &retained);
        }
        HARNESS_RUNTIME_COUNTERS.range_map_merges.fetch_add(1, Ordering::Relaxed);
        self.locs.merge_adjacent_thorough();
        self.rebuild_tag_index();
        self.clear_merged_graph_cache();
    }
}

fn allocation_from_scoped(
    base: &AllocationState<RuntimePermission>,
    output: ScopedConjoinOutput<RuntimePermission>,
) -> AllocationState<RuntimePermission> {
    AllocationState::with_scoped_output(base, output)
}

fn scoped_output_changes_allocation<P>(output: &ScopedConjoinOutput<P>) -> bool {
    output.graphs.is_some() || output.alloc_graph.is_some()
}

fn split_access_contexts(
    alloc: &AllocationState<RuntimePermission>,
    ctx: AccessCtx,
) -> Vec<AccessCtx> {
    if ctx.range.size == Size::ZERO {
        return vec![ctx];
    }
    alloc
        .locs
        .iter(ctx.range.start, ctx.range.size)
        .map(|(segment, _)| {
            AccessCtx {
                range: alloc_range(
                    Size::from_bytes(segment.start.max(ctx.range.start.bytes())),
                    Size::from_bytes(
                        segment.end.min(ctx.range.start.bytes() + ctx.range.size.bytes())
                            - segment.start.max(ctx.range.start.bytes()),
                    ),
                ),
                ..ctx
            }
        })
        .collect()
}

fn split_retag_contexts(
    alloc: &AllocationState<RuntimePermission>,
    contexts: Vec<RetagCtx>,
) -> Vec<RetagCtx> {
    let mut split = Vec::new();
    for ctx in contexts {
        let Some(range) = ctx.range else {
            split.push(ctx);
            continue;
        };
        if range.size == Size::ZERO {
            split.push(ctx);
            continue;
        }
        for (segment, _) in alloc.locs.iter(range.start, range.size) {
            let start = segment.start.max(range.start.bytes());
            let end = segment.end.min(range.start.bytes() + range.size.bytes());
            if start >= end {
                continue;
            }
            split.push(RetagCtx {
                range: Some(alloc_range(Size::from_bytes(start), Size::from_bytes(end - start))),
                ..ctx
            });
        }
    }
    split
}

fn conjoin_scoped_phase<Ctx>(
    alloc: &AllocationState<RuntimePermission>,
    ctx: &Ctx,
    scope: AllocRange,
    global: &GlobalStateInner,
    rules: &[ScopedRule<RuntimePermission, Ctx>],
    block: Option<ScopedRuleBlock<RuntimePermission, Ctx>>,
) -> ScopedConjoinOutput<RuntimePermission> {
    let canon_in = global.harness_tag_canon_snapshot();
    if let Some(block) = block.filter(|_| !harness_profile_enabled()) {
        let results = block(ctx, alloc, global)
            .unwrap_or_else(|err| panic!("borrow harness phase block conflict: {err:?}"));
        return conjoin_scoped_loc_graph_alloc_rules_unchecked(
            &alloc.locs,
            scope,
            &alloc.graph,
            &canon_in,
            results,
        );
    }
    if harness_profile_enabled() {
        let threshold = harness_profile_threshold();
        let phase_start = Instant::now();
        let counters_start = harness_runtime_counter_snapshot();
        let mut results = Vec::with_capacity(rules.len());
        eprintln!(
            "[harness profile] scoped start scope={scope:?} rules={} tags={}",
            rules.len(),
            alloc.tags.len(),
        );
        for (rule_idx, rule) in rules.iter().enumerate() {
            if harness_profile_verbose() {
                eprintln!("[harness profile] scoped rule start idx={rule_idx}");
            }
            let start = Instant::now();
            let result = rule(ctx, alloc, global).unwrap_or_else(|err| {
                panic!("borrow harness rule conflict: rule_idx={rule_idx}, err={err:?}")
            });
            let elapsed = start.elapsed();
            let entries = scoped_result_len(&result);
            if elapsed >= threshold || result.ub || entries != 0 {
                eprintln!(
                    "[harness profile] scoped rule end idx={rule_idx} elapsed={elapsed:?} ub={} entries={entries} ranges={}",
                    result.ub,
                    result.graph_ranges.len(),
                );
            }
            results.push(result);
        }
        let conjoin_start = Instant::now();
        let output = conjoin_scoped_loc_graph_alloc_rules(
            &alloc.locs,
            scope,
            &alloc.graph,
            &canon_in,
            results,
        )
        .unwrap_or_else(|err| panic!("borrow harness phase conflict: {err:?}"));
        eprintln!(
            "[harness profile] scoped conjoin elapsed={:?} total={:?} ub={}",
            conjoin_start.elapsed(),
            phase_start.elapsed(),
            output.ub,
        );
        let counters = harness_runtime_counter_snapshot().saturating_delta_since(counters_start);
        eprintln!(
            "[harness profile] scoped counters clones={} drops={} local_queries={} tag_scans={} materialized_entries={} delta_entries={} range_merges={} deep_eq={} frames={} actions={}",
            counters.graph_clones,
            counters.graph_drops,
            counters.local_target_queries,
            counters.tag_scans,
            counters.materialized_set_entries,
            counters.graph_delta_entries,
            counters.range_map_merges,
            counters.graph_deep_eq_calls,
            counters.graph_query_frames,
            counters.graph_query_actions,
        );
        return output;
    }
    let results = rules.iter().map(|rule| {
        rule(ctx, alloc, global)
            .unwrap_or_else(|err| panic!("borrow harness rule conflict: {err:?}"))
    });
    conjoin_scoped_loc_graph_alloc_rules(&alloc.locs, scope, &alloc.graph, &canon_in, results)
        .unwrap_or_else(|err| panic!("borrow harness phase conflict: {err:?}"))
}

fn conjoin_scoped_phase_for_contexts<Ctx>(
    alloc: &AllocationState<RuntimePermission>,
    contexts: &[Ctx],
    scope: AllocRange,
    global: &GlobalStateInner,
    rules: &[ScopedRule<RuntimePermission, Ctx>],
) -> ScopedConjoinOutput<RuntimePermission> {
    let results = contexts.iter().flat_map(|ctx| {
        rules.iter().map(move |rule| {
            rule(ctx, alloc, global)
                .unwrap_or_else(|err| panic!("borrow harness rule conflict: {err:?}"))
        })
    });
    let canon_in = global.harness_tag_canon_snapshot();
    conjoin_scoped_loc_graph_alloc_rules(&alloc.locs, scope, &alloc.graph, &canon_in, results)
        .unwrap_or_else(|err| panic!("borrow harness phase conflict: {err:?}"))
}

fn conjoin_scoped_phase_for_retag_contexts(
    alloc: &AllocationState<RuntimePermission>,
    contexts: &[RetagCtx],
    scope: AllocRange,
    global: &GlobalStateInner,
    rules: &[ScopedRule<RuntimePermission, RetagCtx>],
    block: Option<ScopedRuleBlock<RuntimePermission, RetagCtx>>,
) -> ScopedConjoinOutput<RuntimePermission> {
    let canon_in = global.harness_tag_canon_snapshot();
    if let Some(block) = block.filter(|_| !harness_profile_enabled()) {
        let mut results = Vec::new();
        for (ctx_idx, ctx) in contexts.iter().enumerate() {
            let mut block_results = block(ctx, alloc, global).unwrap_or_else(|err| {
                panic!("borrow harness retag phase block conflict: ctx_idx={ctx_idx}, err={err:?}")
            });
            if ctx_idx != 0 {
                for result in &mut block_results {
                    result.alloc_graph = GraphDelta::default();
                    result.tag_canon = FxHashMap::default();
                }
            }
            results.extend(block_results);
        }
        return conjoin_scoped_loc_graph_alloc_rules_unchecked(
            &alloc.locs,
            scope,
            &alloc.graph,
            &canon_in,
            results,
        );
    }
    if harness_profile_enabled() {
        let threshold = harness_profile_threshold();
        let phase_start = Instant::now();
        let counters_start = harness_runtime_counter_snapshot();
        let mut results = Vec::with_capacity(contexts.len().saturating_mul(rules.len()));
        eprintln!(
            "[harness profile] retag contexts start scope={scope:?} contexts={} rules={} tags={}",
            contexts.len(),
            rules.len(),
            alloc.tags.len(),
        );
        for (ctx_idx, ctx) in contexts.iter().enumerate() {
            for (rule_idx, rule) in rules.iter().enumerate() {
                if harness_profile_verbose() {
                    eprintln!("[harness profile] retag rule start ctx={ctx_idx} idx={rule_idx}");
                }
                let start = Instant::now();
                let mut result = rule(ctx, alloc, global).unwrap_or_else(|err| {
                    panic!("borrow harness rule conflict: ctx_idx={ctx_idx}, rule_idx={rule_idx}, err={err:?}")
                });
                if ctx_idx != 0 {
                    result.alloc_graph = GraphDelta::default();
                    result.tag_canon = FxHashMap::default();
                }
                let elapsed = start.elapsed();
                let entries = scoped_result_len(&result);
                if elapsed >= threshold || result.ub || entries != 0 {
                    eprintln!(
                        "[harness profile] retag rule end ctx={ctx_idx} idx={rule_idx} elapsed={elapsed:?} ub={} entries={} ranges={}",
                        result.ub,
                        entries,
                        result.graph_ranges.len(),
                    );
                }
                results.push(result);
            }
        }
        let conjoin_start = Instant::now();
        let output = conjoin_scoped_loc_graph_alloc_rules(
            &alloc.locs,
            scope,
            &alloc.graph,
            &canon_in,
            results,
        )
        .unwrap_or_else(|err| panic!("borrow harness phase conflict: {err:?}"));
        eprintln!(
            "[harness profile] retag conjoin elapsed={:?} total={:?} ub={}",
            conjoin_start.elapsed(),
            phase_start.elapsed(),
            output.ub,
        );
        let counters = harness_runtime_counter_snapshot().saturating_delta_since(counters_start);
        eprintln!(
            "[harness profile] retag counters clones={} drops={} local_queries={} tag_scans={} materialized_entries={} delta_entries={} range_merges={} deep_eq={} frames={} actions={}",
            counters.graph_clones,
            counters.graph_drops,
            counters.local_target_queries,
            counters.tag_scans,
            counters.materialized_set_entries,
            counters.graph_delta_entries,
            counters.range_map_merges,
            counters.graph_deep_eq_calls,
            counters.graph_query_frames,
            counters.graph_query_actions,
        );
        return output;
    }
    let merged = conjoin_scoped_loc_graph_alloc_rules(
        &alloc.locs,
        scope,
        &alloc.graph,
        &canon_in,
        contexts.iter().enumerate().flat_map(|(ctx_idx, ctx)| {
            rules.iter().enumerate().map(move |(rule_idx, rule)| {
                let mut result = rule(ctx, alloc, global).unwrap_or_else(|err| {
                    panic!("borrow harness rule conflict: ctx_idx={ctx_idx}, rule_idx={rule_idx}, err={err:?}")
                });
                if ctx_idx != 0 {
                    result.alloc_graph = GraphDelta::default();
                    result.tag_canon = FxHashMap::default();
                }
                result
            })
        }),
    );
    merged.unwrap_or_else(|err| {
        let results = contexts
            .iter()
            .enumerate()
            .flat_map(|(ctx_idx, ctx)| {
                rules.iter().enumerate().map(move |(rule_idx, rule)| {
                    let mut result = rule(ctx, alloc, global).unwrap_or_else(|err| {
                        panic!("borrow harness rule conflict while reporting phase conflict: ctx_idx={ctx_idx}, rule_idx={rule_idx}, err={err:?}")
                    });
                    if ctx_idx != 0 {
                        result.alloc_graph = GraphDelta::default();
                        result.tag_canon = FxHashMap::default();
                    }
                    (ctx_idx, rule_idx, result)
                })
            })
            .collect::<Vec<_>>();
        panic!(
            "borrow harness phase conflict: {err:?}; scope={scope:?}; contexts={contexts:?}; nonempty_results={:?}",
            results
                .into_iter()
                .filter_map(|(ctx_idx, rule_idx, result)| {
                    let has_graph = result.graph_ranges.iter().any(|(_, delta)| !delta.is_empty());
                    let has_alloc = !result.alloc_graph.is_empty();
                    let has_canon = !result.tag_canon.is_empty();
                    if result.ub || has_graph || has_alloc || has_canon {
                        Some((ctx_idx, rule_idx, result))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>(),
        )
    })
}

fn apply_scoped_results_in_place_unchecked<P, C>(
    alloc: &mut AllocationState<P>,
    scope: AllocRange,
    old_tag_canon: &C,
    results: impl IntoIterator<Item = ScopedRuleResult<P>>,
) -> ScopedInPlaceResult
where
    P: Clone + Eq,
    C: CanonicalTagLookup + ?Sized,
{
    let mut any_ub = false;
    let mut location_deltas = DedupRangeMap::new(alloc.locs.size(), GraphDelta::<P>::default());
    let mut alloc_graph_delta = GraphDelta::default();
    let mut canon_delta: CanonicalTagDelta = FxHashMap::default();
    let mut retag_returns_fresh = false;
    let mut location_graphs_changed = false;

    for result in results {
        any_ub |= result.ub;
        retag_returns_fresh |= result.retag_returns_fresh;
        for (range, delta) in result.graph_ranges {
            debug_assert!(range_in_scope(range, scope));
            for (seg_range, seg_delta) in location_deltas.iter_mut(range.start, range.size) {
                let raw_old_graph = alloc
                    .locs
                    .iter(Size::from_bytes(seg_range.start), Size::from_bytes(1))
                    .next()
                    .map(|(_, graph)| graph)
                    .expect("missing old graph segment");
                let delta = delta.without_noops_with_defaults(raw_old_graph, &alloc.graph);
                location_graphs_changed |= !delta.is_empty();
                seg_delta.merge_unchecked(&delta);
            }
        }
        let alloc_graph = result.alloc_graph.into_without_noops(&alloc.graph);
        let tag_canon = normalize_canon_delta(old_tag_canon, &result.tag_canon);
        alloc_graph_delta.merge_unchecked(&alloc_graph);
        merge_canon_delta_unchecked(&mut canon_delta, &tag_canon);
    }

    if any_ub {
        return ScopedInPlaceResult { ub: true, ..ScopedInPlaceResult::default() };
    }

    let mut allocation_changed =
        alloc.apply_alloc_graph_delta_in_place_unchecked(&alloc_graph_delta);
    if location_graphs_changed {
        for (range, delta) in location_deltas.iter_all() {
            if delta.is_empty() {
                continue;
            }
            let range = alloc_range_from_range(&range);
            allocation_changed |= alloc.apply_graph_delta_in_place_unchecked(range, delta);
        }
    }

    let tag_canon_changed = !canon_delta.is_empty();
    ScopedInPlaceResult {
        ub: false,
        tag_canon: if tag_canon_changed { canon_delta } else { FxHashMap::default() },
        tag_canon_changed,
        allocation_changed,
        retag_returns_fresh,
    }
}

fn conjoin_scoped_phase_in_place<Ctx>(
    alloc: &mut AllocationState<RuntimePermission>,
    ctx: &Ctx,
    scope: AllocRange,
    global: &GlobalStateInner,
    rules: &[ScopedRule<RuntimePermission, Ctx>],
    block: Option<ScopedRuleBlock<RuntimePermission, Ctx>>,
) -> ScopedInPlaceResult {
    let canon_in = global.harness_tag_canon_snapshot();
    if let Some(block) = block.filter(|_| !harness_profile_enabled()) {
        let results = block(ctx, alloc, global)
            .unwrap_or_else(|err| panic!("borrow harness in-place phase block conflict: {err:?}"));
        return apply_scoped_results_in_place_unchecked(alloc, scope, &canon_in, results);
    }

    let results = rules
        .iter()
        .map(|rule| {
            rule(ctx, alloc, global)
                .unwrap_or_else(|err| panic!("borrow harness in-place rule conflict: {err:?}"))
        })
        .collect::<Vec<_>>();
    apply_scoped_results_in_place_unchecked(alloc, scope, &canon_in, results)
}

fn conjoin_scoped_phase_for_retag_contexts_in_place(
    alloc: &mut AllocationState<RuntimePermission>,
    contexts: &[RetagCtx],
    scope: AllocRange,
    global: &GlobalStateInner,
    rules: &[ScopedRule<RuntimePermission, RetagCtx>],
    block: Option<ScopedRuleBlock<RuntimePermission, RetagCtx>>,
) -> ScopedInPlaceResult {
    let canon_in = global.harness_tag_canon_snapshot();
    if let Some(block) = block.filter(|_| !harness_profile_enabled()) {
        let mut results = Vec::new();
        for (ctx_idx, ctx) in contexts.iter().enumerate() {
            let mut block_results = block(ctx, alloc, global).unwrap_or_else(|err| {
                panic!("borrow harness retag in-place phase block conflict: ctx_idx={ctx_idx}, err={err:?}")
            });
            if ctx_idx != 0 {
                for result in &mut block_results {
                    result.alloc_graph = GraphDelta::default();
                    result.tag_canon = FxHashMap::default();
                }
            }
            results.extend(block_results);
        }
        return apply_scoped_results_in_place_unchecked(alloc, scope, &canon_in, results);
    }
    let mut results = Vec::with_capacity(contexts.len().saturating_mul(rules.len()));
    for (ctx_idx, ctx) in contexts.iter().enumerate() {
        for rule in rules {
            let mut result = rule(ctx, alloc, global)
                .unwrap_or_else(|err| panic!("borrow harness rule conflict: {err:?}"));
            if ctx_idx != 0 {
                result.alloc_graph = GraphDelta::default();
                result.tag_canon = FxHashMap::default();
            }
            results.push(result);
        }
    }
    apply_scoped_results_in_place_unchecked(alloc, scope, &canon_in, results)
}

struct RetagApplyOutcome {
    retag_created: bool,
    retag_returns_fresh: bool,
    tag_canon: Option<CanonicalTagDelta>,
}

fn apply_retag_rules_in_place<'tcx>(
    alloc: &mut AllocationState<RuntimePermission>,
    contexts: Vec<RetagCtx>,
    scope: AllocRange,
    global: &GlobalStateInner,
    alloc_id: AllocId,
    new_tag: BorTag,
    pointer_ty: PointerType,
    im_range_count: usize,
    debug_enabled: bool,
) -> InterpResult<'tcx, RetagApplyOutcome> {
    let contexts = split_retag_contexts(alloc, contexts);
    let start_total = debug_enabled.then(Instant::now);
    if debug_enabled {
        eprintln!(
            "[harness retag] alloc={alloc_id:?} new={new_tag:?} kind={pointer_ty:?} im_ranges={} contexts={} size={}",
            im_range_count,
            contexts.len(),
            scope.size.bytes(),
        );
    }
    let start_static = debug_enabled.then(Instant::now);
    for ctx in &contexts {
        if let Some((idx, _)) =
            generated::RETAG_STATIC.iter().enumerate().find(|(_, rule)| !rule(ctx, alloc, global))
        {
            throw_ub_format!(
                "borrow harness retag static rule violation: idx={}, alloc={:?}, parent_prov={:?}, semantic_parent={:?}, wildcard={}, new_tag={:?}, range={:?}, im_kind={:?}, protector={:?}, pointer_ty={:?}, pointee_is_unpin={}, retag_is_box={}, source_is_raw_ptr={}, is_protect_place={}, is_zero_sized={}, alloc_graph={:?}",
                idx,
                ctx.alloc_id,
                ctx.parent_provenance,
                ctx.semantic_parent_tag,
                ctx.source_is_wildcard,
                ctx.new_tag,
                ctx.range,
                ctx.im_kind,
                ctx.protector,
                ctx.kind,
                ctx.pointee_is_unpin,
                ctx.retag_is_box,
                ctx.source_is_raw_ptr,
                ctx.is_protect_place,
                ctx.is_zero_sized,
                alloc.graph,
            );
        }
    }
    if let Some(start) = start_static {
        eprintln!("[harness retag] static {:?}", start.elapsed());
    }

    let start_effect = debug_enabled.then(Instant::now);
    let (effect_tag_canon, effect_tag_canon_changed, effect_retag_returns) = if let Some(
        effect_block,
    ) =
        generated::RETAG_EFFECT_IN_PLACE_BLOCK
    {
        let mut any_ub = false;
        let mut tag_canon = FxHashMap::default();
        let mut tag_canon_changed = false;
        let mut retag_returns_fresh = false;
        for ctx in &contexts {
            let effect = effect_block(ctx, alloc, global).unwrap_or_else(|err| {
                panic!("borrow harness retag in-place effect conflict: err={err:?}")
            });
            any_ub |= effect.ub;
            retag_returns_fresh |= effect.retag_returns_fresh;
            if effect.tag_canon_changed {
                merge_canon_delta_unchecked(&mut tag_canon, &effect.tag_canon);
                tag_canon_changed = true;
            }
        }
        if any_ub {
            let mut ub_rules = Vec::new();
            for (ctx_idx, ctx) in contexts.iter().enumerate() {
                for (rule_idx, rule) in generated::RETAG_EFFECT.iter().enumerate() {
                    match rule(ctx, alloc, global) {
                        Ok(result) if result.ub => ub_rules.push((ctx_idx, rule_idx, *ctx)),
                        Ok(_) => {}
                        Err(err) =>
                            panic!(
                                "borrow harness retag effect rule conflict while reporting UB: ctx_idx={ctx_idx}, rule_idx={rule_idx}, err={err:?}"
                            ),
                    }
                }
            }
            throw_ub_format!("borrow harness retag effect rule violation: {ub_rules:?}");
        }
        (tag_canon, tag_canon_changed, retag_returns_fresh)
    } else {
        let effect = conjoin_scoped_phase_for_retag_contexts_in_place(
            alloc,
            &contexts,
            scope,
            global,
            generated::RETAG_EFFECT,
            generated::RETAG_EFFECT_BLOCK,
        );
        if effect.ub {
            let mut ub_rules = Vec::new();
            for (ctx_idx, ctx) in contexts.iter().enumerate() {
                for (rule_idx, rule) in generated::RETAG_EFFECT.iter().enumerate() {
                    match rule(ctx, alloc, global) {
                        Ok(result) if result.ub => ub_rules.push((ctx_idx, rule_idx, *ctx)),
                        Ok(_) => {}
                        Err(err) =>
                            panic!(
                                "borrow harness retag effect rule conflict while reporting UB: ctx_idx={ctx_idx}, rule_idx={rule_idx}, err={err:?}"
                            ),
                    }
                }
            }
            throw_ub_format!("borrow harness retag effect rule violation: {ub_rules:?}");
        }
        (effect.tag_canon, effect.tag_canon_changed, effect.retag_returns_fresh)
    };
    if let Some(start) = start_effect {
        eprintln!("[harness retag] effect {:?}", start.elapsed());
    }

    let start_creation = debug_enabled.then(Instant::now);
    let creation = conjoin_scoped_phase_for_retag_contexts_in_place(
        alloc,
        &contexts,
        scope,
        global,
        generated::RETAG_CREATION,
        generated::RETAG_CREATION_BLOCK,
    );
    if creation.ub {
        throw_ub_format!("borrow harness retag creation rule violation");
    }
    if let Some(start) = start_creation {
        eprintln!("[harness retag] creation {:?}", start.elapsed());
    }

    let retag_has_graph_state = alloc.tags_snapshot().into_iter().any(|tag| tag == new_tag);
    let retag_created = creation.tag_canon_changed || retag_has_graph_state;
    let retag_returns_fresh = retag_created || effect_retag_returns || creation.retag_returns_fresh;
    let mut combined_tag_canon = effect_tag_canon;
    if creation.tag_canon_changed {
        merge_canon_delta_unchecked(&mut combined_tag_canon, &creation.tag_canon);
    }
    let tag_canon =
        (effect_tag_canon_changed || creation.tag_canon_changed).then_some(combined_tag_canon);
    if let Some(start) = start_total {
        eprintln!("[harness retag] total {:?}", start.elapsed());
    }
    interp_ok(RetagApplyOutcome { retag_created, retag_returns_fresh, tag_canon })
}

fn prune_graph<P: Clone + Eq>(graph: &mut Graph<P>, live_tags: &FxHashSet<BorTag>) {
    Rc::make_mut(&mut graph.permissions).retain(|tag, _| live_tags.contains(tag));
    graph.clear_permission_cache();
    let children_map = Rc::make_mut(&mut graph.children);
    children_map.retain(|tag, children| {
        if !live_tags.contains(tag) {
            return false;
        }
        Rc::make_mut(children).retain(|tag| live_tags.contains(tag));
        !children.is_empty()
    });
    let mut parents = FxHashMap::default();
    for (&parent, children) in children_map.iter() {
        for &child in children.iter() {
            parents.insert(child, parent);
        }
    }
    graph.parents = Rc::new(parents);
    Rc::make_mut(&mut graph.protectors).retain(|tag, _| live_tags.contains(tag));
    graph.clear_protector_cache();
    Rc::make_mut(&mut graph.exposed).retain(|tag| live_tags.contains(tag));
    Rc::make_mut(&mut graph.used).retain(|tag| live_tags.contains(tag));
    graph.clear_locality_caches();
}

impl<'tcx> EvalContextPrivExt<'tcx> for crate::MiriInterpCx<'tcx> {}
pub trait EvalContextPrivExt<'tcx>: crate::MiriInterpCxExt<'tcx> {
    fn h_reborrow(
        &mut self,
        place: &MPlaceTy<'tcx>,
        loc: Option<(AllocId, Size, ProvenanceExtra)>,
        size: Size,
        _kind: ReborrowKind,
        _ptr_type: Ty<'tcx>,
        new_tag: BorTag,
        protector: Option<ProtectorKind>,
        retag_info: RetagInfo,
    ) -> InterpResult<'tcx, bool> {
        let this = self.eval_context_mut();
        let raw_pointer_ty = crate::borrow_tracker::retag_pointer_type(_ptr_type, retag_info);
        let pointee_is_unpin =
            crate::borrow_tracker::retag_pointee_is_unpin(this, _ptr_type, retag_info);
        let retag_is_box = crate::borrow_tracker::retag_is_box(_ptr_type, retag_info);
        let source_is_raw_ptr = matches!(_ptr_type.kind(), ty::RawPtr(_, _));
        let is_protect_place = matches!(_kind, ReborrowKind::ProtectPlace);
        let is_zero_sized = size == Size::ZERO;
        let pointer_ty = raw_pointer_ty;
        let protector = match protector {
            Some(ProtectorKind::StrongProtector) => {
                let fn_id = this.frame().extra.borrow_tracker.as_ref().unwrap().fn_id;
                Some(Protector::Strong(fn_id))
            }
            Some(ProtectorKind::WeakProtector) => {
                let fn_id = this.frame().extra.borrow_tracker.as_ref().unwrap().fn_id;
                Some(Protector::Weak(fn_id))
            }
            None => None,
        };
        if let Some((alloc_id, base_offset, _orig_tag)) = loc {
            let parent_provenance =
                loc.map(|(_, _, prov)| prov).unwrap_or(ProvenanceExtra::Wildcard);
            let global = this.machine.borrow_tracker.as_ref().unwrap().borrow();
            let semantic_parent_tag = match parent_provenance {
                ProvenanceExtra::Concrete(tag) => Some(global.resolve_tag(tag)),
                ProvenanceExtra::Wildcard => None,
            };
            let source_is_wildcard = matches!(parent_provenance, ProvenanceExtra::Wildcard);
            drop(global);
            let log_protector = protector.map(|protector| {
                match protector {
                    Protector::Strong(_) => ProtectorKind::StrongProtector,
                    Protector::Weak(_) => ProtectorKind::WeakProtector,
                    Protector::None => unreachable!("protector option never stores None"),
                }
            });
            crate::borrow_tracker::log_retag_event(
                this,
                place,
                alloc_id,
                base_offset,
                size,
                parent_provenance,
                crate::borrow_tracker::LogTag::Real(new_tag),
                log_protector,
                retag_info,
                _ptr_type,
            )?;
            if !matches!(this.get_alloc_info(alloc_id).kind, AllocKind::LiveData) {
                return interp_ok(true);
            }
            let im_ranges =
                crate::borrow_tracker::retag_im_ranges(this, place, base_offset, size, _ptr_type)?;
            let mut retag_reads = Vec::new();
            let mut retag_writes = Vec::new();
            for (retag_range, im_kind) in &im_ranges {
                if retag_range.size == Size::ZERO {
                    continue;
                }
                match generated::harness_retag_runtime_access(
                    pointer_ty,
                    *im_kind,
                    pointee_is_unpin,
                    retag_is_box,
                ) {
                    Some(crate::borrow_tracker::AccessKind::Read) => retag_reads.push(*retag_range),
                    Some(crate::borrow_tracker::AccessKind::Write) =>
                        retag_writes.push(*retag_range),
                    None => {}
                }
            }
            let contexts = im_ranges
                .into_iter()
                .map(|(retag_range, im_kind)| {
                    RetagCtx {
                        alloc_id: Some(alloc_id),
                        parent_provenance,
                        semantic_parent_tag,
                        source_is_wildcard,
                        new_tag,
                        range: (retag_range.size != Size::ZERO).then_some(retag_range),
                        im_kind,
                        outside_im_kind: if place.layout.ty.is_freeze(*this.tcx, this.typing_env())
                        {
                            IMKind::Normal
                        } else {
                            IMKind::IM
                        },
                        protector,
                        kind: pointer_ty,
                        pointee_is_unpin,
                        retag_is_box,
                        source_is_raw_ptr,
                        is_protect_place,
                        is_zero_sized,
                    }
                })
                .collect::<Vec<_>>();
            let debug_enabled = harness_debug_enabled();
            let scope = alloc_range(base_offset, size);
            let im_range_count = retag_reads.len() + retag_writes.len();
            let outcome = if retag_writes.is_empty() {
                let alloc_extra = this.get_alloc_extra(alloc_id)?;
                let mut alloc = alloc_extra.borrow_tracker_h().borrow_mut();
                let global_ref = this.machine.borrow_tracker.as_ref().unwrap().borrow();
                apply_retag_rules_in_place(
                    &mut alloc,
                    contexts,
                    scope,
                    &global_ref,
                    alloc_id,
                    new_tag,
                    pointer_ty,
                    im_range_count,
                    debug_enabled,
                )?
            } else {
                let (alloc_extra, machine) = this.get_alloc_extra_mut(alloc_id)?;
                let outcome = {
                    let alloc = alloc_extra.borrow_tracker_h_mut().get_mut();
                    let global_ref = machine.borrow_tracker.as_ref().unwrap().borrow();
                    apply_retag_rules_in_place(
                        alloc,
                        contexts,
                        scope,
                        &global_ref,
                        alloc_id,
                        new_tag,
                        pointer_ty,
                        im_range_count,
                        debug_enabled,
                    )?
                };
                if let Some(data_race) = alloc_extra.data_race.as_vclocks_mut() {
                    for retag_range in &retag_writes {
                        data_race.write_non_atomic(
                            alloc_id,
                            *retag_range,
                            NaWriteType::Retag,
                            Some(place.layout.ty),
                            machine,
                        )?;
                    }
                }
                outcome
            };
            if !retag_reads.is_empty() {
                let alloc_extra = this.get_alloc_extra(alloc_id)?;
                if let Some(data_race) = alloc_extra.data_race.as_vclocks_ref() {
                    for retag_range in &retag_reads {
                        data_race.read_non_atomic(
                            alloc_id,
                            *retag_range,
                            NaReadType::Retag,
                            Some(place.layout.ty),
                            &this.machine,
                        )?;
                    }
                }
            }
            let RetagApplyOutcome { retag_created, retag_returns_fresh, tag_canon } = outcome;
            {
                let mut global = this.machine.borrow_tracker.as_mut().unwrap().borrow_mut();
                if let Some(tag_canon) = tag_canon {
                    apply_canon_delta_to_global(&mut global, &tag_canon);
                }
                if retag_created {
                    global.harness_record_tag_alloc(new_tag, alloc_id);
                }
            }
            if retag_created {
                if let Some(protect) = protector {
                    let protect_kind = match protect {
                        Protector::Strong(_) => ProtectorKind::StrongProtector,
                        Protector::Weak(_) => ProtectorKind::WeakProtector,
                        Protector::None => unreachable!("protector option never stores None"),
                    };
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
                        .borrow_mut()
                        .protected_tags
                        .insert(new_tag, protect_kind);
                }
            }
            return interp_ok(retag_returns_fresh);
        }
        interp_ok(false)
    }

    fn h_expose_tag(&self, alloc_id: AllocId, tag: BorTag) -> InterpResult<'tcx> {
        let this = self.eval_context_ref();
        match this.get_alloc_info(alloc_id).kind {
            AllocKind::LiveData => {
                let alloc_extra = this.get_alloc_extra(alloc_id)?;
                let mut global = this.machine.borrow_tracker.as_ref().unwrap().borrow_mut();
                let semantic_tag = global.resolve_tag(tag);
                let mut alloc = alloc_extra.borrow_tracker_h().borrow_mut();
                let ctx = ExposeCtx { alloc_id, tag: semantic_tag };
                if generated::EXPOSE_STATIC.iter().any(|rule| !rule(&ctx, &alloc, &global)) {
                    throw_ub_format!("borrow harness expose static rule violation");
                }
                let scope = alloc_range(Size::ZERO, alloc.locs.size());
                let effect = conjoin_scoped_phase_in_place(
                    &mut alloc,
                    &ctx,
                    scope,
                    &global,
                    generated::EXPOSE_EFFECT,
                    generated::EXPOSE_EFFECT_BLOCK,
                );
                if effect.ub {
                    throw_ub_format!("borrow harness expose effect rule violation");
                }
                let mut tag_canon = effect.tag_canon;
                let mut tag_canon_changed = effect.tag_canon_changed;
                if !generated::EXPOSE_CREATION.is_empty() {
                    let creation = conjoin_scoped_phase_in_place(
                        &mut alloc,
                        &ctx,
                        scope,
                        &global,
                        generated::EXPOSE_CREATION,
                        generated::EXPOSE_CREATION_BLOCK,
                    );
                    if creation.ub {
                        throw_ub_format!("borrow harness expose creation rule violation");
                    }
                    if creation.tag_canon_changed {
                        merge_canon_delta_unchecked(&mut tag_canon, &creation.tag_canon);
                        tag_canon_changed = true;
                    }
                }
                if tag_canon_changed {
                    apply_canon_delta_to_global(&mut global, &tag_canon);
                }
                alloc.expose_tag(semantic_tag);
                interp_ok(())
            }
            _ => interp_ok(()),
        }
    }
}

impl crate::provenance_gc::VisitProvenance for AllocationState<RuntimePermission> {
    fn visit_provenance(&self, visit: &mut crate::VisitWith<'_>) {
        for tag in collect_allocation_provenance_roots(&self.graph, &self.locs) {
            visit(None, Some(tag));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZero;

    use super::*;
    use crate::borrow_tracker::BorrowTrackerMethod;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    enum TestPerm {
        A,
        B,
        C,
    }

    fn tag(n: u64) -> BorTag {
        BorTag::new(n).unwrap()
    }

    fn tag_set<const N: usize>(tags: [BorTag; N]) -> FxHashSet<BorTag> {
        tags.into_iter().collect()
    }

    fn range(start: u64, size: u64) -> AllocRange {
        AllocRange { start: Size::from_bytes(start), size: Size::from_bytes(size) }
    }

    fn alloc_id(n: u64) -> AllocId {
        AllocId(NonZero::new(n).unwrap())
    }

    fn global() -> GlobalStateInner {
        GlobalStateInner::new(BorrowTrackerMethod::BorrowHarness, FxHashSet::default())
    }

    fn active_model_has_permissions(names: &[&str]) -> bool {
        names.iter().all(|name| generated::PERMISSION_NAMES.contains(name))
    }

    fn active_model_default_permission_is(name: &str) -> bool {
        generated::PERMISSION_NAMES.first().copied() == Some(name)
    }

    fn active_model_looks_like_tree_borrows() -> bool {
        active_model_has_permissions(&["Unique", "Reserved", "Frozen"])
            && active_model_default_permission_is("Unique")
    }

    fn run_scoped_event<Ctx>(
        alloc: &mut AllocationState<RuntimePermission>,
        ctx: &Ctx,
        scope: AllocRange,
        global: &mut GlobalStateInner,
        static_rules: &[StaticRule<RuntimePermission, Ctx>],
        effect_rules: &[ScopedRule<RuntimePermission, Ctx>],
        creation_rules: &[ScopedRule<RuntimePermission, Ctx>],
    ) {
        assert!(static_rules.iter().all(|rule| rule(ctx, alloc, global)));
        let effect = conjoin_scoped_phase(alloc, ctx, scope, global, effect_rules, None);
        assert!(!effect.ub);
        if creation_rules.is_empty() {
            if effect.tag_canon_changed {
                apply_canon_delta_to_global(global, &effect.tag_canon);
            }
            let next = allocation_from_scoped(alloc, effect);
            *alloc = next;
        } else {
            let effect_state = allocation_from_scoped(alloc, effect);
            let creation =
                conjoin_scoped_phase(&effect_state, ctx, scope, global, creation_rules, None);
            assert!(!creation.ub);
            if creation.tag_canon_changed {
                apply_canon_delta_to_global(global, &creation.tag_canon);
            }
            let next = allocation_from_scoped(&effect_state, creation);
            *alloc = next;
        }
    }

    fn access_static(
        ctx: &AccessCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> bool {
        ctx.semantic_tag.is_some()
    }

    fn access_effect(
        ctx: &AccessCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut delta = GraphDelta::default();
        let tag = ctx.semantic_tag.unwrap();
        delta.set_permission(
            tag,
            RuntimePermission::default(),
            GraphTarget::LocationGraph,
            None,
        )?;
        delta.set_used(tag, true, GraphTarget::LocationGraph, None)?;
        let mut result = ScopedRuleResult::default();
        result.push_graph_range(ctx.range, delta);
        Ok(result)
    }

    fn access_creation(
        ctx: &AccessCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut delta = GraphDelta::default();
        delta.set_exposed(ctx.semantic_tag.unwrap(), true, GraphTarget::LocationGraph, None)?;
        let mut result = ScopedRuleResult::default();
        result.push_graph_range(ctx.range, delta);
        Ok(result)
    }

    fn alloc_creation(
        ctx: &AllocCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut result = ScopedRuleResult::default();
        result.alloc_graph.set_permission(
            ctx.root_tag,
            RuntimePermission::default(),
            GraphTarget::AllocationGraph,
            None,
        )?;
        Ok(result)
    }

    fn retag_creation(
        ctx: &RetagCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut result = ScopedRuleResult::default();
        if let Some(parent) = ctx.semantic_parent_tag {
            result.set_tag_canon(ctx.new_tag, Some(parent))?;
        }
        if let Some(range) = ctx.range {
            let mut delta = GraphDelta::default();
            delta.set_permission(
                ctx.new_tag,
                RuntimePermission::default(),
                GraphTarget::LocationGraph,
                None,
            )?;
            result.push_graph_range(range, delta);
        }
        Ok(result)
    }

    fn dealloc_creation(
        ctx: &DeallocCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut result = ScopedRuleResult::default();
        if let Some(tag) = ctx.semantic_tag {
            let mut delta = GraphDelta::default();
            delta.set_used(tag, false, GraphTarget::LocationGraph, None)?;
            result.push_graph_range(range(0, ctx.size.bytes()), delta);
        }
        Ok(result)
    }

    fn fn_end_creation(
        ctx: &FnEndCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut result = ScopedRuleResult::default();
        result.set_tag_canon(ctx.tag, None)?;
        Ok(result)
    }

    fn expose_effect(
        ctx: &ExposeCtx,
        _alloc: &AllocationState<RuntimePermission>,
        _global: &GlobalStateInner,
    ) -> Result<ScopedRuleResult<RuntimePermission>, ConjoinError> {
        let mut result = ScopedRuleResult::default();
        result.alloc_graph.set_exposed(ctx.tag, true, GraphTarget::AllocationGraph, None)?;
        Ok(result)
    }

    #[test]
    fn graph_builtins_find_leaves_and_tree_membership() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::None);
        graph.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);
        graph.add_child(tag(1), tag(3), TestPerm::A, Protector::None, false);
        graph.add_child(tag(2), tag(4), TestPerm::A, Protector::None, false);

        let leaves = graph.get_leaves_in_graph(tag(1));
        assert!(leaves.contains(&tag(3)));
        assert!(leaves.contains(&tag(4)));
        assert_eq!(leaves.len(), 2);
        assert!(graph.is_local_in_tree(tag(1), tag(4)));
        assert!(!graph.is_local_in_tree(tag(3), tag(4)));
        assert!(graph.same_tree_in_graph(tag(3), tag(4)));
    }

    #[test]
    fn protected_permission_delta_checks_protectors_while_building_delta() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::Strong(7));
        graph.add_root(tag(2), TestPerm::A, Protector::None);

        let mut result = ScopedRuleResult::default();
        let delta = permission_delta_checked_protectors(
            &mut result,
            &graph,
            [tag(1), tag(2)],
            TestPerm::B,
            GraphTarget::LocationGraph,
            None,
        )
        .unwrap();

        assert!(result.ub);
        assert_eq!(delta.permissions.get(&tag(1)), Some(&Some(TestPerm::B)));
        assert_eq!(delta.permissions.get(&tag(2)), Some(&Some(TestPerm::B)));
    }

    #[test]
    fn graph_parent_index_tracks_stacked_style_reparenting() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::None);
        graph.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);
        graph.set_permission(tag(3), TestPerm::B);
        graph.set_protector(tag(3), Protector::None);
        graph.set_exposed(tag(3), false);
        graph.set_used(tag(3), false);

        graph.set_children(tag(1), tag_set([tag(3)]));
        graph.set_children(tag(3), tag_set([tag(2)]));

        graph.assert_parent_index_consistent();
        assert_eq!(graph.parent_of(tag(2)), Some(tag(3)));
        assert_eq!(graph.parent_of(tag(3)), Some(tag(1)));
        assert_eq!(graph.root_of(tag(2)), Some(tag(1)));
        assert!(graph.is_local_in_tree(tag(3), tag(2)));
        assert!(!graph.is_local_in_tree(tag(2), tag(3)));
    }

    #[test]
    fn graph_delta_reparenting_updates_parent_index() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::None);
        graph.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);
        graph.set_permission(tag(3), TestPerm::B);

        let mut delta = GraphDelta::default();
        delta.set_children(tag(1), tag_set([tag(3)]), GraphTarget::LocationGraph, None).unwrap();
        delta.set_children(tag(3), tag_set([tag(2)]), GraphTarget::LocationGraph, None).unwrap();
        delta.apply_to(&mut graph);

        graph.assert_parent_index_consistent();
        assert_eq!(graph.parent_of(tag(2)), Some(tag(3)));
        assert_eq!(graph.parent_of(tag(3)), Some(tag(1)));
        assert_eq!(graph.local_targets(tag(2)), tag_set([tag(1), tag(2), tag(3)]));
    }

    #[test]
    fn merged_defaults_populate_parent_index() {
        let raw = Graph::<TestPerm>::default();
        let mut defaults = Graph::default();
        defaults.add_root(tag(1), TestPerm::A, Protector::None);
        defaults.add_child(tag(1), tag(2), TestPerm::B, Protector::None, false);

        let merged = raw.merged_with_defaults(&defaults);

        merged.assert_parent_index_consistent();
        assert_eq!(merged.parent_of(tag(2)), Some(tag(1)));
        assert_eq!(merged.root_of(tag(2)), Some(tag(1)));
        assert!(merged.is_local_in_tree(tag(1), tag(2)));
    }

    #[test]
    fn allocation_clone_preserves_merged_graph_cache_until_mutation() {
        let mut defaults = Graph::default();
        defaults.add_root(tag(1), TestPerm::A, Protector::None);
        let locs = DedupRangeMap::new(Size::from_bytes(1), Graph::default());
        let state = AllocationState::with_parts(defaults, locs);

        let cached = state.merged_graph_at(Size::ZERO);
        let mut cloned = state.clone();
        let cloned_cached = cloned.merged_graph_at(Size::ZERO);
        assert!(Rc::ptr_eq(&cached, &cloned_cached));

        cloned.graph.set_exposed(tag(1), true);
        cloned.clear_merged_graph_cache();
        let after_mutation = cloned.merged_graph_at(Size::ZERO);
        assert!(!Rc::ptr_eq(&cloned_cached, &after_mutation));
    }

    #[test]
    fn scoped_output_preserves_unaffected_merged_graph_cache_entries() {
        let mut defaults = Graph::default();
        defaults.add_root(tag(1), TestPerm::A, Protector::None);
        let locs = DedupRangeMap::new(Size::from_bytes(2), Graph::default());
        let state = AllocationState::with_parts(defaults, locs);

        let cached_0 = state.merged_graph_at(Size::from_bytes(0));
        let cached_1 = state.merged_graph_at(Size::from_bytes(1));

        let mut graphs = state.locs.clone();
        let mut changed_delta = GraphDelta::default();
        changed_delta
            .set_permission(tag(2), TestPerm::B, GraphTarget::LocationGraph, Some(1))
            .unwrap();
        for (_, graph) in graphs.iter_mut(Size::from_bytes(1), Size::from_bytes(1)) {
            changed_delta.apply_to(graph);
        }
        graphs.merge_adjacent_thorough();

        let mut graph_deltas =
            DedupRangeMap::new(state.locs.size(), GraphDelta::<TestPerm>::default());
        for (_, delta) in graph_deltas.iter_mut(Size::from_bytes(1), Size::from_bytes(1)) {
            *delta = changed_delta.clone();
        }

        let output = ScopedConjoinOutput {
            ub: false,
            graphs: Some(graphs),
            alloc_graph: None,
            graph_deltas,
            alloc_graph_delta: GraphDelta::default(),
            tag_canon: FxHashMap::default(),
            tag_canon_changed: false,
            retag_returns_fresh: false,
        };
        let next = AllocationState::with_scoped_output(&state, output);

        assert!(Rc::ptr_eq(&cached_0, &next.merged_graph_at(Size::from_bytes(0))));
        assert!(!Rc::ptr_eq(&cached_1, &next.merged_graph_at(Size::from_bytes(1))));
    }

    #[test]
    fn removed_tags_delta_prunes_merged_default_children() {
        let mut defaults = Graph::default();
        defaults.add_root(tag(1), TestPerm::A, Protector::None);
        defaults.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);

        let mut raw = Graph::default();
        raw.set_permission(tag(3), TestPerm::B);
        raw.set_children(tag(1), tag_set([tag(3)]));

        let merged = MergedGraphView::new(&raw, &defaults);
        let delta = removed_tags_graph_delta(&merged, &tag_set([tag(2)])).unwrap();

        assert_eq!(delta.permissions.get(&tag(2)), Some(&None));
        assert_eq!(delta.children.get(&tag(1)), Some(&tag_set([tag(3)])));
    }

    #[test]
    fn graph_depth_cache_tracks_reparenting_and_maximal_candidates() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::None);
        graph.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);
        graph.add_child(tag(2), tag(3), TestPerm::A, Protector::None, false);
        graph.add_child(tag(1), tag(4), TestPerm::A, Protector::None, false);

        assert_eq!(graph.tag_depth(tag(3)), Some(2));
        assert_eq!(graph.choose_maximal_local_candidate([tag(2), tag(3), tag(4)]), Some(tag(3)));

        graph.set_children(tag(1), tag_set([tag(4)]));
        graph.set_children(tag(4), tag_set([tag(2)]));

        graph.assert_parent_index_consistent();
        assert_eq!(graph.parent_of(tag(2)), Some(tag(4)));
        assert_eq!(graph.tag_depth(tag(3)), Some(3));
        assert_eq!(graph.choose_maximal_local_candidate([tag(2), tag(3)]), Some(tag(3)));
    }

    #[test]
    fn nonlocal_permission_conflicts_follow_branch_paths() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::None);
        graph.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);
        graph.add_child(tag(2), tag(3), TestPerm::A, Protector::None, false);
        graph.add_child(tag(1), tag(4), TestPerm::B, Protector::None, false);
        graph.add_child(tag(4), tag(5), TestPerm::A, Protector::None, false);
        graph.add_child(tag(2), tag(6), TestPerm::A, Protector::None, false);
        graph.add_child(tag(6), tag(7), TestPerm::B, Protector::None, false);
        graph.add_root(tag(8), TestPerm::A, Protector::None);
        graph.add_child(tag(8), tag(9), TestPerm::B, Protector::None, false);

        let conflicts = graph.nonlocal_permission_conflict_targets(Some(tag(3)), &TestPerm::A);

        assert_eq!(conflicts, tag_set([tag(4), tag(5), tag(7), tag(9)]));
    }

    #[test]
    fn graph_delta_without_noops_compares_effective_defaults_lazily() {
        let raw = Graph::<TestPerm>::default();
        let mut defaults = Graph::default();
        defaults.add_root(tag(1), TestPerm::A, Protector::Strong(7));
        defaults.add_child(tag(1), tag(2), TestPerm::B, Protector::None, false);
        defaults.set_exposed(tag(1), true);
        defaults.set_used(tag(2), true);

        let mut noops = GraphDelta::default();
        noops.set_permission(tag(1), TestPerm::A, GraphTarget::LocationGraph, None).unwrap();
        noops.set_children(tag(1), tag_set([tag(2)]), GraphTarget::LocationGraph, None).unwrap();
        noops
            .set_protector(tag(1), Protector::Strong(7), GraphTarget::LocationGraph, None)
            .unwrap();
        noops.set_exposed(tag(1), true, GraphTarget::LocationGraph, None).unwrap();
        noops.set_used(tag(2), true, GraphTarget::LocationGraph, None).unwrap();

        assert!(noops.without_noops_with_defaults(&raw, &defaults).is_empty());
        assert!(noops.clone().into_without_noops_with_defaults(&raw, &defaults).is_empty());

        let mut raw = Graph::default();
        raw.set_children(tag(1), tag_set([tag(3)]));
        let mut union_noop = GraphDelta::default();
        union_noop
            .set_children(tag(1), tag_set([tag(2), tag(3)]), GraphTarget::LocationGraph, None)
            .unwrap();
        assert!(union_noop.without_noops_with_defaults(&raw, &defaults).is_empty());
        assert!(union_noop.clone().into_without_noops_with_defaults(&raw, &defaults).is_empty());

        let mut changed = GraphDelta::default();
        changed
            .set_children(tag(1), tag_set([tag(2), tag(4)]), GraphTarget::LocationGraph, None)
            .unwrap();
        assert_eq!(
            changed.without_noops_with_defaults(&raw, &defaults),
            changed.into_without_noops_with_defaults(&raw, &defaults)
        );
    }

    #[test]
    fn prune_graph_removes_dead_parent_edges() {
        let mut graph = Graph::default();
        graph.add_root(tag(1), TestPerm::A, Protector::None);
        graph.add_child(tag(1), tag(2), TestPerm::A, Protector::None, false);
        graph.add_child(tag(2), tag(3), TestPerm::A, Protector::None, false);

        prune_graph(&mut graph, &tag_set([tag(1), tag(2)]));

        graph.assert_parent_index_consistent();
        assert_eq!(graph.parent_of(tag(2)), Some(tag(1)));
        assert_eq!(graph.parent_of(tag(3)), None);
        assert_eq!(graph.root_of(tag(2)), Some(tag(1)));
        assert!(!graph.in_graph(tag(3)));
    }

    #[test]
    fn empty_children_do_not_create_tag_presence() {
        let mut graph = Graph::<TestPerm>::default();
        graph.set_children(tag(1), tag_set([tag(2)]));
        graph.set_children(tag(1), FxHashSet::default());

        graph.assert_parent_index_consistent();
        assert!(!graph.children.contains_key(&tag(1)));
        assert_eq!(graph.parent_of(tag(2)), None);

        let mut state = AllocationState::<RuntimePermission>::new(Size::from_bytes(1));
        let mut add = GraphDelta::default();
        add.set_children_unchecked(tag(1), [tag(2)]);
        assert!(state.apply_graph_delta_in_place_unchecked(range(0, 1), &add));
        assert!(state.tags_snapshot().into_iter().any(|seen| seen == tag(1)));

        let mut remove = GraphDelta::default();
        remove.set_children_unchecked(tag(1), std::iter::empty::<BorTag>());
        assert!(state.apply_graph_delta_in_place_unchecked(range(0, 1), &remove));
        assert!(!state.tags_snapshot().into_iter().any(|seen| seen == tag(1)));
    }

    #[test]
    fn allocation_visit_provenance_does_not_self_root_internal_children() {
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(1));
        let root = tag(1);
        let child = tag(2);
        alloc.graph.add_root(root, RuntimePermission::default(), Protector::None);
        alloc.graph.add_child(root, child, RuntimePermission::default(), Protector::None, false);

        let mut visited = FxHashSet::default();
        crate::provenance_gc::VisitProvenance::visit_provenance(&alloc, &mut |_, tag| {
            if let Some(tag) = tag {
                visited.insert(tag);
            }
        });

        assert!(visited.contains(&root));
        assert!(!visited.contains(&child));
    }

    #[test]
    fn remove_unreachable_tags_keeps_live_ancestors_but_prunes_dead_leaves() {
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(1));
        let root = tag(1);
        let mid = tag(2);
        let live = tag(3);
        let dead = tag(4);
        alloc.graph.add_root(root, RuntimePermission::default(), Protector::None);
        alloc.graph.add_child(root, mid, RuntimePermission::default(), Protector::None, false);
        alloc.graph.add_child(mid, live, RuntimePermission::default(), Protector::None, false);
        alloc.graph.add_child(mid, dead, RuntimePermission::default(), Protector::None, false);

        alloc.remove_unreachable_tags(&tag_set([live]));

        alloc.graph.assert_parent_index_consistent();
        assert!(alloc.graph.in_graph(root));
        assert!(alloc.graph.in_graph(mid));
        assert!(alloc.graph.in_graph(live));
        assert!(!alloc.graph.in_graph(dead));
        assert_eq!(alloc.graph.parent_of(mid), Some(root));
        assert_eq!(alloc.graph.parent_of(live), Some(mid));
        assert_eq!(alloc.graph.parent_of(dead), None);
    }

    #[test]
    fn global_gc_keeps_redirect_targets_but_drops_dead_redirect_sources() {
        let mut global = global();
        let live_source = tag(1);
        let semantic_target = tag(2);
        let dead_source = tag(3);
        let alloc = alloc_id(1);
        global.harness_record_tag_alloc(live_source, alloc);
        global.harness_record_tag_alloc(semantic_target, alloc);
        global.harness_record_tag_alloc(dead_source, alloc);
        global.harness_set_tag_canon(live_source, semantic_target);
        global.harness_set_tag_canon(dead_source, semantic_target);

        global.remove_unreachable_tags(&tag_set([live_source]));

        assert_eq!(global.resolve_tag(live_source), semantic_target);
        assert!(global.tag_redirects.contains_key(&live_source));
        assert!(!global.tag_redirects.contains_key(&dead_source));
        assert_eq!(global.harness_tag_alloc_of(semantic_target), Some(alloc));
        assert_eq!(global.harness_tag_alloc_of(dead_source), None);
    }

    #[test]
    fn dual_conjoin_merges_independent_updates() {
        let old_graph = Graph::default();
        let old_alloc_graph = Graph::default();
        let old_canon = FxHashMap::default();

        let mut left = DualRuleResult::default();
        left.graph.set_permission(tag(1), TestPerm::A, GraphTarget::LocationGraph, None).unwrap();

        let mut right = DualRuleResult::default();
        right
            .alloc_graph
            .set_permission(tag(2), TestPerm::B, GraphTarget::AllocationGraph, None)
            .unwrap();
        right.set_tag_canon(tag(3), Some(tag(1))).unwrap();

        let merged =
            conjoin_dual_graph_rules(&old_graph, &old_alloc_graph, &old_canon, [left, right])
                .unwrap();

        assert!(!merged.ub);
        assert_eq!(merged.graph.permission(tag(1)), Some(&TestPerm::A));
        assert_eq!(merged.alloc_graph.permission(tag(2)), Some(&TestPerm::B));
        assert_eq!(merged.tag_canon.get(&tag(3)), Some(&Some(tag(1))));
    }

    #[test]
    fn dual_conjoin_rejects_conflicting_permission_updates() {
        let old_graph = Graph::default();
        let old_alloc_graph = Graph::default();
        let old_canon = FxHashMap::default();

        let mut left = DualRuleResult::default();
        left.graph.set_permission(tag(1), TestPerm::A, GraphTarget::LocationGraph, None).unwrap();

        let mut right = DualRuleResult::default();
        right.graph.set_permission(tag(1), TestPerm::B, GraphTarget::LocationGraph, None).unwrap();

        let err = conjoin_dual_graph_rules(&old_graph, &old_alloc_graph, &old_canon, [left, right])
            .unwrap_err();
        assert_eq!(
            err,
            ConjoinError::GraphFieldConflict {
                target: GraphTarget::LocationGraph,
                field: GraphField::Permissions,
                tag: tag(1),
                offset: None,
            }
        );
    }

    #[test]
    fn scoped_conjoin_only_touches_the_requested_range() {
        let old_graphs = DedupRangeMap::new(Size::from_bytes(8), Graph::<TestPerm>::default());
        let old_alloc_graph = Graph::default();
        let old_canon = FxHashMap::default();

        let mut delta = GraphDelta::default();
        delta.set_permission(tag(1), TestPerm::C, GraphTarget::LocationGraph, Some(2)).unwrap();
        let mut result = ScopedRuleResult::default();
        result.push_graph_range(range(2, 2), delta);

        let merged = conjoin_scoped_loc_graph_alloc_rules(
            &old_graphs,
            range(2, 2),
            &old_alloc_graph,
            &old_canon,
            [result],
        )
        .unwrap();

        assert!(!merged.ub);
        let merged_graphs =
            merged.graphs.as_ref().expect("location graph updates should be materialized");
        assert!(
            merged_graphs
                .iter(Size::from_bytes(0), Size::from_bytes(2))
                .all(|(_, g)| !g.in_graph(tag(1)))
        );
        assert!(
            merged_graphs
                .iter(Size::from_bytes(2), Size::from_bytes(2))
                .all(|(_, g)| g.permission(tag(1)) == Some(&TestPerm::C))
        );
        assert!(
            merged_graphs
                .iter(Size::from_bytes(4), Size::from_bytes(4))
                .all(|(_, g)| !g.in_graph(tag(1)))
        );
    }

    #[test]
    fn scoped_conjoin_rejects_conflicting_overlapping_updates() {
        let old_graphs = DedupRangeMap::new(Size::from_bytes(8), Graph::<TestPerm>::default());
        let old_alloc_graph = Graph::default();
        let old_canon = FxHashMap::default();

        let mut left_delta = GraphDelta::default();
        left_delta
            .set_permission(tag(1), TestPerm::A, GraphTarget::LocationGraph, Some(2))
            .unwrap();
        let mut left = ScopedRuleResult::default();
        left.push_graph_range(range(2, 3), left_delta);

        let mut right_delta = GraphDelta::default();
        right_delta
            .set_permission(tag(1), TestPerm::B, GraphTarget::LocationGraph, Some(3))
            .unwrap();
        let mut right = ScopedRuleResult::default();
        right.push_graph_range(range(3, 2), right_delta);

        let err = conjoin_scoped_loc_graph_alloc_rules(
            &old_graphs,
            range(2, 3),
            &old_alloc_graph,
            &old_canon,
            [left, right],
        )
        .unwrap_err();

        assert_eq!(
            err,
            ConjoinError::GraphFieldConflict {
                target: GraphTarget::LocationGraph,
                field: GraphField::Permissions,
                tag: tag(1),
                offset: Some(3),
            }
        );
    }

    #[test]
    fn access_event_shell_applies_static_effect_and_creation() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(8));
        let tag1 = tag(1);
        let ctx = AccessCtx {
            alloc_id: alloc_id(1),
            access_kind: crate::borrow_tracker::AccessKind::Read,
            provenance: ProvenanceExtra::Concrete(tag1),
            semantic_tag: Some(tag1),
            source_is_wildcard: false,
            range: range(2, 2),
        };
        run_scoped_event(
            &mut alloc,
            &ctx,
            ctx.range,
            &mut global,
            &[access_static],
            &[access_effect],
            &[access_creation],
        );
        assert!(
            alloc
                .locs
                .iter(Size::from_bytes(2), Size::from_bytes(2))
                .all(|(_, g)| g.is_used(tag1) && g.is_exposed(tag1))
        );
    }

    #[test]
    fn alloc_event_shell_can_initialize_alloc_graph() {
        let mut global = global();
        let root = tag(10);
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(4));
        let ctx = AllocCtx {
            alloc_id: alloc_id(2),
            root_tag: root,
            alloc_size: Size::from_bytes(4),
            kind: BorrowAllocKind::Rust,
        };
        global.harness_record_tag_alloc(root, ctx.alloc_id);
        global.harness_set_tag_canon(root, root);
        run_scoped_event(&mut alloc, &ctx, range(0, 4), &mut global, &[], &[], &[alloc_creation]);
        assert_eq!(alloc.graph.permission(root), Some(&RuntimePermission::default()));
    }

    #[test]
    fn tag_locs_only_returns_segments_where_tag_is_present() {
        let alloc = alloc_id(9);
        let t1 = tag(1);
        let t2 = tag(2);
        let mut locs = DedupRangeMap::new(Size::from_bytes(4), Graph::default());
        for (_, graph) in locs.iter_mut(Size::from_bytes(0), Size::from_bytes(2)) {
            graph.set_permission(t1, RuntimePermission::default());
        }
        for (_, graph) in locs.iter_mut(Size::from_bytes(2), Size::from_bytes(2)) {
            graph.set_permission(t2, RuntimePermission::default());
        }
        let mut state = HarnessState::<RuntimePermission>::default();
        state.tag_alloc.insert(t1, alloc);
        state.tag_alloc.insert(t2, alloc);
        state.alloc_graphs.insert(alloc, AllocationState::with_parts(Graph::default(), locs));

        assert_eq!(state.tag_locs(t1), vec![0..2]);
        assert_eq!(state.tag_locs(t2), vec![2..4]);
    }

    #[test]
    fn retag_event_shell_can_update_canonical_tag_map() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(8));
        let old = tag(1);
        let new = tag(2);
        global.harness_record_tag_alloc(old, alloc_id(3));
        global.harness_set_tag_canon(old, old);
        let ctx = RetagCtx {
            alloc_id: Some(alloc_id(3)),
            parent_provenance: ProvenanceExtra::Concrete(old),
            semantic_parent_tag: Some(old),
            source_is_wildcard: false,
            new_tag: new,
            range: Some(range(0, 4)),
            im_kind: IMKind::Normal,
            outside_im_kind: IMKind::Normal,
            protector: None,
            kind: PointerType::Mut,
            pointee_is_unpin: true,
            retag_is_box: false,
            source_is_raw_ptr: false,
            is_protect_place: false,
            is_zero_sized: false,
        };
        run_scoped_event(
            &mut alloc,
            &ctx,
            ctx.range.unwrap(),
            &mut global,
            &[],
            &[],
            &[retag_creation],
        );
        assert_eq!(global.resolve_tag(new), old);
    }

    #[test]
    fn dealloc_event_shell_can_apply_touched_location_updates() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(8));
        let tag1 = tag(1);
        for (_, g) in alloc.locs.iter_mut(Size::from_bytes(0), Size::from_bytes(4)) {
            g.set_permission(tag1, RuntimePermission::default());
            g.set_used(tag1, true);
        }
        let ctx = DeallocCtx {
            alloc_id: alloc_id(4),
            provenance: ProvenanceExtra::Concrete(tag1),
            semantic_tag: Some(tag1),
            source_is_wildcard: false,
            size: Size::from_bytes(4),
        };
        run_scoped_event(&mut alloc, &ctx, range(0, 4), &mut global, &[], &[], &[dealloc_creation]);
        assert!(
            alloc
                .locs
                .iter(Size::from_bytes(0), Size::from_bytes(4))
                .all(|(_, g)| !g.is_used(tag1))
        );
    }

    #[test]
    fn fn_end_event_shell_can_remove_canonical_mapping() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(4));
        let tag1 = tag(1);
        global.harness_set_tag_canon(tag1, tag1);
        let ctx = FnEndCtx { alloc_id: alloc_id(5), tag: tag1, function_id: 7 };
        run_scoped_event(&mut alloc, &ctx, range(0, 4), &mut global, &[], &[], &[fn_end_creation]);
        assert!(!global.tag_redirects.contains_key(&tag1));
    }

    #[test]
    fn expose_event_shell_can_update_alloc_graph_and_hardcoded_expose() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(4));
        let tag1 = tag(1);
        let ctx = ExposeCtx { alloc_id: alloc_id(6), tag: tag1 };
        run_scoped_event(&mut alloc, &ctx, range(0, 4), &mut global, &[], &[expose_effect], &[]);
        alloc.expose_tag(tag1);
        assert!(alloc.graph.is_exposed(tag1));
    }

    #[test]
    fn tree_alternate_read_write_transitions() {
        if !active_model_looks_like_tree_borrows() {
            return;
        }

        let mut global = global();
        let alloc_id = alloc_id(9);
        let root = tag(100);
        let child = tag(101);

        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(1));
        global.harness_record_tag_alloc(root, alloc_id);
        global.harness_set_tag_canon(root, root);
        alloc.graph.set_permission(root, RuntimePermission::default());
        alloc.graph.set_protector(root, Protector::None);
        alloc.graph.set_children(root, FxHashSet::default());
        for (_, graph) in alloc.locs.iter_mut(Size::from_bytes(0), Size::from_bytes(1)) {
            graph.set_used(root, true);
        }

        let retag = RetagCtx {
            alloc_id: Some(alloc_id),
            parent_provenance: ProvenanceExtra::Concrete(root),
            semantic_parent_tag: Some(root),
            source_is_wildcard: false,
            new_tag: child,
            range: Some(range(0, 1)),
            im_kind: IMKind::Normal,
            outside_im_kind: IMKind::Normal,
            protector: None,
            kind: PointerType::Mut,
            pointee_is_unpin: true,
            retag_is_box: false,
            source_is_raw_ptr: false,
            is_protect_place: false,
            is_zero_sized: false,
        };
        run_scoped_event(
            &mut alloc,
            &retag,
            retag.range.unwrap(),
            &mut global,
            generated::RETAG_STATIC,
            generated::RETAG_EFFECT,
            generated::RETAG_CREATION,
        );
        let child_permission = alloc
            .locs
            .iter(Size::from_bytes(0), Size::from_bytes(1))
            .next()
            .unwrap()
            .1
            .merged_with_defaults(&alloc.graph)
            .permission(child)
            .map(|permission| format!("{permission:?}"));
        assert_eq!(child_permission.as_deref(), Some("Reserved"));

        let read_root = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Read,
            provenance: ProvenanceExtra::Concrete(root),
            semantic_tag: Some(root),
            source_is_wildcard: false,
            range: range(0, 1),
        };
        run_scoped_event(
            &mut alloc,
            &read_root,
            read_root.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );

        let write_child = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Write,
            provenance: ProvenanceExtra::Concrete(child),
            semantic_tag: Some(child),
            source_is_wildcard: false,
            range: range(0, 1),
        };
        run_scoped_event(
            &mut alloc,
            &write_child,
            write_child.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );
        assert_eq!(
            alloc
                .locs
                .iter(Size::from_bytes(0), Size::from_bytes(1))
                .next()
                .unwrap()
                .1
                .merged_with_defaults(&alloc.graph)
                .permission(child),
            Some(&RuntimePermission::default())
        );

        run_scoped_event(
            &mut alloc,
            &read_root,
            read_root.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );
        let merged = alloc
            .locs
            .iter(Size::from_bytes(0), Size::from_bytes(1))
            .next()
            .unwrap()
            .1
            .merged_with_defaults(&alloc.graph);
        assert_eq!(
            merged.permission(child).map(|permission| format!("{permission:?}")).as_deref(),
            Some("Frozen")
        );
        assert!(
            generated::ACCESS_STATIC.iter().any(|rule| !rule(&write_child, &alloc, &global)),
            "final write should be rejected once the child becomes Frozen",
        );
    }

    #[test]
    fn tree_alternate_read_write_logged_sequence() {
        if !active_model_looks_like_tree_borrows() {
            return;
        }

        let mut global = global();
        let alloc_id = alloc_id(10);
        let root = tag(200);
        let mid = tag(201);
        let child = tag(202);

        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(1));
        global.harness_record_tag_alloc(root, alloc_id);
        global.harness_set_tag_canon(root, root);
        alloc.graph.set_permission(root, RuntimePermission::default());
        alloc.graph.set_protector(root, Protector::None);
        alloc.graph.set_children(root, FxHashSet::default());
        for (_, graph) in alloc.locs.iter_mut(Size::from_bytes(0), Size::from_bytes(1)) {
            graph.set_used(root, true);
        }

        let retag_mid = RetagCtx {
            alloc_id: Some(alloc_id),
            parent_provenance: ProvenanceExtra::Concrete(root),
            semantic_parent_tag: Some(root),
            source_is_wildcard: false,
            new_tag: mid,
            range: Some(range(0, 1)),
            im_kind: IMKind::Normal,
            outside_im_kind: IMKind::Normal,
            protector: None,
            kind: PointerType::Mut,
            pointee_is_unpin: true,
            retag_is_box: false,
            source_is_raw_ptr: false,
            is_protect_place: false,
            is_zero_sized: false,
        };
        run_scoped_event(
            &mut alloc,
            &retag_mid,
            retag_mid.range.unwrap(),
            &mut global,
            generated::RETAG_STATIC,
            generated::RETAG_EFFECT,
            generated::RETAG_CREATION,
        );
        let retag_child = RetagCtx {
            alloc_id: Some(alloc_id),
            parent_provenance: ProvenanceExtra::Concrete(mid),
            semantic_parent_tag: Some(mid),
            source_is_wildcard: false,
            new_tag: child,
            range: Some(range(0, 1)),
            im_kind: IMKind::Normal,
            outside_im_kind: IMKind::Normal,
            protector: None,
            kind: PointerType::Mut,
            pointee_is_unpin: true,
            retag_is_box: false,
            source_is_raw_ptr: false,
            is_protect_place: false,
            is_zero_sized: false,
        };
        run_scoped_event(
            &mut alloc,
            &retag_child,
            retag_child.range.unwrap(),
            &mut global,
            generated::RETAG_STATIC,
            generated::RETAG_EFFECT,
            generated::RETAG_CREATION,
        );

        let read_root = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Read,
            provenance: ProvenanceExtra::Concrete(root),
            semantic_tag: Some(root),
            source_is_wildcard: false,
            range: range(0, 1),
        };
        let read_child = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Read,
            provenance: ProvenanceExtra::Concrete(child),
            semantic_tag: Some(child),
            source_is_wildcard: false,
            range: range(0, 1),
        };
        let write_child = AccessCtx {
            alloc_id,
            access_kind: crate::borrow_tracker::AccessKind::Write,
            provenance: ProvenanceExtra::Concrete(child),
            semantic_tag: Some(child),
            source_is_wildcard: false,
            range: range(0, 1),
        };

        run_scoped_event(
            &mut alloc,
            &read_root,
            read_root.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );
        run_scoped_event(
            &mut alloc,
            &read_child,
            read_child.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );
        run_scoped_event(
            &mut alloc,
            &write_child,
            write_child.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );
        run_scoped_event(
            &mut alloc,
            &read_root,
            read_root.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );
        run_scoped_event(
            &mut alloc,
            &read_child,
            read_child.range,
            &mut global,
            generated::ACCESS_STATIC,
            generated::ACCESS_EFFECT,
            generated::ACCESS_CREATION,
        );

        let merged = alloc
            .locs
            .iter(Size::from_bytes(0), Size::from_bytes(1))
            .next()
            .unwrap()
            .1
            .merged_with_defaults(&alloc.graph);
        assert_eq!(
            merged.permission(child).map(|permission| format!("{permission:?}")).as_deref(),
            Some("Frozen")
        );
        assert!(
            generated::ACCESS_STATIC.iter().any(|rule| !rule(&write_child, &alloc, &global)),
            "final write should be rejected for the logged runtime sequence",
        );
    }
}
