//! Implements "Stacked Borrows".  See <https://github.com/rust-lang/unsafe-code-guidelines/blob/master/wip/stacked-borrows.md>
//! for further information.

// pub mod diagnostics;
// mod item;
// mod stack;

use rustc_abi::Size;
use rustc_middle::mir::RetagKind;
use rustc_middle::ty::{self, Ty};

// use self::diagnostics::{RetagCause, RetagInfo};
// pub use self::item::{Item, Permission};
// pub use self::stack::Stack;
use crate::borrow_tracker::AccessKind;
use crate::*;

#[derive(Clone, Debug)]
pub struct ConstMut {
    mutability: Option<AccessKind>,
    violation_reported: bool,
}

pub type AllocState = ConstMut;

impl ConstMut {
    /// Creates new AccessMap
    fn new() -> Self {
        ConstMut { mutability: None, violation_reported: false }
    }
}

impl ConstMut {
    pub fn new_allocation() -> Self {
        ConstMut::new()
    }

    // #[inline(always)]
    // pub fn before_memory_read<'ecx, 'tcx>(
    //     &mut self,
    //     alloc_id: AllocId,
    //     tag: ProvenanceExtra,
    //     range: AllocRange,
    //     machine: &'ecx MiriMachine<'tcx>,
    // ) -> InterpResult<'tcx>
    // where
    //     'tcx: 'ecx,
    // {
    //     trace!(
    //         "read access with tag {:?}: {:?}, size {}",
    //         tag,
    //         interpret::Pointer::new(alloc_id, range.start),
    //         range.size.bytes()
    //     );
    //     let dcx = DiagnosticCxBuilder::read(machine, tag, range);
    //     let state = machine.borrow_tracker.as_ref().unwrap().borrow();
    //     self.for_each(range, dcx, |stack, dcx, exposed_tags| {
    //         stack.access(AccessKind::Read, tag, &state, dcx, exposed_tags)
    //     })
    // }

    #[inline(always)]
    pub fn before_memory_write<'tcx>(
        &mut self,
        alloc_id: AllocId,
        tag: ProvenanceExtra,
        range: AllocRange,
        _machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        trace!(
            "write access with tag {:?}: {:?}, size {}",
            tag,
            interpret::Pointer::new(alloc_id, range.start),
            range.size.bytes()
        );

        // Check if we're trying to write to something that was marked as Read-only
        if self.mutability == Some(AccessKind::Read) && !self.violation_reported {
            // This is the actual UB: writing to read-only memory
            println!("{:?}, write to immutable violation", alloc_id);
            self.violation_reported = true;
            // return machine
            //     .emit_ub(
            //         format!("writing to memory (alloc {:?}) that was borrowed as immutable", alloc_id),
            //         DiagnosticCxBuilder::write(machine, tag, range),
            //     )
            //     .into();
        }

        interp_ok(())
    }

    #[inline(always)]
    pub fn before_memory_deallocation<'tcx>(
        &mut self,
        alloc_id: AllocId,
        tag: ProvenanceExtra,
        size: Size,
        _machine: &MiriMachine<'tcx>,
    ) -> InterpResult<'tcx> {
        trace!("deallocation with tag {:?}: {:?}, size {}", tag, alloc_id, size.bytes());
        // self.mutability = None;
        interp_ok(())
    }
}

impl VisitProvenance for ConstMut {
    fn visit_provenance(&self, _visit: &mut VisitWith<'_>) {}
}

impl<'tcx> EvalContextExt<'tcx> for crate::MiriInterpCx<'tcx> {}
pub trait EvalContextExt<'tcx>: crate::MiriInterpCxExt<'tcx> {
    fn ds_retag_ptr_value(
        &mut self,
        _kind: RetagKind,
        val: &ImmTy<'tcx>,
    ) -> InterpResult<'tcx, ImmTy<'tcx>> {
        let this = self.eval_context_mut();

        // Handle both references and raw pointers
        match val.layout.ty.kind() {
            ty::Ref(_, _, mutability) | ty::RawPtr(_, mutability) => {
                let (ptr, _meta) = val.to_scalar_and_meta();
                if let Some(Provenance::Concrete { alloc_id, tag: _ }) =
                    ptr.to_pointer(this)?.provenance
                {
                    // Check if this is a LiveData allocation before accessing borrow_tracker_ds
                    let info = this.get_alloc_info(alloc_id);
                    match info.kind {
                        AllocKind::LiveData => {
                            let alloc_extra = this.get_alloc_extra(alloc_id)?;
                            let mut disable_mut_to_const =
                                alloc_extra.borrow_tracker_ds().borrow_mut();

                            // Track pointer creation
                            match disable_mut_to_const.mutability {
                                None if *mutability == rustc_middle::mir::Mutability::Not => {
                                    // First time seeing this allocation with immutable access
                                    disable_mut_to_const.mutability = Some(AccessKind::Read);
                                    // println!("Alloc {:?}: set to Read (immutable pointer created)", alloc_id);
                                }
                                None => {
                                    // First time seeing this allocation with mutable access
                                    disable_mut_to_const.mutability = Some(AccessKind::Write);
                                    // println!("Alloc {:?}: set to Write (mutable pointer created)", alloc_id);
                                }
                                Some(AccessKind::Write)
                                    if *mutability == rustc_middle::mir::Mutability::Not =>
                                {
                                    // Converted from mutable to immutable
                                    // println!("Alloc {:?} was converted from mut to const", alloc_id);
                                    // println!("Creating immutable pointer from mutable pointer with tag {:?} in allocation {:?}", tag, alloc_id);
                                    // Don't change the mutability - keep it as Write to track the violation
                                }
                                Some(AccessKind::Read)
                                    if *mutability == rustc_middle::mir::Mutability::Mut =>
                                {
                                    // Converted from mutable to immutable
                                    // println!("Alloc {:?} was converted from const to mut", alloc_id);
                                    // println!("Creating mutable pointer from immutable pointer with tag {:?} in allocation {:?}", tag, alloc_id);
                                    // Don't change the mutability - keep it as Write to track the violation
                                }
                                Some(_current) => {
                                    // Already tracked - just log
                                    // println!("Alloc {:?}: already set to {:?}, new pointer with mutability {:?}",
                                    //     alloc_id, current, mutability);
                                }
                            }
                        }
                        AllocKind::Function
                        | AllocKind::VTable
                        | AllocKind::TypeId
                        | AllocKind::Dead => {
                            // These allocation types don't have borrow_tracker_ds
                            // Just skip them
                        }
                    }
                }
            }
            _ => {
                // Not a pointer type, nothing to do
            }
        }

        interp_ok(val.clone())
    }

    fn ds_retag_place_contents(
        &mut self,
        kind: RetagKind,
        place: &PlaceTy<'tcx>,
    ) -> InterpResult<'tcx> {
        let this = self.eval_context_mut();
        let mut visitor = RetagVisitor { ecx: this, kind };
        return visitor.visit_value(place);

        /// The visitor traverses the complex data structure (Place) to find all references.
        struct RetagVisitor<'ecx, 'tcx> {
            ecx: &'ecx mut MiriInterpCx<'tcx>,
            kind: RetagKind,
        }

        impl<'ecx, 'tcx> ValueVisitor<'tcx, MiriMachine<'tcx>> for RetagVisitor<'ecx, 'tcx> {
            type V = PlaceTy<'tcx>;

            #[inline(always)]
            fn ecx(&self) -> &MiriInterpCx<'tcx> {
                self.ecx
            }

            fn visit_box(
                &mut self,
                _box_ty: Ty<'tcx>,
                place: &PlaceTy<'tcx>,
            ) -> InterpResult<'tcx> {
                let val = self.ecx.read_immediate(&self.ecx.place_to_op(place)?)?;
                let (temp, _meta) = val.to_scalar_and_meta();
                let ptr = temp.to_pointer(self.ecx)?;

                if let Some(Provenance::Concrete { alloc_id, tag: _ }) = ptr.provenance {
                    // Check allocation kind first
                    let info = self.ecx.get_alloc_info(alloc_id);

                    match info.kind {
                        AllocKind::LiveData => {
                            let alloc_extra = self.ecx.get_alloc_extra(alloc_id)?;
                            let mut disable_mut_to_const =
                                alloc_extra.borrow_tracker_ds().borrow_mut();

                            if let ty::Ref(_, _, mutability) = val.layout.ty.kind() {
                                match disable_mut_to_const.mutability {
                                    None if *mutability == rustc_middle::mir::Mutability::Not => {
                                        disable_mut_to_const.mutability = Some(AccessKind::Read);
                                    }
                                    None => {
                                        disable_mut_to_const.mutability = Some(AccessKind::Write);
                                    }
                                    Some(AccessKind::Write)
                                        if *mutability == rustc_middle::mir::Mutability::Not =>
                                    {
                                        println!(
                                            "{:?} (BOX) was converted from mut to const",
                                            alloc_id
                                        );
                                    }
                                    _ => (),
                                }
                            }
                        }
                        AllocKind::Function
                        | AllocKind::VTable
                        | AllocKind::TypeId
                        | AllocKind::Dead => {
                            // Skip non-data allocations
                            return self.walk_value(place);
                        }
                    }
                }

                self.walk_value(place)
            }

            fn visit_value(&mut self, place: &PlaceTy<'tcx>) -> InterpResult<'tcx> {
                // Optimization: Stop recursion if the place is too small to contain a pointer.
                if place.layout.is_sized() && place.layout.size < self.ecx.pointer_size() {
                    return interp_ok(());
                }

                // Identify what this place is
                match place.layout.ty.kind() {
                    // Case 1: It is a Reference (&T, &mut T)
                    ty::Ref(..) | ty::RawPtr(..) => {
                        // Always retag both references and raw pointers
                        let val = self.ecx.read_immediate(&self.ecx.place_to_op(place)?)?;
                        self.ecx.ds_retag_ptr_value(self.kind, &val)?;

                        // For raw pointers, we might want to recursively check if they point to
                        // compound types that contain more pointers
                        if matches!(place.layout.ty.kind(), ty::RawPtr(..)) {
                            // Raw pointers don't have accessible fields to recurse into
                            // The pointed-to data would be visited separately if accessed
                        }
                    }

                    // Case 2: It is a Box<T> - handled by visit_box
                    ty::Adt(adt, _) if adt.is_box() => {
                        // Will be handled by visit_box
                        self.walk_value(place)?;
                    }

                    // Case 3: It is a struct/tuple/enum/array - recurse into fields
                    _ => {
                        self.walk_value(place)?;
                    }
                }

                interp_ok(())
            }
        }
    }

    fn print_accesskind(&mut self, alloc_id: AllocId) -> InterpResult<'tcx> {
        let this = self.eval_context_mut();
        let info = this.get_alloc_info(alloc_id);

        match info.kind {
            AllocKind::LiveData => {
                let alloc_extra = this.get_alloc_extra(alloc_id)?;
                let const_mut = alloc_extra.borrow_tracker_ds().borrow();
                if let Some(access) = const_mut.mutability {
                    print!("{:?}: [{:?}]", alloc_id, access);
                } else {
                    print!("{:?}: [{:?}]", alloc_id, const_mut.mutability);
                }
            }
            _ => {
                print!("{:?}: [Non-data allocation]", alloc_id);
            }
        }

        interp_ok(())
    }
}
