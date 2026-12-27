use std::ffi::{CStr, c_char, c_void};
use std::ptr::null;

pub(super) type Ref = *const c_void;
pub(super) const UTF8: u32 = 0x0800_0100;
pub(super) const SINT64: i32 = 4;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegistryEntryCreateCFProperty(entry: u32, key: Ref, allocator: Ref, options: u32) -> Ref;
    pub(super) fn IOObjectRelease(object: u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    pub(super) fn CFGetTypeID(value: Ref) -> usize;
    fn CFStringCreateWithCString(allocator: Ref, text: *const c_char, encoding: u32) -> Ref;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberIsFloatType(value: Ref) -> u8;
    fn CFNumberGetValue(value: Ref, kind: i32, out: *mut i64) -> u8;
}

pub(super) struct Owned(pub(super) Ref);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

pub(super) fn key(name: &CStr) -> Option<Owned> {
    let value = unsafe { CFStringCreateWithCString(null(), name.as_ptr(), UTF8) };
    (!value.is_null()).then_some(value).map(Owned)
}

pub(super) fn property(service: u32, name: &CStr) -> Option<Owned> {
    let name = key(name)?;
    let value = unsafe { IORegistryEntryCreateCFProperty(service, name.0, null(), 0) };
    (!value.is_null()).then_some(value).map(Owned)
}

// SAFETY: value is null or borrowed from a live property for this call.
pub(super) unsafe fn integer(value: Ref) -> Option<u64> {
    let mut n = 0;
    unsafe {
        if value.is_null()
            || CFGetTypeID(value) != CFNumberGetTypeID()
            || CFNumberIsFloatType(value) != 0
            || CFNumberGetValue(value, SINT64, &mut n) == 0
        {
            return None;
        }
    }
    n.try_into().ok()
}
