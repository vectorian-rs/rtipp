use super::registry::*;
use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

unsafe extern "C" {
    fn IORegistryEntryFromPath(port: u32, path: *const c_char) -> u32;
    fn IORegistryEntryGetChildIterator(entry: u32, plane: *const c_char, iter: *mut u32) -> i32;
    fn IOIteratorNext(iter: u32) -> u32;
    fn CFDataGetTypeID() -> usize;
    fn CFDataGetLength(data: Ref) -> isize;
    fn CFDataGetBytePtr(data: Ref) -> *const u8;
    fn mach_port_deallocate(task: u32, name: u32) -> i32;
}

struct Object(u32);

impl Drop for Object {
    fn drop(&mut self) {
        unsafe { IOObjectRelease(self.0) };
    }
}

impl Object {
    fn bytes<const N: usize>(&self, key: &CStr) -> Option<[u8; N]> {
        let data = property(self.0, key)?;
        // SAFETY: the live CFData owns exactly N bytes, copied before release.
        unsafe {
            if CFGetTypeID(data.0) != CFDataGetTypeID() || CFDataGetLength(data.0) != N as isize {
                return None;
            }
            CFDataGetBytePtr(data.0).cast::<[u8; N]>().as_ref().copied()
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Core {
    pub performance: bool,
    pub number: usize,
    pub cluster: u32,
}

pub(super) fn cores() -> &'static [Core] {
    static CORES: OnceLock<Vec<Core>> = OnceLock::new();
    CORES.get_or_init(|| detect().unwrap_or_default())
}

// sysinfo reads Mach's processor array in order. Never assume that E cores come first.
#[allow(deprecated)]
fn ordered_slots() -> Option<usize> {
    let (mut count, mut words, mut data) = (0, 0, std::ptr::null_mut());
    // SAFETY: check the returned array length before reading slots and release both Mach resources.
    unsafe {
        let host = libc::mach_host_self();
        let result = libc::host_processor_info(
            host,
            libc::PROCESSOR_BASIC_INFO,
            &mut count,
            &mut data,
            &mut words,
        );
        let task = libc::mach_task_self();
        mach_port_deallocate(task, host);
        if result != 0 || data.is_null() {
            return None;
        }
        let len = count as usize;
        let bytes = words as usize * size_of::<libc::integer_t>();
        let valid = len > 0
            && bytes == len * size_of::<libc::processor_basic_info>()
            && std::slice::from_raw_parts(data.cast::<libc::processor_basic_info>(), len)
                .iter()
                .enumerate()
                .all(|(i, slot)| slot.slot_num == i as i32);
        libc::vm_deallocate(task, data as usize, bytes);
        valid.then_some(len)
    }
}

fn detect() -> Option<Vec<Core>> {
    let count = ordered_slots()?;
    let root = unsafe { IORegistryEntryFromPath(0, c"IODeviceTree:/cpus".as_ptr()) };
    if root == 0 {
        return None;
    }
    let root = Object(root);
    let expected = [
        u32::from_le_bytes(root.bytes(c"e-core-count")?),
        u32::from_le_bytes(root.bytes(c"p-core-count")?),
    ];
    let mut iter = 0;
    if unsafe { IORegistryEntryGetChildIterator(root.0, c"IODeviceTree".as_ptr(), &mut iter) } != 0
    {
        return None;
    }
    let iter = Object(iter);
    let mut slots = vec![None; count];
    loop {
        let child = unsafe { IOIteratorNext(iter.0) };
        if child == 0 {
            break;
        }
        let cpu = Object(child);
        let id = property(child, c"logical-cpu-id")?;
        let index = unsafe { integer(id.0) }? as usize;
        let performance = match cpu.bytes::<2>(c"cluster-type")? {
            [b'P', 0] => true,
            [b'E', 0] => false,
            _ => return None,
        };
        let cluster = u32::from_le_bytes(cpu.bytes(c"cluster-id")?);
        if slots
            .get_mut(index)?
            .replace((performance, cluster))
            .is_some()
        {
            return None;
        }
    }
    number(slots, expected)
}

fn number(slots: Vec<Option<(bool, u32)>>, expected: [u32; 2]) -> Option<Vec<Core>> {
    let mut counts = [0, 0];
    let mut cores = Vec::with_capacity(slots.len());
    for slot in slots {
        let (performance, cluster) = slot?;
        let n = &mut counts[performance as usize];
        cores.push(Core {
            performance,
            number: *n as usize,
            cluster,
        });
        *n += 1;
    }
    (counts == expected).then_some(cores)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_logical_ids_not_cluster_order() {
        let slots = vec![Some((true, 2)), Some((false, 0)), Some((true, 1))];
        let map = number(slots.clone(), [1, 2]).unwrap();
        assert_eq!(
            map[1],
            Core {
                performance: false,
                number: 0,
                cluster: 0
            }
        );
        assert_eq!(
            map[2],
            Core {
                performance: true,
                number: 1,
                cluster: 1
            }
        );
        assert!(number(slots, [2, 1]).is_none());
        assert!(number(vec![None], [1, 0]).is_none());
    }
}
