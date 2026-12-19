//! Native Win32 process memory read/write & Forza game profiles.
//!
//! Parity with `src/native.py` and `src/game_profiles.py` (zero pywin32 / zero Python).

#[derive(Clone, Debug)]
pub struct GameProfile {
    pub key: &'static str,
    pub label: &'static str,
    pub process_names: &'static [&'static str],
    pub signature_patterns: &'static [&'static [u8]],
    pub scan_regions: &'static [(usize, usize)],
    pub validation_mirror_offset: usize,
    pub livery_root_pointer_offset: usize,
    pub editor_pointer_offset: usize,
    pub livery_pointer_offset: usize,
    pub livery_group_offset: usize,
    pub livery_count_offset: usize,
    pub layer_table_offset: usize,
    pub layer_position_offset: usize,
    pub layer_scale_offset: usize,
    pub layer_rotation_offset: usize,
    pub layer_color_offset: usize,
    pub layer_skew_offset: usize,
    pub layer_mask_offset: usize,
    pub layer_shape_id_offset: usize,
}

pub const KNOWN_LIVERY_SIGNATURE: &[u8] = &[0x12, 0x47, 0x9B, 0x13, 0x29, 0xD9, 0xA2, 0xB1];

const COMMON_SCAN_REGIONS: &[(usize, usize)] = &[
    (0x0600_0000, 0x0200_0000),
    (0x0800_0000, 0x0200_0000),
    (0x0A00_0000, 0x0200_0000),
];

pub const PROFILE_FH6: GameProfile = GameProfile {
    key: "fh6",
    label: "Forza Horizon 6",
    process_names: &["ForzaHorizon6.exe", "ForzaHorizon6-Win64-Shipping.exe"],
    signature_patterns: &[KNOWN_LIVERY_SIGNATURE],
    scan_regions: COMMON_SCAN_REGIONS,
    validation_mirror_offset: 0x70,
    livery_root_pointer_offset: 0xB8,
    editor_pointer_offset: 0xA58,
    livery_pointer_offset: 0x8,
    livery_group_offset: 0x20,
    livery_count_offset: 0x5A,
    layer_table_offset: 0x78,
    layer_position_offset: 0x18,
    layer_scale_offset: 0x28,
    layer_rotation_offset: 0x50,
    layer_color_offset: 0x74,
    layer_skew_offset: 0x70,
    layer_mask_offset: 0x78,
    layer_shape_id_offset: 0x7A,
};

pub const PROFILE_FH5: GameProfile = GameProfile {
    key: "fh5",
    label: "Forza Horizon 5",
    process_names: &["ForzaHorizon5.exe"],
    signature_patterns: &[KNOWN_LIVERY_SIGNATURE],
    scan_regions: COMMON_SCAN_REGIONS,
    validation_mirror_offset: 0x70,
    livery_root_pointer_offset: 0xB8,
    editor_pointer_offset: 0xA58,
    livery_pointer_offset: 0x8,
    livery_group_offset: 0x20,
    livery_count_offset: 0x5A,
    layer_table_offset: 0x78,
    layer_position_offset: 0x18,
    layer_scale_offset: 0x28,
    layer_rotation_offset: 0x50,
    layer_color_offset: 0x74,
    layer_skew_offset: 0x70,
    layer_mask_offset: 0x78,
    layer_shape_id_offset: 0x7A,
};

pub fn get_profile(key: &str) -> Result<&'static GameProfile, String> {
    match key.trim().to_ascii_lowercase().as_str() {
        "fh6" => Ok(&PROFILE_FH6),
        "fh5" => Ok(&PROFILE_FH5),
        other => Err(format!("Unsupported game '{other}'. Supported profiles: fh6, fh5")),
    }
}

pub fn all_profiles() -> [&'static GameProfile; 2] {
    [&PROFILE_FH6, &PROFILE_FH5]
}

/// Find the first occurrence of `needle` inside `haystack`.
pub fn find_signature(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(windows)]
pub struct ProcessMemory {
    handle: windows_sys::Win32::Foundation::HANDLE,
    pid: u32,
}

#[cfg(windows)]
impl ProcessMemory {
    pub fn open(pid: u32, writable: bool) -> Result<Self, String> {
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
            PROCESS_VM_WRITE,
        };
        if pid == 0 {
            return Err("Invalid process id: 0".to_string());
        }
        let access = if writable {
            PROCESS_QUERY_LIMITED_INFORMATION
                | PROCESS_VM_READ
                | PROCESS_VM_WRITE
                | PROCESS_VM_OPERATION
        } else {
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ
        };
        let handle = unsafe { OpenProcess(access, 0, pid) };
        if handle.is_null() {
            return Err(format!("Failed to open process {pid}"));
        }
        Ok(Self { handle, pid })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn base_address(&self) -> Result<usize, String> {
        use windows_sys::Win32::System::ProcessStatus::EnumProcessModules;
        let mut module: windows_sys::Win32::Foundation::HMODULE = std::ptr::null_mut();
        let mut needed = 0u32;
        let ok = unsafe {
            EnumProcessModules(
                self.handle,
                &mut module,
                std::mem::size_of::<windows_sys::Win32::Foundation::HMODULE>() as u32,
                &mut needed,
            )
        };
        if ok == 0 || module.is_null() {
            return Err(format!("Failed to enumerate modules for pid {}", self.pid));
        }
        Ok(module as usize)
    }

    pub fn read(&self, address: usize, size: usize) -> Vec<u8> {
        use std::ffi::c_void;
        use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
        let mut buf = vec![0u8; size];
        let mut read = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                address as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                size,
                &mut read,
            )
        };
        if ok == 0 && read == 0 {
            return Vec::new();
        }
        buf.truncate(read);
        buf
    }

    pub fn write(&self, address: usize, data: &[u8]) -> Result<usize, String> {
        use std::ffi::c_void;
        use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
        let mut written = 0usize;
        let ok = unsafe {
            WriteProcessMemory(
                self.handle,
                address as *const c_void,
                data.as_ptr() as *const c_void,
                data.len(),
                &mut written,
            )
        };
        if ok == 0 {
            return Err(format!(
                "Failed to write {} bytes to 0x{address:x} in process {}",
                data.len(),
                self.pid
            ));
        }
        Ok(written)
    }

    pub fn dereference_pointer(&self, address: usize) -> usize {
        let b = self.read(address, 8);
        if b.len() != 8 {
            return 0;
        }
        u64::from_le_bytes(b.try_into().unwrap()) as usize
    }

    pub fn read_u32(&self, address: usize) -> u32 {
        let b = self.read(address, 4);
        if b.len() != 4 {
            return 0;
        }
        u32::from_le_bytes(b.try_into().unwrap())
    }

    pub fn read_u64(&self, address: usize) -> u64 {
        let b = self.read(address, 8);
        if b.len() != 8 {
            return 0;
        }
        u64::from_le_bytes(b.try_into().unwrap())
    }

    pub fn scan_block(&self, start_address: usize, block_size: usize, pattern: &[u8]) -> Option<usize> {
        let mem = self.read(start_address, block_size);
        find_signature(&mem, pattern)
    }
}

#[cfg(windows)]
impl Drop for ProcessMemory {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_game_profiles_and_finds_signature() {
        let fh6 = get_profile("fh6").unwrap();
        assert_eq!(fh6.label, "Forza Horizon 6");
        assert!(get_profile("fh5").is_ok());
        assert!(get_profile("invalid").is_err());

        let buf = [0u8, 1, 0x12, 0x47, 0x9B, 0x13, 0x29, 0xD9, 0xA2, 0xB1, 9];
        assert_eq!(find_signature(&buf, KNOWN_LIVERY_SIGNATURE), Some(2));
        assert_eq!(find_signature(&buf, &[0xFF, 0xFE]), None);
    }
}
