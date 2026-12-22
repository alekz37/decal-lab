#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

pub type CUresult = c_int;
pub type CUdevice = c_int;
pub type CUdeviceptr = u64;
pub type CUcontext = *mut c_void;
pub type CUstream = *mut c_void;
pub type CUevent = *mut c_void;
pub type CUmodule = *mut c_void;
pub type CUfunction = *mut c_void;
pub type nvrtcResult = c_int;
pub type nvrtcProgram = *mut c_void;

pub const CUDA_SUCCESS: CUresult = 0;
pub const NVRTC_SUCCESS: nvrtcResult = 0;

pub const CU_DEVICE_ATTRIBUTE_MAX_THREADS_PER_BLOCK: c_int = 1;
pub const CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT: c_int = 16;
pub const CU_DEVICE_ATTRIBUTE_INTEGRATED: c_int = 18;
pub const CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR: c_int = 75;
pub const CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR: c_int = 76;

pub const CU_STREAM_NON_BLOCKING: c_uint = 1;
pub const CU_EVENT_DISABLE_TIMING: c_uint = 2;

const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const c_char) -> *mut c_void;
    fn LoadLibraryExA(lpLibFileName: *const c_char, hFile: *mut c_void, dwFlags: u32) -> *mut c_void;
    fn SetDllDirectoryA(lpPathName: *const c_char) -> c_int;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
}

// Driver API function pointers
type FnCuInit = unsafe extern "system" fn(c_uint) -> CUresult;
type FnCuDriverGetVersion = unsafe extern "system" fn(*mut c_int) -> CUresult;
type FnCuDeviceGetCount = unsafe extern "system" fn(*mut c_int) -> CUresult;
type FnCuDeviceGet = unsafe extern "system" fn(*mut CUdevice, c_int) -> CUresult;
type FnCuDeviceGetName = unsafe extern "system" fn(*mut c_char, c_int, CUdevice) -> CUresult;
type FnCuDeviceTotalMemV2 = unsafe extern "system" fn(*mut usize, CUdevice) -> CUresult;
type FnCuDeviceGetAttribute = unsafe extern "system" fn(*mut c_int, c_int, CUdevice) -> CUresult;
type FnCuCtxCreateV2 = unsafe extern "system" fn(*mut CUcontext, c_uint, CUdevice) -> CUresult;
type FnCuCtxDestroyV2 = unsafe extern "system" fn(CUcontext) -> CUresult;
type FnCuCtxSetCurrent = unsafe extern "system" fn(CUcontext) -> CUresult;
type FnCuCtxSynchronize = unsafe extern "system" fn() -> CUresult;
type FnCuStreamCreate = unsafe extern "system" fn(*mut CUstream, c_uint) -> CUresult;
type FnCuStreamDestroyV2 = unsafe extern "system" fn(CUstream) -> CUresult;
type FnCuStreamSynchronize = unsafe extern "system" fn(CUstream) -> CUresult;
type FnCuEventCreate = unsafe extern "system" fn(*mut CUevent, c_uint) -> CUresult;
type FnCuEventDestroyV2 = unsafe extern "system" fn(CUevent) -> CUresult;
type FnCuEventRecord = unsafe extern "system" fn(CUevent, CUstream) -> CUresult;
type FnCuEventQuery = unsafe extern "system" fn(CUevent) -> CUresult;
type FnCuEventSynchronize = unsafe extern "system" fn(CUevent) -> CUresult;
type FnCuMemAllocV2 = unsafe extern "system" fn(*mut CUdeviceptr, usize) -> CUresult;
type FnCuMemFreeV2 = unsafe extern "system" fn(CUdeviceptr) -> CUresult;
type FnCuMemcpyHtoDV2 = unsafe extern "system" fn(CUdeviceptr, *const c_void, usize) -> CUresult;
type FnCuMemcpyDtoHV2 = unsafe extern "system" fn(*mut c_void, CUdeviceptr, usize) -> CUresult;
type FnCuMemcpyHtoDAsyncV2 =
    unsafe extern "system" fn(CUdeviceptr, *const c_void, usize, CUstream) -> CUresult;
type FnCuMemcpyDtoHAsyncV2 =
    unsafe extern "system" fn(*mut c_void, CUdeviceptr, usize, CUstream) -> CUresult;
type FnCuModuleLoadDataEx = unsafe extern "system" fn(
    *mut CUmodule,
    *const c_void,
    c_uint,
    *mut c_int,
    *mut *mut c_void,
) -> CUresult;
type FnCuModuleUnload = unsafe extern "system" fn(CUmodule) -> CUresult;
type FnCuModuleGetFunction =
    unsafe extern "system" fn(*mut CUfunction, CUmodule, *const c_char) -> CUresult;
type FnCuLaunchKernel = unsafe extern "system" fn(
    CUfunction,
    c_uint,
    c_uint,
    c_uint,
    c_uint,
    c_uint,
    c_uint,
    c_uint,
    CUstream,
    *mut *mut c_void,
    *mut *mut c_void,
) -> CUresult;

// NVRTC function pointers (C calling convention on Windows x64 == system)
type FnNvrtcCreateProgram = unsafe extern "system" fn(
    *mut nvrtcProgram,
    *const c_char,
    *const c_char,
    c_int,
    *const *const c_char,
    *const *const c_char,
) -> nvrtcResult;
type FnNvrtcDestroyProgram = unsafe extern "system" fn(*mut nvrtcProgram) -> nvrtcResult;
type FnNvrtcCompileProgram =
    unsafe extern "system" fn(nvrtcProgram, c_int, *const *const c_char) -> nvrtcResult;
type FnNvrtcGetProgramLogSize = unsafe extern "system" fn(nvrtcProgram, *mut usize) -> nvrtcResult;
type FnNvrtcGetProgramLog = unsafe extern "system" fn(nvrtcProgram, *mut c_char) -> nvrtcResult;
type FnNvrtcGetPTXSize = unsafe extern "system" fn(nvrtcProgram, *mut usize) -> nvrtcResult;
type FnNvrtcGetPTX = unsafe extern "system" fn(nvrtcProgram, *mut c_char) -> nvrtcResult;
type FnNvrtcGetCUBINSize = unsafe extern "system" fn(nvrtcProgram, *mut usize) -> nvrtcResult;
type FnNvrtcGetCUBIN = unsafe extern "system" fn(nvrtcProgram, *mut c_char) -> nvrtcResult;

pub struct CudaApi {
    cuInit: FnCuInit,
    cuDriverGetVersion: FnCuDriverGetVersion,
    cuDeviceGetCount: FnCuDeviceGetCount,
    cuDeviceGet: FnCuDeviceGet,
    cuDeviceGetName: FnCuDeviceGetName,
    cuDeviceTotalMem_v2: FnCuDeviceTotalMemV2,
    cuDeviceGetAttribute: FnCuDeviceGetAttribute,
    cuCtxCreate_v2: FnCuCtxCreateV2,
    cuCtxDestroy_v2: FnCuCtxDestroyV2,
    cuCtxSetCurrent: FnCuCtxSetCurrent,
    cuCtxSynchronize: FnCuCtxSynchronize,
    cuStreamCreate: FnCuStreamCreate,
    cuStreamDestroy_v2: FnCuStreamDestroyV2,
    cuStreamSynchronize: FnCuStreamSynchronize,
    cuEventCreate: FnCuEventCreate,
    cuEventDestroy_v2: FnCuEventDestroyV2,
    cuEventRecord: FnCuEventRecord,
    cuEventQuery: FnCuEventQuery,
    cuEventSynchronize: FnCuEventSynchronize,
    cuMemAlloc_v2: FnCuMemAllocV2,
    cuMemFree_v2: FnCuMemFreeV2,
    cuMemcpyHtoD_v2: FnCuMemcpyHtoDV2,
    cuMemcpyDtoH_v2: FnCuMemcpyDtoHV2,
    cuMemcpyHtoDAsync_v2: FnCuMemcpyHtoDAsyncV2,
    cuMemcpyDtoHAsync_v2: FnCuMemcpyDtoHAsyncV2,
    cuModuleLoadDataEx: FnCuModuleLoadDataEx,
    cuModuleUnload: FnCuModuleUnload,
    cuModuleGetFunction: FnCuModuleGetFunction,
    cuLaunchKernel: FnCuLaunchKernel,
    nvrtcCreateProgram: FnNvrtcCreateProgram,
    nvrtcDestroyProgram: FnNvrtcDestroyProgram,
    nvrtcCompileProgram: FnNvrtcCompileProgram,
    nvrtcGetProgramLogSize: FnNvrtcGetProgramLogSize,
    nvrtcGetProgramLog: FnNvrtcGetProgramLog,
    nvrtcGetPTXSize: FnNvrtcGetPTXSize,
    nvrtcGetPTX: FnNvrtcGetPTX,
    nvrtcGetCUBINSize: Option<FnNvrtcGetCUBINSize>,
    nvrtcGetCUBIN: Option<FnNvrtcGetCUBIN>,
}

unsafe fn load_sym<T>(module: *mut c_void, name: &str) -> Result<T, String> {
    let cname = CString::new(name).map_err(|_| format!("symbol name contains NUL byte: {name}"))?;
    let ptr = GetProcAddress(module, cname.as_ptr());
    if ptr.is_null() {
        return Err(format!("missing symbol {name}"));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

unsafe fn load_opt_sym<T>(module: *mut c_void, name: &str) -> Option<T> {
    let cname = CString::new(name).ok()?;
    let ptr = GetProcAddress(module, cname.as_ptr());
    if ptr.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&ptr))
    }
}

fn find_nvrtc_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut matches: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        let lc = n.to_ascii_lowercase();
                        lc.starts_with("nvrtc64_") && lc.ends_with(".dll")
                    })
                    .unwrap_or(false)
        })
        .collect();
    matches.sort();
    matches.pop()
}

fn load_nvrtc_library() -> Result<(*mut c_void, String), String> {
    let bare_candidates = [
        "nvrtc64_130_0.dll",
        "nvrtc64_120_0.dll",
        "nvrtc64_112_0.dll",
    ];
    for name in bare_candidates {
        let Ok(cname) = CString::new(name) else { continue; };
        let h = unsafe { LoadLibraryA(cname.as_ptr()) };
        if !h.is_null() {
            return Ok((h, name.to_string()));
        }
    }

    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(cuda_path) = std::env::var("CUDA_PATH") {
        let base = PathBuf::from(cuda_path);
        search_dirs.push(base.join("bin").join("x64"));
        search_dirs.push(base.join("bin"));
    }

    let toolkit_root = Path::new(r"C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA");
    if let Ok(entries) = std::fs::read_dir(toolkit_root) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with('v') || n.starts_with('V'))
                        .unwrap_or(false)
            })
            .collect();
        let parse_ver = |p: &Path| -> Vec<u32> {
            p.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .trim_start_matches(['v', 'V'])
                .split('.')
                .filter_map(|s| s.parse::<u32>().ok())
                .collect()
        };
        versions.sort_by(|a, b| parse_ver(b).cmp(&parse_ver(a)));
        for vdir in versions {
            search_dirs.push(vdir.join("bin").join("x64"));
            search_dirs.push(vdir.join("bin"));
        }
    }

    for dir in search_dirs {
        if let Some(dll_path) = find_nvrtc_in_dir(&dir) {
            let dir_str = dir.to_string_lossy().to_string();
            let set_dll_dir = if let Ok(cdir) = CString::new(dir_str.as_str()) {
                unsafe { SetDllDirectoryA(cdir.as_ptr()) != 0 }
            } else {
                false
            };
            // Preload sibling nvrtc-builtins64_*.dll so NVRTC can locate it at compile time.
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let p = entry.path();
                    let is_builtin = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| {
                            let lc = n.to_ascii_lowercase();
                            lc.starts_with("nvrtc-builtins64_") && lc.ends_with(".dll")
                        })
                        .unwrap_or(false);
                    if is_builtin {
                        if let Ok(bp) = CString::new(p.to_string_lossy().as_bytes()) {
                            unsafe {
                                let _ = LoadLibraryExA(
                                    bp.as_ptr(),
                                    ptr::null_mut(),
                                    LOAD_WITH_ALTERED_SEARCH_PATH,
                                );
                            }
                        }
                    }
                }
            }
            let path_str = dll_path.to_string_lossy().to_string();
            let loaded = if let Ok(cpath) = CString::new(path_str.as_str()) {
                unsafe {
                    LoadLibraryExA(cpath.as_ptr(), ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH)
                }
            } else {
                ptr::null_mut()
            };
            if set_dll_dir {
                unsafe {
                    let _ = SetDllDirectoryA(ptr::null());
                }
            }
            if !loaded.is_null() {
                return Ok((loaded, path_str));
            }
        }
    }

    Err("nvrtc64_*.dll not found in PATH, %CUDA_PATH%, or CUDA Toolkit directory".to_string())
}

impl CudaApi {
    pub fn load() -> Result<(Self, String), String> {
        let nvcuda_name = CString::new("nvcuda.dll")
            .map_err(|e| format!("Invalid nvcuda.dll name: {e}"))?;
        let nvcuda = unsafe { LoadLibraryA(nvcuda_name.as_ptr()) };
        if nvcuda.is_null() {
            return Err("nvcuda.dll not found".to_string());
        }
        let (nvrtc, nvrtc_path) = load_nvrtc_library()?;

        let api = unsafe {
            Self {
                cuInit: load_sym(nvcuda, "cuInit")?,
                cuDriverGetVersion: load_sym(nvcuda, "cuDriverGetVersion")?,
                cuDeviceGetCount: load_sym(nvcuda, "cuDeviceGetCount")?,
                cuDeviceGet: load_sym(nvcuda, "cuDeviceGet")?,
                cuDeviceGetName: load_sym(nvcuda, "cuDeviceGetName")?,
                cuDeviceTotalMem_v2: load_sym(nvcuda, "cuDeviceTotalMem_v2")?,
                cuDeviceGetAttribute: load_sym(nvcuda, "cuDeviceGetAttribute")?,
                cuCtxCreate_v2: load_sym(nvcuda, "cuCtxCreate_v2")?,
                cuCtxDestroy_v2: load_sym(nvcuda, "cuCtxDestroy_v2")?,
                cuCtxSetCurrent: load_sym(nvcuda, "cuCtxSetCurrent")?,
                cuCtxSynchronize: load_sym(nvcuda, "cuCtxSynchronize")?,
                cuStreamCreate: load_sym(nvcuda, "cuStreamCreate")?,
                cuStreamDestroy_v2: load_sym(nvcuda, "cuStreamDestroy_v2")?,
                cuStreamSynchronize: load_sym(nvcuda, "cuStreamSynchronize")?,
                cuEventCreate: load_sym(nvcuda, "cuEventCreate")?,
                cuEventDestroy_v2: load_sym(nvcuda, "cuEventDestroy_v2")?,
                cuEventRecord: load_sym(nvcuda, "cuEventRecord")?,
                cuEventQuery: load_sym(nvcuda, "cuEventQuery")?,
                cuEventSynchronize: load_sym(nvcuda, "cuEventSynchronize")?,
                cuMemAlloc_v2: load_sym(nvcuda, "cuMemAlloc_v2")?,
                cuMemFree_v2: load_sym(nvcuda, "cuMemFree_v2")?,
                cuMemcpyHtoD_v2: load_sym(nvcuda, "cuMemcpyHtoD_v2")?,
                cuMemcpyDtoH_v2: load_sym(nvcuda, "cuMemcpyDtoH_v2")?,
                cuMemcpyHtoDAsync_v2: load_sym(nvcuda, "cuMemcpyHtoDAsync_v2")?,
                cuMemcpyDtoHAsync_v2: load_sym(nvcuda, "cuMemcpyDtoHAsync_v2")?,
                cuModuleLoadDataEx: load_sym(nvcuda, "cuModuleLoadDataEx")?,
                cuModuleUnload: load_sym(nvcuda, "cuModuleUnload")?,
                cuModuleGetFunction: load_sym(nvcuda, "cuModuleGetFunction")?,
                cuLaunchKernel: load_sym(nvcuda, "cuLaunchKernel")?,
                nvrtcCreateProgram: load_sym(nvrtc, "nvrtcCreateProgram")?,
                nvrtcDestroyProgram: load_sym(nvrtc, "nvrtcDestroyProgram")?,
                nvrtcCompileProgram: load_sym(nvrtc, "nvrtcCompileProgram")?,
                nvrtcGetProgramLogSize: load_sym(nvrtc, "nvrtcGetProgramLogSize")?,
                nvrtcGetProgramLog: load_sym(nvrtc, "nvrtcGetProgramLog")?,
                nvrtcGetPTXSize: load_sym(nvrtc, "nvrtcGetPTXSize")?,
                nvrtcGetPTX: load_sym(nvrtc, "nvrtcGetPTX")?,
                nvrtcGetCUBINSize: load_opt_sym(nvrtc, "nvrtcGetCUBINSize"),
                nvrtcGetCUBIN: load_opt_sym(nvrtc, "nvrtcGetCUBIN"),
            }
        };
        Ok((api, nvrtc_path))
    }
}

#[derive(Debug, Clone)]
pub struct CudaDeviceDescriptor {
    pub device: CUdevice,
    pub name: String,
    pub vendor: String,
    pub driver_version: String,
    pub compute_cap: (i32, i32),
    pub is_gpu: bool,
    pub is_discrete: bool,
    pub vram_mb: u64,
    pub compute_units: u32,
    pub max_work_group_size: usize,
    pub nvrtc_path: String,
}

impl CudaDeviceDescriptor {
    pub fn display_name(&self) -> &str {
        self.name.trim()
    }
}

fn device_attr(api: &CudaApi, dev: CUdevice, attr: c_int) -> i32 {
    let mut val: c_int = 0;
    let err = unsafe { (api.cuDeviceGetAttribute)(&mut val, attr, dev) };
    if err == CUDA_SUCCESS {
        val
    } else {
        0
    }
}

pub struct CudaContext {
    pub api: CudaApi,
    pub device: CudaDeviceDescriptor,
    pub context: CUcontext,
    pub stream: CUstream,
}

impl CudaContext {
    pub fn create_best_gpu() -> Result<Self, String> {
        let (api, nvrtc_path) = CudaApi::load()?;
        let err = unsafe { (api.cuInit)(0) };
        if err != CUDA_SUCCESS {
            return Err(format!("cuInit failed: {err}"));
        }
        let mut count: c_int = 0;
        let err = unsafe { (api.cuDeviceGetCount)(&mut count) };
        if err != CUDA_SUCCESS || count <= 0 {
            return Err("No CUDA-capable GPU devices found".to_string());
        }

        let mut driver_ver: c_int = 0;
        unsafe {
            let _ = (api.cuDriverGetVersion)(&mut driver_ver);
        }
        let driver_str = format!("{}.{}", driver_ver / 1000, (driver_ver % 1000) / 10);

        let mut best: Option<CudaDeviceDescriptor> = None;
        let mut best_score: i64 = i64::MIN;

        for idx in 0..count {
            let mut dev: CUdevice = 0;
            if unsafe { (api.cuDeviceGet)(&mut dev, idx) } != CUDA_SUCCESS {
                continue;
            }
            let mut name_buf = vec![0u8; 256];
            if unsafe { (api.cuDeviceGetName)(name_buf.as_mut_ptr() as *mut c_char, 256, dev) }
                != CUDA_SUCCESS
            {
                continue;
            }
            let name = unsafe { CStr::from_ptr(name_buf.as_ptr() as *const c_char) }
                .to_string_lossy()
                .trim()
                .to_string();

            let mut total_mem: usize = 0;
            unsafe {
                let _ = (api.cuDeviceTotalMem_v2)(&mut total_mem, dev);
            }
            let vram_mb = (total_mem as u64) / (1024 * 1024);
            let sms = device_attr(&api, dev, CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT).max(0) as u32;
            let max_tpb =
                device_attr(&api, dev, CU_DEVICE_ATTRIBUTE_MAX_THREADS_PER_BLOCK).max(0) as usize;
            let cc_maj = device_attr(&api, dev, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR);
            let cc_min = device_attr(&api, dev, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR);
            let integrated = device_attr(&api, dev, CU_DEVICE_ATTRIBUTE_INTEGRATED) != 0;
            let is_discrete = !integrated;

            let score = if is_discrete { 1_000_000i64 } else { 0 }
                + (vram_mb as i64) * 10
                + (sms as i64) * 5;
            if score > best_score {
                best_score = score;
                best = Some(CudaDeviceDescriptor {
                    device: dev,
                    name,
                    vendor: "NVIDIA Corporation".to_string(),
                    driver_version: driver_str.clone(),
                    compute_cap: (cc_maj, cc_min),
                    is_gpu: true,
                    is_discrete,
                    vram_mb,
                    compute_units: sms,
                    max_work_group_size: max_tpb,
                    nvrtc_path: nvrtc_path.clone(),
                });
            }
        }

        let desc = best.ok_or_else(|| "No usable CUDA GPU device found".to_string())?;
        let mut ctx: CUcontext = ptr::null_mut();
        let err = unsafe { (api.cuCtxCreate_v2)(&mut ctx, 0, desc.device) };
        if err != CUDA_SUCCESS || ctx.is_null() {
            return Err(format!("cuCtxCreate_v2 failed: {err}"));
        }
        let mut stream: CUstream = ptr::null_mut();
        let err = unsafe { (api.cuStreamCreate)(&mut stream, CU_STREAM_NON_BLOCKING) };
        if err != CUDA_SUCCESS || stream.is_null() {
            unsafe {
                let _ = (api.cuCtxDestroy_v2)(ctx);
            }
            return Err(format!("cuStreamCreate failed: {err}"));
        }

        Ok(Self {
            api,
            device: desc,
            context: ctx,
            stream,
        })
    }

    fn program_cache_path(&self, source: &str, opts: &[String], is_cubin: bool) -> PathBuf {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_bytes = |hash: &mut u64, data: &[u8]| {
            for &b in data {
                *hash ^= b as u64;
                *hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            *hash ^= 0xff;
            *hash = hash.wrapping_mul(0x0100_0000_01b3);
        };
        mix_bytes(&mut h, source.as_bytes());
        for o in opts {
            mix_bytes(&mut h, o.as_bytes());
        }
        mix_bytes(&mut h, &self.device.compute_cap.0.to_le_bytes());
        mix_bytes(&mut h, &self.device.compute_cap.1.to_le_bytes());
        mix_bytes(&mut h, self.device.driver_version.as_bytes());
        mix_bytes(&mut h, self.device.nvrtc_path.as_bytes());
        let ext = if is_cubin { "cubin" } else { "ptx" };
        let base = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        base.join("decal-lab")
            .join("cuda_cache")
            .join(format!("cuda_{h:016x}.{ext}"))
    }

    pub fn build_program(&self, source: &str, extra_opts: &[String]) -> Result<CudaProgram<'_>, String> {
        let use_cubin = self.api.nvrtcGetCUBINSize.is_some() && self.api.nvrtcGetCUBIN.is_some();
        let (cc_maj, cc_min) = self.device.compute_cap;
        let arch_opt = if use_cubin {
            format!("--gpu-architecture=sm_{cc_maj}{cc_min}")
        } else {
            format!("--gpu-architecture=compute_{cc_maj}{cc_min}")
        };
        let mut opts: Vec<String> = vec![
            arch_opt,
            "--use_fast_math".to_string(),
            "--extra-device-vectorization".to_string(),
        ];
        opts.extend_from_slice(extra_opts);

        let cache_path = self.program_cache_path(source, &opts, use_cubin);
        if let Ok(mut cached) = std::fs::read(&cache_path) {
            if !cached.is_empty() {
                if !use_cubin && cached.last() != Some(&0) {
                    cached.push(0);
                }
                if let Ok(prog) = self.load_module(&cached) {
                    return Ok(prog);
                }
            }
        }

        let bin = self.compile_nvrtc(source, &opts, use_cubin)?;
        let prog = self.load_module(&bin)?;

        if let Some(parent) = cache_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = cache_path.with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::write(&tmp, &bin).is_ok() {
            let _ = std::fs::rename(&tmp, &cache_path);
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(prog)
    }

    fn compile_nvrtc(&self, source: &str, opts: &[String], use_cubin: bool) -> Result<Vec<u8>, String> {
        let csrc = CString::new(source).map_err(|_| "kernel source contains NUL byte".to_string())?;
        let cname = CString::new("decal_lab_kernels.cu")
            .map_err(|_| "kernel name contains NUL byte".to_string())?;
        let mut prog: nvrtcProgram = ptr::null_mut();
        let res = unsafe {
            (self.api.nvrtcCreateProgram)(&mut prog, csrc.as_ptr(), cname.as_ptr(), 0, ptr::null(), ptr::null())
        };
        if res != NVRTC_SUCCESS || prog.is_null() {
            return Err(format!("nvrtcCreateProgram failed: {res}"));
        }

        let c_opts: Vec<CString> = opts
            .iter()
            .filter_map(|s| CString::new(s.as_str()).ok())
            .collect();
        let opt_ptrs: Vec<*const c_char> = c_opts.iter().map(|s| s.as_ptr()).collect();

        let compile_res = unsafe {
            (self.api.nvrtcCompileProgram)(prog, opt_ptrs.len() as c_int, opt_ptrs.as_ptr())
        };

        let mut log_size: usize = 0;
        let _ = unsafe { (self.api.nvrtcGetProgramLogSize)(prog, &mut log_size) };
        let log_str = if log_size > 1 {
            let mut log_buf = vec![0u8; log_size];
            let _ = unsafe {
                (self.api.nvrtcGetProgramLog)(prog, log_buf.as_mut_ptr() as *mut c_char)
            };
            String::from_utf8_lossy(&log_buf)
                .trim_end_matches('\0')
                .to_string()
        } else {
            String::new()
        };

        if compile_res != NVRTC_SUCCESS {
            unsafe {
                let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
            }
            return Err(format!("NVRTC compile failed ({compile_res}):\n{log_str}"));
        }

        let mut out_bytes: Vec<u8> = if use_cubin {
            let (Some(get_sz), Some(get_bin)) = (self.api.nvrtcGetCUBINSize, self.api.nvrtcGetCUBIN) else {
                unsafe {
                    let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
                }
                return Err("NVRTC CUBIN symbols are unavailable".to_string());
            };
            let mut sz: usize = 0;
            let r = unsafe { get_sz(prog, &mut sz) };
            if r != NVRTC_SUCCESS || sz == 0 {
                unsafe {
                    let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
                }
                return Err(format!("nvrtcGetCUBINSize failed: {r}"));
            }
            let mut buf = vec![0u8; sz];
            let r = unsafe { get_bin(prog, buf.as_mut_ptr() as *mut c_char) };
            if r != NVRTC_SUCCESS {
                unsafe {
                    let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
                }
                return Err(format!("nvrtcGetCUBIN failed: {r}"));
            }
            buf
        } else {
            let mut sz: usize = 0;
            let r = unsafe { (self.api.nvrtcGetPTXSize)(prog, &mut sz) };
            if r != NVRTC_SUCCESS || sz == 0 {
                unsafe {
                    let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
                }
                return Err(format!("nvrtcGetPTXSize failed: {r}"));
            }
            let mut buf = vec![0u8; sz];
            let r = unsafe { (self.api.nvrtcGetPTX)(prog, buf.as_mut_ptr() as *mut c_char) };
            if r != NVRTC_SUCCESS {
                unsafe {
                    let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
                }
                return Err(format!("nvrtcGetPTX failed: {r}"));
            }
            if *buf.last().unwrap_or(&1) != 0 {
                buf.push(0);
            }
            buf
        };

        unsafe {
            let _ = (self.api.nvrtcDestroyProgram)(&mut prog);
        }
        if !use_cubin && *out_bytes.last().unwrap_or(&1) != 0 {
            out_bytes.push(0);
        }
        Ok(out_bytes)
    }

    fn load_module(&self, image: &[u8]) -> Result<CudaProgram<'_>, String> {
        let mut module: CUmodule = ptr::null_mut();
        let err = unsafe {
            (self.api.cuModuleLoadDataEx)(
                &mut module,
                image.as_ptr() as *const c_void,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if err != CUDA_SUCCESS || module.is_null() {
            return Err(format!("cuModuleLoadDataEx failed: {err}"));
        }
        Ok(CudaProgram { ctx: self, module })
    }

    pub fn alloc_rw(&self, bytes: usize) -> Result<CudaBuffer<'_>, String> {
        let mut ptr_dev: CUdeviceptr = 0;
        let alloc_bytes = bytes.max(4);
        let err = unsafe { (self.api.cuMemAlloc_v2)(&mut ptr_dev, alloc_bytes) };
        if err != CUDA_SUCCESS || ptr_dev == 0 {
            return Err(format!("cuMemAlloc_v2 ({alloc_bytes}B) failed: {err}"));
        }
        Ok(CudaBuffer {
            ctx: self,
            ptr: ptr_dev,
            bytes,
        })
    }

    pub fn alloc_rw_copy<T>(&self, data: &[T]) -> Result<CudaBuffer<'_>, String> {
        let bytes = std::mem::size_of_val(data);
        let buf = self.alloc_rw(bytes)?;
        if bytes > 0 {
            self.write_slice(&buf, 0, data)?;
        }
        Ok(buf)
    }

    pub fn alloc_ro_copy<T>(&self, data: &[T]) -> Result<CudaBuffer<'_>, String> {
        self.alloc_rw_copy(data)
    }

    pub fn write_slice<T>(
        &self,
        buf: &CudaBuffer<'_>,
        offset_bytes: usize,
        data: &[T],
    ) -> Result<(), String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(());
        }
        let err = unsafe {
            (self.api.cuMemcpyHtoDAsync_v2)(
                buf.ptr + offset_bytes as u64,
                data.as_ptr() as *const c_void,
                bytes,
                self.stream,
            )
        };
        if err != CUDA_SUCCESS {
            return Err(format!("cuMemcpyHtoDAsync_v2 failed: {err}"));
        }
        let err = unsafe { (self.api.cuStreamSynchronize)(self.stream) };
        if err != CUDA_SUCCESS {
            return Err(format!("cuStreamSynchronize(write) failed: {err}"));
        }
        Ok(())
    }

    pub unsafe fn write_slice_async<T>(
        &self,
        buf: &CudaBuffer<'_>,
        offset_bytes: usize,
        data: &[T],
    ) -> Result<Option<CudaEvent<'_>>, String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(None);
        }
        let err = (self.api.cuMemcpyHtoDAsync_v2)(
            buf.ptr + offset_bytes as u64,
            data.as_ptr() as *const c_void,
            bytes,
            self.stream,
        );
        if err != CUDA_SUCCESS {
            return Err(format!("cuMemcpyHtoDAsync_v2(async) failed: {err}"));
        }
        let ev = self.record_event()?;
        Ok(Some(ev))
    }

    pub fn read_slice<T>(
        &self,
        buf: &CudaBuffer<'_>,
        offset_bytes: usize,
        data: &mut [T],
    ) -> Result<(), String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(());
        }
        let err = unsafe {
            (self.api.cuMemcpyDtoHAsync_v2)(
                data.as_mut_ptr() as *mut c_void,
                buf.ptr + offset_bytes as u64,
                bytes,
                self.stream,
            )
        };
        if err != CUDA_SUCCESS {
            return Err(format!("cuMemcpyDtoHAsync_v2 failed: {err}"));
        }
        let err = unsafe { (self.api.cuStreamSynchronize)(self.stream) };
        if err != CUDA_SUCCESS {
            return Err(format!("cuStreamSynchronize(read) failed: {err}"));
        }
        Ok(())
    }

    pub unsafe fn read_slice_async<T>(
        &self,
        buf: &CudaBuffer<'_>,
        offset_bytes: usize,
        data: &mut [T],
    ) -> Result<Option<CudaEvent<'_>>, String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(None);
        }
        let err = (self.api.cuMemcpyDtoHAsync_v2)(
            data.as_mut_ptr() as *mut c_void,
            buf.ptr + offset_bytes as u64,
            bytes,
            self.stream,
        );
        if err != CUDA_SUCCESS {
            return Err(format!("cuMemcpyDtoHAsync_v2(async) failed: {err}"));
        }
        let ev = self.record_event()?;
        Ok(Some(ev))
    }

    fn record_event(&self) -> Result<CudaEvent<'_>, String> {
        let mut ev: CUevent = ptr::null_mut();
        let err = unsafe { (self.api.cuEventCreate)(&mut ev, CU_EVENT_DISABLE_TIMING) };
        if err != CUDA_SUCCESS || ev.is_null() {
            return Err(format!("cuEventCreate failed: {err}"));
        }
        let err = unsafe { (self.api.cuEventRecord)(ev, self.stream) };
        if err != CUDA_SUCCESS {
            unsafe {
                let _ = (self.api.cuEventDestroy_v2)(ev);
            }
            return Err(format!("cuEventRecord failed: {err}"));
        }
        Ok(CudaEvent { ctx: self, event: ev })
    }

    pub fn flush(&self) -> Result<(), String> {
        // CUDA streams submit asynchronously on launch.
        Ok(())
    }

    pub fn finish(&self) -> Result<(), String> {
        let err = unsafe { (self.api.cuStreamSynchronize)(self.stream) };
        if err != CUDA_SUCCESS {
            return Err(format!("cuStreamSynchronize failed: {err}"));
        }
        Ok(())
    }
}

impl Drop for CudaContext {
    fn drop(&mut self) {
        unsafe {
            if !self.stream.is_null() {
                let _ = (self.api.cuStreamDestroy_v2)(self.stream);
            }
            if !self.context.is_null() {
                let _ = (self.api.cuCtxDestroy_v2)(self.context);
            }
        }
    }
}

pub struct CudaEvent<'a> {
    ctx: &'a CudaContext,
    event: CUevent,
}

impl CudaEvent<'_> {
    pub fn wait(&self) -> Result<(), String> {
        if self.event.is_null() {
            return Ok(());
        }
        let err = unsafe { (self.ctx.api.cuEventSynchronize)(self.event) };
        if err != CUDA_SUCCESS {
            return Err(format!("cuEventSynchronize failed: {err}"));
        }
        Ok(())
    }

    pub fn is_complete(&self) -> bool {
        if self.event.is_null() {
            return true;
        }
        let err = unsafe { (self.ctx.api.cuEventQuery)(self.event) };
        err == CUDA_SUCCESS
    }
}

impl Drop for CudaEvent<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.event.is_null() {
                let _ = (self.ctx.api.cuEventDestroy_v2)(self.event);
            }
        }
    }
}

pub struct CudaBuffer<'a> {
    ctx: &'a CudaContext,
    pub ptr: CUdeviceptr,
    pub bytes: usize,
}

impl Drop for CudaBuffer<'_> {
    fn drop(&mut self) {
        unsafe {
            if self.ptr != 0 {
                let _ = (self.ctx.api.cuMemFree_v2)(self.ptr);
            }
        }
    }
}

pub struct CudaProgram<'a> {
    ctx: &'a CudaContext,
    module: CUmodule,
}

impl<'a> CudaProgram<'a> {
    pub fn kernel(&self, name: &str) -> Result<CudaKernel<'a>, String> {
        let cname = CString::new(name)
            .map_err(|e| format!("Invalid CUDA kernel name '{name}': {e}"))?;
        let mut func: CUfunction = ptr::null_mut();
        let err = unsafe { (self.ctx.api.cuModuleGetFunction)(&mut func, self.module, cname.as_ptr()) };
        if err != CUDA_SUCCESS || func.is_null() {
            return Err(format!("cuModuleGetFunction({name}) failed: {err}"));
        }
        Ok(CudaKernel {
            ctx: self.ctx,
            func,
            name: name.to_string(),
            args: RefCell::new(Vec::with_capacity(32)),
            params: RefCell::new(Vec::with_capacity(32)),
        })
    }
}

impl Drop for CudaProgram<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.module.is_null() {
                let _ = (self.ctx.api.cuModuleUnload)(self.module);
            }
        }
    }
}

pub struct CudaKernel<'a> {
    ctx: &'a CudaContext,
    func: CUfunction,
    name: String,
    args: RefCell<Vec<Vec<u8>>>,
    params: RefCell<Vec<*mut c_void>>,
}

impl CudaKernel<'_> {
    fn set_raw(&self, idx: usize, bytes: &[u8]) {
        let mut args = self.args.borrow_mut();
        if args.len() <= idx {
            args.resize_with(idx + 1, Vec::new);
        }
        args[idx].clear();
        args[idx].extend_from_slice(bytes);
    }

    pub fn set_buf(&self, idx: u32, buf: &CudaBuffer<'_>) -> Result<(), String> {
        let raw = buf.ptr.to_ne_bytes();
        self.set_raw(idx as usize, &raw);
        Ok(())
    }

    pub fn set_val<T: Sized>(&self, idx: u32, val: &T) -> Result<(), String> {
        let raw = unsafe {
            std::slice::from_raw_parts(val as *const T as *const u8, std::mem::size_of::<T>())
        };
        self.set_raw(idx as usize, raw);
        Ok(())
    }

    fn launch(&self, grid: [u32; 3], block: [u32; 3]) -> Result<(), String> {
        let mut args = self.args.borrow_mut();
        if let Some(empty_idx) = args.iter().position(|slot| slot.is_empty()) {
            return Err(format!(
                "cuLaunchKernel({}) missing argument at index {empty_idx}",
                self.name
            ));
        }
        let mut params = self.params.borrow_mut();
        params.clear();
        for slot in args.iter_mut() {
            params.push(slot.as_mut_ptr() as *mut c_void);
        }
        let err = unsafe {
            (self.ctx.api.cuLaunchKernel)(
                self.func,
                grid[0],
                grid[1],
                grid[2],
                block[0],
                block[1],
                block[2],
                0,
                self.ctx.stream,
                params.as_mut_ptr(),
                ptr::null_mut(),
            )
        };
        if err != CUDA_SUCCESS {
            return Err(format!(
                "cuLaunchKernel({}) grid={grid:?} block={block:?} failed: {err}",
                self.name
            ));
        }
        Ok(())
    }

    pub fn dispatch_1d(&self, global: usize, local: Option<usize>) -> Result<(), String> {
        if global == 0 {
            return Ok(());
        }
        let bx = local.unwrap_or(256).max(1);
        let gx = (global + bx - 1) / bx;
        self.launch([gx as u32, 1, 1], [bx as u32, 1, 1])
    }

    pub fn dispatch_2d(&self, global: [usize; 2], local: Option<[usize; 2]>) -> Result<(), String> {
        if global[0] == 0 || global[1] == 0 {
            return Ok(());
        }
        let [bx, by] = local.unwrap_or([16, 16]);
        let bx = bx.max(1);
        let by = by.max(1);
        let gx = (global[0] + bx - 1) / bx;
        let gy = (global[1] + by - 1) / by;
        self.launch([gx as u32, gy as u32, 1], [bx as u32, by as u32, 1])
    }
}
