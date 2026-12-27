use super::registry::*;
use std::ffi::{CStr, c_char};
#[cfg(test)]
use std::ptr::null;

unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> Ref;
    fn IOServiceGetMatchingService(port: u32, matching: Ref) -> u32;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetCString(value: Ref, buf: *mut c_char, size: isize, encoding: u32) -> u8;
}

fn model(value: Owned) -> Option<String> {
    let mut buf = [0; 128];
    unsafe {
        if CFGetTypeID(value.0) != CFStringGetTypeID()
            || CFStringGetCString(value.0, buf.as_mut_ptr(), buf.len() as isize, UTF8) == 0
        {
            return None;
        }
        let name = CStr::from_ptr(buf.as_ptr()).to_str().ok()?.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }
}

#[derive(Clone, Default)]
pub struct Reading {
    pub model: Option<String>,
    pub cores: Option<u32>,
    pub usage: Option<f32>,
    pub shared: Option<u64>,
}

impl Reading {
    fn update(&mut self, usage: Option<u64>, shared: Option<u64>) {
        self.usage = usage.filter(|&n| n <= 100).map(|n| n as f32);
        self.shared = shared;
    }
}

pub(super) struct Device {
    service: u32,
    hardware: Reading,
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { IOObjectRelease(self.service) };
    }
}

impl Device {
    pub(super) fn open() -> Option<Self> {
        let matching = unsafe { IOServiceMatching(c"IOAccelerator".as_ptr()) };
        if matching.is_null() {
            return None;
        }
        // Matching consumes the dictionary; Apple Silicon exposes one integrated GPU.
        let service = unsafe { IOServiceGetMatchingService(0, matching) };
        if service == 0 {
            return None;
        }
        let mut device = Self {
            service,
            hardware: Reading::default(),
        };
        device.hardware.model = property(service, c"model").and_then(model);
        device.hardware.cores = property(service, c"gpu-core-count")
            .and_then(|v| unsafe { integer(v.0) })
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n > 0);
        Some(device)
    }

    pub(super) fn read(&self) -> Reading {
        let mut reading = self.hardware.clone();
        if let Some(stats) = property(self.service, c"PerformanceStatistics")
            && unsafe { CFGetTypeID(stats.0) == CFDictionaryGetTypeID() }
        {
            let counter = |name| {
                let key = key(name)?;
                unsafe { integer(CFDictionaryGetValue(stats.0, key.0)) }
            };
            reading.update(
                counter(c"Device Utilization %"),
                counter(c"In use system memory"),
            );
        }
        reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_types_and_ranges() {
        unsafe extern "C" {
            fn CFNumberCreate(allocator: Ref, kind: i32, value: *const i64) -> Ref;
        }
        let number = |n| unsafe {
            let value = CFNumberCreate(null(), SINT64, &n);
            assert!(!value.is_null());
            integer(Owned(value).0)
        };
        assert_eq!(unsafe { integer(null()) }, None);
        assert_eq!(unsafe { integer(key(c"12").unwrap().0) }, None);
        assert_eq!(number(-1), None);
        let mut r = Reading::default();
        r.update(number(0), number(0));
        assert_eq!((r.usage, r.shared), (Some(0.0), Some(0)));
        r.update(number(100), None);
        assert_eq!((r.usage, r.shared), (Some(100.0), None));
        r.update(number(101), number(1 << 33));
        assert_eq!((r.usage, r.shared), (None, Some(1 << 33)));
    }
}
