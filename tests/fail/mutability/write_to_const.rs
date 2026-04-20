fn main() {
    let mut n: i32 = 79;
    let mut_ptr = &mut n as *mut i32 as *const i32 as *mut i32;
    unsafe {
        mut_ptr.write(42);
    }
    let r = &n;
    let ptr = r as *const i32 as *mut i32;
    unsafe {
        mut_ptr.write(34);
    }

    panic!("this should never print: {:?}", n);
}
