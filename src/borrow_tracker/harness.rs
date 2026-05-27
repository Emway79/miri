#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;
use rustc_abi::Size;
use rustc_const_eval::interpret::AllocRange;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_middle::ty::Ty;
use rustc_middle::ty::layout::HasTypingEnv;
use std::time::{Duration, Instant};

use crate::borrow_tracker::stacked_borrows::diagnostics::RetagInfo;
use crate::borrow_tracker::{
    BorTag, BorrowAllocKind, GlobalState, GlobalStateInner, IMKind, PointerType, Protector, ProtectorKind,
    ReborrowKind,
};
use crate::concurrency::data_race::{NaReadType, NaWriteType};
use crate::data_structures::dedup_range_map::DedupRangeMap;
use crate::*;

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
    pub permissions: FxHashMap<BorTag, P>,
    pub children: FxHashMap<BorTag, FxHashSet<BorTag>>,
    pub parents: FxHashMap<BorTag, BorTag>,
    pub protectors: FxHashMap<BorTag, Protector>,
    pub exposed: FxHashSet<BorTag>,
    pub used: FxHashSet<BorTag>,
    local_cache: RefCell<FxHashMap<(BorTag, BorTag), bool>>,
    same_tree_cache: RefCell<FxHashMap<(BorTag, BorTag), bool>>,
}

impl<P: Clone> Clone for Graph<P> {
    fn clone(&self) -> Self {
        Self {
            permissions: self.permissions.clone(),
            children: self.children.clone(),
            parents: self.parents.clone(),
            protectors: self.protectors.clone(),
            exposed: self.exposed.clone(),
            used: self.used.clone(),
            local_cache: RefCell::default(),
            same_tree_cache: RefCell::default(),
        }
    }
}

impl<P: PartialEq> PartialEq for Graph<P> {
    fn eq(&self, other: &Self) -> bool {
        self.permissions == other.permissions
            && self.children == other.children
            && self.parents == other.parents
            && self.protectors == other.protectors
            && self.exposed == other.exposed
            && self.used == other.used
    }
}

impl<P: Eq> Eq for Graph<P> {
}

impl<P> Default for Graph<P> {
    fn default() -> Self {
        Self {
            permissions: FxHashMap::default(),
            children: FxHashMap::default(),
            parents: FxHashMap::default(),
            protectors: FxHashMap::default(),
            exposed: FxHashSet::default(),
            used: FxHashSet::default(),
            local_cache: RefCell::default(),
            same_tree_cache: RefCell::default(),
        }
    }
}

impl<P: Clone + Eq> Graph<P> {
    pub fn permission(&self, tag: BorTag) -> Option<&P> {
        self.permissions.get(&tag)
    }

    pub fn children_of(&self, tag: BorTag) -> FxHashSet<BorTag> {
        self.children.get(&tag).cloned().unwrap_or_default()
    }

    fn parent_of(&self, child: BorTag) -> Option<BorTag> {
        self.parents.get(&child).copied()
    }

    fn rebuild_parents(&mut self) {
        self.parents.clear();
        for (&parent, children) in &self.children {
            for &child in children {
                self.parents.insert(child, parent);
            }
        }
        self.local_cache.get_mut().clear();
        self.same_tree_cache.get_mut().clear();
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

    pub fn merged_with_defaults(&self, defaults: &Self) -> Self {
        let mut merged = self.clone();
        for (&tag, perm) in &defaults.permissions {
            merged.permissions.entry(tag).or_insert_with(|| perm.clone());
        }
        for (&tag, children) in &defaults.children {
            merged.children.entry(tag).or_default().extend(children.iter().copied());
        }
        for (&tag, protector) in &defaults.protectors {
            merged.protectors.entry(tag).or_insert(*protector);
        }
        for &tag in &defaults.exposed {
            merged.exposed.insert(tag);
        }
        for &tag in &defaults.used {
            merged.used.insert(tag);
        }
        merged.rebuild_parents();
        merged
    }

    pub fn without_defaults(&self, defaults: &Self) -> Self {
        let mut raw = Self::default();

        for (&tag, perm) in &self.permissions {
            if defaults.permission(tag) != Some(perm) {
                raw.permissions.insert(tag, perm.clone());
            }
        }
        for &tag in self.children.keys().chain(defaults.children.keys()) {
            let children = self.children_of(tag);
            if let Some(children) = defaults.children.get(&tag) {
                if children != &self.children_of(tag) {
                    raw.children.insert(tag, self.children_of(tag));
                }
            } else if self.children.contains_key(&tag) {
                raw.children.insert(tag, children);
            }
        }
        for (&tag, protector) in &self.protectors {
            if defaults.protector(tag) != *protector {
                raw.protectors.insert(tag, *protector);
            }
        }
        for &tag in &self.exposed {
            if !defaults.is_exposed(tag) {
                raw.exposed.insert(tag);
            }
        }
        for &tag in &self.used {
            if !defaults.is_used(tag) {
                raw.used.insert(tag);
            }
        }

        raw.rebuild_parents();

        raw
    }

    pub fn is_local_in_tree(&self, tag_ref: BorTag, tag_find: BorTag) -> bool {
        if !self.in_graph(tag_ref) || !self.in_graph(tag_find) {
            return false;
        }
        if let Some(&cached) = self.local_cache.borrow().get(&(tag_ref, tag_find)) {
            return cached;
        }
        let mut current = Some(tag_find);
        let mut found = false;
        while let Some(tag) = current {
            if tag == tag_ref {
                found = true;
                break;
            }
            current = self.parent_of(tag);
        }
        self.local_cache.borrow_mut().insert((tag_ref, tag_find), found);
        found
    }

    pub fn is_foreign_in_tree(&self, tag_ref: BorTag, tag_find: BorTag) -> bool {
        !self.is_local_in_tree(tag_ref, tag_find)
    }

    pub fn roots(&self) -> FxHashSet<BorTag> {
        let mut roots: FxHashSet<BorTag> = self.permissions.keys().copied().collect();
        for children in self.children.values() {
            for child in children {
                roots.remove(child);
            }
        }
        roots
    }

    pub fn tags_in_graph(&self) -> FxHashSet<BorTag> {
        self.permissions.keys().copied().collect()
    }

    pub fn exposed_tags_in_graph(&self) -> FxHashSet<BorTag> {
        self.exposed
            .iter()
            .copied()
            .filter(|tag| self.in_graph(*tag))
            .collect()
    }

    pub fn local_targets(&self, tag: BorTag) -> FxHashSet<BorTag> {
        if !self.in_graph(tag) {
            return FxHashSet::default();
        }

        let mut targets = FxHashSet::default();
        let mut seen = FxHashSet::default();
        let mut current = Some(tag);
        while let Some(tag) = current {
            if !seen.insert(tag) || !self.in_graph(tag) {
                break;
            }
            targets.insert(tag);
            current = self.parent_of(tag);
        }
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
        let local = self.local_targets(tag);
        self.tree_targets(tag)
            .into_iter()
            .filter(|target| !local.contains(target))
            .collect()
    }

    pub fn root_of(&self, tag: BorTag) -> Option<BorTag> {
        if !self.in_graph(tag) {
            return None;
        }
        let mut root = tag;
        while let Some(parent) = self.parent_of(root) {
            root = parent;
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
        let mut root1 = tag1;
        while let Some(parent) = self.parent_of(root1) {
            root1 = parent;
        }
        let mut root2 = tag2;
        while let Some(parent) = self.parent_of(root2) {
            root2 = parent;
        }
        let same = root1 == root2;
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
            } else {
                stack.extend(children.into_iter().flatten().copied());
            }
        }
        leaves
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
        self.permissions.insert(tag, perm);
    }

    pub fn set_children(&mut self, tag: BorTag, children: FxHashSet<BorTag>) {
        if let Some(old_children) = self.children.get(&tag) {
            for &child in old_children {
                if self.parents.get(&child) == Some(&tag) {
                    self.parents.remove(&child);
                }
            }
        }
        for &child in &children {
            self.parents.insert(child, tag);
        }
        self.children.insert(tag, children);
        self.local_cache.get_mut().clear();
        self.same_tree_cache.get_mut().clear();
    }

    pub fn set_protector(&mut self, tag: BorTag, protector: Protector) {
        if protector == Protector::None {
            self.protectors.remove(&tag);
        } else {
            self.protectors.insert(tag, protector);
        }
    }

    pub fn set_exposed(&mut self, tag: BorTag, exposed: bool) {
        if exposed {
            self.exposed.insert(tag);
        } else {
            self.exposed.remove(&tag);
        }
    }

    pub fn set_used(&mut self, tag: BorTag, used: bool) {
        if used {
            self.used.insert(tag);
        } else {
            self.used.remove(&tag);
        }
    }
}

pub(crate) fn harness_debug_enabled() -> bool {
    std::env::var_os("HARNESS_DEBUG").is_some()
        || std::env::var_os("BORROW_HARNESS_DEBUG").is_some()
}

fn harness_profile_enabled() -> bool {
    std::env::var_os("HARNESS_PROFILE").is_some()
        || std::env::var_os("BORROW_HARNESS_PROFILE").is_some()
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
        let children = children
            .into_iter()
            .filter_map(IntoMaybeTag::into_maybe_tag)
            .collect::<FxHashSet<_>>();
        insert_or_agree(
            &mut self.children,
            tag,
            children,
            ConjoinError::GraphFieldConflict { target, field: GraphField::Children, tag, offset },
        )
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

    pub fn apply_to(&self, graph: &mut Graph<P>) {
        for (&tag, perm) in &self.permissions {
            if let Some(perm) = perm {
                graph.set_permission(tag, perm.clone());
            } else {
                graph.permissions.remove(&tag);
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
            if old_graph.children_of(tag) != *children {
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
}

fn graph_delta_len<P>(delta: &GraphDelta<P>) -> usize {
    delta.permissions.len()
        + delta.children.len()
        + delta.protectors.len()
        + delta.exposed.len()
        + delta.used.len()
}

fn scoped_result_len<P>(result: &ScopedRuleResult<P>) -> usize {
    result
        .graph_ranges
        .iter()
        .map(|(_, delta)| graph_delta_len(delta))
        .sum::<usize>()
        + graph_delta_len(&result.alloc_graph)
        + result.tag_canon.len()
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
}

impl<P> Default for ScopedRuleResult<P> {
    fn default() -> Self {
        Self {
            ub: false,
            graph_ranges: Vec::new(),
            alloc_graph: GraphDelta::default(),
            tag_canon: FxHashMap::default(),
        }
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DualConjoinOutput<P> {
    pub ub: bool,
    pub graph: Graph<P>,
    pub alloc_graph: Graph<P>,
    pub tag_canon: CanonicalTagMap,
    pub tag_canon_changed: bool,
}

#[derive(Clone, Debug)]
pub struct ScopedConjoinOutput<P> {
    pub ub: bool,
    pub graphs: DedupRangeMap<Graph<P>>,
    pub alloc_graph: Graph<P>,
    pub tag_canon: CanonicalTagMap,
    pub tag_canon_changed: bool,
}

pub fn conjoin_dual_graph_rules<P: Clone + Eq>(
    old_graph: &Graph<P>,
    old_alloc_graph: &Graph<P>,
    old_tag_canon: &CanonicalTagMap,
    results: impl IntoIterator<Item = DualRuleResult<P>>,
) -> Result<DualConjoinOutput<P>, ConjoinError> {
    let mut any_ub = false;
    let mut graph_delta = GraphDelta::default();
    let mut alloc_graph_delta = GraphDelta::default();
    let mut canon_delta: CanonicalTagDelta = FxHashMap::default();

    for result in results {
        any_ub |= result.ub;
        let graph = result.graph.without_noops(old_graph);
        let alloc_graph = result.alloc_graph.without_noops(old_alloc_graph);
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
    let (tag_canon, tag_canon_changed) = if canon_delta.is_empty() {
        (FxHashMap::default(), false)
    } else {
        let mut tag_canon = old_tag_canon.clone();
        apply_canon_delta(&mut tag_canon, &canon_delta);
        (tag_canon, true)
    };

    Ok(DualConjoinOutput { ub: false, graph, alloc_graph, tag_canon, tag_canon_changed })
}

pub fn conjoin_scoped_loc_graph_alloc_rules<P: Clone + Eq>(
    old_graphs: &DedupRangeMap<Graph<P>>,
    scope: AllocRange,
    old_alloc_graph: &Graph<P>,
    old_tag_canon: &CanonicalTagMap,
    results: impl IntoIterator<Item = ScopedRuleResult<P>>,
) -> Result<ScopedConjoinOutput<P>, ConjoinError> {
    let mut any_ub = false;
    let mut location_deltas = DedupRangeMap::new(old_graphs.size(), GraphDelta::<P>::default());
    let mut alloc_graph_delta = GraphDelta::default();
    let mut canon_delta: CanonicalTagDelta = FxHashMap::default();
    let mut merged_old_graph_cache: FxHashMap<u64, Graph<P>> = FxHashMap::default();

    for result in results {
        any_ub |= result.ub;
        for (range, delta) in result.graph_ranges {
            debug_assert!(range_in_scope(range, scope));
            for (seg_range, seg_delta) in location_deltas.iter_mut(range.start, range.size) {
                let old_graph = merged_old_graph_cache.entry(seg_range.start).or_insert_with(|| {
                    old_graphs
                        .iter(Size::from_bytes(seg_range.start), Size::from_bytes(1))
                        .next()
                        .map(|(_, graph)| graph.merged_with_defaults(old_alloc_graph))
                        .expect("missing old graph segment")
                });
                let delta = delta.without_noops(old_graph);
                seg_delta.merge_with(&delta, GraphTarget::LocationGraph, Some(seg_range.start))?;
            }
        }
        let alloc_graph = result.alloc_graph.without_noops(old_alloc_graph);
        let tag_canon = normalize_canon_delta(old_tag_canon, &result.tag_canon);
        alloc_graph_delta.merge_with(&alloc_graph, GraphTarget::AllocationGraph, None)?;
        merge_canon_delta(&mut canon_delta, &tag_canon)?;
    }

    if any_ub {
        return Ok(ScopedConjoinOutput {
            ub: true,
            graphs: old_graphs.clone(),
            alloc_graph: old_alloc_graph.clone(),
            tag_canon: FxHashMap::default(),
            tag_canon_changed: false,
        });
    }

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
    graphs.merge_adjacent_thorough();

    let mut alloc_graph = old_alloc_graph.clone();
    alloc_graph_delta.apply_to(&mut alloc_graph);

    let (tag_canon, tag_canon_changed) = if canon_delta.is_empty() {
        (FxHashMap::default(), false)
    } else {
        let mut tag_canon = old_tag_canon.clone();
        apply_canon_delta(&mut tag_canon, &canon_delta);
        (tag_canon, true)
    };

    Ok(ScopedConjoinOutput { ub: false, graphs, alloc_graph, tag_canon, tag_canon_changed })
}

#[derive(Debug)]
pub struct AllocationState<P> {
    pub graph: Graph<P>,
    pub locs: DedupRangeMap<Graph<P>>,
    pub tags: FxHashSet<BorTag>,
    merged_graph_cache: RefCell<FxHashMap<u64, Rc<Graph<P>>>>,
}

impl<P: Clone + Eq> AllocationState<P> {
    pub fn new(size: Size) -> Self {
        Self {
            graph: Graph::default(),
            locs: DedupRangeMap::new(size, Graph::default()),
            tags: FxHashSet::default(),
            merged_graph_cache: RefCell::new(FxHashMap::default()),
        }
    }

    pub fn tags_snapshot(&self) -> TagSetView<'_> {
        TagSetView(&self.tags)
    }

    pub fn merged_graph_at(&self, offset: Size) -> Rc<Graph<P>> {
        let key = offset.bytes();
        if let Some(graph) = self.merged_graph_cache.borrow().get(&key).cloned() {
            return graph;
        }

        let graph = self
            .locs
            .iter(offset, Size::from_bytes(1))
            .next()
            .map(|(_, graph)| graph.merged_with_defaults(&self.graph))
            .unwrap_or_else(|| self.graph.clone());
        let graph = Rc::new(graph);
        self.merged_graph_cache.borrow_mut().insert(key, Rc::clone(&graph));
        graph
    }
}

impl<P: Clone> Clone for AllocationState<P> {
    fn clone(&self) -> Self {
        Self {
            graph: self.graph.clone(),
            locs: self.locs.clone(),
            tags: self.tags.clone(),
            merged_graph_cache: RefCell::new(FxHashMap::default()),
        }
    }
}

fn collect_graph_tags<P>(graph: &Graph<P>, tags: &mut FxHashSet<BorTag>) {
    tags.extend(graph.permissions.keys().copied());
    tags.extend(graph.children.keys().copied());
    tags.extend(graph.protectors.keys().copied());
    tags.extend(graph.exposed.iter().copied());
    tags.extend(graph.used.iter().copied());
}

fn collect_allocation_tags<P>(graph: &Graph<P>, locs: &DedupRangeMap<Graph<P>>) -> FxHashSet<BorTag> {
    let mut tags = FxHashSet::default();
    collect_graph_tags(graph, &mut tags);
    for (_, graph) in locs.iter_all() {
        collect_graph_tags(graph, &mut tags);
    }
    tags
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
        let tags = collect_allocation_tags(&graph, &locs);
        Self {
            graph,
            locs,
            tags,
            merged_graph_cache: RefCell::new(FxHashMap::default()),
        }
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

fn normalize_canon_delta(
    old_tag_canon: &CanonicalTagMap,
    delta: &CanonicalTagDelta,
) -> CanonicalTagDelta {
    delta.iter()
        .filter_map(|(&tag, &target)| {
            let old = old_tag_canon.get(&tag).copied();
            (old != target).then_some((tag, target))
        })
        .collect()
}

fn apply_canon_delta(into: &mut CanonicalTagMap, delta: &CanonicalTagDelta) {
    for (&tag, &target) in delta {
        match target {
            Some(target) => {
                into.insert(tag, target);
            }
            None => {
                into.remove(&tag);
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
        (GeneratedValue::Bool(l), GeneratedBinaryOp::And, GeneratedValue::Bool(r)) => {
            GeneratedValue::Bool(l && r)
        }
        (GeneratedValue::Bool(l), GeneratedBinaryOp::Or, GeneratedValue::Bool(r)) => {
            GeneratedValue::Bool(l || r)
        }
        (GeneratedValue::Int(l), GeneratedBinaryOp::Eq, GeneratedValue::Int(r)) => {
            GeneratedValue::Bool(l == r)
        }
        (GeneratedValue::Int(l), GeneratedBinaryOp::Ne, GeneratedValue::Int(r)) => {
            GeneratedValue::Bool(l != r)
        }
        (GeneratedValue::Bool(l), GeneratedBinaryOp::Eq, GeneratedValue::Bool(r)) => {
            GeneratedValue::Bool(l == r)
        }
        (GeneratedValue::Bool(l), GeneratedBinaryOp::Ne, GeneratedValue::Bool(r)) => {
            GeneratedValue::Bool(l != r)
        }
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

pub fn generated_set_union<T, U>(
    left: FxHashSet<T>,
    right: FxHashSet<U>,
) -> FxHashSet<T>
where
    T: Eq + std::hash::Hash,
    U: IntoGeneratedSetItem<T>,
{
    left.into_iter()
        .chain(right.into_iter().filter_map(IntoGeneratedSetItem::into_generated_set_item))
        .collect()
}

pub fn generated_set_intersect<T: Eq + std::hash::Hash + Clone>(
    left: FxHashSet<T>,
    right: &FxHashSet<T>,
) -> FxHashSet<T> {
    left.into_iter().filter(|item| right.contains(item)).collect()
}

pub fn generated_set_diff<T: Eq + std::hash::Hash>(
    left: FxHashSet<T>,
    right: &FxHashSet<T>,
) -> FxHashSet<T> {
    left.into_iter().filter(|item| !right.contains(item)).collect()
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

pub fn builtin_in_graph<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> bool {
    tag.is_some_and(|tag| graph.permissions.contains_key(&tag))
}

pub fn builtin_perm<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> Option<P> {
    tag.and_then(|tag| graph.permissions.get(&tag).cloned())
}

pub fn builtin_protector<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> Option<Protector> {
    tag.and_then(|tag| match graph.protectors.get(&tag).copied().unwrap_or(Protector::None) {
        Protector::None => None,
        protector => Some(protector),
    })
}

pub fn builtin_exposed<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> bool {
    tag.is_some_and(|tag| graph.exposed.contains(&tag))
}

pub fn builtin_used<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> bool {
    tag.is_some_and(|tag| graph.used.contains(&tag))
}

pub fn builtin_children<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.and_then(|tag| graph.children.get(&tag).cloned()).unwrap_or_default()
}

pub fn builtin_tag_set(tag: Option<BorTag>) -> FxHashSet<BorTag> {
    tag.into_iter().collect()
}

pub fn builtin_same_tree<P: Clone + Eq>(
    graph: &Graph<P>,
    left: Option<BorTag>,
    right: Option<BorTag>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => graph.same_tree_in_graph(left, right),
        _ => false,
    }
}

pub fn builtin_root<P: Clone + Eq>(graph: &Graph<P>, tag: Option<BorTag>) -> Option<BorTag> {
    tag.and_then(|tag| graph.root_of(tag))
}

pub fn builtin_tag_lt(left: Option<BorTag>, right: Option<BorTag>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left < right,
        _ => false,
    }
}

pub fn builtin_get_leaves<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.get_leaves_in_graph(tag)).unwrap_or_default()
}

pub fn builtin_graph_tags<P: Clone + Eq>(graph: &Graph<P>) -> FxHashSet<BorTag> {
    graph.tags_in_graph()
}

pub fn builtin_exposed_tags<P: Clone + Eq>(graph: &Graph<P>) -> FxHashSet<BorTag> {
    graph.exposed_tags_in_graph()
}

pub fn builtin_local_targets<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.local_targets(tag)).unwrap_or_default()
}

pub fn builtin_foreign_targets<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.foreign_targets(tag)).unwrap_or_default()
}

pub fn builtin_tree_targets<P: Clone + Eq>(
    graph: &Graph<P>,
    tag: Option<BorTag>,
) -> FxHashSet<BorTag> {
    tag.map(|tag| graph.tree_targets(tag)).unwrap_or_default()
}

pub fn builtin_is_local<P: Clone + Eq>(
    graph: &Graph<P>,
    left: Option<BorTag>,
    right: Option<BorTag>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => graph.is_local_in_tree(left, right),
        _ => false,
    }
}

pub fn builtin_is_foreign<P: Clone + Eq>(
    graph: &Graph<P>,
    left: Option<BorTag>,
    right: Option<BorTag>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => graph.is_foreign_in_tree(left, right),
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

    if let Some((last_range, last_delta)) = result.graph_ranges.last_mut() {
        if last_range.start == range.start && last_range.size == range.size {
            last_delta.merge_with(
                &delta,
                GraphTarget::LocationGraph,
                Some(range.start.bytes()),
            )?;
            return Ok(());
        }
    }

    result.push_graph_range(range, delta);
    Ok(())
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
        let ctx = AllocCtx {
            alloc_id: id,
            root_tag: root,
            alloc_size: size,
            kind: kind.into(),
        };
        let static_ok = generated::ALLOC_STATIC.iter().all(|rule| rule(&ctx, &alloc, state));
        assert!(static_ok, "borrow harness alloc static rules rejected allocation creation");
        let scope = alloc_range(Size::ZERO, size);
        if !generated::ALLOC_EFFECT.is_empty() {
            let effect = conjoin_scoped_phase(&alloc, &ctx, scope, state, generated::ALLOC_EFFECT);
            assert!(!effect.ub, "borrow harness alloc effect rules raised UB");
            if effect.tag_canon_changed {
                state.harness_replace_tag_canon(effect.tag_canon.clone());
            }
            alloc = allocation_from_scoped(effect);
        }
        let creation = conjoin_scoped_phase(&alloc, &ctx, scope, state, generated::ALLOC_CREATION);
        assert!(!creation.ub, "borrow harness alloc creation rules raised UB");
        if creation.tag_canon_changed {
            state.harness_replace_tag_canon(creation.tag_canon.clone());
        }
        alloc = allocation_from_scoped(creation);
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
                    .map(|(seg, graph)| format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph)))
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        let contexts = split_access_contexts(self, ctx);
        if let Some((idx, _)) = contexts.iter().find_map(|ctx| {
            generated::ACCESS_STATIC
                .iter()
                .enumerate()
                .find(|(_, rule)| !rule(ctx, self, &global))
        })
        {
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
            let effect = conjoin_scoped_phase(self, &ctx, ctx.range, &global, generated::ACCESS_EFFECT);
            if effect.ub {
                let failing = generated::ACCESS_EFFECT.iter().enumerate().filter_map(|(idx, rule)| {
                    let result = rule(&ctx, self, &global)
                        .unwrap_or_else(|err| panic!("borrow harness access rule conflict: idx={idx}, err={err:?}"));
                    result.ub.then_some(idx)
                }).collect::<Vec<_>>();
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
            } else {
                let effect_state = allocation_from_scoped(effect.clone());
                let creation = conjoin_scoped_phase(
                    &effect_state,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_CREATION,
                );
                if creation.ub {
                    throw_ub_format!("borrow harness access creation rule violation");
                }
                creation
            };
            drop(global);
            let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
            if final_state.tag_canon_changed {
                global.harness_replace_tag_canon(final_state.tag_canon.clone());
            }
            *self = allocation_from_scoped(final_state);
            if harness_debug_enabled() {
                eprintln!(
                    "[harness read post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                    ctx.range,
                    self.locs
                        .iter(ctx.range.start, ctx.range.size)
                        .map(|(seg, graph)| format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph)))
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
                    .map(|(seg, graph)| format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph)))
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        let contexts = split_access_contexts(self, ctx);
        if let Some((idx, _)) = contexts.iter().find_map(|ctx| {
            generated::ACCESS_STATIC
                .iter()
                .enumerate()
                .find(|(_, rule)| !rule(ctx, self, &global))
        })
        {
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
            let effect = conjoin_scoped_phase(self, &ctx, ctx.range, &global, generated::ACCESS_EFFECT);
            if effect.ub {
                let failing = generated::ACCESS_EFFECT.iter().enumerate().filter_map(|(idx, rule)| {
                    let result = rule(&ctx, self, &global)
                        .unwrap_or_else(|err| panic!("borrow harness access rule conflict: idx={idx}, err={err:?}"));
                    result.ub.then_some(idx)
                }).collect::<Vec<_>>();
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
            } else {
                let effect_state = allocation_from_scoped(effect.clone());
                let creation = conjoin_scoped_phase(
                    &effect_state,
                    &ctx,
                    ctx.range,
                    &global,
                    generated::ACCESS_CREATION,
                );
                if creation.ub {
                    throw_ub_format!("borrow harness access creation rule violation");
                }
                creation
            };
            drop(global);
            let mut global = machine.borrow_tracker.as_ref().unwrap().borrow_mut();
            if final_state.tag_canon_changed {
                global.harness_replace_tag_canon(final_state.tag_canon.clone());
            }
            *self = allocation_from_scoped(final_state);
            if harness_debug_enabled() {
                eprintln!(
                    "[harness write post] alloc={alloc_id:?} prov={tag:?} semantic={semantic_tag:?} range={:?} locs={:?} alloc_graph={:?}",
                    ctx.range,
                    self.locs
                        .iter(ctx.range.start, ctx.range.size)
                        .map(|(seg, graph)| format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph)))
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
        let effect =
            conjoin_scoped_phase(self, &ctx, scope, &global_ref, generated::DEALLOC_EFFECT);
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
        let creation = if generated::DEALLOC_CREATION.is_empty() {
            effect
        } else {
            let effect_state = allocation_from_scoped(effect.clone());
            let creation = conjoin_scoped_phase(
                &effect_state,
                &ctx,
                scope,
                &global_ref,
                generated::DEALLOC_CREATION,
            );
            if creation.ub {
                throw_ub_format!(
                    "borrow harness dealloc creation rule violation: alloc={:?}, prov={:?}, semantic_tag={:?}, wildcard={}, size={}, alloc_graph={:?}, touched={:?}",
                    alloc_id,
                    tag,
                    semantic_tag,
                    matches!(tag, ProvenanceExtra::Wildcard),
                    size.bytes(),
                    effect_state.graph,
                    effect_state
                        .locs
                        .iter(Size::ZERO, size)
                        .map(|(range, graph)| format!("{range:?}:{graph:?}"))
                        .collect::<Vec<_>>(),
                );
            }
            creation
        };
        drop(global_ref);
        if let Some(global) = &machine.borrow_tracker {
            let mut global = global.borrow_mut();
            if creation.tag_canon_changed {
                global.harness_replace_tag_canon(creation.tag_canon.clone());
            }
            *self = allocation_from_scoped(creation);
            global.harness_remove_allocation_tags(alloc_id);
            return interp_ok(());
        }
        *self = allocation_from_scoped(creation);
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
                    .map(|(seg, graph)| format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph)))
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        if generated::FN_END_STATIC.iter().any(|rule| !rule(&ctx, self, &global_ref)) {
            throw_ub_format!("borrow harness fn-end static rule violation");
        }
        let effect = conjoin_scoped_phase(self, &ctx, scope, &global_ref, generated::FN_END_EFFECT);
        if effect.ub {
            throw_ub_format!("borrow harness fn-end effect rule violation");
        }
        let creation = if generated::FN_END_CREATION.is_empty() {
            effect
        } else {
            let effect_state = allocation_from_scoped(effect.clone());
            let creation = conjoin_scoped_phase(
                &effect_state,
                &ctx,
                scope,
                &global_ref,
                generated::FN_END_CREATION,
            );
            if creation.ub {
                throw_ub_format!("borrow harness fn-end creation rule violation");
            }
            creation
        };
        drop(global_ref);
        let mut global = global.borrow_mut();
        if creation.tag_canon_changed {
            global.harness_replace_tag_canon(creation.tag_canon.clone());
        }
        *self = allocation_from_scoped(creation);
        if harness_debug_enabled() {
            eprintln!(
                "[harness fnend post] alloc={alloc_id:?} tag={tag:?} fid={function_id} locs={:?} alloc_graph={:?}",
                self.locs
                    .iter(scope.start, scope.size)
                    .map(|(seg, graph)| format!("{seg:?}:{:?}", graph.merged_with_defaults(&self.graph)))
                    .collect::<Vec<_>>(),
                self.graph,
            );
        }
        interp_ok(())
    }

    pub fn expose_tag(&mut self, tag: BorTag) {
        self.graph.set_exposed(tag, true);
        for (_, graph) in self.locs.iter_mut_all() {
            if graph.in_graph(tag) {
                graph.set_exposed(tag, true);
            }
        }
    }

    pub fn remove_unreachable_tags(&mut self, live_tags: &FxHashSet<BorTag>) {
        prune_graph(&mut self.graph, live_tags);
        for (_, graph) in self.locs.iter_mut_all() {
            prune_graph(graph, live_tags);
        }
        self.locs.merge_adjacent_thorough();
        self.tags = collect_allocation_tags(&self.graph, &self.locs);
    }
}

fn allocation_from_scoped(
    output: ScopedConjoinOutput<RuntimePermission>,
) -> AllocationState<RuntimePermission> {
    AllocationState::with_parts(output.alloc_graph, output.graphs)
}

fn split_access_contexts(
    alloc: &AllocationState<RuntimePermission>,
    ctx: AccessCtx,
) -> Vec<AccessCtx> {
    if ctx.range.size == Size::ZERO {
        return vec![ctx];
    }
    alloc.locs
        .iter(ctx.range.start, ctx.range.size)
        .map(|(segment, _)| AccessCtx {
            range: alloc_range(
                Size::from_bytes(segment.start.max(ctx.range.start.bytes())),
                Size::from_bytes(
                    segment.end.min(ctx.range.start.bytes() + ctx.range.size.bytes())
                        - segment.start.max(ctx.range.start.bytes()),
                ),
            ),
            ..ctx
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
                range: Some(alloc_range(
                    Size::from_bytes(start),
                    Size::from_bytes(end - start),
                )),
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
) -> ScopedConjoinOutput<RuntimePermission> {
    let canon_in = global.harness_tag_canon_owned();
    if harness_profile_enabled() {
        let threshold = harness_profile_threshold();
        let phase_start = Instant::now();
        let mut results = Vec::with_capacity(rules.len());
        eprintln!(
            "[harness profile] scoped start scope={scope:?} rules={} tags={}",
            rules.len(),
            alloc.tags.len(),
        );
        for (rule_idx, rule) in rules.iter().enumerate() {
            eprintln!("[harness profile] scoped rule start idx={rule_idx}");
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
    let canon_in = global.harness_tag_canon_owned();
    conjoin_scoped_loc_graph_alloc_rules(&alloc.locs, scope, &alloc.graph, &canon_in, results)
        .unwrap_or_else(|err| panic!("borrow harness phase conflict: {err:?}"))
}

fn conjoin_scoped_phase_for_retag_contexts(
    alloc: &AllocationState<RuntimePermission>,
    contexts: &[RetagCtx],
    scope: AllocRange,
    global: &GlobalStateInner,
    rules: &[ScopedRule<RuntimePermission, RetagCtx>],
) -> ScopedConjoinOutput<RuntimePermission> {
    let canon_in = global.harness_tag_canon_owned();
    if harness_profile_enabled() {
        let threshold = harness_profile_threshold();
        let phase_start = Instant::now();
        let mut results = Vec::with_capacity(contexts.len().saturating_mul(rules.len()));
        eprintln!(
            "[harness profile] retag contexts start scope={scope:?} contexts={} rules={} tags={}",
            contexts.len(),
            rules.len(),
            alloc.tags.len(),
        );
        for (ctx_idx, ctx) in contexts.iter().enumerate() {
            for (rule_idx, rule) in rules.iter().enumerate() {
                eprintln!("[harness profile] retag rule start ctx={ctx_idx} idx={rule_idx}");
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

fn prune_graph<P: Clone + Eq>(graph: &mut Graph<P>, live_tags: &FxHashSet<BorTag>) {
    graph.permissions.retain(|tag, _| live_tags.contains(tag));
    graph.children.retain(|tag, _| live_tags.contains(tag));
    for children in graph.children.values_mut() {
        children.retain(|tag| live_tags.contains(tag));
    }
    graph.protectors.retain(|tag, _| live_tags.contains(tag));
    graph.exposed.retain(|tag| live_tags.contains(tag));
    graph.used.retain(|tag| live_tags.contains(tag));
    graph.rebuild_parents();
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
    ) -> InterpResult<'tcx> {
        let this = self.eval_context_mut();
        let raw_pointer_ty = crate::borrow_tracker::retag_pointer_type(_ptr_type, retag_info);
        let pointee_is_unpin =
            crate::borrow_tracker::retag_pointee_is_unpin(this, _ptr_type, retag_info);
        let retag_is_box = crate::borrow_tracker::retag_is_box(_ptr_type, retag_info);
        let pointer_ty = generated::harness_effective_retag_kind(
            raw_pointer_ty,
            pointee_is_unpin,
            retag_is_box,
        );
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
        if generated::harness_skip_retag(
            pointer_ty,
            size == Size::ZERO,
            pointee_is_unpin,
            retag_is_box,
        ) {
            return interp_ok(());
        }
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
            let log_protector = protector.map(|protector| match protector {
                Protector::Strong(_) => ProtectorKind::StrongProtector,
                Protector::Weak(_) => ProtectorKind::WeakProtector,
                Protector::None => unreachable!("protector option never stores None"),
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
                return interp_ok(());
            }
            let alloc_snapshot = {
                let alloc_extra = this.get_alloc_extra(alloc_id)?;
                alloc_extra.borrow_tracker_h().borrow().clone()
            };
            let im_ranges =
                crate::borrow_tracker::retag_im_ranges(this, place, base_offset, size, _ptr_type)?;
            let mut retag_reads = Vec::new();
            let mut retag_writes = Vec::new();
            for (retag_range, im_kind) in &im_ranges {
                if retag_range.size == Size::ZERO {
                    continue;
                }
                match generated::harness_retag_implicit_access(
                    pointer_ty,
                    *im_kind,
                    pointee_is_unpin,
                    retag_is_box,
                ) {
                    Some(crate::borrow_tracker::AccessKind::Read) => retag_reads.push(*retag_range),
                    Some(crate::borrow_tracker::AccessKind::Write) => retag_writes.push(*retag_range),
                    None => {}
                }
            }
            let contexts = im_ranges
                .into_iter()
                .map(|(retag_range, im_kind)| RetagCtx {
                    alloc_id: Some(alloc_id),
                    parent_provenance,
                    semantic_parent_tag,
                    source_is_wildcard,
                    new_tag,
                    range: (retag_range.size != Size::ZERO).then_some(retag_range),
                    im_kind,
                    outside_im_kind: if place.layout.ty.is_freeze(*this.tcx, this.typing_env()) {
                        IMKind::Normal
                    } else {
                        IMKind::IM
                    },
                    protector,
                    kind: pointer_ty,
                })
                .collect::<Vec<_>>();
            if alloc_snapshot.tags_snapshot().is_empty() {
                return interp_ok(());
            }
            let contexts = split_retag_contexts(&alloc_snapshot, contexts);
            let debug_enabled = harness_debug_enabled();
            let start_total = debug_enabled.then(Instant::now);
            let global_ref = this.machine.borrow_tracker.as_ref().unwrap().borrow();
            if debug_enabled {
                eprintln!(
                    "[harness retag] alloc={alloc_id:?} new={new_tag:?} kind={pointer_ty:?} im_ranges={} contexts={} size={}",
                    retag_reads.len() + retag_writes.len(),
                    contexts.len(),
                    size.bytes(),
                );
            }
            let start_static = debug_enabled.then(Instant::now);
            for ctx in &contexts {
                if let Some((idx, _)) = generated::RETAG_STATIC
                    .iter()
                    .enumerate()
                    .find(|(_, rule)| !rule(ctx, &alloc_snapshot, &global_ref))
                {
                    throw_ub_format!(
                        "borrow harness retag static rule violation: idx={}, alloc={:?}, parent_prov={:?}, semantic_parent={:?}, wildcard={}, new_tag={:?}, range={:?}, im_kind={:?}, protector={:?}, pointer_ty={:?}, alloc_graph={:?}",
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
                        alloc_snapshot.graph,
                    );
                }
            }
            if let Some(start) = start_static {
                eprintln!("[harness retag] static {:?}", start.elapsed());
            }
            let scope = alloc_range(base_offset, size);
            let start_effect = debug_enabled.then(Instant::now);
            let effect = conjoin_scoped_phase_for_retag_contexts(
                &alloc_snapshot,
                &contexts,
                scope,
                &global_ref,
                generated::RETAG_EFFECT,
            );
            if effect.ub {
                let mut ub_rules = Vec::new();
                for (ctx_idx, ctx) in contexts.iter().enumerate() {
                    for (rule_idx, rule) in generated::RETAG_EFFECT.iter().enumerate() {
                        match rule(ctx, &alloc_snapshot, &global_ref) {
                            Ok(result) if result.ub => ub_rules.push((ctx_idx, rule_idx, *ctx)),
                            Ok(_) => {}
                            Err(err) => panic!(
                                "borrow harness retag effect rule conflict while reporting UB: ctx_idx={ctx_idx}, rule_idx={rule_idx}, err={err:?}"
                            ),
                        }
                    }
                }
                throw_ub_format!("borrow harness retag effect rule violation: {ub_rules:?}");
            }
            if let Some(start) = start_effect {
                eprintln!("[harness retag] effect {:?}", start.elapsed());
            }
            let effect_state = allocation_from_scoped(effect);
            let start_creation = debug_enabled.then(Instant::now);
            let creation = conjoin_scoped_phase_for_retag_contexts(
                &effect_state,
                &contexts,
                scope,
                &global_ref,
                generated::RETAG_CREATION,
            );
            if creation.ub {
                throw_ub_format!("borrow harness retag creation rule violation");
            }
            if let Some(start) = start_creation {
                eprintln!("[harness retag] creation {:?}", start.elapsed());
            }
            drop(global_ref);
            if retag_writes.is_empty() {
                let alloc_extra = this.get_alloc_extra(alloc_id)?;
                *alloc_extra.borrow_tracker_h().borrow_mut() = allocation_from_scoped(creation.clone());
            } else {
                let (alloc_extra, machine) = this.get_alloc_extra_mut(alloc_id)?;
                {
                    let alloc = alloc_extra.borrow_tracker_h_mut().get_mut();
                    *alloc = allocation_from_scoped(creation.clone());
                }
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
            }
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
            let mut global = this.machine.borrow_tracker.as_mut().unwrap().borrow_mut();
            if creation.tag_canon_changed {
                global.harness_replace_tag_canon(creation.tag_canon.clone());
            }
            global.harness_record_tag_alloc(new_tag, alloc_id);
            if generated::harness_retag_canonicalizes_to_parent(pointer_ty) {
                if let Some(parent) = semantic_parent_tag {
                    assert_eq!(
                        global.resolve_tag(new_tag),
                        parent,
                        "borrow harness raw retag canonicalization mismatch: new={new_tag:?}, parent={parent:?}, map={:?}",
                        global.harness_tag_canon_owned(),
                    );
                }
            }
            if let Some(start) = start_total {
                eprintln!("[harness retag] total {:?}", start.elapsed());
            }
        }
        interp_ok(())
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
                let effect =
                    conjoin_scoped_phase(&alloc, &ctx, scope, &global, generated::EXPOSE_EFFECT);
                if effect.ub {
                    throw_ub_format!("borrow harness expose effect rule violation");
                }
                let creation = if generated::EXPOSE_CREATION.is_empty() {
                    effect
                } else {
                    let effect_state = allocation_from_scoped(effect.clone());
                    let creation = conjoin_scoped_phase(
                        &effect_state,
                        &ctx,
                        scope,
                        &global,
                        generated::EXPOSE_CREATION,
                    );
                    if creation.ub {
                        throw_ub_format!("borrow harness expose creation rule violation");
                    }
                    creation
                };
                if creation.tag_canon_changed {
                    global.harness_replace_tag_canon(creation.tag_canon.clone());
                }
                *alloc = allocation_from_scoped(creation);
                alloc.expose_tag(semantic_tag);
                interp_ok(())
            }
            _ => interp_ok(()),
        }
    }
}

impl crate::provenance_gc::VisitProvenance for AllocationState<RuntimePermission> {
    fn visit_provenance(&self, visit: &mut crate::VisitWith<'_>) {
        for tag in self.tags_snapshot() {
            visit(None, Some(tag));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZero;

    use crate::borrow_tracker::BorrowTrackerMethod;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum TestPerm {
        A,
        B,
        C,
    }

    fn tag(n: u64) -> BorTag {
        BorTag::new(n).unwrap()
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
        let effect = conjoin_scoped_phase(alloc, ctx, scope, global, effect_rules);
        assert!(!effect.ub);
        if creation_rules.is_empty() {
            if effect.tag_canon_changed {
                global.harness_replace_tag_canon(effect.tag_canon.clone());
            }
            *alloc = allocation_from_scoped(effect);
        } else {
            let effect_state = allocation_from_scoped(effect.clone());
            let creation = conjoin_scoped_phase(&effect_state, ctx, scope, global, creation_rules);
            assert!(!creation.ub);
            if creation.tag_canon_changed {
                global.harness_replace_tag_canon(creation.tag_canon.clone());
            }
            *alloc = allocation_from_scoped(creation);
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
        delta.set_permission(tag, RuntimePermission::default(), GraphTarget::LocationGraph, None)?;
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
        assert_eq!(merged.tag_canon.get(&tag(3)), Some(&tag(1)));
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
        assert!(
            merged
                .graphs
                .iter(Size::from_bytes(0), Size::from_bytes(2))
                .all(|(_, g)| !g.in_graph(tag(1)))
        );
        assert!(
            merged
                .graphs
                .iter(Size::from_bytes(2), Size::from_bytes(2))
                .all(|(_, g)| g.permission(tag(1)) == Some(&TestPerm::C))
        );
        assert!(
            merged
                .graphs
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
        assert!(alloc
            .locs
            .iter(Size::from_bytes(2), Size::from_bytes(2))
            .all(|(_, g)| g.is_used(tag1) && g.is_exposed(tag1)));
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
        run_scoped_event(
            &mut alloc,
            &ctx,
            range(0, 4),
            &mut global,
            &[],
            &[],
            &[alloc_creation],
        );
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
        run_scoped_event(
            &mut alloc,
            &ctx,
            range(0, 4),
            &mut global,
            &[],
            &[],
            &[dealloc_creation],
        );
        assert!(alloc
            .locs
            .iter(Size::from_bytes(0), Size::from_bytes(4))
            .all(|(_, g)| !g.is_used(tag1)));
    }

    #[test]
    fn fn_end_event_shell_can_remove_canonical_mapping() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(4));
        let tag1 = tag(1);
        global.harness_set_tag_canon(tag1, tag1);
        let ctx = FnEndCtx { alloc_id: alloc_id(5), tag: tag1, function_id: 7 };
        run_scoped_event(
            &mut alloc,
            &ctx,
            range(0, 4),
            &mut global,
            &[],
            &[],
            &[fn_end_creation],
        );
        assert!(!global.tag_redirects.contains_key(&tag1));
    }

    #[test]
    fn expose_event_shell_can_update_alloc_graph_and_hardcoded_expose() {
        let mut global = global();
        let mut alloc = AllocationState::<RuntimePermission>::new(Size::from_bytes(4));
        let tag1 = tag(1);
        let ctx = ExposeCtx { alloc_id: alloc_id(6), tag: tag1 };
        run_scoped_event(
            &mut alloc,
            &ctx,
            range(0, 4),
            &mut global,
            &[],
            &[expose_effect],
            &[],
        );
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
            merged
                .permission(child)
                .map(|permission| format!("{permission:?}"))
                .as_deref(),
            Some("Frozen")
        );
        assert!(
            generated::ACCESS_STATIC
                .iter()
                .any(|rule| !rule(&write_child, &alloc, &global)),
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
        eprintln!("merged after second root read/child read: {merged:?}");
        eprintln!("active access effect rules: {}", generated::ACCESS_EFFECT.len());
        assert_eq!(
            merged
                .permission(child)
                .map(|permission| format!("{permission:?}"))
                .as_deref(),
            Some("Frozen")
        );
        assert!(
            generated::ACCESS_STATIC
                .iter()
                .any(|rule| !rule(&write_child, &alloc, &global)),
            "final write should be rejected for the logged runtime sequence",
        );
    }
}
