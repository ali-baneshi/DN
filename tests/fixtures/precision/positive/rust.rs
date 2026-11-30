fn read(ptr: *const u8) -> u8 {
    unsafe { *ptr }
}

unsafe fn read_raw(ptr: *const u8) -> u8 { *ptr }
unsafe impl Send for Wrapper {}
