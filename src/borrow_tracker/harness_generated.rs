// Generated borrow core lowering for the Miri harness

#![allow(unused_variables, non_snake_case, dead_code, unused_parens, unreachable_code)]

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    Unique,
    Frozen,
    Disabled,
    Reserved,
    ReservedIM,
    ReservedC,
    Cell,
}

impl Default for Permission {
    fn default() -> Self { Self::Unique }
}

pub const PERMISSION_NAMES: &[&str] = &[
    "Unique",
    "Frozen",
    "Disabled",
    "Reserved",
    "ReservedIM",
    "ReservedC",
    "Cell",
];

pub fn retag_applies(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, pointee_is_unpin: bool, retag_is_box: bool, source_is_raw_ptr: bool, is_protect_place: bool, is_zero_sized: bool) -> bool {
    if is_protect_place {
        return true;}
    if retag_is_box {
        return pointee_is_unpin;}
    if source_is_raw_ptr {
        return false;}
    if !(pointee_is_unpin) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) {
        return false;}
    return true;
    true}

pub fn retag_runtime_access(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, IMKind: crate::borrow_tracker::IMKind, pointee_is_unpin: bool, retag_is_box: bool) -> Option<crate::borrow_tracker::AccessKind> {
    if !(({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst })) && !(((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::IM))) {
        return Some(crate::borrow_tracker::AccessKind::Read);}
    return None;
    None}

pub fn wildcard_allows_read(Tags: TagSetView<'_>, perm_value: Option<Permission>, protected: bool) -> bool {
    return (perm_value != None) && (perm_value != Some(Permission::Disabled));
    true}

pub fn wildcard_allows_write(Tags: TagSetView<'_>, perm_value: Option<Permission>, protected: bool) -> bool {
    return ((perm_value != None) && !(({ let __generated_in_left = perm_value; __generated_in_left == Some(Permission::Frozen) || __generated_in_left == Some(Permission::Disabled) }))) && !(((perm_value == Some(Permission::ReservedC)) && protected));
    true}

pub fn wildcard_source_supports(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> bool {
    if accessType == crate::borrow_tracker::AccessKind::Read {
        return builtin_exposed(&g, (tag).into_maybe_tag()) && wildcard_allows_read(Tags, builtin_perm(&g, (tag).into_maybe_tag()), builtin_is_protected(builtin_protector(&g, (tag).into_maybe_tag())));}
    return builtin_exposed(&g, (tag).into_maybe_tag()) && wildcard_allows_write(Tags, builtin_perm(&g, (tag).into_maybe_tag()), builtin_is_protected(builtin_protector(&g, (tag).into_maybe_tag())));
    true}

pub fn wildcard_sources(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return builtin_exposed_tag_iter(&g).filter_map(|t| { if wildcard_source_supports(Tags, accessType, Some(t), &(g)) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn wildcard_sources_exist(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>) -> bool {
    return !((wildcard_sources(Tags, accessType, &(g))).is_empty());
    true}

pub fn wildcard_has_local_source(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, tag: Option<BorTag>) -> bool {
    return (wildcard_sources(Tags, accessType, &(g))).into_iter().any(|src| { builtin_is_local(&g, (tag).into_maybe_tag(), (src).into_maybe_tag()) });
    true}

pub fn wildcard_has_foreign_source(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, tag: Option<BorTag>) -> bool {
    return (wildcard_sources(Tags, accessType, &(g))).into_iter().any(|src| { !(builtin_is_local(&g, (tag).into_maybe_tag(), (src).into_maybe_tag())) });
    true}

pub fn wildcard_local_only(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, tag: Option<BorTag>) -> bool {
    return wildcard_has_local_source(Tags, accessType, &(g), tag) && !(wildcard_has_foreign_source(Tags, accessType, &(g), tag));
    true}

pub fn wildcard_foreign_only(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, tag: Option<BorTag>) -> bool {
    return wildcard_has_foreign_source(Tags, accessType, &(g), tag) && !(wildcard_has_local_source(Tags, accessType, &(g), tag));
    true}

pub fn wildcard_in_scope(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return builtin_in_graph(&g, (tag).into_maybe_tag()) && ((source_tag == None) || !(builtin_same_tree(&g, (tag).into_maybe_tag(), (source_tag).into_maybe_tag())));
    true}

pub fn wildcard_local_only_in_scope(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return wildcard_in_scope(Tags, &(g), source_tag, tag) && wildcard_local_only(Tags, accessType, &(g), tag);
    true}

pub fn wildcard_foreign_only_in_scope(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return wildcard_in_scope(Tags, &(g), source_tag, tag) && wildcard_foreign_only(Tags, accessType, &(g), tag);
    true}

pub fn concrete_local_targets(Tags: TagSetView<'_>, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return builtin_local_targets(&g, (source_tag).into_maybe_tag());
    Default::default()}

pub fn concrete_foreign_targets(Tags: TagSetView<'_>, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return builtin_foreign_targets(&g, (source_tag).into_maybe_tag());
    Default::default()}

pub fn wildcard_local_targets(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return g.cached_source_relation_targets(SourceRelationTargetCacheKey { kind: 0, access: accessType, source: source_tag }, || {
    let frame = GraphQueryFrame::new(&g);
    let facts = frame.source_relation_facts(|src| {
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let targets = frame.tag_iter().filter_map(|t| {
    let target = Some(t);
    if (source_tag == None || !frame.same_tree_cached(target, source_tag)) && facts.has_local_source(&frame, target) && !facts.has_nonlocal_source(&frame, target) { Some(t) } else { None }
    }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
    targets
    });
    Default::default()}

pub fn wildcard_foreign_targets(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return g.cached_source_relation_targets(SourceRelationTargetCacheKey { kind: 1, access: accessType, source: source_tag }, || {
    let frame = GraphQueryFrame::new(&g);
    let facts = frame.source_relation_facts(|src| {
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let targets = frame.tag_iter().filter_map(|t| {
    let target = Some(t);
    if (source_tag == None || !frame.same_tree_cached(target, source_tag)) && facts.has_nonlocal_source(&frame, target) && !facts.has_local_source(&frame, target) { Some(t) } else { None }
    }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
    targets
    });
    Default::default()}

pub fn cross_tree_in_scope(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return ((source_tag != None) && builtin_in_graph(&g, (tag).into_maybe_tag())) && !(builtin_same_tree(&g, (tag).into_maybe_tag(), (source_tag).into_maybe_tag()));
    true}

pub fn cross_tree_only_foreign(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return builtin_tag_lt((builtin_root(&g, (source_tag).into_maybe_tag())).into_maybe_tag(), (tag).into_maybe_tag());
    true}

pub fn cross_tree_source_can_be_local(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, src: Option<BorTag>) -> bool {
    if accessType == crate::borrow_tracker::AccessKind::Read {
        return true;}
    return !(builtin_tag_lt((builtin_root(&g, (source_tag).into_maybe_tag())).into_maybe_tag(), (src).into_maybe_tag()));
    true}

pub fn cross_tree_has_local_source(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return builtin_exposed_tag_iter(&g).any(|src| { (cross_tree_source_can_be_local(Tags, accessType, &(g), source_tag, Some(src)) && wildcard_source_supports(Tags, accessType, Some(src), &(g))) && builtin_is_local(&g, (tag).into_maybe_tag(), (src).into_maybe_tag()) });
    true}

pub fn cross_tree_has_implicit_foreign_source(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, tag: Option<BorTag>) -> bool {
    return (builtin_root(&g, (tag).into_maybe_tag()) != None) && builtin_graph_tag_iter(&g).any(|t| { builtin_tag_lt((builtin_root(&g, (t).into_maybe_tag())).into_maybe_tag(), (builtin_root(&g, (tag).into_maybe_tag())).into_maybe_tag()) });
    true}

pub fn cross_tree_has_foreign_source(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return cross_tree_has_implicit_foreign_source(Tags, &(g), tag) || (wildcard_sources(Tags, accessType, &(g))).into_iter().any(|src| { !(builtin_is_local(&g, (tag).into_maybe_tag(), (src).into_maybe_tag())) });
    true}

pub fn cross_tree_has_any_source(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    if cross_tree_only_foreign(Tags, &(g), source_tag, tag) {
        return cross_tree_has_foreign_source(Tags, accessType, &(g), source_tag, tag);}
    return cross_tree_has_local_source(Tags, accessType, &(g), source_tag, tag) || cross_tree_has_foreign_source(Tags, accessType, &(g), source_tag, tag);
    true}

pub fn cross_tree_no_source(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return cross_tree_in_scope(Tags, &(g), source_tag, tag) && !(cross_tree_has_any_source(Tags, accessType, &(g), source_tag, tag));
    true}

pub fn cross_tree_local_only(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return ((cross_tree_in_scope(Tags, &(g), source_tag, tag) && !(cross_tree_only_foreign(Tags, &(g), source_tag, tag))) && cross_tree_has_local_source(Tags, accessType, &(g), source_tag, tag)) && !(cross_tree_has_foreign_source(Tags, accessType, &(g), source_tag, tag));
    true}

pub fn cross_tree_foreign_only(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, g: &impl GraphRead<Permission = Permission>, source_tag: Option<BorTag>, tag: Option<BorTag>) -> bool {
    return cross_tree_in_scope(Tags, &(g), source_tag, tag) && ((cross_tree_only_foreign(Tags, &(g), source_tag, tag) && cross_tree_has_foreign_source(Tags, accessType, &(g), source_tag, tag)) || ((!(cross_tree_only_foreign(Tags, &(g), source_tag, tag)) && cross_tree_has_foreign_source(Tags, accessType, &(g), source_tag, tag)) && !(cross_tree_has_local_source(Tags, accessType, &(g), source_tag, tag))));
    true}

pub fn cross_tree_local_targets(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if source_tag == None {
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    }
    if let Some(__generated_source_tag_value) = source_tag {
    if !g.has_tags_outside_tree(__generated_source_tag_value) {
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    }
    }
    return g.cached_source_relation_targets(SourceRelationTargetCacheKey { kind: 2, access: accessType, source: source_tag }, || {
    let frame = GraphQueryFrame::new(&g);
    let local_facts = frame.source_relation_facts(|src| {
    cross_tree_source_can_be_local(Tags, accessType, &(g), source_tag, Some(src)) &&
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let foreign_facts = frame.source_relation_facts(|src| {
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let targets = frame.tag_iter().filter_map(|t| {
    let target = Some(t);
    let in_scope = !frame.same_tree_cached(target, source_tag);
    let only_foreign = frame.root_lt_tag(source_tag, target);
    let has_local = local_facts.has_local_source(&frame, target);
    let has_foreign = frame.has_lower_root_than(target) || foreign_facts.has_nonlocal_source(&frame, target);
    if in_scope && (!only_foreign && has_local && !has_foreign) { Some(t) } else { None }
    }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
    targets
    });
    Default::default()}

pub fn cross_tree_foreign_targets(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if source_tag == None {
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    }
    if let Some(__generated_source_tag_value) = source_tag {
    if !g.has_tags_outside_tree(__generated_source_tag_value) {
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    }
    }
    return g.cached_source_relation_targets(SourceRelationTargetCacheKey { kind: 3, access: accessType, source: source_tag }, || {
    let frame = GraphQueryFrame::new(&g);
    let local_facts = frame.source_relation_facts(|src| {
    cross_tree_source_can_be_local(Tags, accessType, &(g), source_tag, Some(src)) &&
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let foreign_facts = frame.source_relation_facts(|src| {
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let targets = frame.tag_iter().filter_map(|t| {
    let target = Some(t);
    let in_scope = !frame.same_tree_cached(target, source_tag);
    let only_foreign = frame.root_lt_tag(source_tag, target);
    let has_local = local_facts.has_local_source(&frame, target);
    let has_foreign = frame.has_lower_root_than(target) || foreign_facts.has_nonlocal_source(&frame, target);
    if in_scope && ((only_foreign && has_foreign) || (!only_foreign && has_foreign && !has_local)) { Some(t) } else { None }
    }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
    targets
    });
    Default::default()}

pub fn concrete_local_targets_if(Tags: TagSetView<'_>, applies: bool, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return concrete_local_targets(Tags, source_tag, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn concrete_foreign_targets_if(Tags: TagSetView<'_>, applies: bool, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return concrete_foreign_targets(Tags, source_tag, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn wildcard_local_targets_if(Tags: TagSetView<'_>, applies: bool, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return wildcard_local_targets(Tags, accessType, source_tag, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn wildcard_foreign_targets_if(Tags: TagSetView<'_>, applies: bool, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return wildcard_foreign_targets(Tags, accessType, source_tag, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn cross_tree_local_targets_if(Tags: TagSetView<'_>, applies: bool, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return cross_tree_local_targets(Tags, accessType, source_tag, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn cross_tree_foreign_targets_if(Tags: TagSetView<'_>, applies: bool, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return cross_tree_foreign_targets(Tags, accessType, source_tag, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn retag_performs_implicit_read(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, IMKind: crate::borrow_tracker::IMKind) -> bool {
    return !(({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst })) && !(((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::IM)));
    true}

pub fn retag_wildcard_source(Tags: TagSetView<'_>, source_is_wildcard: bool, tag_old: Option<BorTag>) -> Option<BorTag> {
    if source_is_wildcard {
        return None;}
    return tag_old;
    None}

pub fn upgrade_reserved_local(Tags: TagSetView<'_>, applies: bool, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>, local_targets: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Permission> {
    if (applies && generated_in(t, &(local_targets))) && ((builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Reserved)) || (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::ReservedIM))) {
        return Some(Permission::Unique);}
    return builtin_perm(&g, (t).into_maybe_tag());
    None}

pub fn used_if_local(Tags: TagSetView<'_>, applies: bool, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>, local_targets: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    if (applies && builtin_in_graph(&g, (t).into_maybe_tag())) && generated_in(t, &(local_targets)) {
        return true;}
    return builtin_used(&g, (t).into_maybe_tag());
    true}

pub fn disabled_if_write_foreign(Tags: TagSetView<'_>, applies: bool, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>, foreign_targets: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Permission> {
    if (((applies && generated_in(t, &(foreign_targets))) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::ReservedIM))) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Cell))) && (builtin_perm(&g, (t).into_maybe_tag()) != None) {
        return Some(Permission::Disabled);}
    return builtin_perm(&g, (t).into_maybe_tag());
    None}

pub fn write_foreign_protector_would_trigger(Tags: TagSetView<'_>, applies: bool, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>, foreign_targets: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    return (((((applies && generated_in(t, &(foreign_targets))) && builtin_is_protected(builtin_protector(&g, (t).into_maybe_tag()))) && builtin_used(&g, (t).into_maybe_tag())) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::ReservedIM))) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Cell))) && (builtin_perm(&g, (t).into_maybe_tag()) != None);
    true}

pub fn reserved_conflict_if_protected(Tags: TagSetView<'_>, applies: bool, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>, foreign_targets: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Permission> {
    if ((applies && generated_in(t, &(foreign_targets))) && (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Reserved))) && builtin_is_protected(builtin_protector(&g, (t).into_maybe_tag())) {
        return Some(Permission::ReservedC);}
    return builtin_perm(&g, (t).into_maybe_tag());
    None}

pub fn freeze_unique_permission(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>) -> Permission {
    if builtin_is_protected(builtin_protector(&g, (t).into_maybe_tag())) {
        return Permission::Disabled;}
    return Permission::Frozen;
    Permission::default()}

pub fn freeze_unique_permission_if_applies(Tags: TagSetView<'_>, applies: bool, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>) -> Option<Permission> {
    if applies {
        return Some(freeze_unique_permission(Tags, &(g), t));}
    return builtin_perm(&g, (t).into_maybe_tag());
    None}

pub fn retag_semantic_new(Tags: TagSetView<'_>, tag_old: Option<BorTag>, tag_new: Option<BorTag>, retagKind: crate::borrow_tracker::PointerType) -> Option<BorTag> {
    if { let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst } {
        return tag_old;}
    return tag_new;
    None}

pub fn clear_protector_if_has_fid(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>, functionCallID: u64) -> Option<Protector> {
    if builtin_has_fid(builtin_protector(&g, (t).into_maybe_tag()), functionCallID) {
        return None;}
    return builtin_protector(&g, (t).into_maybe_tag());
    None}

pub fn freeze_unique_targets(Tags: TagSetView<'_>, tag_old: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (builtin_foreign_targets(&g, (tag_old).into_maybe_tag())).into_iter().filter_map(|t| { if builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Unique) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn freeze_unique_targets_if(Tags: TagSetView<'_>, applies: bool, tag_old: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return freeze_unique_targets(Tags, tag_old, &(g));}
    return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    Default::default()}

pub fn unique_targets(Tags: TagSetView<'_>, targets: &rustc_data_structures::fx::FxHashSet<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (targets).clone().into_iter().filter_map(|t| { if builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Unique) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn reserved_promotion_targets(Tags: TagSetView<'_>, targets: &rustc_data_structures::fx::FxHashSet<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (targets).clone().into_iter().filter_map(|t| { if (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Reserved)) || (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::ReservedIM)) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn write_disabled_targets(Tags: TagSetView<'_>, targets: &rustc_data_structures::fx::FxHashSet<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (targets).clone().into_iter().filter_map(|t| { if ((builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::ReservedIM)) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Cell))) && (builtin_perm(&g, (t).into_maybe_tag()) != None) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn reserved_protected_targets(Tags: TagSetView<'_>, targets: &rustc_data_structures::fx::FxHashSet<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (targets).clone().into_iter().filter_map(|t| { if (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Reserved)) && builtin_is_protected(builtin_protector(&g, (t).into_maybe_tag())) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn wildcard_freeze_unique_targets_if(Tags: TagSetView<'_>, applies: bool, accessType: crate::borrow_tracker::AccessKind, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if !applies {
        return rustc_data_structures::fx::FxHashSet::<BorTag>::default();
    }
    return g.cached_source_relation_targets(SourceRelationTargetCacheKey { kind: 4, access: accessType, source: source_tag }, || {
    let frame = GraphQueryFrame::new(&g);
    let facts = frame.source_relation_facts(|src| {
    wildcard_source_supports(Tags, accessType, Some(src), &(g))
    });
    let targets = frame.tag_iter().filter_map(|t| {
    let target = Some(t);
    if (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Unique)) && (source_tag == None || !frame.same_tree_cached(target, source_tag)) && facts.has_nonlocal_source(&frame, target) && !facts.has_local_source(&frame, target) { Some(t) } else { None }
    }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    harness_counter_add(&HARNESS_RUNTIME_COUNTERS.materialized_set_entries, targets.len());
    targets
    });
    Default::default()}

pub fn alloc_graph_default_mutable_perm(Tags: TagSetView<'_>, IMKind: crate::borrow_tracker::IMKind, protector_value: Option<Protector>) -> Permission {
    if (IMKind == crate::borrow_tracker::IMKind::IM) && (protector_value == None) {
        return Permission::ReservedIM;}
    return Permission::Reserved;
    Permission::default()}

pub fn alloc_graph_default_shared_perm(Tags: TagSetView<'_>, IMKind: crate::borrow_tracker::IMKind) -> Permission {
    if IMKind == crate::borrow_tracker::IMKind::IM {
        return Permission::Cell;}
    return Permission::Frozen;
    Permission::default()}

pub fn fn_end_is_accessed(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, tag: Option<BorTag>) -> bool {
    return (builtin_local_targets(&g, (tag).into_maybe_tag())).into_iter().any(|accessed_tag| { builtin_used(&g, (accessed_tag).into_maybe_tag()) && builtin_is_local(&g, (tag).into_maybe_tag(), (accessed_tag).into_maybe_tag()) });
    true}

pub fn fn_end_protected_accessed_sources(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return builtin_tags_with_protector_fid(&g, functionCallID).iter().copied().filter_map(|source| { if fn_end_is_accessed(Tags, &(g), Some(source)) && builtin_perm(&g, (source).into_maybe_tag()) != Some(Permission::Cell) { Some(source) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn fn_end_write_sources(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (fn_end_protected_accessed_sources(Tags, functionCallID, &(g))).into_iter().filter_map(|source| { if builtin_perm(&g, (source).into_maybe_tag()) == Some(Permission::Unique) { Some(source) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn fn_end_read_sources(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (fn_end_protected_accessed_sources(Tags, functionCallID, &(g))).into_iter().filter_map(|source| { if builtin_perm(&g, (source).into_maybe_tag()) != Some(Permission::Unique) { Some(source) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn fn_end_source_kind(Tags: TagSetView<'_>, functionCallID: u64, source: Option<BorTag>, g: &impl GraphRead<Permission = Permission>) -> Option<crate::borrow_tracker::AccessKind> {
    if (!(builtin_in_graph(&g, (source).into_maybe_tag())) || !(builtin_has_fid(builtin_protector(&g, (source).into_maybe_tag()), functionCallID))) || !(fn_end_is_accessed(Tags, &(g), source)) {
        return None;}
    if builtin_perm(&g, (source).into_maybe_tag()) == Some(Permission::Cell) {
        return None;}
    if builtin_perm(&g, (source).into_maybe_tag()) == Some(Permission::Unique) {
        return Some(crate::borrow_tracker::AccessKind::Write);}
    return Some(crate::borrow_tracker::AccessKind::Read);
    None}

pub fn fn_end_local_target(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, source: Option<BorTag>) -> bool {
    return (((target != None) && (source != None)) && builtin_same_tree(&g, (target).into_maybe_tag(), (source).into_maybe_tag())) && builtin_is_local(&g, (target).into_maybe_tag(), (source).into_maybe_tag());
    true}

pub fn fn_end_descendant_target(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, source: Option<BorTag>) -> bool {
    return ((target != source) && builtin_same_tree(&g, (target).into_maybe_tag(), (source).into_maybe_tag())) && builtin_is_local(&g, (source).into_maybe_tag(), (target).into_maybe_tag());
    true}

pub fn fn_end_foreign_target(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, source: Option<BorTag>) -> bool {
    return (((target != source) && builtin_same_tree(&g, (target).into_maybe_tag(), (source).into_maybe_tag())) && !(fn_end_local_target(Tags, &(g), target, source))) && !(fn_end_descendant_target(Tags, &(g), target, source));
    true}

pub fn fn_end_sees_local_write(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>) -> bool {
    return fn_end_sees_local_write_from_sources(Tags, &(g), target, &(fn_end_write_sources(Tags, functionCallID, &(g))));
    true}

pub fn fn_end_sees_foreign_write(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>) -> bool {
    return fn_end_sees_foreign_write_from_sources(Tags, &(g), target, &(fn_end_write_sources(Tags, functionCallID, &(g))));
    true}

pub fn fn_end_sees_foreign_read(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>) -> bool {
    return fn_end_sees_foreign_read_from_sources(Tags, &(g), target, &(fn_end_read_sources(Tags, functionCallID, &(g))));
    true}

pub fn fn_end_sees_local_write_from_sources(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, write_sources: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    return (write_sources).iter().copied().any(|source| { fn_end_local_target(Tags, &(g), target, Some(source)) });
    true}

pub fn fn_end_sees_foreign_write_from_sources(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, write_sources: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    return (write_sources).iter().copied().any(|source| { fn_end_foreign_target(Tags, &(g), target, Some(source)) });
    true}

pub fn fn_end_sees_foreign_read_from_sources(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, read_sources: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    return (read_sources).iter().copied().any(|source| { fn_end_foreign_target(Tags, &(g), target, Some(source)) });
    true}

pub fn fn_end_post_access_permission(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>) -> Option<Permission> {
    return fn_end_post_access_permission_from_sources(Tags, &(g), target, &(fn_end_write_sources(Tags, functionCallID, &(g))), &(fn_end_read_sources(Tags, functionCallID, &(g))));
    None}

pub fn fn_end_post_access_permission_from_sources(Tags: TagSetView<'_>, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, write_sources: &rustc_data_structures::fx::FxHashSet<BorTag>, read_sources: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Permission> {
    if fn_end_sees_foreign_write_from_sources(Tags, &(g), target, &(write_sources)) {
        if (builtin_perm(&g, (target).into_maybe_tag()) == Some(Permission::ReservedIM)) || (builtin_perm(&g, (target).into_maybe_tag()) == Some(Permission::Cell)) {
            return builtin_perm(&g, (target).into_maybe_tag());}
        return Some(Permission::Disabled);}
    if fn_end_sees_foreign_read_from_sources(Tags, &(g), target, &(read_sources)) {
        if builtin_perm(&g, (target).into_maybe_tag()) == Some(Permission::Unique) {
            if builtin_is_protected(builtin_protector(&g, (target).into_maybe_tag())) {
                return Some(Permission::Disabled);}
            return Some(Permission::Frozen);}
        if (builtin_perm(&g, (target).into_maybe_tag()) == Some(Permission::Reserved)) && builtin_is_protected(builtin_protector(&g, (target).into_maybe_tag())) {
            return Some(Permission::ReservedC);}
        return builtin_perm(&g, (target).into_maybe_tag());}
    if fn_end_sees_local_write_from_sources(Tags, &(g), target, &(write_sources)) {
        if (builtin_perm(&g, (target).into_maybe_tag()) == Some(Permission::Reserved)) || (builtin_perm(&g, (target).into_maybe_tag()) == Some(Permission::ReservedIM)) {
            return Some(Permission::Unique);}
        return builtin_perm(&g, (target).into_maybe_tag());}
    return builtin_perm(&g, (target).into_maybe_tag());
    None}

pub fn fn_end_final_permission(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>) -> Option<Permission> {
    let post = fn_end_post_access_permission(Tags, functionCallID, &(g), target);
    if (post == Some(Permission::ReservedC)) && builtin_has_fid(builtin_protector(&g, (target).into_maybe_tag()), functionCallID) {
        return Some(Permission::Reserved);}
    return post;
    None}

pub fn fn_end_final_permission_from_sources(Tags: TagSetView<'_>, functionCallID: u64, g: &impl GraphRead<Permission = Permission>, target: Option<BorTag>, write_sources: &rustc_data_structures::fx::FxHashSet<BorTag>, read_sources: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Permission> {
    let post = fn_end_post_access_permission_from_sources(Tags, &(g), target, &(write_sources), &(read_sources));
    if (post == Some(Permission::ReservedC)) && builtin_has_fid(builtin_protector(&g, (target).into_maybe_tag()), functionCallID) {
        return Some(Permission::Reserved);}
    return post;
    None}

pub fn dealloc_post_used(Tags: TagSetView<'_>, loc: u64, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>) -> bool {
    return (builtin_used(&g, (t).into_maybe_tag()) || ((builtin_perm(&g, (t).into_maybe_tag()) != None) && builtin_is_local(&g, (t).into_maybe_tag(), (source_tag).into_maybe_tag()))) || ((builtin_perm(&g, (t).into_maybe_tag()) != None) && wildcard_local_only_in_scope(Tags, crate::borrow_tracker::AccessKind::Write, &(g), source_tag, t));
    true}

pub fn dealloc_post_perm(Tags: TagSetView<'_>, loc: u64, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>) -> Option<Permission> {
    if (((((builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::ReservedIM)) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Cell))) && (builtin_perm(&g, (t).into_maybe_tag()) != None)) && builtin_same_tree(&g, (t).into_maybe_tag(), (source_tag).into_maybe_tag())) && !(builtin_is_local(&g, (t).into_maybe_tag(), (source_tag).into_maybe_tag()))) || ((((builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::ReservedIM)) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Cell))) && (builtin_perm(&g, (t).into_maybe_tag()) != None)) && wildcard_foreign_only_in_scope(Tags, crate::borrow_tracker::AccessKind::Write, &(g), source_tag, t)) {
        return Some(Permission::Disabled);}
    if (((builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Reserved)) || (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::ReservedIM))) && builtin_is_local(&g, (t).into_maybe_tag(), (source_tag).into_maybe_tag())) || (((builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Reserved)) || (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::ReservedIM))) && wildcard_local_only_in_scope(Tags, crate::borrow_tracker::AccessKind::Write, &(g), source_tag, t)) {
        return Some(Permission::Unique);}
    return builtin_perm(&g, (t).into_maybe_tag());
    None}

pub fn dealloc_strong_protector_would_trigger(Tags: TagSetView<'_>, loc: u64, source_tag: Option<BorTag>, g: &impl GraphRead<Permission = Permission>, t: Option<BorTag>) -> bool {
    return ((builtin_in_graph(&g, (t).into_maybe_tag()) && builtin_is_strong(builtin_protector(&g, (t).into_maybe_tag()))) && (dealloc_post_perm(Tags, loc, source_tag, &(g), t) != Some(Permission::Cell))) && dealloc_post_used(Tags, loc, source_tag, &(g), t);
    true}

// Model runtime classification hook used by the Miri harness
fn empty_tags_for_hook() -> rustc_data_structures::fx::FxHashSet<BorTag> {
    Default::default()
}

pub fn harness_retag_runtime_access(retagKind: crate::borrow_tracker::PointerType, IMKind: crate::borrow_tracker::IMKind, pointee_is_unpin: bool, retag_is_box: bool) -> Option<crate::borrow_tracker::AccessKind> {
    let empty_tags = empty_tags_for_hook();
    retag_runtime_access(TagSetView(&empty_tags), retagKind, IMKind, pointee_is_unpin, retag_is_box)
}

// Rule definitions
// Access.static
pub fn access_in_tree(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if ((loc != None) && (tag != None)) && !(builtin_in_graph(&graph, (tag).into_maybe_tag())) { return false; }
    true
}

// Access.static
pub fn access_not_disabled(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !((((loc == None) || (tag == None)) || (builtin_perm(&graph, (tag).into_maybe_tag()) != Some(Permission::Disabled)))) { return false; }
    true
}

// Access.static
pub fn access_not_write_frozen(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let accessType = ctx.access_kind;
    let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !((((loc == None) || (tag == None)) || !(((accessType == crate::borrow_tracker::AccessKind::Write) && ((builtin_perm(&graph, (tag).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (tag).into_maybe_tag()) == Some(Permission::ReservedC))))))) { return false; }
    true
}

// Access.static
pub fn access_alloc_hint_consistent(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let alloc_hint = Some(ctx.alloc_id);
    if !(((alloc_hint == None) || (alloc == alloc_hint))) { return false; }
    true
}

// Access.static
pub fn access_concrete_source_known(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !(((tag == None) || ((tag != None) && ((loc != None) || (alloc != None))))) { return false; }
    true
}

// Access.static
pub fn access_wildcard_source_known(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let accessType = ctx.access_kind;
    let alloc = Some(ctx.alloc_id);
    let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let source_is_wildcard = ctx.source_is_wildcard;
    if !(((!(source_is_wildcard) || ((loc != None) && wildcard_sources_exist(Tags, accessType, &(graph)))) || ((loc == None) && (alloc != None)))) { return false; }
    true
}

// Access.static
pub fn access_zero_sized_in_alloc_graph(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let alloc_graph = &state.graph;
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !(((((loc != None) || (alloc == None)) || (tag == None)) || builtin_in_graph(&alloc_graph, (tag).into_maybe_tag()))) { return false; }
    true
}

// Access.effect
pub fn access_concrete_effects(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    let applies = (loc != None) && (tag != None);
    let Tags = state.tags_snapshot();
    let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let local_targets = concrete_local_targets_if(Tags, applies, tag, &(graph));
    let foreign_targets = concrete_foreign_targets_if(Tags, applies, tag, &(graph));
    let accessType = ctx.access_kind;
    if accessType == crate::borrow_tracker::AccessKind::Read {
        let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (freezes).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
            if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
    if accessType == crate::borrow_tracker::AccessKind::Write {
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
        result.ub = result.ub || ((foreign_targets).iter().copied().any(|t| { write_foreign_protector_would_trigger(Tags, true, &(graph), Some(t), &(foreign_targets)) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (local_targets).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    Ok(result)
}

// Access.effect
pub fn access_wildcard_effects(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = source_is_wildcard && (loc != None);
    let Tags = state.tags_snapshot();
    let tag = ctx.semantic_tag;
    let source_tag = retag_wildcard_source(Tags, source_is_wildcard, tag);
    let accessType = ctx.access_kind;
    let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let local_targets = wildcard_local_targets_if(Tags, applies, accessType, source_tag, &(graph));
    let foreign_targets = wildcard_foreign_targets_if(Tags, applies, accessType, source_tag, &(graph));
    if accessType == crate::borrow_tracker::AccessKind::Read {
        let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (freezes).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
            if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
    if accessType == crate::borrow_tracker::AccessKind::Write {
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
        result.ub = result.ub || ((foreign_targets).iter().copied().any(|t| { write_foreign_protector_would_trigger(Tags, true, &(graph), Some(t), &(foreign_targets)) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (local_targets).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    Ok(result)
}

// Access.effect
pub fn access_cross_tree_effects(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag = ctx.semantic_tag;
    let applies = (!(source_is_wildcard) && (loc != None)) && (tag != None);
    let Tags = state.tags_snapshot();
    let accessType = ctx.access_kind;
    let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    result.ub = result.ub || (applies && ({ let __generated_graph = &graph; let __generated_source_tag = (tag).into_maybe_tag(); if let Some(__generated_source_tag_value) = __generated_source_tag { if !__generated_graph.has_tags_outside_tree(__generated_source_tag_value) { false } else { let __generated_frame = GraphQueryFrame::new(__generated_graph); let __generated_local_facts = __generated_frame.source_relation_facts(|src| { cross_tree_source_can_be_local(Tags, accessType, __generated_graph, __generated_source_tag, Some(src)) && wildcard_source_supports(Tags, accessType, Some(src), __generated_graph) }); let __generated_foreign_facts = __generated_frame.source_relation_facts(|src| { wildcard_source_supports(Tags, accessType, Some(src), __generated_graph) }); __generated_frame.tag_iter().any(|t| { let target = Some(t); let in_scope = !__generated_frame.same_tree_cached(target, __generated_source_tag); let only_foreign = __generated_frame.root_lt_tag(__generated_source_tag, target); let has_local = __generated_local_facts.has_local_source(&__generated_frame, target); let has_foreign = __generated_frame.has_lower_root_than(target) || __generated_foreign_facts.has_nonlocal_source(&__generated_frame, target); let has_any = if only_foreign { has_foreign } else { has_local || has_foreign }; in_scope && !has_any }) } } else { false } }));
    let local_targets = cross_tree_local_targets_if(Tags, applies, accessType, tag, &(graph));
    let foreign_targets = cross_tree_foreign_targets_if(Tags, applies, accessType, tag, &(graph));
    if accessType == crate::borrow_tracker::AccessKind::Read {
        let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (freezes).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
            if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
    if accessType == crate::borrow_tracker::AccessKind::Write {
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
        result.ub = result.ub || ((foreign_targets).iter().copied().any(|t| { write_foreign_protector_would_trigger(Tags, true, &(graph), Some(t), &(foreign_targets)) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (local_targets).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    Ok(result)
}

// Retag.static
pub fn retag_source_known(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let alloc = ctx.alloc_id;
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    if !(((tag_old == None) || ((tag_old != None) && ((loc != None) || (alloc != None))))) { return false; }
    true
}

// Retag.static
pub fn retag_wildcard_source_known(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let alloc = ctx.alloc_id;
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = ctx.range.map(|range| range.start.bytes());
    let source_is_wildcard = ctx.source_is_wildcard;
    if !(((!(source_is_wildcard) || (({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst }) && (alloc != None))) || (!(({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst })) && (((loc != None) && wildcard_sources_exist(Tags, crate::borrow_tracker::AccessKind::Read, &(graph))) || ((loc == None) && (alloc != None)))))) { return false; }
    true
}

// Retag.static
pub fn retag_old_in_tree(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    if !((((loc == None) || (tag_old == None)) || builtin_in_graph(&graph, (tag_old).into_maybe_tag()))) { return false; }
    true
}

// Retag.static
pub fn retag_new_not_in_concrete_graph(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let loc = ctx.range.map(|range| range.start.bytes());
    let raw_graph = ctx.range.filter(|range| range.size != Size::ZERO).and_then(|range| state.locs.iter(range.start, Size::from_bytes(1)).next().map(|(_, g)| g)).unwrap_or(&state.graph);
    let tag_new = Some(ctx.new_tag);
    if !((((loc == None) || (tag_new == None)) || !(builtin_in_graph(&raw_graph, (tag_new).into_maybe_tag())))) { return false; }
    true
}

// Retag.static
pub fn retag_old_not_disabled(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    if !((((loc == None) || (tag_old == None)) || (builtin_perm(&graph, (tag_old).into_maybe_tag()) != Some(Permission::Disabled)))) { return false; }
    true
}

// Retag.static
pub fn retag_alloc_hint_consistent(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let alloc = ctx.alloc_id;
    let alloc_hint = ctx.alloc_id;
    if !(((alloc_hint == None) || (alloc == alloc_hint))) { return false; }
    true
}

// Retag.static
pub fn retag_no_raw_protector(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let protector = ctx.protector;
    if !((!(({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst })) || (protector == None))) { return false; }
    true
}

// Retag.static
pub fn retag_new_tag_fresh_or_consistent(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let semantic_new = retag_semantic_new(Tags, tag_old, tag_new, retagKind);
    let alloc = ctx.alloc_id;
    let tag_canon = global.harness_tag_canon_snapshot();
    if !(((tag_new == None) || (((builtin_tag_canon_get(&tag_canon, (tag_new).into_maybe_tag()) == None) || (builtin_tag_canon_get(&tag_canon, (tag_new).into_maybe_tag()) == semantic_new)) && ((builtin_tag_alloc_of(global, (tag_new).into_maybe_tag()) == None) || (builtin_tag_alloc_of(global, (tag_new).into_maybe_tag()) == alloc))))) { return false; }
    true
}

// Retag.static
pub fn alloc_graph_retag_old_in_stack(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    if false { return false; }
    true
}

// Retag.static
pub fn alloc_graph_retag_old_not_disabled(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return true;}
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    if !((((((loc != None) || (alloc == None)) || (tag_old == None)) || !(builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag()))) || (builtin_perm(&alloc_graph, (tag_old).into_maybe_tag()) != Some(Permission::Disabled)))) { return false; }
    true
}

// Retag.effect
pub fn retag_implicit_read_concrete(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((retag_applies && retag_performs_implicit_read(Tags, retagKind, IMKind)) && (loc != None)) && (tag_old != None);
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let local_targets = concrete_local_targets_if(Tags, applies, tag_old, &(graph));
    let foreign_targets = concrete_foreign_targets_if(Tags, applies, tag_old, &(graph));
    let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
    result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
    result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (local_targets).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (freezes).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
        if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
            __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    Ok(result)
}

// Retag.effect
pub fn retag_wildcard_implicit_read_effects(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((retag_applies && retag_performs_implicit_read(Tags, retagKind, IMKind)) && (loc != None)) && !((!(source_is_wildcard) && (tag_old == None)));
    let source_tag = retag_wildcard_source(Tags, source_is_wildcard, tag_old);
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let local_targets = wildcard_local_targets_if(Tags, applies, crate::borrow_tracker::AccessKind::Read, source_tag, &(graph));
    let foreign_targets = wildcard_foreign_targets_if(Tags, applies, crate::borrow_tracker::AccessKind::Read, source_tag, &(graph));
    let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
    result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
    result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (local_targets).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (freezes).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
        if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
            __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    let mut __generated_loop_delta = GraphDelta::default();
    for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
        let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
    push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
    Ok(result)
}

// Retag.creation
pub fn retag_mut(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let protector = ctx.protector;
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) && (loc != None)) && (tag_old != None)) && !(((IMKind == crate::borrow_tracker::IMKind::IM) && (protector == None)));
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let tag_new = Some(ctx.new_tag);
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
            delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Reserved);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_mut_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let protector = ctx.protector;
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) && (loc != None)) && (tag_old != None)) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (protector == None);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let tag_new = Some(ctx.new_tag);
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
            delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedIM);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_shared_normal(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && (tag_old != None);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let tag_new = Some(ctx.new_tag);
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
            delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Frozen);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_shared_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (loc != None)) && (tag_old != None);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let tag_new = Some(ctx.new_tag);
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
            delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Cell);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_create_set_used(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((loc != None) && (tag_old != None)) && (tag_new != None)) && (({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) || ((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)));
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_used_unchecked(__generated_graph_key, true);
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_wildcard_mut(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let protector = ctx.protector;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = ((source_is_wildcard && (tag_new != None)) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && !(((IMKind == crate::borrow_tracker::IMKind::IM) && (protector == None)));
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Reserved);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_used_unchecked(__generated_graph_key, false);
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_wildcard_mut_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let protector = ctx.protector;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = (((source_is_wildcard && (tag_new != None)) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (protector == None);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedIM);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_used_unchecked(__generated_graph_key, false);
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_wildcard_shared_normal(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = ((source_is_wildcard && (tag_new != None)) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::Normal);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Frozen);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_used_unchecked(__generated_graph_key, false);
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_wildcard_shared_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = ((source_is_wildcard && (tag_new != None)) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::IM);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Cell);
        delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
        delta.set_used_unchecked(__generated_graph_key, false);
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn retag_wildcard_create_set_used(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = (source_is_wildcard && (tag_new != None)) && (({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) || ((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)));
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
        let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_used_unchecked(__generated_graph_key, true);
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_mut(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Mut);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        let IMKind = ctx.im_kind;
        let protector = ctx.protector;
        let __generated_cse_0 = alloc_graph_default_mutable_perm(Tags, IMKind, protector);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_shared_normal(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::Normal);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        let __generated_cse_0 = alloc_graph_default_shared_perm(Tags, IMKind);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_shared_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::IM);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        let __generated_cse_0 = alloc_graph_default_shared_perm(Tags, IMKind);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_two_phase(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::TwoPhase);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        let IMKind = ctx.im_kind;
        let protector = ctx.protector;
        let __generated_cse_0 = alloc_graph_default_mutable_perm(Tags, IMKind, protector);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_fn_passing(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::InPlaceFnPassing);
    if !applies { return Ok(result); }
    if applies {
        let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        let IMKind = ctx.im_kind;
        let protector = ctx.protector;
        let __generated_cse_0 = alloc_graph_default_mutable_perm(Tags, IMKind, protector);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_wildcard_mut(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let protector = ctx.protector;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = (((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && !(((IMKind == crate::borrow_tracker::IMKind::IM) && (protector == None)));
    if !applies { return Ok(result); }
    if applies {
        let __generated_cse_0 = alloc_graph_default_mutable_perm(Tags, IMKind, protector);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_wildcard_mut_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let protector = ctx.protector;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = ((((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (protector == None);
    if !applies { return Ok(result); }
    if applies {
        let __generated_cse_0 = alloc_graph_default_mutable_perm(Tags, IMKind, protector);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_wildcard_shared_normal(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = (((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::Normal);
    if !applies { return Ok(result); }
    if applies {
        let __generated_cse_0 = alloc_graph_default_shared_perm(Tags, IMKind);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn alloc_graph_retag_wildcard_shared_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let IMKind = ctx.im_kind;
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let applies = (((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::IM);
    if !applies { return Ok(result); }
    if applies {
        let __generated_cse_0 = alloc_graph_default_shared_perm(Tags, IMKind);
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let protector = ctx.protector;
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = protector.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }}
    Ok(result)
}

// Retag.creation
pub fn retag_set_canonical(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
    if !(retag_applies) {
        return Ok(result);}
    let tag_new = Some(ctx.new_tag);
    if tag_new == None {
        return Ok(result);}
    if { let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst } {
        let tag_old = ctx.semantic_parent_tag;
        result.set_tag_canon_unchecked((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), (tag_old).into_tag_canon_target());
        return Ok(result);}
    result.set_tag_canon_unchecked((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), (tag_new).into_tag_canon_target());
    Ok(result)
}

// Alloc.static
pub fn alloc_stack_empty(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let __generated_graph_storage = state.graph.clone();
    let graph = CachedGraphRead::new(&__generated_graph_storage);
    let loc = if ctx.alloc_size == Size::ZERO { None } else { Some(0) };
    if !(((loc == None) || !(builtin_graph_tag_iter(&graph).any(|t| { true })))) { return false; }
    true
}

// Alloc.static
pub fn alloc_tag_fresh_or_matches_alloc(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let tag = Some(ctx.root_tag);
    if !(((((tag == None) || (alloc == None)) || (builtin_tag_alloc_of(global, (tag).into_maybe_tag()) == None)) || (builtin_tag_alloc_of(global, (tag).into_maybe_tag()) == alloc))) { return false; }
    true
}

// Alloc.static
pub fn alloc_tag_fresh_or_canonical_root(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let tag = Some(ctx.root_tag);
    let tag_canon = global.harness_tag_canon_snapshot();
    if !((((tag == None) || (builtin_tag_canon_get(&tag_canon, (tag).into_maybe_tag()) == None)) || (builtin_tag_canon_get(&tag_canon, (tag).into_maybe_tag()) == tag))) { return false; }
    true
}

// Alloc.static
pub fn alloc_alloc_graph_fresh_or_matches_root(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let alloc_graph = &state.graph;
    let loc = if ctx.alloc_size == Size::ZERO { None } else { Some(0) };
    let tag = Some(ctx.root_tag);
    if !((((alloc == None) || !(builtin_graph_tag_iter(&alloc_graph).any(|t| { true }))) || ((loc != None) && builtin_in_graph(&alloc_graph, (tag).into_maybe_tag())))) { return false; }
    true
}

// Alloc.creation
pub fn alloc_initialize(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = if ctx.alloc_size == Size::ZERO { None } else { Some(0) };
    if loc == None {
        return Ok(result);}
    let __generated_graph_storage = state.graph.clone();
    let graph = CachedGraphRead::new(&__generated_graph_storage);
    let tag = Some(ctx.root_tag);
    let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
    let mut delta = GraphDelta::default();
    delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);
    delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
    delta.set_protector_unchecked(__generated_graph_key, None.unwrap_or(Protector::None));
    delta.set_exposed_unchecked(__generated_graph_key, false);
    delta.set_used_unchecked(__generated_graph_key, true);
    push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
    Ok(result)
}

// Alloc.creation
pub fn alloc_graph_initialize(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let alloc = Some(ctx.alloc_id);
    let alloc_graph = &state.graph;
    let applies = (alloc != None) && !(builtin_graph_tag_iter(&alloc_graph).any(|t| { true }));
    if !applies { return Ok(result); }
    if applies {
        let tag = Some(ctx.root_tag);
        let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_permissions_value = Into::<Option<Permission>>::into(Permission::Unique);
        if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
            result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
        }
        let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
        if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
            result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
        }
        let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_protectors_value = None.unwrap_or(Protector::None);
        if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
            result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
        }
        let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_exposed_value = false;
        if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
            result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
        }
        let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
        let __generated_used_value = false;
        if builtin_used(&alloc_graph, Some(__generated_graph_key)) != __generated_used_value {
            result.alloc_graph.set_used_unchecked(__generated_graph_key, __generated_used_value);
        }}
    Ok(result)
}

// Dealloc.static
pub fn dealloc_tag_allocated(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let semantic_tag = ctx.semantic_tag;
    let source_is_wildcard = ctx.source_is_wildcard;
    if !((((semantic_tag != None) && (builtin_tag_alloc_of(global, (semantic_tag).into_maybe_tag()) != None)) || (source_is_wildcard && (alloc != None)))) { return false; }
    true
}

// Dealloc.static
pub fn dealloc_wildcard_source_known(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let source_is_wildcard = ctx.source_is_wildcard;
    if !((!(source_is_wildcard) || state.locs.iter(Size::ZERO, ctx.size).any(|(__generated_graph_range, __generated_graph)| { let loc = __generated_graph_range.start; let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph); let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph); let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index); wildcard_sources_exist(Tags, crate::borrow_tracker::AccessKind::Write, &(graph)) }))) { return false; }
    true
}

// Dealloc.static
pub fn dealloc_alloc_tag_in_graph(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let alloc_graph = &state.graph;
    let semantic_tag = ctx.semantic_tag;
    if !(((((alloc == None) || (semantic_tag == None)) || builtin_in_graph(&alloc_graph, (semantic_tag).into_maybe_tag())) || state.locs.iter(Size::ZERO, ctx.size).any(|(__generated_graph_range, __generated_graph)| { let loc = __generated_graph_range.start; let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph); let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph); let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index); builtin_in_graph(&graph, (semantic_tag).into_maybe_tag()) }))) { return false; }
    true
}

// Dealloc.static
pub fn dealloc_alloc_tag_not_disabled(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let alloc = Some(ctx.alloc_id);
    let alloc_graph = &state.graph;
    let semantic_tag = ctx.semantic_tag;
    if !(((((alloc == None) || (semantic_tag == None)) || (builtin_in_graph(&alloc_graph, (semantic_tag).into_maybe_tag()) && (builtin_perm(&alloc_graph, (semantic_tag).into_maybe_tag()) != Some(Permission::Disabled)))) || state.locs.iter(Size::ZERO, ctx.size).any(|(__generated_graph_range, __generated_graph)| { let loc = __generated_graph_range.start; let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph); let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph); let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index); builtin_in_graph(&graph, (semantic_tag).into_maybe_tag()) && (builtin_perm(&graph, (semantic_tag).into_maybe_tag()) != Some(Permission::Disabled)) }))) { return false; }
    true
}

// Dealloc.effect
pub fn dealloc_concrete_access_effects(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    for (__generated_graph_range, __generated_graph) in state.locs.iter(Size::ZERO, ctx.size) {
    let loc = __generated_graph_range.start;
    let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
    let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let Tags = state.tags_snapshot();
        let semantic_tag = ctx.semantic_tag;
        let local_targets = concrete_local_targets(Tags, semantic_tag, &(graph));
        let foreign_targets = concrete_foreign_targets(Tags, semantic_tag, &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
        if !__generated_loop_delta.is_empty() {
            push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
        }
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        if !__generated_loop_delta.is_empty() {
            push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
        }
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
        if !__generated_loop_delta.is_empty() {
            push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
        }}
    Ok(result)
}

// Dealloc.effect
pub fn dealloc_wildcard_access_effects(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    for (__generated_graph_range, __generated_graph) in state.locs.iter(Size::ZERO, ctx.size) {
    let loc = __generated_graph_range.start;
    let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
    let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let Tags = state.tags_snapshot();
        let semantic_tag = ctx.semantic_tag;
        let local_targets = wildcard_local_targets(Tags, crate::borrow_tracker::AccessKind::Write, semantic_tag, &(graph));
        let foreign_targets = wildcard_foreign_targets(Tags, crate::borrow_tracker::AccessKind::Write, semantic_tag, &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
        if !__generated_loop_delta.is_empty() {
            push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
        }
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        if !__generated_loop_delta.is_empty() {
            push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
        }
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
        if !__generated_loop_delta.is_empty() {
            push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
        }}
    Ok(result)
}

// Dealloc.effect
pub fn dealloc_strong_protector_check(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    for (__generated_graph_range, __generated_graph) in state.locs.iter(Size::ZERO, ctx.size) {
    let loc = __generated_graph_range.start;
    let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
    let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let Tags = state.tags_snapshot();
        let semantic_tag = ctx.semantic_tag;
        result.ub = result.ub || (builtin_graph_tag_iter(&graph).any(|t| { dealloc_strong_protector_would_trigger(Tags, loc, semantic_tag, &(graph), Some(t)) }));}
    Ok(result)
}

// FnEnd.effect
pub fn fn_end_location_permissions(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    for (__generated_graph_range, __generated_graph) in state.locs.iter_all() {
    let loc = __generated_graph_range.start;
    let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
    let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
        let Tags = state.tags_snapshot();
        let functionCallID = ctx.function_id;
        let write_sources = fn_end_write_sources(Tags, functionCallID, &(graph));
        let read_sources = fn_end_read_sources(Tags, functionCallID, &(graph));
        if !(((write_sources).is_empty() && (read_sources).is_empty())) {
            for t in builtin_graph_tag_iter(&graph) {        let __generated_cse_0 = fn_end_final_permission_from_sources(Tags, functionCallID, &(graph), Some(t), &(write_sources), &(read_sources));
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");
                let mut delta = GraphDelta::default();
                delta.set_permission_unchecked(__generated_graph_key, __generated_cse_0);
                if !delta.is_empty() {
                    push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), delta);
                }
            }
        }}
    Ok(result)
}

// FnEnd.effect
pub fn fn_end_location_protectors(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    push_fn_end_location_protector_clear_for_tag_unchecked(&mut result, state, ctx.tag, ctx.function_id);
    Ok(result)
}

// FnEnd.effect
pub fn fn_end_alloc_permissions(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let alloc_graph = &state.graph;
    let functionCallID = ctx.function_id;
    let write_sources = fn_end_write_sources(Tags, functionCallID, &(alloc_graph));
    let read_sources = fn_end_read_sources(Tags, functionCallID, &(alloc_graph));
    if !(((write_sources).is_empty() && (read_sources).is_empty())) {
        for t in builtin_graph_tag_iter(&alloc_graph) {        let __generated_cse_0 = fn_end_final_permission_from_sources(Tags, functionCallID, &(alloc_graph), Some(t), &(write_sources), &(read_sources));
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
        }
    }
    Ok(result)
}

// FnEnd.effect
pub fn fn_end_alloc_protectors(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    push_fn_end_alloc_protector_clear_for_tag_unchecked(&mut result, state, ctx.tag, ctx.function_id);
    Ok(result)
}

// Scoped phase block definitions
// Access.effect block
pub fn access_effect_block(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<Vec<ScopedRuleResult<Permission>>, ConjoinError> {
    let _ = (state, global);
    let Tags = state.tags_snapshot();
    let accessType = ctx.access_kind;
    let __generated_graph_view = if ctx.range.size == Size::ZERO { state.alloc_graph_view() } else { state.merged_graph_view_at(ctx.range.start) };
    let __generated_graph_index = if ctx.range.size == Size::ZERO { state.alloc_graph_index() } else { state.merged_graph_index_at(ctx.range.start) };
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag = ctx.semantic_tag;
    let mut result = ScopedRuleResult::default();
    // AccessConcreteEffects
    (|| -> Result<(), ConjoinError> {
        let applies = (loc != None) && (tag != None);
        let local_targets = concrete_local_targets_if(Tags, applies, tag, &(graph));
        let foreign_targets = concrete_foreign_targets_if(Tags, applies, tag, &(graph));
        if accessType == crate::borrow_tracker::AccessKind::Read {
            let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
            result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (freezes).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
                if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
                }}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
        if accessType == crate::borrow_tracker::AccessKind::Write {
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
            result.ub = result.ub || ((foreign_targets).iter().copied().any(|t| { write_foreign_protector_would_trigger(Tags, true, &(graph), Some(t), &(foreign_targets)) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        Ok(())
    })()?;
    // AccessWildcardEffects
    (|| -> Result<(), ConjoinError> {
        let applies = source_is_wildcard && (loc != None);
        let source_tag = retag_wildcard_source(Tags, source_is_wildcard, tag);
        let local_targets = wildcard_local_targets_if(Tags, applies, accessType, source_tag, &(graph));
        let foreign_targets = wildcard_foreign_targets_if(Tags, applies, accessType, source_tag, &(graph));
        if accessType == crate::borrow_tracker::AccessKind::Read {
            let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
            result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (freezes).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
                if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
                }}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
        if accessType == crate::borrow_tracker::AccessKind::Write {
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
            result.ub = result.ub || ((foreign_targets).iter().copied().any(|t| { write_foreign_protector_would_trigger(Tags, true, &(graph), Some(t), &(foreign_targets)) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        Ok(())
    })()?;
    // AccessCrossTreeEffects
    (|| -> Result<(), ConjoinError> {
        let applies = (!(source_is_wildcard) && (loc != None)) && (tag != None);
        result.ub = result.ub || (applies && ({ let __generated_graph = &graph; let __generated_source_tag = (tag).into_maybe_tag(); if let Some(__generated_source_tag_value) = __generated_source_tag { if !__generated_graph.has_tags_outside_tree(__generated_source_tag_value) { false } else { let __generated_frame = GraphQueryFrame::new(__generated_graph); let __generated_local_facts = __generated_frame.source_relation_facts(|src| { cross_tree_source_can_be_local(Tags, accessType, __generated_graph, __generated_source_tag, Some(src)) && wildcard_source_supports(Tags, accessType, Some(src), __generated_graph) }); let __generated_foreign_facts = __generated_frame.source_relation_facts(|src| { wildcard_source_supports(Tags, accessType, Some(src), __generated_graph) }); __generated_frame.tag_iter().any(|t| { let target = Some(t); let in_scope = !__generated_frame.same_tree_cached(target, __generated_source_tag); let only_foreign = __generated_frame.root_lt_tag(__generated_source_tag, target); let has_local = __generated_local_facts.has_local_source(&__generated_frame, target); let has_foreign = __generated_frame.has_lower_root_than(target) || __generated_foreign_facts.has_nonlocal_source(&__generated_frame, target); let has_any = if only_foreign { has_foreign } else { has_local || has_foreign }; in_scope && !has_any }) } } else { false } }));
        let local_targets = cross_tree_local_targets_if(Tags, applies, accessType, tag, &(graph));
        let foreign_targets = cross_tree_foreign_targets_if(Tags, applies, accessType, tag, &(graph));
        if accessType == crate::borrow_tracker::AccessKind::Read {
            let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
            result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (freezes).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
                if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
                }}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
        if accessType == crate::borrow_tracker::AccessKind::Write {
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
            result.ub = result.ub || ((foreign_targets).iter().copied().any(|t| { write_foreign_protector_would_trigger(Tags, true, &(graph), Some(t), &(foreign_targets)) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
            push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);}
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        Ok(())
    })()?;
    Ok(vec![result])
}
// Retag.effect block
pub fn retag_effect_block(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<Vec<ScopedRuleResult<Permission>>, ConjoinError> {
    let _ = (state, global);
    let IMKind = ctx.im_kind;
    let Tags = state.tags_snapshot();
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let loc = ctx.range.map(|range| range.start.bytes());
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_old = ctx.semantic_parent_tag;
    let mut result = ScopedRuleResult::default();
    // RetagImplicitReadConcrete
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        let applies = ((retag_applies && retag_performs_implicit_read(Tags, retagKind, IMKind)) && (loc != None)) && (tag_old != None);
        let local_targets = concrete_local_targets_if(Tags, applies, tag_old, &(graph));
        let foreign_targets = concrete_foreign_targets_if(Tags, applies, tag_old, &(graph));
        let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (freezes).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
            if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        Ok(())
    })()?;
    // RetagWildcardImplicitReadEffects
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        let applies = ((retag_applies && retag_performs_implicit_read(Tags, retagKind, IMKind)) && (loc != None)) && !((!(source_is_wildcard) && (tag_old == None)));
        let source_tag = retag_wildcard_source(Tags, source_is_wildcard, tag_old);
        let local_targets = wildcard_local_targets_if(Tags, applies, crate::borrow_tracker::AccessKind::Read, source_tag, &(graph));
        let foreign_targets = wildcard_foreign_targets_if(Tags, applies, crate::borrow_tracker::AccessKind::Read, source_tag, &(graph));
        let freezes = unique_targets(Tags, &(foreign_targets), &(graph));
        result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
        result.ub = result.ub || ((freezes).iter().copied().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) && builtin_used(&graph, (t).into_maybe_tag()) }));
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (local_targets).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (freezes).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    let __generated_permissions_value = Into::<Option<Permission>>::into(freeze_unique_permission(Tags, &(graph), Some(t)));
            if builtin_perm(&graph, Some(__generated_graph_key)) != __generated_permissions_value {
                __generated_loop_delta.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        let mut __generated_loop_delta = GraphDelta::default();
        for t in (reserved_protected_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
            let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedC);}
        push_context_graph_delta_unchecked(&mut result, ctx, __generated_loop_delta, state);
        Ok(())
    })()?;
    Ok(vec![result])
}
// Retag.creation block
pub fn retag_creation_block(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<Vec<ScopedRuleResult<Permission>>, ConjoinError> {
    let _ = (state, global);
    let IMKind = ctx.im_kind;
    let Tags = state.tags_snapshot();
    let alloc = ctx.alloc_id;
    let alloc_graph = &state.graph;
    let __generated_graph_view = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_view_at(range.start)).unwrap_or_else(|| state.alloc_graph_view());
    let __generated_graph_index = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_index_at(range.start)).unwrap_or_else(|| state.alloc_graph_index());
    let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
    let is_protect_place = ctx.is_protect_place;
    let is_zero_sized = ctx.is_zero_sized;
    let loc = ctx.range.map(|range| range.start.bytes());
    let pointee_is_unpin = ctx.pointee_is_unpin;
    let protector = ctx.protector;
    let retagKind = ctx.kind;
    let retag_is_box = ctx.retag_is_box;
    let source_is_raw_ptr = ctx.source_is_raw_ptr;
    let source_is_wildcard = ctx.source_is_wildcard;
    let tag_new = Some(ctx.new_tag);
    let tag_old = ctx.semantic_parent_tag;
    let __generated_block_cse_0 = alloc_graph_default_mutable_perm(Tags, IMKind, protector);
    let __generated_block_cse_1 = alloc_graph_default_shared_perm(Tags, IMKind);
    let mut result = ScopedRuleResult::default();
    // RetagMut
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) && (loc != None)) && (tag_old != None)) && !(((IMKind == crate::borrow_tracker::IMKind::IM) && (protector == None)));
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
                delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::Reserved);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagMutIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) && (loc != None)) && (tag_old != None)) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (protector == None);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
                delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedIM);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagSharedNormal
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && (tag_old != None);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
                delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::Frozen);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagSharedIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (loc != None)) && (tag_old != None);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            let __generated_children_value = generated_set_union(builtin_children(&graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&graph, Some(__generated_graph_key)) != __generated_children_value {
                delta.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::Cell);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagCreateSetUsed
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((loc != None) && (tag_old != None)) && (tag_new != None)) && (({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) || ((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)));
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_used_unchecked(__generated_graph_key, true);
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagWildcardMut
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((source_is_wildcard && (tag_new != None)) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && !(((IMKind == crate::borrow_tracker::IMKind::IM) && (protector == None)));
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::Reserved);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_used_unchecked(__generated_graph_key, false);
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagWildcardMutIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((source_is_wildcard && (tag_new != None)) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (protector == None);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::ReservedIM);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_used_unchecked(__generated_graph_key, false);
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagWildcardSharedNormal
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((source_is_wildcard && (tag_new != None)) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::Normal);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::Frozen);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_used_unchecked(__generated_graph_key, false);
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagWildcardSharedIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((source_is_wildcard && (tag_new != None)) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::IM);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_permission_unchecked(__generated_graph_key, Permission::Cell);
            delta.set_protector_unchecked(__generated_graph_key, protector.unwrap_or(Protector::None));
            delta.set_used_unchecked(__generated_graph_key, false);
            delta.set_exposed_unchecked(__generated_graph_key, false);
            delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // RetagWildcardCreateSetUsed
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (source_is_wildcard && (tag_new != None)) && (({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing }) || ((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)));
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let mut delta = GraphDelta::default();
            delta.set_used_unchecked(__generated_graph_key, true);
            push_context_graph_delta_unchecked(&mut result, ctx, delta, state);}
        Ok(())
    })()?;
    // AllocGraphRetagMut
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Mut);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_0);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagSharedNormal
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::Normal);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_1);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagSharedIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::IM);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_1);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagTwoPhase
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::TwoPhase);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_0);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagFnPassing
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((((alloc != None) && (tag_old != None)) && builtin_in_graph(&alloc_graph, (tag_old).into_maybe_tag())) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::InPlaceFnPassing);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_old).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = generated_set_union(builtin_children(&alloc_graph, (tag_old).into_maybe_tag()), ({ let mut __generated_set = rustc_data_structures::fx::FxHashSet::<BorTag>::default(); if let Some(__generated_item) = IntoGeneratedSetItem::<BorTag>::into_generated_set_item(tag_new) { __generated_set.insert(__generated_item); } __generated_set }));
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_0);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagWildcardMut
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && !(((IMKind == crate::borrow_tracker::IMKind::IM) && (protector == None)));
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_0);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagWildcardMutIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = ((((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && ({ let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::Mut || __generated_in_left == crate::borrow_tracker::PointerType::TwoPhase || __generated_in_left == crate::borrow_tracker::PointerType::InPlaceFnPassing })) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (protector == None);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_0);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagWildcardSharedNormal
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::Normal);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_1);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // AllocGraphRetagWildcardSharedIM
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        let applies = (((((alloc != None) && source_is_wildcard) && (tag_new != None)) && !(builtin_in_graph(&alloc_graph, (tag_new).into_maybe_tag()))) && (retagKind == crate::borrow_tracker::PointerType::Shared)) && (IMKind == crate::borrow_tracker::IMKind::IM);
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_block_cse_1);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = protector.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag_new).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }}
        Ok(())
    })()?;
    // RetagSetCanonical
    (|| -> Result<(), ConjoinError> {
        let retag_applies = retag_applies(Tags, retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place, is_zero_sized);
        if !(retag_applies) {
            return Ok(());}
        if tag_new == None {
            return Ok(());}
        if { let __generated_in_left = retagKind; __generated_in_left == crate::borrow_tracker::PointerType::RawMut || __generated_in_left == crate::borrow_tracker::PointerType::RawConst } {
            result.set_tag_canon_unchecked((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), (tag_old).into_tag_canon_target());
            return Ok(());}
        result.set_tag_canon_unchecked((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), (tag_new).into_tag_canon_target());
        Ok(())
    })()?;
    Ok(vec![result])
}
// Alloc.creation block
pub fn alloc_creation_block(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<Vec<ScopedRuleResult<Permission>>, ConjoinError> {
    let _ = (state, global);
    let alloc = Some(ctx.alloc_id);
    let alloc_graph = &state.graph;
    let __generated_graph_storage = state.graph.clone();
    let graph = CachedGraphRead::new(&__generated_graph_storage);
    let loc = if ctx.alloc_size == Size::ZERO { None } else { Some(0) };
    let tag = Some(ctx.root_tag);
    let mut result = ScopedRuleResult::default();
    // AllocInitialize
    (|| -> Result<(), ConjoinError> {
        if loc == None {
            return Ok(());}
        let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
        let mut delta = GraphDelta::default();
        delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);
        delta.set_children_unchecked(__generated_graph_key, rustc_data_structures::fx::FxHashSet::<BorTag>::default());
        delta.set_protector_unchecked(__generated_graph_key, None.unwrap_or(Protector::None));
        delta.set_exposed_unchecked(__generated_graph_key, false);
        delta.set_used_unchecked(__generated_graph_key, true);
        push_context_graph_delta_unchecked(&mut result, ctx, delta, state);
        Ok(())
    })()?;
    // AllocGraphInitialize
    (|| -> Result<(), ConjoinError> {
        let applies = (alloc != None) && !(builtin_graph_tag_iter(&alloc_graph).any(|t| { true }));
        if !applies { return Ok(()); }
        if applies {
            let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_permissions_value = Into::<Option<Permission>>::into(Permission::Unique);
            if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
            }
            let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_children_value = rustc_data_structures::fx::FxHashSet::<BorTag>::default();
            if builtin_children(&alloc_graph, Some(__generated_graph_key)) != __generated_children_value {
                result.alloc_graph.set_children_unchecked(__generated_graph_key, __generated_children_value);
            }
            let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_protectors_value = None.unwrap_or(Protector::None);
            if builtin_protector(&alloc_graph, Some(__generated_graph_key)).unwrap_or(Protector::None) != __generated_protectors_value {
                result.alloc_graph.set_protector_unchecked(__generated_graph_key, __generated_protectors_value);
            }
            let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_exposed_value = false;
            if builtin_exposed(&alloc_graph, Some(__generated_graph_key)) != __generated_exposed_value {
                result.alloc_graph.set_exposed_unchecked(__generated_graph_key, __generated_exposed_value);
            }
            let __generated_graph_key = (tag).into_maybe_tag().expect("graph/tag update key must be concrete");
            let __generated_used_value = false;
            if builtin_used(&alloc_graph, Some(__generated_graph_key)) != __generated_used_value {
                result.alloc_graph.set_used_unchecked(__generated_graph_key, __generated_used_value);
            }}
        Ok(())
    })()?;
    Ok(vec![result])
}
// Dealloc.effect block
pub fn dealloc_effect_block(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<Vec<ScopedRuleResult<Permission>>, ConjoinError> {
    let _ = (state, global);
    let Tags = state.tags_snapshot();
    let graphs = ScopedGraphView::new(state);
    let semantic_tag = ctx.semantic_tag;
    let touched = state.locs.iter(Size::ZERO, ctx.size).map(|(range, _)| range.start).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    let mut result = ScopedRuleResult::default();
    // DeallocConcreteAccessEffects
    (|| -> Result<(), ConjoinError> {
        for (__generated_graph_range, __generated_graph) in state.locs.iter(Size::ZERO, ctx.size) {
        let loc = __generated_graph_range.start;
        let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
        let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
            let local_targets = concrete_local_targets(Tags, semantic_tag, &(graph));
            let foreign_targets = concrete_foreign_targets(Tags, semantic_tag, &(graph));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
            if !__generated_loop_delta.is_empty() {
                push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
            }
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (local_targets).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
            if !__generated_loop_delta.is_empty() {
                push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
            }
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
            if !__generated_loop_delta.is_empty() {
                push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
            }}
        Ok(())
    })()?;
    // DeallocWildcardAccessEffects
    (|| -> Result<(), ConjoinError> {
        for (__generated_graph_range, __generated_graph) in state.locs.iter(Size::ZERO, ctx.size) {
        let loc = __generated_graph_range.start;
        let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
        let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
            let local_targets = wildcard_local_targets(Tags, crate::borrow_tracker::AccessKind::Write, semantic_tag, &(graph));
            let foreign_targets = wildcard_foreign_targets(Tags, crate::borrow_tracker::AccessKind::Write, semantic_tag, &(graph));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled) }));
            result.ub = result.ub || ((local_targets).iter().copied().any(|t| { ((builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Frozen)) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::ReservedC))) || (builtin_perm(&graph, (t).into_maybe_tag()) == Some(Permission::Disabled)) }));
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (reserved_promotion_targets(Tags, &(local_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Unique);}
            if !__generated_loop_delta.is_empty() {
                push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
            }
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (local_targets).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_used_unchecked(__generated_graph_key, true);}
            if !__generated_loop_delta.is_empty() {
                push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
            }
            let mut __generated_loop_delta = GraphDelta::default();
            for t in (write_disabled_targets(Tags, &(foreign_targets), &(graph))).into_iter() {
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");    __generated_loop_delta.set_permission_unchecked(__generated_graph_key, Permission::Disabled);}
            if !__generated_loop_delta.is_empty() {
                push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), __generated_loop_delta);
            }}
        Ok(())
    })()?;
    // DeallocStrongProtectorCheck
    (|| -> Result<(), ConjoinError> {
        for (__generated_graph_range, __generated_graph) in state.locs.iter(Size::ZERO, ctx.size) {
        let loc = __generated_graph_range.start;
        let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
        let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
            result.ub = result.ub || (builtin_graph_tag_iter(&graph).any(|t| { dealloc_strong_protector_would_trigger(Tags, loc, semantic_tag, &(graph), Some(t)) }));}
        Ok(())
    })()?;
    Ok(vec![result])
}
// FnEnd.effect block
pub fn fn_end_effect_block(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<Vec<ScopedRuleResult<Permission>>, ConjoinError> {
    let _ = (state, global);
    let Tags = state.tags_snapshot();
    let alloc_graph = &state.graph;
    let functionCallID = ctx.function_id;
    let graphs = ScopedGraphView::new(state);
    let scope = state.locs.iter_all().map(|(range, _)| range.start).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    let mut result = ScopedRuleResult::default();
    // FnEndLocationPermissions
    (|| -> Result<(), ConjoinError> {
        for (__generated_graph_range, __generated_graph) in state.locs.iter_all() {
        let loc = __generated_graph_range.start;
        let __generated_graph_view = state.merged_graph_view_for_segment(__generated_graph);
        let __generated_graph_index = state.merged_graph_index_for_segment(__generated_graph_range.start, __generated_graph);
        let graph = CachedGraphRead::new_with_index(&__generated_graph_view, __generated_graph_index);
            let write_sources = fn_end_write_sources(Tags, functionCallID, &(graph));
            let read_sources = fn_end_read_sources(Tags, functionCallID, &(graph));
            if !(((write_sources).is_empty() && (read_sources).is_empty())) {
                for t in builtin_graph_tag_iter(&graph) {        let __generated_cse_0 = fn_end_final_permission_from_sources(Tags, functionCallID, &(graph), Some(t), &(write_sources), &(read_sources));
                    let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");
                    let mut delta = GraphDelta::default();
                    delta.set_permission_unchecked(__generated_graph_key, __generated_cse_0);
                    if !delta.is_empty() {
                        push_graph_range_delta_unchecked(&mut result, __generated_graph_range.clone(), delta);
                    }
                }
            }}
        Ok(())
    })()?;
    // FnEndLocationProtectors
    (|| -> Result<(), ConjoinError> {
        push_fn_end_location_protector_clear_for_tag_unchecked(&mut result, state, ctx.tag, ctx.function_id);
        Ok(())
    })()?;
    // FnEndAllocPermissions
    (|| -> Result<(), ConjoinError> {
        let write_sources = fn_end_write_sources(Tags, functionCallID, &(alloc_graph));
        let read_sources = fn_end_read_sources(Tags, functionCallID, &(alloc_graph));
        if !(((write_sources).is_empty() && (read_sources).is_empty())) {
            for t in builtin_graph_tag_iter(&alloc_graph) {        let __generated_cse_0 = fn_end_final_permission_from_sources(Tags, functionCallID, &(alloc_graph), Some(t), &(write_sources), &(read_sources));
                let __generated_graph_key = (t).into_maybe_tag().expect("graph/tag update key must be concrete");
                let __generated_permissions_value = Into::<Option<Permission>>::into(__generated_cse_0);
                if builtin_perm(&alloc_graph, Some(__generated_graph_key)) != __generated_permissions_value {
                    result.alloc_graph.set_permission_unchecked(__generated_graph_key, __generated_permissions_value);
                }
            }
        }
        Ok(())
    })()?;
    // FnEndAllocProtectors
    (|| -> Result<(), ConjoinError> {
        push_fn_end_alloc_protector_clear_for_tag_unchecked(&mut result, state, ctx.tag, ctx.function_id);
        Ok(())
    })()?;
    Ok(vec![result])
}
// Registration tables expected by src/borrow_tracker/harness.rs
pub static ACCESS_STATIC: &[StaticRule<Permission, AccessCtx>] = &[access_in_tree, access_not_disabled, access_not_write_frozen, access_alloc_hint_consistent, access_concrete_source_known, access_wildcard_source_known, access_zero_sized_in_alloc_graph];
pub static ACCESS_EFFECT: &[ScopedRule<Permission, AccessCtx>] = &[access_concrete_effects, access_wildcard_effects, access_cross_tree_effects];
pub static ACCESS_CREATION: &[ScopedRule<Permission, AccessCtx>] = &[];
pub static ACCESS_EFFECT_BLOCK: Option<ScopedRuleBlock<Permission, AccessCtx>> = Some(access_effect_block);
pub static ACCESS_EFFECT_IN_PLACE_BLOCK: Option<ScopedInPlaceBlock<Permission, AccessCtx>> = None;
pub static ACCESS_CREATION_BLOCK: Option<ScopedRuleBlock<Permission, AccessCtx>> = None;
pub static RETAG_STATIC: &[StaticRule<Permission, RetagCtx>] = &[retag_source_known, retag_wildcard_source_known, retag_old_in_tree, retag_new_not_in_concrete_graph, retag_old_not_disabled, retag_alloc_hint_consistent, retag_no_raw_protector, retag_new_tag_fresh_or_consistent, alloc_graph_retag_old_in_stack, alloc_graph_retag_old_not_disabled];
pub static RETAG_EFFECT: &[ScopedRule<Permission, RetagCtx>] = &[retag_implicit_read_concrete, retag_wildcard_implicit_read_effects];
pub static RETAG_CREATION: &[ScopedRule<Permission, RetagCtx>] = &[retag_mut, retag_mut_i_m, retag_shared_normal, retag_shared_i_m, retag_create_set_used, retag_wildcard_mut, retag_wildcard_mut_i_m, retag_wildcard_shared_normal, retag_wildcard_shared_i_m, retag_wildcard_create_set_used, alloc_graph_retag_mut, alloc_graph_retag_shared_normal, alloc_graph_retag_shared_i_m, alloc_graph_retag_two_phase, alloc_graph_retag_fn_passing, alloc_graph_retag_wildcard_mut, alloc_graph_retag_wildcard_mut_i_m, alloc_graph_retag_wildcard_shared_normal, alloc_graph_retag_wildcard_shared_i_m, retag_set_canonical];
pub static RETAG_EFFECT_BLOCK: Option<ScopedRuleBlock<Permission, RetagCtx>> = Some(retag_effect_block);
pub static RETAG_EFFECT_IN_PLACE_BLOCK: Option<ScopedInPlaceBlock<Permission, RetagCtx>> = None;
pub static RETAG_CREATION_BLOCK: Option<ScopedRuleBlock<Permission, RetagCtx>> = Some(retag_creation_block);
pub static ALLOC_STATIC: &[StaticRule<Permission, AllocCtx>] = &[alloc_stack_empty, alloc_tag_fresh_or_matches_alloc, alloc_tag_fresh_or_canonical_root, alloc_alloc_graph_fresh_or_matches_root];
pub static ALLOC_EFFECT: &[ScopedRule<Permission, AllocCtx>] = &[];
pub static ALLOC_CREATION: &[ScopedRule<Permission, AllocCtx>] = &[alloc_initialize, alloc_graph_initialize];
pub static ALLOC_EFFECT_BLOCK: Option<ScopedRuleBlock<Permission, AllocCtx>> = None;
pub static ALLOC_EFFECT_IN_PLACE_BLOCK: Option<ScopedInPlaceBlock<Permission, AllocCtx>> = None;
pub static ALLOC_CREATION_BLOCK: Option<ScopedRuleBlock<Permission, AllocCtx>> = Some(alloc_creation_block);
pub static DEALLOC_STATIC: &[StaticRule<Permission, DeallocCtx>] = &[dealloc_tag_allocated, dealloc_wildcard_source_known, dealloc_alloc_tag_in_graph, dealloc_alloc_tag_not_disabled];
pub static DEALLOC_EFFECT: &[ScopedRule<Permission, DeallocCtx>] = &[dealloc_concrete_access_effects, dealloc_wildcard_access_effects, dealloc_strong_protector_check];
pub static DEALLOC_CREATION: &[ScopedRule<Permission, DeallocCtx>] = &[];
pub static DEALLOC_EFFECT_BLOCK: Option<ScopedRuleBlock<Permission, DeallocCtx>> = Some(dealloc_effect_block);
pub static DEALLOC_EFFECT_IN_PLACE_BLOCK: Option<ScopedInPlaceBlock<Permission, DeallocCtx>> = None;
pub static DEALLOC_CREATION_BLOCK: Option<ScopedRuleBlock<Permission, DeallocCtx>> = None;
pub static FN_END_STATIC: &[StaticRule<Permission, FnEndCtx>] = &[];
pub static FN_END_EFFECT: &[ScopedRule<Permission, FnEndCtx>] = &[fn_end_location_permissions, fn_end_location_protectors, fn_end_alloc_permissions, fn_end_alloc_protectors];
pub static FN_END_CREATION: &[ScopedRule<Permission, FnEndCtx>] = &[];
pub static FN_END_EFFECT_BLOCK: Option<ScopedRuleBlock<Permission, FnEndCtx>> = Some(fn_end_effect_block);
pub static FN_END_EFFECT_IN_PLACE_BLOCK: Option<ScopedInPlaceBlock<Permission, FnEndCtx>> = None;
pub static FN_END_CREATION_BLOCK: Option<ScopedRuleBlock<Permission, FnEndCtx>> = None;
pub static EXPOSE_STATIC: &[StaticRule<Permission, ExposeCtx>] = &[];
pub static EXPOSE_EFFECT: &[ScopedRule<Permission, ExposeCtx>] = &[];
pub static EXPOSE_CREATION: &[ScopedRule<Permission, ExposeCtx>] = &[];
pub static EXPOSE_EFFECT_BLOCK: Option<ScopedRuleBlock<Permission, ExposeCtx>> = None;
pub static EXPOSE_EFFECT_IN_PLACE_BLOCK: Option<ScopedInPlaceBlock<Permission, ExposeCtx>> = None;
pub static EXPOSE_CREATION_BLOCK: Option<ScopedRuleBlock<Permission, ExposeCtx>> = None;
