//! Dynamic OpenCL GPU enumeration and env override helpers (parity with `src/gpu_devices.py`).

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct GpuDevice {
    pub key: String,
    pub name: String,
    pub board_name: String,
    pub vendor: String,
    pub vendor_kind: String,
    pub platform_name: String,
    pub platform_index: usize,
    pub device_index: usize,
    pub memory_mb: u64,
    pub compute_units: u32,
    pub is_discrete: bool,
    pub occurrence: usize,
}

impl GpuDevice {
    pub fn display_name(&self) -> &str {
        if !self.board_name.is_empty() {
            &self.board_name
        } else if !self.name.is_empty() {
            &self.name
        } else {
            "Unknown device"
        }
    }

    pub fn label(&self) -> String {
        let mut details = Vec::new();
        if self.memory_mb > 0 {
            let gb = self.memory_mb as f64 / 1024.0;
            if (gb - gb.round()).abs() < 0.05 {
                details.push(format!("{:.0} GB", gb));
            } else {
                details.push(format!("{:.1} GB", gb));
            }
        }
        if self.compute_units > 0 {
            details.push(format!("{} CU", self.compute_units));
        }
        let mut label = self.display_name().to_string();
        if !details.is_empty() {
            label.push_str(&format!(" ({})", details.join(", ")));
        }
        if self.occurrence > 0 {
            label.push_str(&format!(" #{}", self.occurrence + 1));
        }
        label
    }

    pub fn can_be_forced(&self) -> bool {
        matches!(self.vendor_kind.as_str(), "amd" | "nvidia")
    }

    pub fn to_json_value(&self) -> Value {
        json!({
            "key": self.key,
            "label": self.label(),
            "display_name": self.display_name(),
            "vendor": self.vendor,
            "vendor_kind": self.vendor_kind,
            "memory_mb": self.memory_mb,
            "compute_units": self.compute_units,
            "is_discrete": self.is_discrete,
            "can_be_forced": self.can_be_forced(),
        })
    }
}

pub fn vendor_kind(vendor: &str, name: &str) -> &'static str {
    let text = format!("{vendor} {name}").to_ascii_lowercase();
    if text.contains("nvidia") {
        "nvidia"
    } else if text.contains("advanced micro devices")
        || text.contains("amd")
        || text.contains("ati technologies")
    {
        "amd"
    } else if text.contains("intel") {
        "intel"
    } else {
        "other"
    }
}

fn ordinal_env_var(vk: &str) -> Option<&'static str> {
    match vk {
        "amd" => Some("GPU_DEVICE_ORDINAL"),
        "nvidia" => Some("CUDA_VISIBLE_DEVICES"),
        _ => None,
    }
}

fn hide_env_value(vk: &str) -> Option<&'static str> {
    match vk {
        "amd" => Some("9999"),
        "nvidia" => Some("-1"),
        _ => None,
    }
}

pub fn find_device<'a>(key: &str, devices: &'a [GpuDevice]) -> Option<&'a GpuDevice> {
    if key.is_empty() {
        return None;
    }
    devices.iter().find(|d| d.key == key)
}

pub fn device_env_overrides(
    device: Option<&GpuDevice>,
    devices: &[GpuDevice],
) -> HashMap<String, String> {
    let Some(device) = device else {
        return HashMap::new();
    };
    let Some(var) = ordinal_env_var(&device.vendor_kind) else {
        return HashMap::new();
    };
    let mut overrides = HashMap::new();
    overrides.insert(var.to_string(), device.device_index.to_string());
    for other in devices {
        if other.vendor_kind == device.vendor_kind {
            continue;
        }
        if let (Some(hide_var), Some(hide_val)) = (
            ordinal_env_var(&other.vendor_kind),
            hide_env_value(&other.vendor_kind),
        ) {
            overrides
                .entry(hide_var.to_string())
                .or_insert_with(|| hide_val.to_string());
        }
    }
    overrides
}

static GPU_CACHE: OnceLock<Mutex<Option<Vec<GpuDevice>>>> = OnceLock::new();

pub fn list_gpu_devices(refresh: bool) -> Vec<GpuDevice> {
    let cache = GPU_CACHE.get_or_init(|| Mutex::new(None));
    if !refresh {
        if let Ok(guard) = cache.lock() {
            if let Some(list) = guard.as_ref() {
                return list.clone();
            }
        }
    }
    let devices = enumerate_devices();
    if let Ok(mut guard) = cache.lock() {
        *guard = Some(devices.clone());
    }
    devices
}

#[cfg(windows)]
fn enumerate_devices() -> Vec<GpuDevice> {
    use std::collections::HashSet;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    const CL_SUCCESS: i32 = 0;
    const CL_DEVICE_TYPE_GPU: u64 = 1 << 2;
    const CL_DEVICE_TYPE_ALL: u64 = 0xFFFF_FFFF;

    const CL_PLATFORM_NAME: u32 = 0x0902;
    const CL_PLATFORM_VENDOR: u32 = 0x0903;

    const CL_DEVICE_TYPE: u32 = 0x1000;
    const CL_DEVICE_MAX_COMPUTE_UNITS: u32 = 0x1002;
    const CL_DEVICE_GLOBAL_MEM_SIZE: u32 = 0x101F;
    const CL_DEVICE_NAME: u32 = 0x102B;
    const CL_DEVICE_VENDOR: u32 = 0x102C;
    const CL_DEVICE_HOST_UNIFIED_MEMORY: u32 = 0x1035;
    const CL_DEVICE_BOARD_NAME_AMD: u32 = 0x4038;

    type FnGetPlatformIDs = unsafe extern "system" fn(u32, *mut *mut c_void, *mut u32) -> i32;
    type FnGetPlatformInfo =
        unsafe extern "system" fn(*mut c_void, u32, usize, *mut c_void, *mut usize) -> i32;
    type FnGetDeviceIDs =
        unsafe extern "system" fn(*mut c_void, u64, u32, *mut *mut c_void, *mut u32) -> i32;
    type FnGetDeviceInfo =
        unsafe extern "system" fn(*mut c_void, u32, usize, *mut c_void, *mut usize) -> i32;

    unsafe fn info_text(
        query: unsafe extern "system" fn(*mut c_void, u32, usize, *mut c_void, *mut usize) -> i32,
        handle: *mut c_void,
        param: u32,
    ) -> String {
        let mut size = 0usize;
        if query(handle, param, 0, std::ptr::null_mut(), &mut size) != CL_SUCCESS || size == 0 {
            return String::new();
        }
        let mut buf = vec![0u8; size];
        if query(
            handle,
            param,
            size,
            buf.as_mut_ptr() as *mut c_void,
            std::ptr::null_mut(),
        ) != CL_SUCCESS
        {
            return String::new();
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).trim().to_string()
    }

    unsafe {
        let lib = LoadLibraryA(b"OpenCL.dll\0".as_ptr());
        if lib.is_null() {
            return Vec::new();
        }

        let p_get_platforms = GetProcAddress(lib, b"clGetPlatformIDs\0".as_ptr());
        let p_get_platform_info = GetProcAddress(lib, b"clGetPlatformInfo\0".as_ptr());
        let p_get_devices = GetProcAddress(lib, b"clGetDeviceIDs\0".as_ptr());
        let p_get_device_info = GetProcAddress(lib, b"clGetDeviceInfo\0".as_ptr());

        let (Some(p_get_platforms), Some(p_get_platform_info), Some(p_get_devices), Some(p_get_device_info)) =
            (p_get_platforms, p_get_platform_info, p_get_devices, p_get_device_info)
        else {
            FreeLibrary(lib);
            return Vec::new();
        };

        let cl_get_platform_ids: FnGetPlatformIDs = std::mem::transmute(p_get_platforms);
        let cl_get_platform_info: FnGetPlatformInfo = std::mem::transmute(p_get_platform_info);
        let cl_get_device_ids: FnGetDeviceIDs = std::mem::transmute(p_get_devices);
        let cl_get_device_info: FnGetDeviceInfo = std::mem::transmute(p_get_device_info);

        let mut platform_count = 0u32;
        if cl_get_platform_ids(0, std::ptr::null_mut(), &mut platform_count) != CL_SUCCESS
            || platform_count == 0
        {
            FreeLibrary(lib);
            return Vec::new();
        }
        let mut platforms = vec![std::ptr::null_mut::<c_void>(); platform_count as usize];
        if cl_get_platform_ids(platform_count, platforms.as_mut_ptr(), std::ptr::null_mut())
            != CL_SUCCESS
        {
            FreeLibrary(lib);
            return Vec::new();
        }

        let mut devices = Vec::new();
        let mut seen: HashSet<(usize, usize, String, String, String, u64, u32)> = HashSet::new();
        let mut name_counts: HashMap<(String, u64, u32), usize> = HashMap::new();

        for (platform_index, &platform) in platforms.iter().enumerate() {
            let platform_name = info_text(cl_get_platform_info, platform, CL_PLATFORM_NAME);
            let platform_vendor = info_text(cl_get_platform_info, platform, CL_PLATFORM_VENDOR);

            let mut device_count = 0u32;
            if cl_get_device_ids(
                platform,
                CL_DEVICE_TYPE_ALL,
                0,
                std::ptr::null_mut(),
                &mut device_count,
            ) != CL_SUCCESS
                || device_count == 0
            {
                continue;
            }
            let mut handles = vec![std::ptr::null_mut::<c_void>(); device_count as usize];
            if cl_get_device_ids(
                platform,
                CL_DEVICE_TYPE_ALL,
                device_count,
                handles.as_mut_ptr(),
                std::ptr::null_mut(),
            ) != CL_SUCCESS
            {
                continue;
            }

            for (device_index, &device) in handles.iter().enumerate() {
                let mut dev_type = 0u64;
                if cl_get_device_info(
                    device,
                    CL_DEVICE_TYPE,
                    std::mem::size_of::<u64>(),
                    &mut dev_type as *mut _ as *mut c_void,
                    std::ptr::null_mut(),
                ) != CL_SUCCESS
                    || (dev_type & CL_DEVICE_TYPE_GPU) == 0
                {
                    continue;
                }

                let name = info_text(cl_get_device_info, device, CL_DEVICE_NAME);
                let dev_vendor = info_text(cl_get_device_info, device, CL_DEVICE_VENDOR);
                let vendor = if dev_vendor.is_empty() {
                    platform_vendor.clone()
                } else {
                    dev_vendor
                };
                let board_name = info_text(cl_get_device_info, device, CL_DEVICE_BOARD_NAME_AMD);

                let mut global_mem = 0u64;
                let _ = cl_get_device_info(
                    device,
                    CL_DEVICE_GLOBAL_MEM_SIZE,
                    std::mem::size_of::<u64>(),
                    &mut global_mem as *mut _ as *mut c_void,
                    std::ptr::null_mut(),
                );
                let memory_mb = global_mem / (1024 * 1024);

                let mut compute_units = 0u32;
                let _ = cl_get_device_info(
                    device,
                    CL_DEVICE_MAX_COMPUTE_UNITS,
                    std::mem::size_of::<u32>(),
                    &mut compute_units as *mut _ as *mut c_void,
                    std::ptr::null_mut(),
                );

                let mut unified = 0u32;
                let _ = cl_get_device_info(
                    device,
                    CL_DEVICE_HOST_UNIFIED_MEMORY,
                    std::mem::size_of::<u32>(),
                    &mut unified as *mut _ as *mut c_void,
                    std::ptr::null_mut(),
                );

                let fingerprint = (
                    platform_index,
                    device_index,
                    name.clone(),
                    board_name.clone(),
                    vendor.clone(),
                    memory_mb,
                    compute_units,
                );
                if !seen.insert(fingerprint) {
                    continue;
                }

                let display = if !board_name.is_empty() {
                    board_name.clone()
                } else if !name.is_empty() {
                    name.clone()
                } else {
                    "gpu".to_string()
                };
                let label_base = (display.clone(), memory_mb, compute_units);
                let occurrence = *name_counts.get(&label_base).unwrap_or(&0);
                name_counts.insert(label_base, occurrence + 1);
                let vk = vendor_kind(&vendor, &name).to_string();

                devices.push(GpuDevice {
                    key: format!("{vk}|{display}|{memory_mb}|{compute_units}|{occurrence}"),
                    name,
                    board_name,
                    vendor,
                    vendor_kind: vk,
                    platform_name: platform_name.clone(),
                    platform_index,
                    device_index,
                    memory_mb,
                    compute_units,
                    is_discrete: unified == 0,
                    occurrence,
                });
            }
        }

        FreeLibrary(lib);
        devices
    }
}

#[cfg(not(windows))]
fn enumerate_devices() -> Vec<GpuDevice> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_gpu(vk: &str, name: &str, idx: usize, mem_mb: u64, cu: u32, occ: usize) -> GpuDevice {
        GpuDevice {
            key: format!("{vk}|{name}|{mem_mb}|{cu}|{occ}"),
            name: name.to_string(),
            board_name: String::new(),
            vendor: vk.to_string(),
            vendor_kind: vk.to_string(),
            platform_name: "OpenCL".to_string(),
            platform_index: 0,
            device_index: idx,
            memory_mb: mem_mb,
            compute_units: cu,
            is_discrete: true,
            occurrence: occ,
        }
    }

    #[test]
    fn formats_label_and_classifies_vendor() {
        assert_eq!(vendor_kind("NVIDIA Corporation", "RTX 4080"), "nvidia");
        assert_eq!(vendor_kind("Advanced Micro Devices, Inc.", "gfx1201"), "amd");
        assert_eq!(vendor_kind("Intel(R) Corporation", "Arc A770"), "intel");
        assert_eq!(vendor_kind("Other", "Unknown"), "other");

        let g1 = sample_gpu("nvidia", "RTX 4080", 0, 16384, 76, 0);
        assert_eq!(g1.label(), "RTX 4080 (16 GB, 76 CU)");
        let g2 = sample_gpu("nvidia", "RTX 4080", 1, 16384, 76, 1);
        assert_eq!(g2.label(), "RTX 4080 (16 GB, 76 CU) #2");
    }

    #[test]
    fn builds_multi_gpu_env_overrides() {
        let amd = sample_gpu("amd", "RX 9070 XT", 0, 16384, 64, 0);
        let nv = sample_gpu("nvidia", "RTX 4080", 1, 16384, 76, 0);
        let intel = sample_gpu("intel", "Arc A770", 0, 16384, 32, 0);
        let all = vec![amd.clone(), nv.clone(), intel.clone()];

        let ov_amd = device_env_overrides(Some(&amd), &all);
        assert_eq!(ov_amd.get("GPU_DEVICE_ORDINAL").map(String::as_str), Some("0"));
        assert_eq!(ov_amd.get("CUDA_VISIBLE_DEVICES").map(String::as_str), Some("-1"));

        let ov_nv = device_env_overrides(Some(&nv), &all);
        assert_eq!(ov_nv.get("CUDA_VISIBLE_DEVICES").map(String::as_str), Some("1"));
        assert_eq!(ov_nv.get("GPU_DEVICE_ORDINAL").map(String::as_str), Some("9999"));

        assert!(device_env_overrides(Some(&intel), &all).is_empty());
        assert!(device_env_overrides(None, &all).is_empty());
    }
}
