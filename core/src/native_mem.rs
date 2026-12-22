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
    (0x0400_0000, 0x0200_0000),
    (0x0600_0000, 0x0200_0000),
    (0x0800_0000, 0x0200_0000),
    (0x0A00_0000, 0x0200_0000),
    (0x0C00_0000, 0x0200_0000),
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

/// Find all occurrences of `needle` inside `haystack`.
pub fn find_all_signatures(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut start = 0;
    while start + needle.len() <= haystack.len() {
        if let Some(pos) = haystack[start..].windows(needle.len()).position(|w| w == needle) {
            hits.push(start + pos);
            start += pos + 1;
        } else {
            break;
        }
    }
    hits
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
            OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
        };
        if pid == 0 {
            return Err("Invalid process id: 0".to_string());
        }
        let rw_flags = if writable {
            PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION
        } else {
            PROCESS_VM_READ
        };
        // VirtualQueryEx requires PROCESS_QUERY_INFORMATION; fall back to LIMITED if denied.
        let mut handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | rw_flags, 0, pid) };
        if handle.is_null() {
            handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | rw_flags, 0, pid) };
        }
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
        const MAX_READ_BYTES: usize = 64 * 1024 * 1024;
        if size == 0 || size > MAX_READ_BYTES {
            return Vec::new();
        }
        let mut buf = Vec::new();
        if buf.try_reserve_exact(size).is_err() {
            return Vec::new();
        }
        buf.resize(size, 0u8);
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
        if ok == 0 || written != data.len() {
            return Err(format!(
                "Failed to write {} bytes (wrote {written}) to 0x{address:x} in process {}",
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
        self.scan_block_all(start_address, block_size, pattern).into_iter().next()
    }

    /// Enumerate committed `MEM_PRIVATE` readable+writable regions via `VirtualQueryEx`,
    /// sorted by base address ascending.
    fn private_writable_regions(&self) -> Vec<MemoryRegion> {
        use std::ffi::c_void;
        use windows_sys::Win32::System::Memory::{
            VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_PRIVATE, PAGE_GUARD,
            PAGE_NOACCESS,
        };
        const MIN_ADDR: usize = 0x10000;
        const MAX_ADDR: usize = 0x7FFF_FFFF_FFFF;
        const READABLE_WRITABLE_MASK: u32 = 0xCC;

        let mut regions = Vec::new();
        let mut address = MIN_ADDR;
        let mbi_size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
        while address < MAX_ADDR {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let ret = unsafe {
                VirtualQueryEx(
                    self.handle,
                    address as *const c_void,
                    &mut info,
                    mbi_size,
                )
            };
            if ret == 0 {
                break;
            }
            let base = info.BaseAddress as usize;
            let size = info.RegionSize;
            let protect = info.Protect;
            if info.State == MEM_COMMIT
                && info.Type == MEM_PRIVATE
                && (protect & (PAGE_GUARD | PAGE_NOACCESS)) == 0
                && (protect & READABLE_WRITABLE_MASK) != 0
                && size > 0
            {
                regions.push(MemoryRegion { base, size });
            }
            let next_address = base.saturating_add(size);
            if next_address <= address {
                break;
            }
            address = next_address;
        }
        regions.sort_unstable_by_key(|r| r.base);
        regions
    }

    /// Scan `start_address..start_address+block_size` in 64 KiB chunks so that a single
    /// uncommitted or guarded page does not cause the entire region read to fail, and return
    /// all matching offsets relative to `start_address`.
    pub fn scan_block_all(&self, start_address: usize, block_size: usize, pattern: &[u8]) -> Vec<usize> {
        const CHUNK_SIZE: usize = 64 * 1024;
        if pattern.is_empty() || block_size < pattern.len() {
            return Vec::new();
        }
        let overlap = pattern.len().saturating_sub(1);
        let mut hits = Vec::new();
        let mut offset = 0usize;
        while offset < block_size {
            let remaining = block_size - offset;
            let read_len = remaining.min(CHUNK_SIZE + overlap);
            let mem = self.read(start_address.saturating_add(offset), read_len);
            if mem.len() >= pattern.len() {
                for rel in find_all_signatures(&mem, pattern) {
                    let abs_rel = offset + rel;
                    if abs_rel + pattern.len() <= block_size && hits.last() != Some(&abs_rel) {
                        hits.push(abs_rel);
                    }
                }
            }
            offset = offset.saturating_add(CHUNK_SIZE);
        }
        hits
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
        assert_eq!(parse_pid_from_text("ForzaHorizon6.exe (PID 12345)"), Some(12345));
        assert_eq!(parse_pid_from_text("4567"), Some(4567));
        assert_eq!(parse_hex_addr("0x1A2B3C"), Some(0x1A2B3C));
    }

    #[test]
    fn writes_valid_uncompressed_zip_header() {
        let dir = std::env::temp_dir().join("decal_lab_zip_test.zip");
        write_simple_zip(&dir, &[("hello.txt", b"world")]).unwrap();
        let data = std::fs::read(&dir).unwrap();
        assert_eq!(&data[0..4], b"PK\x03\x04");
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn checks_user_region_membership() {
        let regions = vec![
            MemoryRegion { base: 0x0010_0000, size: 0x2000 },
            MemoryRegion { base: 0x0040_0000, size: 0x1000 },
        ];
        assert!(is_in_regions(&regions, 0x0010_0000));
        assert!(is_in_regions(&regions, 0x0010_1FFF));
        assert!(!is_in_regions(&regions, 0x0010_2000));
        assert!(!is_in_regions(&regions, 0x0000_0000));
        assert!(!is_in_regions(&regions, 0x0020_0000));
        assert!(is_in_regions(&regions, 0x0040_0800));
        assert!(!is_in_regions(&regions, 0x8000_0000_0000));
    }

    #[test]
    fn scores_layer_blob_valid_and_invalid() {
        let profile = get_profile("fh6").unwrap();
        let mut raw = vec![0u8; LAYER_PROBE_READ_SIZE];
        raw[profile.layer_position_offset..profile.layer_position_offset + 4]
            .copy_from_slice(&12.5f32.to_le_bytes());
        raw[profile.layer_position_offset + 4..profile.layer_position_offset + 8]
            .copy_from_slice(&(-3.25f32).to_le_bytes());
        raw[profile.layer_scale_offset..profile.layer_scale_offset + 4]
            .copy_from_slice(&1.5f32.to_le_bytes());
        raw[profile.layer_scale_offset + 4..profile.layer_scale_offset + 8]
            .copy_from_slice(&2.0f32.to_le_bytes());
        raw[profile.layer_color_offset..profile.layer_color_offset + 4]
            .copy_from_slice(&[255, 128, 64, 255]);
        raw[profile.layer_mask_offset] = 1;
        raw[profile.layer_shape_id_offset] = 100;

        let (score, is_strict) = score_layer_blob(&raw, profile);
        assert_eq!(score, 5);
        assert!(is_strict);

        // Zero scale fails strict check but still has score 5
        let mut zero_scale = raw.clone();
        zero_scale[profile.layer_scale_offset..profile.layer_scale_offset + 8].fill(0);
        let (s2, strict2) = score_layer_blob(&zero_scale, profile);
        assert_eq!(s2, 5);
        assert!(!strict2);

        // Too-short buffer yields (0, false)
        assert_eq!(score_layer_blob(&raw[..16], profile), (0, false));
    }

    #[test]
    fn converts_legacy_geometry_to_save_safe_fh6_fields() {
        let rect = serde_json::json!({
            "type": 2,
            "data": [100.0, -50.0, 254.0, 127.0, 30.0],
            "color": [255, 10, 20, 255]
        });
        let w = parse_fh6_write_shape(0, &rect).expect("rect should convert");
        assert_eq!(w.shape_word, 0x0065);
        assert_eq!(w.x, 100.0);
        assert_eq!(w.y, 50.0);
        assert!((w.sx - 2.0).abs() < 1e-5);
        assert!((w.sy - 1.0).abs() < 1e-5);
        assert!((w.rotation - 330.0).abs() < 1e-5);

        let ellipse = serde_json::json!({
            "type": 8,
            "data": [0.0, 10.0, 126.0, 63.0, 45.0],
            "color": [1, 2, 3, 255]
        });
        let we = parse_fh6_write_shape(1, &ellipse).expect("ellipse should convert");
        assert_eq!(we.shape_word, 0x0066);
        assert!((we.sx - 2.0).abs() < 1e-5);
        assert!((we.sy - 1.0).abs() < 1e-5);
        assert_eq!(we.rotation, 0.0);

        // Transparent sentinel is skipped
        let sentinel = serde_json::json!({
            "type": 1,
            "data": [0.0, 0.0, 1000.0, 1000.0, 0.0],
            "color": [0, 0, 0, 0]
        });
        assert!(parse_fh6_write_shape(0, &sentinel).is_none());
    }
}

#[derive(Clone, Copy, Debug)]
struct MemoryRegion {
    base: usize,
    size: usize,
}

fn is_user_pointer(value: usize) -> bool {
    (0x10000..=0x7FFF_FFFF_FFFF).contains(&value)
}

fn is_in_regions(regions_by_base: &[MemoryRegion], addr: usize) -> bool {
    if !is_user_pointer(addr) {
        return false;
    }
    let idx = regions_by_base.partition_point(|r| r.base <= addr);
    if idx == 0 {
        return false;
    }
    let r = regions_by_base[idx - 1];
    addr < r.base.saturating_add(r.size)
}

const LAYER_PROBE_READ_SIZE: usize = 0x80;

fn score_layer_blob(raw: &[u8], profile: &GameProfile) -> (u32, bool) {
    if raw.len() < LAYER_PROBE_READ_SIZE {
        return (0, false);
    }
    let p_off = profile.layer_position_offset;
    let s_off = profile.layer_scale_offset;
    let c_off = profile.layer_color_offset;
    let shape_off = profile.layer_shape_id_offset;
    let mask_off = profile.layer_mask_offset;

    let px = f32::from_le_bytes(raw[p_off..p_off + 4].try_into().unwrap());
    let py = f32::from_le_bytes(raw[p_off + 4..p_off + 8].try_into().unwrap());
    let sx = f32::from_le_bytes(raw[s_off..s_off + 4].try_into().unwrap());
    let sy = f32::from_le_bytes(raw[s_off + 4..s_off + 8].try_into().unwrap());
    let color = &raw[c_off..c_off + 4];
    let shape = raw[shape_off];
    let mask = raw[mask_off];

    let pos_ok = px.is_finite()
        && py.is_finite()
        && px > -10000.0
        && px < 10000.0
        && py > -10000.0
        && py < 10000.0;
    let scale_ok =
        sx.is_finite() && sy.is_finite() && sx.abs() < 10000.0 && sy.abs() < 10000.0;
    let scale_nonzero = sx.abs() >= 0.0001 || sy.abs() >= 0.0001;
    let shape_ok = matches!(shape, 0 | 1 | 2 | 100 | 101 | 102);
    let mask_ok = mask <= 1;
    let alpha_strict = color[3] == 0 || color[3] == 255;

    let score = (pos_ok as u32)
        + (scale_ok as u32)
        + 1 // color len 4
        + (shape_ok as u32)
        + (mask_ok as u32);
    let is_strict = pos_ok && scale_ok && scale_nonzero && alpha_strict && shape_ok && mask_ok;
    (score, is_strict)
}

pub const FULL_LAYER_SIZE: usize = 0x140;
pub const GROUPED_SAFE_LAYER_SIZE: usize = 0xC0;
pub const MIN_LAYER_DECODE_SIZE: usize = 0x7C;
pub const TYPE_CODE_BASE: u32 = 0x100000;
pub const GROUP_HEADER_READ_SIZE: usize = 0x300;
pub const GROUP_COUNT_OFFSET: usize = 0x5A;
pub const GROUP_TABLE_BEGIN_OFFSET: usize = 0x78;
pub const GROUP_TABLE_END_OFFSET: usize = 0x80;
pub const GROUP_TABLE_CAPACITY_OFFSET: usize = 0x88;

/// Parse a numeric PID from UI strings such as `"ForzaHorizon6.exe (PID 1234)"` or `"1234"`.
pub fn parse_pid_from_text(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if let Ok(n) = trimmed.parse::<u32>() {
        return (n > 0).then_some(n);
    }
    let mut digits = String::new();
    let mut last = None;
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            if let Ok(n) = digits.parse::<u32>() {
                if n > 0 {
                    last = Some(n);
                }
            }
            digits.clear();
        }
    }
    if !digits.is_empty() {
        if let Ok(n) = digits.parse::<u32>() {
            if n > 0 {
                last = Some(n);
            }
        }
    }
    last
}

/// Parse a hex or decimal memory address string (e.g. `"0x7ff6..."`).
pub fn parse_hex_addr(text: &str) -> Option<usize> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).ok().filter(|&v| v != 0)
    } else if t.bytes().all(|b| b.is_ascii_digit()) {
        t.parse::<usize>().ok().filter(|&v| v != 0)
    } else {
        usize::from_str_radix(t, 16).ok().filter(|&v| v != 0)
    }
}

#[derive(Clone, Debug)]
pub struct LocatedLayerTable {
    pub count_address: usize,
    pub table_address: usize,
    pub group_address: usize,
    pub layer_count: u32,
}

#[cfg(windows)]
fn score_table(
    mem: &ProcessMemory,
    regions_by_base: &[MemoryRegion],
    profile: &GameProfile,
    table_address: usize,
    sample_count: usize,
) -> u32 {
    use std::collections::HashSet;

    if !is_in_regions(regions_by_base, table_address) || sample_count == 0 {
        return 0;
    }
    let sample_total = sample_count.min(64);
    let table_bytes = mem.read(table_address, sample_total * 8);
    if table_bytes.len() < sample_total * 8 {
        return 0;
    }

    let mut unique_ptrs = HashSet::with_capacity(sample_total);
    let mut layer_like = 0usize;
    let mut total = 0u32;

    for chunk in table_bytes.chunks_exact(8) {
        let ptr = u64::from_le_bytes(chunk.try_into().unwrap()) as usize;
        if !is_in_regions(regions_by_base, ptr) {
            return 0;
        }
        unique_ptrs.insert(ptr);
        let raw = mem.read(ptr, LAYER_PROBE_READ_SIZE);
        let (s, _) = score_layer_blob(&raw, profile);
        total += s;
        if s >= 3 {
            layer_like += 1;
        }
    }

    if sample_total >= 16 && unique_ptrs.len() < ((sample_total * 3) / 4).max(8) {
        return 0;
    }
    if sample_total >= 16 && layer_like < (sample_total / 2).max(8) {
        return 0;
    }
    total + layer_like as u32
}

#[cfg(windows)]
fn validate_table_layer_coverage(
    mem: &ProcessMemory,
    regions_by_base: &[MemoryRegion],
    profile: &GameProfile,
    table_address: usize,
    layer_count: u32,
) -> Option<usize> {
    use std::collections::HashSet;

    if !is_in_regions(regions_by_base, table_address) {
        return None;
    }
    let required = (layer_count as usize).min(3000);
    let scan_limit = (required + 512).max(required.saturating_mul(2)).min(3000);
    let table_bytes = mem.read(table_address, scan_limit * 8);
    if table_bytes.len() < required * 8 {
        return None;
    }

    let mut seen = HashSet::with_capacity(required);
    let mut valid = 0usize;
    let mut strict_valid = 0usize;

    for chunk in table_bytes.chunks_exact(8) {
        let ptr = u64::from_le_bytes(chunk.try_into().unwrap()) as usize;
        if !seen.insert(ptr) {
            continue;
        }
        if !is_in_regions(regions_by_base, ptr) {
            continue;
        }
        let raw = mem.read(ptr, LAYER_PROBE_READ_SIZE);
        let (s, strict) = score_layer_blob(&raw, profile);
        if s >= 3 {
            valid += 1;
            if strict {
                strict_valid += 1;
            }
            if valid >= required {
                let strict_required = required.min((required / 4).max(32));
                return (strict_valid >= strict_required).then_some(strict_valid);
            }
        }
    }
    None
}

#[cfg(windows)]
fn locate_clivery_groups_by_layout_count(
    mem: &ProcessMemory,
    regions_by_base: &[MemoryRegion],
    profile: &GameProfile,
    layer_count: u32,
    max_region_size: Option<usize>,
    sort_size_desc: bool,
    max_seconds: f64,
) -> Option<LocatedLayerTable> {
    use std::time::Instant;

    if layer_count == 0 || layer_count > u16::MAX as u32 {
        return None;
    }
    const CHUNK_SIZE: usize = 4 * 1024 * 1024;
    const MAX_CANDIDATES: usize = 200_000;

    let started = Instant::now();
    let pattern = (layer_count as u16).to_le_bytes();
    let table_delta = profile.layer_table_offset - profile.livery_count_offset;

    let mut regions: Vec<MemoryRegion> = regions_by_base
        .iter()
        .copied()
        .filter(|r| max_region_size.map_or(true, |lim| r.size <= lim))
        .collect();
    if sort_size_desc {
        regions.sort_unstable_by(|a, b| b.size.cmp(&a.size));
    }

    let mut candidates = 0usize;
    let mut best: Option<(u32, LocatedLayerTable)> = None;

    for region in regions {
        if started.elapsed().as_secs_f64() > max_seconds {
            break;
        }
        let mut offset = 0usize;
        let mut carry: Option<u8> = None;
        let mut found_in_region = false;

        while offset < region.size {
            if started.elapsed().as_secs_f64() > max_seconds {
                break;
            }
            let to_read = CHUNK_SIZE.min(region.size - offset);
            let chunk_base = region.base.saturating_add(offset);
            let memory = mem.read(chunk_base, to_read);
            if memory.len() < 2 {
                carry = memory.last().copied();
                offset = offset.saturating_add(to_read);
                continue;
            }

            let (scan_base, scan_buf);
            let scan: &[u8] = if let Some(prev) = carry {
                scan_base = chunk_base.saturating_sub(1);
                let mut tmp = Vec::with_capacity(1 + memory.len());
                tmp.push(prev);
                tmp.extend_from_slice(&memory);
                scan_buf = tmp;
                &scan_buf
            } else {
                scan_base = chunk_base;
                &memory
            };

            let mut start = 0usize;
            while start + 2 <= scan.len() {
                let Some(rel) = scan[start..].windows(2).position(|w| w == pattern) else {
                    break;
                };
                let pos = start + rel;
                start = pos + 1;
                candidates += 1;
                if candidates > MAX_CANDIDATES {
                    return best.map(|(_, loc)| loc);
                }
                let count_address = scan_base.saturating_add(pos);
                if count_address < region.base.saturating_add(profile.livery_count_offset) {
                    continue;
                }
                let group_address = count_address - profile.livery_count_offset;
                let table_field = group_address.saturating_add(profile.layer_table_offset);
                let table_address = if pos + table_delta + 8 <= scan.len() {
                    u64::from_le_bytes(
                        scan[pos + table_delta..pos + table_delta + 8]
                            .try_into()
                            .unwrap(),
                    ) as usize
                } else {
                    mem.read_u64(table_field) as usize
                };
                if table_address == 0
                    || (table_address & 7) != 0
                    || !is_in_regions(regions_by_base, table_address)
                {
                    continue;
                }
                let score = score_table(
                    mem,
                    regions_by_base,
                    profile,
                    table_address,
                    (layer_count as usize).min(64),
                );
                if score == 0 {
                    continue;
                }
                if validate_table_layer_coverage(
                    mem,
                    regions_by_base,
                    profile,
                    table_address,
                    layer_count,
                )
                .is_some()
                {
                    let total_score = score + 60;
                    let loc = LocatedLayerTable {
                        count_address,
                        table_address,
                        group_address,
                        layer_count,
                    };
                    if best.as_ref().map_or(true, |(bs, _)| total_score > *bs) {
                        best = Some((total_score, loc));
                    }
                    found_in_region = true;
                }
            }

            carry = memory.last().copied();
            offset = offset.saturating_add(to_read);
        }

        if found_in_region {
            break;
        }
    }

    best.map(|(_, loc)| loc)
}

#[cfg(windows)]
pub fn locate_layer_table(pid: u32, game: &str, layer_count: u32) -> Result<LocatedLayerTable, String> {
    let profile = get_profile(game)?;
    let mem = ProcessMemory::open(pid, false)?;

    // FH6 uses a dynamic heap-layout CLiveryGroup scan (ported from fh6_probe.py)
    // because the legacy FH5 signature pointer chain does not hold on live FH6 builds.
    if profile.key == "fh6" && layer_count > 0 && layer_count <= u16::MAX as u32 {
        let regions_by_base = mem.private_writable_regions();
        let region_count = regions_by_base.len();

        // Strategy 1: small/medium private writable regions in ascending address order.
        if let Some(located) = locate_clivery_groups_by_layout_count(
            &mem,
            &regions_by_base,
            profile,
            layer_count,
            Some(256 * 1024 * 1024),
            false,
            20.0,
        ) {
            return Ok(located);
        }
        // Strategy 2: all private writable regions ordered largest-first.
        if let Some(located) = locate_clivery_groups_by_layout_count(
            &mem,
            &regions_by_base,
            profile,
            layer_count,
            None,
            true,
            25.0,
        ) {
            return Ok(located);
        }

        return Err(format!(
            "Could not locate {} layer table with {layer_count} layers in PID {pid}. \
Scanned {region_count} private writable memory region(s) using the FH6 heap-layout locator. \
Make sure you are inside the vinyl group editor with the group ungrouped and run Decal Lab as Administrator if access is denied.",
            profile.label
        ));
    }

    let base = mem.base_address()?;

    let mut sig_hits = 0usize;
    let mut found_counts: Vec<u32> = Vec::new();
    let mut hit_notes: Vec<String> = Vec::new();

    for &(offset, size) in profile.scan_regions {
        let scan_start = base.saturating_add(offset);
        for hit_rel in mem.scan_block_all(scan_start, size, known_sig(profile)) {
            sig_hits += 1;
            let sig_addr = scan_start.saturating_add(hit_rel);
            let mod_off = sig_addr.saturating_sub(base);
            let root = mem.dereference_pointer(sig_addr.saturating_add(profile.livery_root_pointer_offset));
            if root == 0 {
                if hit_notes.len() < 4 {
                    hit_notes.push(format!("#{sig_hits}@+0x{mod_off:x}: root=0"));
                }
                continue;
            }
            let editor = mem.dereference_pointer(root.saturating_add(profile.editor_pointer_offset));
            if editor == 0 {
                if hit_notes.len() < 4 {
                    hit_notes.push(format!("#{sig_hits}@+0x{mod_off:x}: editor=0 (root=0x{root:x})"));
                }
                continue;
            }
            let livery = mem.dereference_pointer(editor.saturating_add(profile.livery_pointer_offset));
            if livery == 0 {
                if hit_notes.len() < 4 {
                    hit_notes.push(format!("#{sig_hits}@+0x{mod_off:x}: livery=0 (editor=0x{editor:x})"));
                }
                continue;
            }
            let group = mem.dereference_pointer(livery.saturating_add(profile.livery_group_offset));
            if group == 0 {
                if hit_notes.len() < 4 {
                    hit_notes.push(format!("#{sig_hits}@+0x{mod_off:x}: group=0 (livery=0x{livery:x})"));
                }
                continue;
            }
            let hdr = mem.read(group, GROUP_HEADER_READ_SIZE);
            if hdr.len() < GROUP_TABLE_CAPACITY_OFFSET + 8 {
                if hit_notes.len() < 4 {
                    hit_notes.push(format!("#{sig_hits}@+0x{mod_off:x}: hdr_len={} (group=0x{group:x})", hdr.len()));
                }
                continue;
            }
            let count_u16 = u16::from_le_bytes([hdr[GROUP_COUNT_OFFSET], hdr[GROUP_COUNT_OFFSET + 1]]) as u32;
            let table_begin = u64::from_le_bytes(hdr[GROUP_TABLE_BEGIN_OFFSET..GROUP_TABLE_BEGIN_OFFSET + 8].try_into().unwrap()) as usize;
            if table_begin != 0 {
                if layer_count == 0 || count_u16 == layer_count {
                    return Ok(LocatedLayerTable {
                        count_address: group.saturating_add(GROUP_COUNT_OFFSET),
                        table_address: table_begin,
                        group_address: group,
                        layer_count: count_u16,
                    });
                }
                if !found_counts.contains(&count_u16) {
                    found_counts.push(count_u16);
                }
            } else if hit_notes.len() < 4 {
                hit_notes.push(format!("#{sig_hits}@+0x{mod_off:x}: table_begin=0 (count={count_u16})"));
            }
        }
    }

    let detail = if sig_hits == 0 {
        "No matching signature was found in process memory.".to_string()
    } else if !found_counts.is_empty() {
        format!(
            "Found {sig_hits} signature hit(s) with layer count(s) {:?}, expected {layer_count}.",
            found_counts
        )
    } else if !hit_notes.is_empty() {
        format!(
            "Found {sig_hits} signature hit(s), but the pointer chain did not resolve ({}).",
            hit_notes.join("; ")
        )
    } else {
        format!("Found {sig_hits} signature hit(s), but the pointer chain did not resolve to an active layer table.")
    };

    Err(format!(
        "Could not locate {} layer table with {layer_count} layers in PID {pid}. {detail} \
Make sure you are inside the vinyl group editor with the group ungrouped and run Decal Lab as Administrator if access is denied.",
        profile.label
    ))
}

#[cfg(not(windows))]
pub fn locate_layer_table(_pid: u32, _game: &str, _layer_count: u32) -> Result<LocatedLayerTable, String> {
    Err("Memory scanning is only supported on Windows.".to_string())
}

fn known_sig(profile: &GameProfile) -> &'static [u8] {
    profile.signature_patterns.first().copied().unwrap_or(KNOWN_LIVERY_SIGNATURE)
}

#[cfg(windows)]
pub fn export_fh6_layer_table_to_json(
    pid: u32,
    game: &str,
    layer_count: u32,
    out_path: &std::path::Path,
) -> Result<usize, String> {
    use serde_json::json;

    if layer_count == 0 {
        return Err("Layer count must be greater than 0.".to_string());
    }
    let profile = get_profile(game)?;
    let located = locate_layer_table(pid, game, layer_count)?;
    let mem = ProcessMemory::open(pid, false)?;

    let mut shapes = Vec::with_capacity(layer_count as usize);
    for idx in 0..layer_count as usize {
        let Some(entry_addr) = idx.checked_mul(8).and_then(|off| located.table_address.checked_add(off)) else {
            continue;
        };
        let ptr = mem.dereference_pointer(entry_addr);
        if ptr == 0 {
            continue;
        }
        let raw = {
            let full = mem.read(ptr, FULL_LAYER_SIZE);
            if full.len() >= MIN_LAYER_DECODE_SIZE {
                full
            } else {
                mem.read(ptr, GROUPED_SAFE_LAYER_SIZE)
            }
        };
        let min_required = MIN_LAYER_DECODE_SIZE
            .max(profile.layer_position_offset + 8)
            .max(profile.layer_scale_offset + 8)
            .max(profile.layer_rotation_offset + 4)
            .max(profile.layer_color_offset + 4)
            .max(profile.layer_shape_id_offset + 2);
        if raw.len() < min_required {
            continue;
        }
        let px = f32::from_le_bytes(raw[profile.layer_position_offset..profile.layer_position_offset + 4].try_into().unwrap());
        let py = f32::from_le_bytes(raw[profile.layer_position_offset + 4..profile.layer_position_offset + 8].try_into().unwrap());
        let sx = f32::from_le_bytes(raw[profile.layer_scale_offset..profile.layer_scale_offset + 4].try_into().unwrap());
        let sy = f32::from_le_bytes(raw[profile.layer_scale_offset + 4..profile.layer_scale_offset + 8].try_into().unwrap());
        let rot = f32::from_le_bytes(raw[profile.layer_rotation_offset..profile.layer_rotation_offset + 4].try_into().unwrap());
        let c = &raw[profile.layer_color_offset..profile.layer_color_offset + 4];
        let shape_byte = raw[profile.layer_shape_id_offset] as u32;
        let shape_word = u16::from_le_bytes([raw[profile.layer_shape_id_offset], raw[profile.layer_shape_id_offset + 1]]) as u32;
        let type_code = TYPE_CODE_BASE + shape_byte;

        shapes.push(json!({
            "type": type_code,
            "shape_id_byte": shape_byte,
            "shape_id_word": shape_word,
            "data": [px, py, sx, sy, rot],
            "color": [c[0], c[1], c[2], c[3]],
        }));
    }

    let exported = shapes.len();
    let payload = json!({
        "format": "decal_lab_fh6_full_shape",
        "game": profile.key,
        "count": exported,
        "requested_count": layer_count,
        "group_address": format!("0x{:x}", located.group_address),
        "table_address": format!("0x{:x}", located.table_address),
        "shapes": shapes,
    });

    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed to serialize export JSON: {e}"))?;
    std::fs::write(out_path, text)
        .map_err(|e| format!("Failed to write export JSON '{}': {e}", out_path.display()))?;
    Ok(exported)
}

#[cfg(not(windows))]
pub fn export_fh6_layer_table_to_json(
    _pid: u32,
    _game: &str,
    _layer_count: u32,
    _out_path: &std::path::Path,
) -> Result<usize, String> {
    Err("Forza layer export is only supported on Windows.".to_string())
}

#[cfg(any(windows, test))]
#[derive(Clone, Debug)]
struct Fh6WriteShape {
    shape_word: u16,
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
    rotation: f32,
    skew: f32,
    color: [u8; 4],
    mask: bool,
}

#[cfg(any(windows, test))]
fn parse_fh6_write_shape(index: usize, shape: &serde_json::Value) -> Option<Fh6WriteShape> {
    let data = shape.get("data").and_then(serde_json::Value::as_array)?;
    if data.len() < 4 {
        return None;
    }
    let color_arr = shape.get("color").and_then(serde_json::Value::as_array);
    let color = match color_arr {
        Some(c) if c.len() >= 4 => [
            c[0].as_u64().unwrap_or(255).min(255) as u8,
            c[1].as_u64().unwrap_or(255).min(255) as u8,
            c[2].as_u64().unwrap_or(255).min(255) as u8,
            c[3].as_u64().unwrap_or(255).min(255) as u8,
        ],
        Some(c) if c.len() == 3 => [
            c[0].as_u64().unwrap_or(255).min(255) as u8,
            c[1].as_u64().unwrap_or(255).min(255) as u8,
            c[2].as_u64().unwrap_or(255).min(255) as u8,
            255,
        ],
        _ => [255, 255, 255, 255],
    };

    let mask = ["mask", "is_mask", "isMask"]
        .iter()
        .find_map(|k| shape.get(*k).and_then(serde_json::Value::as_bool))
        .unwrap_or_else(|| {
            data.get(6)
                .and_then(serde_json::Value::as_f64)
                .map(|v| (v as i64) != 0)
                .unwrap_or(false)
        });

    let has_explicit_word = [
        "shape_word",
        "shapeWord",
        "type_word",
        "typeWord",
        "shape_id_word",
        "shape_id_byte",
        "font_shape",
        "fontShape",
    ]
    .iter()
    .any(|k| shape.get(*k).is_some());

    let shape_type = shape.get("type").and_then(serde_json::Value::as_u64).unwrap_or(1) as u32;

    if !has_explicit_word
        && matches!(
            shape_type,
            1 | 2 | 4 | 8 | 16 | 32 | 64 | 65 | 66 | 67 | 68 | 69
        )
    {
        if color[3] == 0 {
            return None;
        }
        let x = data.first().and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
        let y = data.get(1).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
        let w = data.get(2).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
        let h = data.get(3).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
        let mut rot = data.get(4).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
        let skew = data.get(5).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;

        let (shape_word, div_x, div_y): (u16, f32, f32) = match shape_type {
            1 | 2 => {
                if shape_type != 2 {
                    rot = 0.0;
                }
                (0x0065, 127.0, 127.0)
            }
            4 => (0x0067, 127.0, 110.0),
            32 => (0x006D, 127.0, 63.5),
            64 => (0x0068, 128.5, 128.5),
            65 => (0x0082, 128.5, 128.5),
            66 => (0x008A, 128.5, 128.5),
            67 => (0x0081, 128.5, 128.5),
            68 => (0x00E4, 128.4, 128.4),
            69 => (0x00D5, 128.5, 128.5),
            8 | 16 => {
                if shape_type != 16 {
                    rot = 0.0;
                }
                (0x0066, 63.0, 63.0)
            }
            _ => (0x0066, 63.0, 63.0),
        };
        return Some(Fh6WriteShape {
            shape_word,
            x,
            y: -y,
            sx: w / div_x,
            sy: h / div_y,
            rotation: (360.0 - rot).rem_euclid(360.0),
            skew,
            color,
            mask,
        });
    }

    // Transparent canvas sentinel at index 0
    if index == 0 && color[3] == 0 {
        let x = data.first().and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        let y = data.get(1).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        let w = data.get(2).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        let h = data.get(3).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        if x == 0.0 && y == 0.0 && w > 0.0 && h > 0.0 {
            return None;
        }
    }

    let shape_word = shape
        .get("shape_id_word")
        .or_else(|| shape.get("shape_word"))
        .or_else(|| shape.get("shapeWord"))
        .or_else(|| shape.get("type_word"))
        .or_else(|| shape.get("typeWord"))
        .and_then(serde_json::Value::as_u64)
        .map(|w| w as u16)
        .or_else(|| {
            shape
                .get("shape_id_byte")
                .and_then(serde_json::Value::as_u64)
                .map(|b| (b & 0xFF) as u16)
        })
        .unwrap_or_else(|| shape_type.saturating_sub(TYPE_CODE_BASE) as u16);

    if shape_word == 0 {
        return None;
    }

    Some(Fh6WriteShape {
        shape_word,
        x: data.first().and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
        y: data.get(1).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
        sx: data.get(2).and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32,
        sy: data.get(3).and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32,
        rotation: data.get(4).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
        skew: data.get(5).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
        color,
        mask,
    })
}

#[cfg(windows)]
pub fn import_json_into_fh6_layer_table(
    pid: u32,
    game: &str,
    layer_count: u32,
    json_path: &std::path::Path,
    manual_count_addr: Option<usize>,
    manual_table_addr: Option<usize>,
) -> Result<usize, String> {
    let profile = get_profile(game)?;
    let raw_json = std::fs::read_to_string(json_path)
        .map_err(|e| format!("Failed to read JSON '{}': {e}", json_path.display()))?;
    let val: serde_json::Value = serde_json::from_str(&raw_json)
        .map_err(|e| format!("Invalid geometry JSON '{}': {e}", json_path.display()))?;
    let shapes = val
        .get("shapes")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "JSON file does not contain a 'shapes' array.".to_string())?;

    let prepared: Vec<Fh6WriteShape> = shapes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| parse_fh6_write_shape(i, s))
        .collect();
    if prepared.is_empty() {
        return Err("JSON contains no valid FH6-compatible shapes to import.".to_string());
    }

    let table_addr = match manual_table_addr {
        Some(a) => a,
        None => locate_layer_table(pid, game, layer_count)?.table_address,
    };
    let _count_addr = manual_count_addr;

    let mem = ProcessMemory::open(pid, true)?;
    let write_count = prepared.len().min(layer_count as usize);

    for (idx, item) in prepared.iter().take(write_count).enumerate() {
        let Some(entry_addr) = idx.checked_mul(8).and_then(|off| table_addr.checked_add(off)) else {
            continue;
        };
        let ptr = mem.dereference_pointer(entry_addr);
        if ptr == 0 {
            continue;
        }

        let mut pos_bytes = [0u8; 8];
        pos_bytes[0..4].copy_from_slice(&item.x.to_le_bytes());
        pos_bytes[4..8].copy_from_slice(&item.y.to_le_bytes());
        mem.write(ptr.saturating_add(profile.layer_position_offset), &pos_bytes)?;

        let mut scale_bytes = [0u8; 8];
        scale_bytes[0..4].copy_from_slice(&item.sx.to_le_bytes());
        scale_bytes[4..8].copy_from_slice(&item.sy.to_le_bytes());
        mem.write(ptr.saturating_add(profile.layer_scale_offset), &scale_bytes)?;

        mem.write(ptr.saturating_add(profile.layer_rotation_offset), &item.rotation.to_le_bytes())?;
        mem.write(ptr.saturating_add(profile.layer_skew_offset), &item.skew.to_le_bytes())?;
        mem.write(ptr.saturating_add(profile.layer_color_offset), &item.color)?;
        mem.write(ptr.saturating_add(profile.layer_mask_offset), &[if item.mask { 1 } else { 0 }])?;
        mem.write(ptr.saturating_add(profile.layer_shape_id_offset), &item.shape_word.to_le_bytes())?;
    }

    // Clear any remaining unused template layers so old shapes don't bleed through
    let mut zero_pos = [0u8; 8];
    zero_pos[0..4].copy_from_slice(&0.0f32.to_le_bytes());
    zero_pos[4..8].copy_from_slice(&0.0f32.to_le_bytes());
    let mut min_scale = [0u8; 8];
    min_scale[0..4].copy_from_slice(&0.001f32.to_le_bytes());
    min_scale[4..8].copy_from_slice(&0.001f32.to_le_bytes());
    for idx in write_count..(layer_count as usize) {
        let Some(entry_addr) = idx.checked_mul(8).and_then(|off| table_addr.checked_add(off)) else {
            continue;
        };
        let ptr = mem.dereference_pointer(entry_addr);
        if ptr == 0 {
            continue;
        }
        let _ = mem.write(ptr.saturating_add(profile.layer_position_offset), &zero_pos);
        let _ = mem.write(ptr.saturating_add(profile.layer_scale_offset), &min_scale);
        let _ = mem.write(ptr.saturating_add(profile.layer_rotation_offset), &0.0f32.to_le_bytes());
        let _ = mem.write(ptr.saturating_add(profile.layer_skew_offset), &0.0f32.to_le_bytes());
        let _ = mem.write(ptr.saturating_add(profile.layer_color_offset), &[0, 0, 0, 0]);
        let _ = mem.write(ptr.saturating_add(profile.layer_mask_offset), &[0]);
    }

    Ok(write_count)
}

#[cfg(not(windows))]
pub fn import_json_into_fh6_layer_table(
    _pid: u32,
    _game: &str,
    _layer_count: u32,
    _json_path: &std::path::Path,
    _manual_count_addr: Option<usize>,
    _manual_table_addr: Option<usize>,
) -> Result<usize, String> {
    Err("Forza layer import is only supported on Windows.".to_string())
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320u32;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Write a standard uncompressed (STORE) ZIP archive with pure Rust (zero external zip crate).
pub fn write_simple_zip(out_path: &std::path::Path, entries: &[(&str, &[u8])]) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    if entries.len() > u16::MAX as usize {
        return Err(format!("Too many zip entries ({})", entries.len()));
    }
    let mut buf: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        if name_bytes.len() > u16::MAX as usize {
            return Err(format!("Zip entry name too long: {}", name_bytes.len()));
        }
        let size = u32::try_from(data.len())
            .map_err(|_| format!("Zip entry '{}' exceeds 4 GiB ZIP32 limit", name))?;
        let offset = u32::try_from(buf.len())
            .map_err(|_| "Zip archive exceeds 4 GiB ZIP32 limit".to_string())?;
        let crc = crc32_ieee(data);

        // Local file header
        buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes()); // version needed
        buf.extend_from_slice(&0u16.to_le_bytes());  // flags
        buf.extend_from_slice(&0u16.to_le_bytes());  // compression = STORE
        buf.extend_from_slice(&0u16.to_le_bytes());  // mod time
        buf.extend_from_slice(&0u16.to_le_bytes());  // mod date
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());  // extra len
        buf.extend_from_slice(name_bytes);
        buf.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes());  // flags
        central.extend_from_slice(&0u16.to_le_bytes());  // method = STORE
        central.extend_from_slice(&0u16.to_le_bytes());  // mod time
        central.extend_from_slice(&0u16.to_le_bytes());  // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());  // extra len
        central.extend_from_slice(&0u16.to_le_bytes());  // comment len
        central.extend_from_slice(&0u16.to_le_bytes());  // disk number
        central.extend_from_slice(&0u16.to_le_bytes());  // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes());  // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = buf.len() as u32;
    let cd_size = central.len() as u32;
    buf.extend_from_slice(&central);

    // End of central directory
    buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // disk
    buf.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_offset.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // comment len

    std::fs::write(out_path, buf)
        .map_err(|e| format!("Failed to write zip '{}': {e}", out_path.display()))
}
