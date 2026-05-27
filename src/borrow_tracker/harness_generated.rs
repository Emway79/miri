// Generated borrow core lowering for the Miri harness

#![allow(unused_variables, non_snake_case, dead_code, unused_parens, unreachable_code)]

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    Unique,
    SharedRW,
    Disabled,
    SharedRO,
}

impl Default for Permission {
    fn default() -> Self { Self::Unique }
}

pub const PERMISSION_NAMES: &[&str] = &[
    "Unique",
    "SharedRW",
    "Disabled",
    "SharedRO",
];

pub fn should_retag(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, pointee_is_unpin: bool, retag_is_box: bool, source_is_raw_ptr: bool, is_protect_place: bool) -> bool {
    return true;
    true}

pub fn effective_retag_kind(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, pointee_is_unpin: bool, retag_is_box: bool) -> crate::borrow_tracker::PointerType {
    if (retagKind == crate::borrow_tracker::PointerType::Mut) && !(pointee_is_unpin) {
        return crate::borrow_tracker::PointerType::RawMut;}
    return retagKind;
    crate::borrow_tracker::PointerType::RawMut}

pub fn retag_implicit_access(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, IMKind: crate::borrow_tracker::IMKind, pointee_is_unpin: bool, retag_is_box: bool) -> Option<crate::borrow_tracker::AccessKind> {
    let effective = effective_retag_kind(Tags, retagKind, pointee_is_unpin, retag_is_box);
    if (effective == crate::borrow_tracker::PointerType::Mut) || (effective == crate::borrow_tracker::PointerType::InPlaceFnPassing) {
        return Some(crate::borrow_tracker::AccessKind::Write);}
    if ((effective == crate::borrow_tracker::PointerType::Shared) || (effective == crate::borrow_tracker::PointerType::RawConst)) && (IMKind == crate::borrow_tracker::IMKind::Normal) {
        return Some(crate::borrow_tracker::AccessKind::Read);}
    return None;
    None}

pub fn skip_retag(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, is_zero_sized: bool, pointee_is_unpin: bool, retag_is_box: bool) -> bool {
    return is_zero_sized;
    true}

pub fn retag_canonicalizes_to_parent(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType) -> bool {
    return false;
    true}

pub fn write_removals(Tags: TagSetView<'_>, source: Option<BorTag>, loc: Option<u64>, g: &Graph<Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (Tags).clone().into_iter().filter_map(|t| { if (builtin_in_graph(&g, (t).into_maybe_tag()) && builtin_is_foreign(&g, (t).into_maybe_tag(), (source).into_maybe_tag())) && !((((builtin_perm(&g, (source).into_maybe_tag()) == Some(Permission::SharedRW)) && (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::SharedRW))) && !((Tags).clone().into_iter().any(|mid| { ((builtin_in_graph(&g, (mid).into_maybe_tag()) && (builtin_perm(&g, (mid).into_maybe_tag()) != Some(Permission::SharedRW))) && builtin_is_foreign(&g, (mid).into_maybe_tag(), (source).into_maybe_tag())) && builtin_is_local(&g, (mid).into_maybe_tag(), (t).into_maybe_tag()) })))) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn read_disables(Tags: TagSetView<'_>, source: Option<BorTag>, loc: Option<u64>, g: &Graph<Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (Tags).clone().into_iter().filter_map(|t| { if (builtin_in_graph(&g, (t).into_maybe_tag()) && builtin_is_foreign(&g, (t).into_maybe_tag(), (source).into_maybe_tag())) && (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::Unique)) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn granting_tags_for_access(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, loc: Option<u64>, g: &Graph<Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (Tags).clone().into_iter().filter_map(|t| { if ((builtin_in_graph(&g, (t).into_maybe_tag()) && builtin_exposed(&g, (t).into_maybe_tag())) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Disabled))) && !(((accessType == crate::borrow_tracker::AccessKind::Write) && (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::SharedRO)))) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn get_granting_tag(Tags: TagSetView<'_>, accessType: crate::borrow_tracker::AccessKind, loc: Option<u64>, g: &Graph<Permission>) -> Option<BorTag> {
    let granting = granting_tags_for_access(Tags, accessType, loc, &(g));
    return (granting).clone().into_iter().find_map(|t| { if !((granting).clone().into_iter().any(|t2| { (t2 != t) && builtin_is_local(&g, (t).into_maybe_tag(), (t2).into_maybe_tag()) })) { Some(t) } else { None } });
    None}

pub fn granting_tags_for_retag(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, loc: Option<u64>, g: &Graph<Permission>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    return (Tags).clone().into_iter().filter_map(|t| { if ((builtin_in_graph(&g, (t).into_maybe_tag()) && builtin_exposed(&g, (t).into_maybe_tag())) && (builtin_perm(&g, (t).into_maybe_tag()) != Some(Permission::Disabled))) && !(((retagKind == crate::borrow_tracker::PointerType::Mut) && (builtin_perm(&g, (t).into_maybe_tag()) == Some(Permission::SharedRO)))) { Some(t) } else { None } }).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    Default::default()}

pub fn get_granting_tag_for_retag(Tags: TagSetView<'_>, retagKind: crate::borrow_tracker::PointerType, loc: Option<u64>, g: &Graph<Permission>) -> Option<BorTag> {
    let granting = granting_tags_for_retag(Tags, retagKind, loc, &(g));
    return (granting).clone().into_iter().find_map(|t| { if !((granting).clone().into_iter().any(|t2| { (t2 != t) && builtin_is_local(&g, (t).into_maybe_tag(), (t2).into_maybe_tag()) })) { Some(t) } else { None } });
    None}

pub fn pick_leaf(Tags: TagSetView<'_>, g: &Graph<Permission>, loc: Option<u64>, tag: Option<BorTag>) -> Option<BorTag> {
    let leaves = builtin_get_leaves(&g, (tag).into_maybe_tag());
    return (leaves).clone().into_iter().find_map(|t| { if true { Some(t) } else { None } });
    None}

pub fn dealloc_write_source(Tags: TagSetView<'_>, source: Option<BorTag>, loc: Option<u64>, g: &Graph<Permission>) -> Option<BorTag> {
    if (source != None) && builtin_in_graph(&g, (source).into_maybe_tag()) {
        return source;}
    return get_granting_tag(Tags, crate::borrow_tracker::AccessKind::Write, loc, &(g));
    None}

pub fn pruned_children(Tags: TagSetView<'_>, applies: bool, g: &Graph<Permission>, t: Option<BorTag>, removals: &rustc_data_structures::fx::FxHashSet<BorTag>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies {
        return generated_set_diff(builtin_children(&g, (t).into_maybe_tag()), &(removals));}
    return builtin_children(&g, (t).into_maybe_tag());
    Default::default()}

pub fn cleared_protector(Tags: TagSetView<'_>, p: Option<Protector>, fid: u64) -> Option<Protector> {
    if builtin_has_fid(p, fid) {
        return None;}
    return p;
    None}

pub fn removed_permission(Tags: TagSetView<'_>, applies: bool, g: &Graph<Permission>, t: Option<BorTag>, removals: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Permission> {
    if applies && generated_in(t, &(removals)) {
        return None;}
    return builtin_perm(&g, (t).into_maybe_tag());
    None}

pub fn removed_children(Tags: TagSetView<'_>, applies: bool, g: &Graph<Permission>, t: Option<BorTag>, removals: &rustc_data_structures::fx::FxHashSet<BorTag>) -> rustc_data_structures::fx::FxHashSet<BorTag> {
    if applies && generated_in(t, &(removals)) {
        return rustc_data_structures::fx::FxHashSet::<BorTag>::default();}
    if applies {
        return generated_set_diff(builtin_children(&g, (t).into_maybe_tag()), &(removals));}
    return builtin_children(&g, (t).into_maybe_tag());
    Default::default()}

pub fn removed_protector(Tags: TagSetView<'_>, applies: bool, g: &Graph<Permission>, t: Option<BorTag>, removals: &rustc_data_structures::fx::FxHashSet<BorTag>) -> Option<Protector> {
    if applies && generated_in(t, &(removals)) {
        return None;}
    return builtin_protector(&g, (t).into_maybe_tag());
    None}

pub fn removed_exposed(Tags: TagSetView<'_>, applies: bool, g: &Graph<Permission>, t: Option<BorTag>, removals: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    if applies && generated_in(t, &(removals)) {
        return false;}
    return builtin_exposed(&g, (t).into_maybe_tag());
    true}

pub fn removed_used(Tags: TagSetView<'_>, applies: bool, g: &Graph<Permission>, t: Option<BorTag>, removals: &rustc_data_structures::fx::FxHashSet<BorTag>) -> bool {
    if applies && generated_in(t, &(removals)) {
        return false;}
    return builtin_used(&g, (t).into_maybe_tag());
    true}

// Model policy hooks used by the Miri harness
fn empty_tags_for_hook() -> rustc_data_structures::fx::FxHashSet<BorTag> {
    Default::default()
}

pub fn harness_should_retag(retagKind: crate::borrow_tracker::PointerType, pointee_is_unpin: bool, retag_is_box: bool, source_is_raw_ptr: bool, is_protect_place: bool) -> bool {
    let empty_tags = empty_tags_for_hook();
    should_retag(TagSetView(&empty_tags), retagKind, pointee_is_unpin, retag_is_box, source_is_raw_ptr, is_protect_place)
}

pub fn harness_effective_retag_kind(retagKind: crate::borrow_tracker::PointerType, pointee_is_unpin: bool, retag_is_box: bool) -> crate::borrow_tracker::PointerType {
    let empty_tags = empty_tags_for_hook();
    effective_retag_kind(TagSetView(&empty_tags), retagKind, pointee_is_unpin, retag_is_box)
}

pub fn harness_retag_implicit_access(retagKind: crate::borrow_tracker::PointerType, IMKind: crate::borrow_tracker::IMKind, pointee_is_unpin: bool, retag_is_box: bool) -> Option<crate::borrow_tracker::AccessKind> {
    let empty_tags = empty_tags_for_hook();
    retag_implicit_access(TagSetView(&empty_tags), retagKind, IMKind, pointee_is_unpin, retag_is_box)
}

pub fn harness_skip_retag(retagKind: crate::borrow_tracker::PointerType, is_zero_sized: bool, pointee_is_unpin: bool, retag_is_box: bool) -> bool {
    let empty_tags = empty_tags_for_hook();
    skip_retag(TagSetView(&empty_tags), retagKind, is_zero_sized, pointee_is_unpin, retag_is_box)
}

pub fn harness_retag_canonicalizes_to_parent(retagKind: crate::borrow_tracker::PointerType) -> bool {
    let empty_tags = empty_tags_for_hook();
    retag_canonicalizes_to_parent(TagSetView(&empty_tags), retagKind)
}

// Rule definitions
// Access.static
pub fn access_in_stack(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !((((loc == None) || (tag == None)) || builtin_in_graph(&graph, (tag).into_maybe_tag()))) { return false; }
    true
}

// Access.static
pub fn access_not_disabled(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !((((loc == None) || (tag == None)) || (builtin_perm(&graph, (tag).into_maybe_tag()) != Some(Permission::Disabled)))) { return false; }
    true
}

// Access.static
pub fn access_not_write_shared_r_o(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let accessType = ctx.access_kind;
    let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    if !((((loc == None) || (tag == None)) || !(((accessType == crate::borrow_tracker::AccessKind::Write) && (builtin_perm(&graph, (tag).into_maybe_tag()) == Some(Permission::SharedRO)))))) { return false; }
    true
}

// Access.effect
pub fn access_write(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let accessType = ctx.access_kind;
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    let applies = ((accessType == crate::borrow_tracker::AccessKind::Write) && (loc != None)) && (tag != None);
    let Tags = state.tags_snapshot();
    let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let removals = write_removals(Tags, tag, loc, &(graph));
    result.ub = result.ub || (applies && (removals).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag0 in (Tags).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag0).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_permission(Tags, true, &(graph), Some(tag0), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_children((tag0).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_children(Tags, true, &(graph), Some(tag0), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_protector((tag0).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_protector(Tags, true, &(graph), Some(tag0), &(removals)).unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_exposed((tag0).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_exposed(Tags, true, &(graph), Some(tag0), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_used((tag0).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_used(Tags, true, &(graph), Some(tag0), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Access.effect
pub fn access_read(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let accessType = ctx.access_kind;
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let tag = ctx.semantic_tag;
    let applies = ((accessType == crate::borrow_tracker::AccessKind::Read) && (loc != None)) && (tag != None);
    let Tags = state.tags_snapshot();
    let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let disables = read_disables(Tags, tag, loc, &(graph));
    result.ub = result.ub || (applies && (disables).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag1 in (disables).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag1).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Disabled, GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Access.effect
pub fn access_write_wildcard(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let accessType = ctx.access_kind;
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((accessType == crate::borrow_tracker::AccessKind::Write) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let exposed_tag = get_granting_tag(Tags, accessType, loc, &(graph));
    result.ub = result.ub || (applies && (exposed_tag == None));
    let removals = write_removals(Tags, exposed_tag, loc, &(graph));
    result.ub = result.ub || (applies && (removals).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag2 in (Tags).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag2).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_permission(Tags, true, &(graph), Some(tag2), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_children((tag2).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_children(Tags, true, &(graph), Some(tag2), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_protector((tag2).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_protector(Tags, true, &(graph), Some(tag2), &(removals)).unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_exposed((tag2).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_exposed(Tags, true, &(graph), Some(tag2), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_used((tag2).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_used(Tags, true, &(graph), Some(tag2), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Access.effect
pub fn access_read_wildcard(ctx: &AccessCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let accessType = ctx.access_kind;
    let loc = if ctx.range.size == Size::ZERO { None } else { Some(ctx.range.start.bytes()) };
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((accessType == crate::borrow_tracker::AccessKind::Read) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = if ctx.range.size == Size::ZERO { std::rc::Rc::new(state.graph.clone()) } else { state.merged_graph_at(ctx.range.start) };
    let exposed_tag = get_granting_tag(Tags, accessType, loc, &(graph));
    result.ub = result.ub || (applies && (exposed_tag == None));
    let disables = read_disables(Tags, exposed_tag, loc, &(graph));
    result.ub = result.ub || (applies && (disables).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag3 in (disables).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag3).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Disabled, GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Retag.static
pub fn retag_old_in_stack(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    if !((((loc == None) || (tag_old == None)) || builtin_in_graph(&graph, (tag_old).into_maybe_tag()))) { return false; }
    true
}

// Retag.static
pub fn retag_new_not_in_stack(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_new = Some(ctx.new_tag);
    if !((((loc == None) || (tag_new == None)) || !(builtin_in_graph(&graph, (tag_new).into_maybe_tag())))) { return false; }
    true
}

// Retag.static
pub fn retag_old_not_disabled(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let loc = ctx.range.map(|range| range.start.bytes());
    let tag_old = ctx.semantic_parent_tag;
    if !((((loc == None) || (tag_old == None)) || (builtin_perm(&graph, (tag_old).into_maybe_tag()) != Some(Permission::Disabled)))) { return false; }
    true
}

// Retag.static
pub fn retag_old_can_write(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    if !(((((loc == None) || (tag_old == None)) || (retagKind != crate::borrow_tracker::PointerType::Mut)) || (builtin_perm(&graph, (tag_old).into_maybe_tag()) != Some(Permission::SharedRO)))) { return false; }
    true
}

// Retag.effect
pub fn retag_implicit_write(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::Mut) && (loc != None)) && (tag_old != None);
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let removals = write_removals(Tags, tag_old, loc, &(graph));
    result.ub = result.ub || (applies && (removals).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag4 in (Tags).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag4).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_permission(Tags, true, &(graph), Some(tag4), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_children((tag4).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_children(Tags, true, &(graph), Some(tag4), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_protector((tag4).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_protector(Tags, true, &(graph), Some(tag4), &(removals)).unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_exposed((tag4).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_exposed(Tags, true, &(graph), Some(tag4), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_used((tag4).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_used(Tags, true, &(graph), Some(tag4), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Retag.effect
pub fn retag_implicit_read(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((((retagKind == crate::borrow_tracker::PointerType::Shared) || (retagKind == crate::borrow_tracker::PointerType::RawConst)) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && (tag_old != None);
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let disables = read_disables(Tags, tag_old, loc, &(graph));
    result.ub = result.ub || (applies && (disables).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag5 in (disables).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag5).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Disabled, GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Retag.effect
pub fn retag_implicit_write_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::Mut) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    let removals = write_removals(Tags, found_tag, loc, &(graph));
    result.ub = result.ub || (applies && (removals).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag6 in (Tags).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag6).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_permission(Tags, true, &(graph), Some(tag6), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_children((tag6).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_children(Tags, true, &(graph), Some(tag6), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_protector((tag6).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_protector(Tags, true, &(graph), Some(tag6), &(removals)).unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_exposed((tag6).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_exposed(Tags, true, &(graph), Some(tag6), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;
            let mut delta = GraphDelta::default();
            delta.set_used((tag6).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_used(Tags, true, &(graph), Some(tag6), &(removals)), GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Retag.effect
pub fn retag_implicit_read_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((((retagKind == crate::borrow_tracker::PointerType::Shared) || (retagKind == crate::borrow_tracker::PointerType::RawConst)) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    let disables = read_disables(Tags, found_tag, loc, &(graph));
    result.ub = result.ub || (applies && (disables).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graph, (t).into_maybe_tag())) }));
    if applies {
        for tag7 in (disables).clone() {
            let mut delta = GraphDelta::default();
            delta.set_permission((tag7).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Disabled, GraphTarget::LocationGraph, None)?;
            push_context_graph_delta(&mut result, ctx, delta, state)?;}}
    Ok(result)
}

// Retag.creation
pub fn retag_mut(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::Mut) && (loc != None)) && (tag_old != None);
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let leaf = pick_leaf(Tags, &(graph), loc, tag_old);
    if applies {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Unique, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_raw_mut(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    if ((retagKind == crate::borrow_tracker::PointerType::RawMut) && (loc != None)) && (tag_old != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((tag_old).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (tag_old).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_raw_const(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::RawConst) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && (tag_old != None);
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let leaf = pick_leaf(Tags, &(graph), loc, tag_old);
    if applies {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRO, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_raw_const_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    if (((retagKind == crate::borrow_tracker::PointerType::RawConst) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (loc != None)) && (tag_old != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((tag_old).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), None.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (tag_old).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_shared_normal(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && (tag_old != None);
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let leaf = pick_leaf(Tags, &(graph), loc, tag_old);
    if applies {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRO, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_shared_i_m(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    if (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (loc != None)) && (tag_old != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((tag_old).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), None.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (tag_old).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_two_phase(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    if ((retagKind == crate::borrow_tracker::PointerType::TwoPhase) && (loc != None)) && (tag_old != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((tag_old).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (tag_old).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_fn_passing(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let tag_old = ctx.semantic_parent_tag;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::InPlaceFnPassing) && (loc != None)) && (tag_old != None);
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let leaf = pick_leaf(Tags, &(graph), loc, tag_old);
    if applies {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Unique, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_mut_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::Mut) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    let leaf = pick_leaf(Tags, &(graph), loc, found_tag);
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Unique, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_raw_mut_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::RawMut) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((found_tag).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (found_tag).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_raw_const_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::RawConst) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    let leaf = pick_leaf(Tags, &(graph), loc, found_tag);
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRO, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_raw_const_i_m_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::RawConst) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((found_tag).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), None.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (found_tag).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_shared_normal_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::Normal)) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    let leaf = pick_leaf(Tags, &(graph), loc, found_tag);
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRO, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_shared_i_m_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let IMKind = ctx.im_kind;
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = (((retagKind == crate::borrow_tracker::PointerType::Shared) && (IMKind == crate::borrow_tracker::IMKind::IM)) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((found_tag).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), None.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (found_tag).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_two_phase_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::TwoPhase) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((found_tag).into_maybe_tag().expect("graph/tag update key must be concrete"), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), builtin_children(&graph, (found_tag).into_maybe_tag()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_fn_passing_wildcard(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = ctx.range.map(|range| range.start.bytes());
    let retagKind = ctx.kind;
    let source_is_wildcard = ctx.source_is_wildcard;
    let applies = ((retagKind == crate::borrow_tracker::PointerType::InPlaceFnPassing) && (loc != None)) && source_is_wildcard;
    let Tags = state.tags_snapshot();
    let graph = ctx.range.filter(|range| range.size != Size::ZERO).map(|range| state.merged_graph_at(range.start)).unwrap_or_else(|| std::rc::Rc::new(state.graph.clone()));
    let found_tag = get_granting_tag_for_retag(Tags, retagKind, loc, &(graph));
    result.ub = result.ub || (applies && (found_tag == None));
    let leaf = pick_leaf(Tags, &(graph), loc, found_tag);
    if applies && (found_tag != None) {
        let tag_new = Some(ctx.new_tag);
        let mut delta = GraphDelta::default();
        delta.set_children((leaf).into_maybe_tag().expect("graph/tag update key must be concrete"), generated_set_union(builtin_children(&graph, (leaf).into_maybe_tag()), vec![tag_new].into_iter().filter_map(IntoGeneratedSetItem::<BorTag>::into_generated_set_item).collect::<rustc_data_structures::fx::FxHashSet<_>>()), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_permission((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Unique, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let protector = ctx.protector;
        let mut delta = GraphDelta::default();
        delta.set_protector((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), protector.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_exposed((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;
        let mut delta = GraphDelta::default();
        delta.set_children((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    Ok(result)
}

// Retag.creation
pub fn retag_set_canonical(ctx: &RetagCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let tag_new = Some(ctx.new_tag);
    result.set_tag_canon((tag_new).into_maybe_tag().expect("graph/tag update key must be concrete"), (tag_new).into_tag_canon_target())?;
    Ok(result)
}

// Alloc.static
pub fn alloc_stack_empty(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> bool {
    let _ = (state, global);
        let Tags = state.tags_snapshot();
    let graph = state.graph.clone();
    let loc = if ctx.alloc_size == Size::ZERO { None } else { Some(0) };
    if !(((loc == None) || !((Tags).clone().into_iter().any(|t| { builtin_in_graph(&graph, (t).into_maybe_tag()) })))) { return false; }
    true
}

// Alloc.creation
pub fn alloc_initialize(ctx: &AllocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let loc = if ctx.alloc_size == Size::ZERO { None } else { Some(0) };
    if loc == None {
        return Ok(result);}
    let allocKind = ctx.kind;
    if allocKind == crate::borrow_tracker::BorrowAllocKind::Stack {
        let tag = Some(ctx.root_tag);
        let mut delta = GraphDelta::default();
        delta.set_permission((tag).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::Unique, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;} else {
        let tag = Some(ctx.root_tag);
        let mut delta = GraphDelta::default();
        delta.set_permission((tag).into_maybe_tag().expect("graph/tag update key must be concrete"), Permission::SharedRW, GraphTarget::LocationGraph, None)?;
        push_context_graph_delta(&mut result, ctx, delta, state)?;}
    let tag = Some(ctx.root_tag);
    let mut delta = GraphDelta::default();
    delta.set_children((tag).into_maybe_tag().expect("graph/tag update key must be concrete"), rustc_data_structures::fx::FxHashSet::<BorTag>::default(), GraphTarget::LocationGraph, None)?;
    push_context_graph_delta(&mut result, ctx, delta, state)?;
    let mut delta = GraphDelta::default();
    delta.set_protector((tag).into_maybe_tag().expect("graph/tag update key must be concrete"), None.unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
    push_context_graph_delta(&mut result, ctx, delta, state)?;
    let mut delta = GraphDelta::default();
    delta.set_exposed((tag).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
    push_context_graph_delta(&mut result, ctx, delta, state)?;
    let mut delta = GraphDelta::default();
    delta.set_used((tag).into_maybe_tag().expect("graph/tag update key must be concrete"), false, GraphTarget::LocationGraph, None)?;
    push_context_graph_delta(&mut result, ctx, delta, state)?;
    Ok(result)
}

// Dealloc.effect
pub fn dealloc_write(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let touched = state.locs.iter(Size::ZERO, ctx.size).map(|(range, _)| range.start).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    for loc in (touched).clone() {
        let Tags = state.tags_snapshot();
        let graphs = state.locs.iter(Size::ZERO, ctx.size).map(|(range, g)| (range.start, g.merged_with_defaults(&state.graph))).collect::<rustc_data_structures::fx::FxHashMap<_, _>>();
        let semantic_tag = ctx.semantic_tag;
        result.ub = result.ub || (dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) == None);
        result.ub = result.ub || ((dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) != None) && (write_removals(Tags, dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])), Some(loc), &(graphs[&loc]))).clone().into_iter().any(|t| { builtin_is_protected(builtin_protector(&graphs[&loc], (t).into_maybe_tag())) }));
        for tag10 in (Tags).clone() {
            let graph_ranges = state.locs.iter(Size::ZERO, ctx.size).map(|(range, _)| (range.start, range)).collect::<rustc_data_structures::fx::FxHashMap<_, _>>();
            let mut delta = GraphDelta::default();
            delta.set_permission((tag10).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_permission(Tags, (dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) != None), &(graphs[&loc]), Some(tag10), &(write_removals(Tags, dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])), Some(loc), &(graphs[&loc])))), GraphTarget::LocationGraph, None)?;
            push_graph_range_delta(&mut result, graph_ranges.get(&loc).expect("missing graph range for scoped graph update").clone(), delta)?;
            let mut delta = GraphDelta::default();
            delta.set_children((tag10).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_children(Tags, (dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) != None), &(graphs[&loc]), Some(tag10), &(write_removals(Tags, dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])), Some(loc), &(graphs[&loc])))), GraphTarget::LocationGraph, None)?;
            push_graph_range_delta(&mut result, graph_ranges.get(&loc).expect("missing graph range for scoped graph update").clone(), delta)?;
            let mut delta = GraphDelta::default();
            delta.set_protector((tag10).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_protector(Tags, (dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) != None), &(graphs[&loc]), Some(tag10), &(write_removals(Tags, dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])), Some(loc), &(graphs[&loc])))).unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
            push_graph_range_delta(&mut result, graph_ranges.get(&loc).expect("missing graph range for scoped graph update").clone(), delta)?;
            let mut delta = GraphDelta::default();
            delta.set_exposed((tag10).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_exposed(Tags, (dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) != None), &(graphs[&loc]), Some(tag10), &(write_removals(Tags, dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])), Some(loc), &(graphs[&loc])))), GraphTarget::LocationGraph, None)?;
            push_graph_range_delta(&mut result, graph_ranges.get(&loc).expect("missing graph range for scoped graph update").clone(), delta)?;
            let mut delta = GraphDelta::default();
            delta.set_used((tag10).into_maybe_tag().expect("graph/tag update key must be concrete"), removed_used(Tags, (dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])) != None), &(graphs[&loc]), Some(tag10), &(write_removals(Tags, dealloc_write_source(Tags, semantic_tag, Some(loc), &(graphs[&loc])), Some(loc), &(graphs[&loc])))), GraphTarget::LocationGraph, None)?;
            push_graph_range_delta(&mut result, graph_ranges.get(&loc).expect("missing graph range for scoped graph update").clone(), delta)?;}}
    Ok(result)
}

// Dealloc.creation
pub fn dealloc_no_strong_protected_tags(ctx: &DeallocCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    let graphs = state.locs.iter(Size::ZERO, ctx.size).map(|(range, g)| (range.start, g.merged_with_defaults(&state.graph))).collect::<rustc_data_structures::fx::FxHashMap<_, _>>();
    let touched = state.locs.iter(Size::ZERO, ctx.size).map(|(range, _)| range.start).collect::<rustc_data_structures::fx::FxHashSet<_>>();
    result.ub = result.ub || ((touched).clone().into_iter().any(|loc| { (Tags).clone().into_iter().any(|t| { builtin_in_graph(&graphs[&loc], (t).into_maybe_tag()) && builtin_is_strong(builtin_protector(&graphs[&loc], (t).into_maybe_tag())) }) }));
    Ok(result)
}

// FnEnd.effect
pub fn fn_end_location_protectors(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let graphs = state.locs.iter_all().map(|(range, g)| (range.start, g.merged_with_defaults(&state.graph))).collect::<rustc_data_structures::fx::FxHashMap<_, _>>();
    let scope = graphs.keys().copied().collect::<rustc_data_structures::fx::FxHashSet<_>>();
    for loc in (scope).clone() {
        let Tags = state.tags_snapshot();
        for tag8 in (Tags).clone() {
            let graph_ranges = state.locs.iter_all().map(|(range, _)| (range.start, range)).collect::<rustc_data_structures::fx::FxHashMap<_, _>>();
            let functionCallID = ctx.function_id;
            let mut delta = GraphDelta::default();
            delta.set_protector((tag8).into_maybe_tag().expect("graph/tag update key must be concrete"), cleared_protector(Tags, builtin_protector(&graphs[&loc], (tag8).into_maybe_tag()), functionCallID).unwrap_or(Protector::None), GraphTarget::LocationGraph, None)?;
            push_graph_range_delta(&mut result, graph_ranges.get(&loc).expect("missing graph range for scoped graph update").clone(), delta)?;}}
    Ok(result)
}

// FnEnd.effect
pub fn fn_end_alloc_protectors(ctx: &FnEndCtx, state: &AllocationState<Permission>, global: &GlobalStateInner) -> Result<ScopedRuleResult<Permission>, ConjoinError> {
    let _ = (state, global);
        let mut result = ScopedRuleResult::default();
    let Tags = state.tags_snapshot();
    for tag9 in (Tags).clone() {
        let alloc_graph = &state.graph;
        let functionCallID = ctx.function_id;
        result.alloc_graph.set_protector((tag9).into_maybe_tag().expect("graph/tag update key must be concrete"), cleared_protector(Tags, builtin_protector(&alloc_graph, (tag9).into_maybe_tag()), functionCallID).unwrap_or(Protector::None), GraphTarget::AllocationGraph, None)?;}
    Ok(result)
}

// Registration tables expected by src/borrow_tracker/harness.rs
pub static ACCESS_STATIC: &[StaticRule<Permission, AccessCtx>] = &[access_in_stack, access_not_disabled, access_not_write_shared_r_o];
pub static ACCESS_EFFECT: &[ScopedRule<Permission, AccessCtx>] = &[access_write, access_read, access_write_wildcard, access_read_wildcard];
pub static ACCESS_CREATION: &[ScopedRule<Permission, AccessCtx>] = &[];
pub static RETAG_STATIC: &[StaticRule<Permission, RetagCtx>] = &[retag_old_in_stack, retag_new_not_in_stack, retag_old_not_disabled, retag_old_can_write];
pub static RETAG_EFFECT: &[ScopedRule<Permission, RetagCtx>] = &[retag_implicit_write, retag_implicit_read, retag_implicit_write_wildcard, retag_implicit_read_wildcard];
pub static RETAG_CREATION: &[ScopedRule<Permission, RetagCtx>] = &[retag_mut, retag_raw_mut, retag_raw_const, retag_raw_const_i_m, retag_shared_normal, retag_shared_i_m, retag_two_phase, retag_fn_passing, retag_mut_wildcard, retag_raw_mut_wildcard, retag_raw_const_wildcard, retag_raw_const_i_m_wildcard, retag_shared_normal_wildcard, retag_shared_i_m_wildcard, retag_two_phase_wildcard, retag_fn_passing_wildcard, retag_set_canonical];
pub static ALLOC_STATIC: &[StaticRule<Permission, AllocCtx>] = &[alloc_stack_empty];
pub static ALLOC_EFFECT: &[ScopedRule<Permission, AllocCtx>] = &[];
pub static ALLOC_CREATION: &[ScopedRule<Permission, AllocCtx>] = &[alloc_initialize];
pub static DEALLOC_STATIC: &[StaticRule<Permission, DeallocCtx>] = &[];
pub static DEALLOC_EFFECT: &[ScopedRule<Permission, DeallocCtx>] = &[dealloc_write];
pub static DEALLOC_CREATION: &[ScopedRule<Permission, DeallocCtx>] = &[dealloc_no_strong_protected_tags];
pub static FN_END_STATIC: &[StaticRule<Permission, FnEndCtx>] = &[];
pub static FN_END_EFFECT: &[ScopedRule<Permission, FnEndCtx>] = &[fn_end_location_protectors, fn_end_alloc_protectors];
pub static FN_END_CREATION: &[ScopedRule<Permission, FnEndCtx>] = &[];
pub static EXPOSE_STATIC: &[StaticRule<Permission, ExposeCtx>] = &[];
pub static EXPOSE_EFFECT: &[ScopedRule<Permission, ExposeCtx>] = &[];
pub static EXPOSE_CREATION: &[ScopedRule<Permission, ExposeCtx>] = &[];
