#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::ptr;

pub type cl_int = c_int;
pub type cl_uint = c_uint;
pub type cl_ulong = u64;
pub type cl_bitfield = u64;
pub type cl_bool = c_uint;
pub type cl_platform_id = *mut c_void;
pub type cl_device_id = *mut c_void;
pub type cl_context = *mut c_void;
pub type cl_command_queue = *mut c_void;
pub type cl_mem = *mut c_void;
pub type cl_program = *mut c_void;
pub type cl_kernel = *mut c_void;
pub type cl_event = *mut c_void;

pub const CL_SUCCESS: cl_int = 0;
pub const CL_TRUE: cl_bool = 1;
pub const CL_FALSE: cl_bool = 0;

pub const CL_DEVICE_TYPE_GPU: cl_bitfield = 1 << 2;
pub const CL_DEVICE_TYPE_ALL: cl_bitfield = 0xFFFF_FFFF;

pub const CL_PLATFORM_NAME: cl_uint = 0x0902;
pub const CL_PLATFORM_VENDOR: cl_uint = 0x0903;

pub const CL_DEVICE_TYPE: cl_uint = 0x1000;
pub const CL_DEVICE_MAX_COMPUTE_UNITS: cl_uint = 0x1002;
pub const CL_DEVICE_MAX_WORK_GROUP_SIZE: cl_uint = 0x1004;
pub const CL_DEVICE_GLOBAL_MEM_SIZE: cl_uint = 0x101F;
pub const CL_DEVICE_NAME: cl_uint = 0x102B;
pub const CL_DEVICE_VENDOR: cl_uint = 0x102C;
pub const CL_DRIVER_VERSION: cl_uint = 0x102D;
pub const CL_DEVICE_EXTENSIONS: cl_uint = 0x1030;
pub const CL_DEVICE_HOST_UNIFIED_MEMORY: cl_uint = 0x1035;
pub const CL_DEVICE_BOARD_NAME_AMD: cl_uint = 0x4038;

pub const CL_MEM_READ_WRITE: cl_bitfield = 1 << 0;
pub const CL_MEM_WRITE_ONLY: cl_bitfield = 1 << 1;
pub const CL_MEM_READ_ONLY: cl_bitfield = 1 << 2;
pub const CL_MEM_COPY_HOST_PTR: cl_bitfield = 1 << 5;

pub const CL_PROGRAM_BUILD_LOG: cl_uint = 0x1183;
pub const CL_PROGRAM_BINARY_SIZES: cl_uint = 0x1185;
pub const CL_PROGRAM_BINARIES: cl_uint = 0x1186;
pub const CL_CONTEXT_PLATFORM: isize = 0x1084;
pub const CL_EVENT_COMMAND_EXECUTION_STATUS: cl_uint = 0x11D3;
pub const CL_COMPLETE: cl_int = 0;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const c_char) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
}

type FnGetPlatformIDs = unsafe extern "system" fn(cl_uint, *mut cl_platform_id, *mut cl_uint) -> cl_int;
type FnGetPlatformInfo = unsafe extern "system" fn(cl_platform_id, cl_uint, usize, *mut c_void, *mut usize) -> cl_int;
type FnGetDeviceIDs = unsafe extern "system" fn(cl_platform_id, cl_bitfield, cl_uint, *mut cl_device_id, *mut cl_uint) -> cl_int;
type FnGetDeviceInfo = unsafe extern "system" fn(cl_device_id, cl_uint, usize, *mut c_void, *mut usize) -> cl_int;
type FnCreateContext = unsafe extern "system" fn(*const isize, cl_uint, *const cl_device_id, *const c_void, *mut c_void, *mut cl_int) -> cl_context;
type FnReleaseContext = unsafe extern "system" fn(cl_context) -> cl_int;
type FnCreateCommandQueue = unsafe extern "system" fn(cl_context, cl_device_id, cl_bitfield, *mut cl_int) -> cl_command_queue;
type FnReleaseCommandQueue = unsafe extern "system" fn(cl_command_queue) -> cl_int;
type FnCreateBuffer = unsafe extern "system" fn(cl_context, cl_bitfield, usize, *mut c_void, *mut cl_int) -> cl_mem;
type FnReleaseMemObject = unsafe extern "system" fn(cl_mem) -> cl_int;
type FnEnqueueReadBuffer = unsafe extern "system" fn(cl_command_queue, cl_mem, cl_bool, usize, usize, *mut c_void, cl_uint, *const cl_event, *mut cl_event) -> cl_int;
type FnEnqueueWriteBuffer = unsafe extern "system" fn(cl_command_queue, cl_mem, cl_bool, usize, usize, *const c_void, cl_uint, *const cl_event, *mut cl_event) -> cl_int;
type FnCreateProgramWithSource = unsafe extern "system" fn(cl_context, cl_uint, *const *const c_char, *const usize, *mut cl_int) -> cl_program;
type FnCreateProgramWithBinary = unsafe extern "system" fn(cl_context, cl_uint, *const cl_device_id, *const usize, *const *const u8, *mut cl_int, *mut cl_int) -> cl_program;
type FnGetProgramInfo = unsafe extern "system" fn(cl_program, cl_uint, usize, *mut c_void, *mut usize) -> cl_int;
type FnReleaseProgram = unsafe extern "system" fn(cl_program) -> cl_int;
type FnBuildProgram = unsafe extern "system" fn(cl_program, cl_uint, *const cl_device_id, *const c_char, *const c_void, *mut c_void) -> cl_int;
type FnGetProgramBuildInfo = unsafe extern "system" fn(cl_program, cl_device_id, cl_uint, usize, *mut c_void, *mut usize) -> cl_int;
type FnCreateKernel = unsafe extern "system" fn(cl_program, *const c_char, *mut cl_int) -> cl_kernel;
type FnReleaseKernel = unsafe extern "system" fn(cl_kernel) -> cl_int;
type FnSetKernelArg = unsafe extern "system" fn(cl_kernel, cl_uint, usize, *const c_void) -> cl_int;
type FnEnqueueNDRangeKernel = unsafe extern "system" fn(cl_command_queue, cl_kernel, cl_uint, *const usize, *const usize, *const usize, cl_uint, *const cl_event, *mut cl_event) -> cl_int;
type FnFlush = unsafe extern "system" fn(cl_command_queue) -> cl_int;
type FnFinish = unsafe extern "system" fn(cl_command_queue) -> cl_int;
type FnWaitForEvents = unsafe extern "system" fn(cl_uint, *const cl_event) -> cl_int;
type FnGetEventInfo = unsafe extern "system" fn(cl_event, cl_uint, usize, *mut c_void, *mut usize) -> cl_int;
type FnReleaseEvent = unsafe extern "system" fn(cl_event) -> cl_int;

pub struct OpenClApi {
    clGetPlatformIDs: FnGetPlatformIDs,
    clGetPlatformInfo: FnGetPlatformInfo,
    clGetDeviceIDs: FnGetDeviceIDs,
    clGetDeviceInfo: FnGetDeviceInfo,
    clCreateContext: FnCreateContext,
    clReleaseContext: FnReleaseContext,
    clCreateCommandQueue: FnCreateCommandQueue,
    clReleaseCommandQueue: FnReleaseCommandQueue,
    clCreateBuffer: FnCreateBuffer,
    clReleaseMemObject: FnReleaseMemObject,
    clEnqueueReadBuffer: FnEnqueueReadBuffer,
    clEnqueueWriteBuffer: FnEnqueueWriteBuffer,
    clCreateProgramWithSource: FnCreateProgramWithSource,
    clCreateProgramWithBinary: Option<FnCreateProgramWithBinary>,
    clGetProgramInfo: Option<FnGetProgramInfo>,
    clReleaseProgram: FnReleaseProgram,
    clBuildProgram: FnBuildProgram,
    clGetProgramBuildInfo: FnGetProgramBuildInfo,
    clCreateKernel: FnCreateKernel,
    clReleaseKernel: FnReleaseKernel,
    clSetKernelArg: FnSetKernelArg,
    clEnqueueNDRangeKernel: FnEnqueueNDRangeKernel,
    clFlush: FnFlush,
    clFinish: FnFinish,
    clWaitForEvents: FnWaitForEvents,
    clGetEventInfo: FnGetEventInfo,
    clReleaseEvent: FnReleaseEvent,
}

unsafe fn load_sym<T>(module: *mut c_void, name: &str) -> Result<T, String> {
    let cname = CString::new(name)
        .map_err(|e| format!("invalid OpenCL symbol name '{name}': {e}"))?;
    let ptr = GetProcAddress(module, cname.as_ptr());
    if ptr.is_null() {
        return Err(format!("missing OpenCL symbol: {name}"));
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

impl OpenClApi {
    pub fn load() -> Result<Self, String> {
        let lib_name = CString::new("OpenCL.dll")
            .map_err(|e| format!("invalid OpenCL.dll name: {e}"))?;
        let module = unsafe { LoadLibraryA(lib_name.as_ptr()) };
        if module.is_null() {
            return Err("OpenCL.dll could not be loaded. Update your GPU drivers.".to_string());
        }
        unsafe {
            Ok(Self {
                clGetPlatformIDs: load_sym(module, "clGetPlatformIDs")?,
                clGetPlatformInfo: load_sym(module, "clGetPlatformInfo")?,
                clGetDeviceIDs: load_sym(module, "clGetDeviceIDs")?,
                clGetDeviceInfo: load_sym(module, "clGetDeviceInfo")?,
                clCreateContext: load_sym(module, "clCreateContext")?,
                clReleaseContext: load_sym(module, "clReleaseContext")?,
                clCreateCommandQueue: load_sym(module, "clCreateCommandQueue")?,
                clReleaseCommandQueue: load_sym(module, "clReleaseCommandQueue")?,
                clCreateBuffer: load_sym(module, "clCreateBuffer")?,
                clReleaseMemObject: load_sym(module, "clReleaseMemObject")?,
                clEnqueueReadBuffer: load_sym(module, "clEnqueueReadBuffer")?,
                clEnqueueWriteBuffer: load_sym(module, "clEnqueueWriteBuffer")?,
                clCreateProgramWithSource: load_sym(module, "clCreateProgramWithSource")?,
                clCreateProgramWithBinary: load_opt_sym(module, "clCreateProgramWithBinary"),
                clGetProgramInfo: load_opt_sym(module, "clGetProgramInfo"),
                clReleaseProgram: load_sym(module, "clReleaseProgram")?,
                clBuildProgram: load_sym(module, "clBuildProgram")?,
                clGetProgramBuildInfo: load_sym(module, "clGetProgramBuildInfo")?,
                clCreateKernel: load_sym(module, "clCreateKernel")?,
                clReleaseKernel: load_sym(module, "clReleaseKernel")?,
                clSetKernelArg: load_sym(module, "clSetKernelArg")?,
                clEnqueueNDRangeKernel: load_sym(module, "clEnqueueNDRangeKernel")?,
                clFlush: load_sym(module, "clFlush")?,
                clFinish: load_sym(module, "clFinish")?,
                clWaitForEvents: load_sym(module, "clWaitForEvents")?,
                clGetEventInfo: load_sym(module, "clGetEventInfo")?,
                clReleaseEvent: load_sym(module, "clReleaseEvent")?,
            })
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeviceDescriptor {
    pub platform: cl_platform_id,
    pub device: cl_device_id,
    pub name: String,
    pub board_name: String,
    pub vendor: String,
    pub driver_version: String,
    pub extensions: String,
    pub is_gpu: bool,
    pub is_discrete: bool,
    pub vram_mb: u64,
    pub compute_units: u32,
    pub max_work_group_size: usize,
}

impl DeviceDescriptor {
    pub fn display_name(&self) -> &str {
        if !self.board_name.is_empty() {
            &self.board_name
        } else if !self.name.is_empty() {
            &self.name
        } else {
            "Unknown GPU"
        }
    }
}

fn info_string<F>(query: F) -> String
where
    F: Fn(usize, *mut c_void, *mut usize) -> cl_int,
{
    let mut size: usize = 0;
    if query(0, ptr::null_mut(), &mut size) != CL_SUCCESS || size == 0 {
        return String::new();
    }
    let mut buf = vec![0u8; size];
    if query(size, buf.as_mut_ptr() as *mut c_void, ptr::null_mut()) != CL_SUCCESS {
        return String::new();
    }
    let cstr = CStr::from_bytes_until_nul(&buf).ok();
    match cstr {
        Some(s) => s.to_string_lossy().trim().to_string(),
        None => String::from_utf8_lossy(&buf).trim_end_matches('\0').trim().to_string(),
    }
}

fn device_u64(api: &OpenClApi, dev: cl_device_id, param: cl_uint) -> u64 {
    let mut val: u64 = 0;
    let err = unsafe {
        (api.clGetDeviceInfo)(
            dev,
            param,
            std::mem::size_of::<u64>(),
            &mut val as *mut u64 as *mut c_void,
            ptr::null_mut(),
        )
    };
    if err == CL_SUCCESS { val } else { 0 }
}

fn device_u32(api: &OpenClApi, dev: cl_device_id, param: cl_uint) -> u32 {
    let mut val: u32 = 0;
    let err = unsafe {
        (api.clGetDeviceInfo)(
            dev,
            param,
            std::mem::size_of::<u32>(),
            &mut val as *mut u32 as *mut c_void,
            ptr::null_mut(),
        )
    };
    if err == CL_SUCCESS { val } else { 0 }
}

fn device_usize(api: &OpenClApi, dev: cl_device_id, param: cl_uint) -> usize {
    let mut val: usize = 0;
    let err = unsafe {
        (api.clGetDeviceInfo)(
            dev,
            param,
            std::mem::size_of::<usize>(),
            &mut val as *mut usize as *mut c_void,
            ptr::null_mut(),
        )
    };
    if err == CL_SUCCESS { val } else { 64 }
}

pub struct ClContext {
    pub api: OpenClApi,
    pub device: DeviceDescriptor,
    pub context: cl_context,
    pub queue: cl_command_queue,
}

impl ClContext {
    pub fn create_best_gpu() -> Result<Self, String> {
        let api = OpenClApi::load()?;
        let mut num_platforms: cl_uint = 0;
        let err = unsafe { (api.clGetPlatformIDs)(0, ptr::null_mut(), &mut num_platforms) };
        if err != CL_SUCCESS || num_platforms == 0 {
            return Err("No OpenCL platforms found.".to_string());
        }
        let mut platforms = vec![ptr::null_mut(); num_platforms as usize];
        let err = unsafe { (api.clGetPlatformIDs)(num_platforms, platforms.as_mut_ptr(), ptr::null_mut()) };
        if err != CL_SUCCESS {
            return Err(format!("clGetPlatformIDs failed: {err}"));
        }

        let mut candidates: Vec<DeviceDescriptor> = Vec::new();
        for &plat in &platforms {
            let plat_vendor = info_string(|sz, buf, out_sz| unsafe {
                (api.clGetPlatformInfo)(plat, CL_PLATFORM_VENDOR, sz, buf, out_sz)
            });
            let mut num_devs: cl_uint = 0;
            if unsafe { (api.clGetDeviceIDs)(plat, CL_DEVICE_TYPE_ALL, 0, ptr::null_mut(), &mut num_devs) }
                != CL_SUCCESS
                || num_devs == 0
            {
                continue;
            }
            let mut devs = vec![ptr::null_mut(); num_devs as usize];
            if unsafe { (api.clGetDeviceIDs)(plat, CL_DEVICE_TYPE_ALL, num_devs, devs.as_mut_ptr(), ptr::null_mut()) }
                != CL_SUCCESS
            {
                continue;
            }
            for &dev in &devs {
                let dtype = device_u64(&api, dev, CL_DEVICE_TYPE);
                let is_gpu = (dtype & CL_DEVICE_TYPE_GPU) != 0;
                if !is_gpu {
                    continue;
                }
                let name = info_string(|sz, buf, out_sz| unsafe {
                    (api.clGetDeviceInfo)(dev, CL_DEVICE_NAME, sz, buf, out_sz)
                });
                let mut vendor = info_string(|sz, buf, out_sz| unsafe {
                    (api.clGetDeviceInfo)(dev, CL_DEVICE_VENDOR, sz, buf, out_sz)
                });
                if vendor.is_empty() {
                    vendor = plat_vendor.clone();
                }
                let board_name = info_string(|sz, buf, out_sz| unsafe {
                    (api.clGetDeviceInfo)(dev, CL_DEVICE_BOARD_NAME_AMD, sz, buf, out_sz)
                });
                let driver_version = info_string(|sz, buf, out_sz| unsafe {
                    (api.clGetDeviceInfo)(dev, CL_DRIVER_VERSION, sz, buf, out_sz)
                });
                let extensions = info_string(|sz, buf, out_sz| unsafe {
                    (api.clGetDeviceInfo)(dev, CL_DEVICE_EXTENSIONS, sz, buf, out_sz)
                });
                let vram_mb = device_u64(&api, dev, CL_DEVICE_GLOBAL_MEM_SIZE) / (1024 * 1024);
                let compute_units = device_u32(&api, dev, CL_DEVICE_MAX_COMPUTE_UNITS);
                let unified = device_u32(&api, dev, CL_DEVICE_HOST_UNIFIED_MEMORY) != 0;
                let max_work_group_size = device_usize(&api, dev, CL_DEVICE_MAX_WORK_GROUP_SIZE);
                candidates.push(DeviceDescriptor {
                    platform: plat,
                    device: dev,
                    name,
                    board_name,
                    vendor,
                    driver_version,
                    extensions,
                    is_gpu,
                    is_discrete: !unified,
                    vram_mb,
                    compute_units,
                    max_work_group_size,
                });
            }
        }

        if candidates.is_empty() {
            return Err("No OpenCL GPU devices found.".to_string());
        }

        let want_name = std::env::var("DECAL_LAB_GPU_NAME")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let want_vendor = std::env::var("DECAL_LAB_GPU_VENDOR")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();

        candidates.sort_by(|a, b| {
            let a_name_match = !want_name.is_empty()
                && a.name.to_ascii_lowercase().contains(&want_name);
            let b_name_match = !want_name.is_empty()
                && b.name.to_ascii_lowercase().contains(&want_name);
            let vendor_matches = |vendor: &str| {
                if want_vendor.is_empty() {
                    return false;
                }
                let v = vendor.to_ascii_lowercase();
                v.contains(&want_vendor)
                    || (want_vendor == "amd" && v.contains("advanced micro devices"))
            };
            let a_vendor_match = vendor_matches(&a.vendor);
            let b_vendor_match = vendor_matches(&b.vendor);
            (
                b_name_match,
                b_vendor_match,
                b.is_gpu,
                b.is_discrete,
                b.vram_mb,
                b.compute_units,
            )
                .cmp(&(
                    a_name_match,
                    a_vendor_match,
                    a.is_gpu,
                    a.is_discrete,
                    a.vram_mb,
                    a.compute_units,
                ))
        });

        let chosen = candidates
            .into_iter()
            .next()
            .ok_or_else(|| "No suitable OpenCL device found.".to_string())?;
        let mut err: cl_int = 0;
        let props: [isize; 3] = [CL_CONTEXT_PLATFORM, chosen.platform as isize, 0];
        let context = unsafe {
            (api.clCreateContext)(
                props.as_ptr(),
                1,
                &chosen.device,
                ptr::null(),
                ptr::null_mut(),
                &mut err,
            )
        };
        if err != CL_SUCCESS || context.is_null() {
            return Err(format!("clCreateContext failed: {err}"));
        }

        let queue = unsafe { (api.clCreateCommandQueue)(context, chosen.device, 0, &mut err) };
        if err != CL_SUCCESS || queue.is_null() {
            unsafe { (api.clReleaseContext)(context) };
            return Err(format!("clCreateCommandQueue failed: {err}"));
        }

        Ok(Self {
            api,
            device: chosen,
            context,
            queue,
        })
    }

    pub fn build_program(&self, source: &str, extra_opts: &str) -> Result<ClProgram<'_>, String> {
        let full_opts = if extra_opts.trim().is_empty() {
            String::from("-cl-fast-relaxed-math -cl-mad-enable")
        } else {
            format!("-cl-fast-relaxed-math -cl-mad-enable {}", extra_opts.trim())
        };
        let opts = CString::new(full_opts.as_str())
            .map_err(|e| format!("invalid OpenCL build options: {e}"))?;
        let cache_path = self.program_cache_path(source, &full_opts);

        if let Some(create_bin) = self.api.clCreateProgramWithBinary {
            if let Ok(bin_bytes) = std::fs::read(&cache_path) {
                if !bin_bytes.is_empty() {
                    let bin_len = bin_bytes.len();
                    let bin_ptr = bin_bytes.as_ptr();
                    let mut bin_status: cl_int = 0;
                    let mut err: cl_int = 0;
                    let program = unsafe {
                        create_bin(
                            self.context,
                            1,
                            &self.device.device,
                            &bin_len,
                            &bin_ptr,
                            &mut bin_status,
                            &mut err,
                        )
                    };
                    if err == CL_SUCCESS && bin_status == CL_SUCCESS && !program.is_null() {
                        let build_err = unsafe {
                            (self.api.clBuildProgram)(
                                program,
                                1,
                                &self.device.device,
                                opts.as_ptr(),
                                ptr::null(),
                                ptr::null_mut(),
                            )
                        };
                        if build_err == CL_SUCCESS {
                            return Ok(ClProgram { ctx: self, program });
                        }
                        unsafe { (self.api.clReleaseProgram)(program) };
                    } else if !program.is_null() {
                        unsafe { (self.api.clReleaseProgram)(program) };
                    }
                }
            }
        }

        let c_src = CString::new(source).map_err(|_| "NUL byte in OpenCL source".to_string())?;
        let ptr_src = c_src.as_ptr();
        let len_src = source.len();
        let mut err: cl_int = 0;
        let program = unsafe {
            (self.api.clCreateProgramWithSource)(self.context, 1, &ptr_src, &len_src, &mut err)
        };
        if err != CL_SUCCESS || program.is_null() {
            return Err(format!("clCreateProgramWithSource failed: {err}"));
        }

        let build_err = unsafe {
            (self.api.clBuildProgram)(
                program,
                1,
                &self.device.device,
                opts.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if build_err != CL_SUCCESS {
            let log = info_string(|sz, buf, out_sz| unsafe {
                (self.api.clGetProgramBuildInfo)(
                    program,
                    self.device.device,
                    CL_PROGRAM_BUILD_LOG,
                    sz,
                    buf,
                    out_sz,
                )
            });
            unsafe { (self.api.clReleaseProgram)(program) };
            return Err(format!("OpenCL build failed ({build_err}):\n{log}"));
        }

        self.save_program_binary_cache(program, &cache_path);
        Ok(ClProgram { ctx: self, program })
    }

    fn program_cache_path(&self, source: &str, opts: &str) -> std::path::PathBuf {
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
        mix_bytes(&mut h, opts.as_bytes());
        mix_bytes(&mut h, self.device.name.as_bytes());
        mix_bytes(&mut h, self.device.vendor.as_bytes());
        mix_bytes(&mut h, self.device.driver_version.as_bytes());
        mix_bytes(&mut h, &self.device.compute_units.to_le_bytes());
        std::env::temp_dir()
            .join("decal-lab-engine-ocl-cache")
            .join(format!("ocl_{h:016x}.bin"))
    }

    fn save_program_binary_cache(&self, program: cl_program, cache_path: &std::path::Path) {
        let Some(get_info) = self.api.clGetProgramInfo else {
            return;
        };
        let mut bin_size: usize = 0;
        let err = unsafe {
            get_info(
                program,
                CL_PROGRAM_BINARY_SIZES,
                std::mem::size_of::<usize>(),
                &mut bin_size as *mut usize as *mut c_void,
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS || bin_size == 0 {
            return;
        }
        let mut buf = vec![0u8; bin_size];
        let mut ptr_buf = buf.as_mut_ptr();
        let err = unsafe {
            get_info(
                program,
                CL_PROGRAM_BINARIES,
                std::mem::size_of::<*mut u8>(),
                &mut ptr_buf as *mut *mut u8 as *mut c_void,
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS {
            return;
        }
        if let Some(parent) = cache_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        static CL_CACHE_SEQ: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(1);
        let seq = CL_CACHE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = cache_path.with_extension(format!("{}.{}.tmp", std::process::id(), seq));
        if std::fs::write(&tmp, &buf).is_ok() {
            if std::fs::rename(&tmp, cache_path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }

    pub fn alloc_rw(&self, bytes: usize) -> Result<ClBuffer<'_>, String> {
        let mut err: cl_int = 0;
        let mem = unsafe {
            (self.api.clCreateBuffer)(self.context, CL_MEM_READ_WRITE, bytes.max(4), ptr::null_mut(), &mut err)
        };
        if err != CL_SUCCESS || mem.is_null() {
            return Err(format!("clCreateBuffer (rw {bytes}B) failed: {err}"));
        }
        Ok(ClBuffer {
            ctx: self,
            mem,
            bytes,
        })
    }

    pub fn alloc_rw_copy<T>(&self, data: &[T]) -> Result<ClBuffer<'_>, String> {
        let raw_bytes = std::mem::size_of_val(data);
        let (bytes, needs_stage) = copy_buffer_layout(raw_bytes);
        let mut padded: [u8; 4];
        let mut err: cl_int = 0;
        let (flags, host_ptr) = if raw_bytes == 0 {
            (CL_MEM_READ_WRITE, ptr::null_mut())
        } else if needs_stage {
            let src = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, raw_bytes) };
            padded = stage_small_copy(src);
            (
                CL_MEM_READ_WRITE | CL_MEM_COPY_HOST_PTR,
                padded.as_mut_ptr() as *mut c_void,
            )
        } else {
            (
                CL_MEM_READ_WRITE | CL_MEM_COPY_HOST_PTR,
                data.as_ptr() as *mut c_void,
            )
        };
        let mem = unsafe { (self.api.clCreateBuffer)(self.context, flags, bytes, host_ptr, &mut err) };
        if err != CL_SUCCESS || mem.is_null() {
            return Err(format!("clCreateBuffer (rw_copy {bytes}B) failed: {err}"));
        }
        Ok(ClBuffer {
            ctx: self,
            mem,
            bytes,
        })
    }

    pub fn alloc_ro_copy<T>(&self, data: &[T]) -> Result<ClBuffer<'_>, String> {
        let raw_bytes = std::mem::size_of_val(data);
        let (bytes, needs_stage) = copy_buffer_layout(raw_bytes);
        let mut padded: [u8; 4];
        let mut err: cl_int = 0;
        let (flags, host_ptr) = if raw_bytes == 0 {
            (CL_MEM_READ_ONLY, ptr::null_mut())
        } else if needs_stage {
            let src = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, raw_bytes) };
            padded = stage_small_copy(src);
            (
                CL_MEM_READ_ONLY | CL_MEM_COPY_HOST_PTR,
                padded.as_mut_ptr() as *mut c_void,
            )
        } else {
            (
                CL_MEM_READ_ONLY | CL_MEM_COPY_HOST_PTR,
                data.as_ptr() as *mut c_void,
            )
        };
        let mem = unsafe { (self.api.clCreateBuffer)(self.context, flags, bytes, host_ptr, &mut err) };
        if err != CL_SUCCESS || mem.is_null() {
            return Err(format!("clCreateBuffer (ro {bytes}B) failed: {err}"));
        }
        Ok(ClBuffer {
            ctx: self,
            mem,
            bytes,
        })
    }

    pub fn write_slice<T>(&self, buf: &ClBuffer<'_>, offset_bytes: usize, data: &[T]) -> Result<(), String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(());
        }
        let err = unsafe {
            (self.api.clEnqueueWriteBuffer)(
                self.queue,
                buf.mem,
                CL_TRUE,
                offset_bytes,
                bytes,
                data.as_ptr() as *const c_void,
                0,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS {
            return Err(format!("clEnqueueWriteBuffer failed: {err}"));
        }
        Ok(())
    }

    /// Enqueue a non-blocking buffer write (`CL_FALSE`).
    ///
    /// # Safety
    /// The caller must keep `data` alive and unmodified at its current address
    /// until the returned [`ClEvent`] has completed (`wait()`).
    pub unsafe fn write_slice_async<T>(
        &self,
        buf: &ClBuffer<'_>,
        offset_bytes: usize,
        data: &[T],
    ) -> Result<Option<ClEvent<'_>>, String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(None);
        }
        let mut ev: cl_event = ptr::null_mut();
        let err = (self.api.clEnqueueWriteBuffer)(
            self.queue,
            buf.mem,
            CL_FALSE,
            offset_bytes,
            bytes,
            data.as_ptr() as *const c_void,
            0,
            ptr::null(),
            &mut ev,
        );
        if err != CL_SUCCESS {
            if !ev.is_null() {
                (self.api.clReleaseEvent)(ev);
            }
            return Err(format!("clEnqueueWriteBuffer(async) failed: {err}"));
        }
        if ev.is_null() {
            Ok(None)
        } else {
            Ok(Some(ClEvent { ctx: self, event: ev }))
        }
    }

    pub fn read_slice<T>(&self, buf: &ClBuffer<'_>, offset_bytes: usize, data: &mut [T]) -> Result<(), String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(());
        }
        let err = unsafe {
            (self.api.clEnqueueReadBuffer)(
                self.queue,
                buf.mem,
                CL_TRUE,
                offset_bytes,
                bytes,
                data.as_mut_ptr() as *mut c_void,
                0,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS {
            return Err(format!("clEnqueueReadBuffer failed: {err}"));
        }
        Ok(())
    }

    /// Enqueue a non-blocking buffer read (`CL_FALSE`).
    ///
    /// # Safety
    /// The caller must keep `data` alive and untouched until the returned
    /// [`ClEvent`] has completed (`wait()`).
    pub unsafe fn read_slice_async<T>(
        &self,
        buf: &ClBuffer<'_>,
        offset_bytes: usize,
        data: &mut [T],
    ) -> Result<Option<ClEvent<'_>>, String> {
        let bytes = std::mem::size_of_val(data);
        if bytes == 0 {
            return Ok(None);
        }
        let mut ev: cl_event = ptr::null_mut();
        let err = (self.api.clEnqueueReadBuffer)(
            self.queue,
            buf.mem,
            CL_FALSE,
            offset_bytes,
            bytes,
            data.as_mut_ptr() as *mut c_void,
            0,
            ptr::null(),
            &mut ev,
        );
        if err != CL_SUCCESS {
            if !ev.is_null() {
                (self.api.clReleaseEvent)(ev);
            }
            return Err(format!("clEnqueueReadBuffer(async) failed: {err}"));
        }
        if ev.is_null() {
            Ok(None)
        } else {
            Ok(Some(ClEvent { ctx: self, event: ev }))
        }
    }

    pub fn flush(&self) -> Result<(), String> {
        let err = unsafe { (self.api.clFlush)(self.queue) };
        if err != CL_SUCCESS {
            return Err(format!("clFlush failed: {err}"));
        }
        Ok(())
    }

    pub fn finish(&self) -> Result<(), String> {
        let err = unsafe { (self.api.clFinish)(self.queue) };
        if err != CL_SUCCESS {
            return Err(format!("clFinish failed: {err}"));
        }
        Ok(())
    }
}

impl Drop for ClContext {
    fn drop(&mut self) {
        unsafe {
            if !self.queue.is_null() {
                (self.api.clReleaseCommandQueue)(self.queue);
            }
            if !self.context.is_null() {
                (self.api.clReleaseContext)(self.context);
            }
        }
    }
}

pub struct ClEvent<'a> {
    ctx: &'a ClContext,
    event: cl_event,
}

impl ClEvent<'_> {
    pub fn wait(&self) -> Result<(), String> {
        if self.event.is_null() {
            return Ok(());
        }
        let err = unsafe { (self.ctx.api.clWaitForEvents)(1, &self.event) };
        if err != CL_SUCCESS {
            return Err(format!("clWaitForEvents failed: {err}"));
        }
        Ok(())
    }

    pub fn is_complete(&self) -> bool {
        if self.event.is_null() {
            return true;
        }
        let mut status: cl_int = 1;
        let err = unsafe {
            (self.ctx.api.clGetEventInfo)(
                self.event,
                CL_EVENT_COMMAND_EXECUTION_STATUS,
                std::mem::size_of::<cl_int>(),
                &mut status as *mut cl_int as *mut c_void,
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS {
            // Surface failure on wait() rather than polling forever.
            return true;
        }
        status <= CL_COMPLETE
    }
}

impl Drop for ClEvent<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.event.is_null() {
                (self.ctx.api.clReleaseEvent)(self.event);
            }
        }
    }
}

pub struct ClBuffer<'a> {
    ctx: &'a ClContext,
    pub mem: cl_mem,
    pub bytes: usize,
}

impl Drop for ClBuffer<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.mem.is_null() {
                (self.ctx.api.clReleaseMemObject)(self.mem);
            }
        }
    }
}

pub struct ClProgram<'a> {
    ctx: &'a ClContext,
    program: cl_program,
}

impl<'a> ClProgram<'a> {
    pub fn kernel(&self, name: &str) -> Result<ClKernel<'a>, String> {
        let cname = CString::new(name)
            .map_err(|e| format!("invalid OpenCL kernel name '{name}': {e}"))?;
        let mut err: cl_int = 0;
        let kernel = unsafe { (self.ctx.api.clCreateKernel)(self.program, cname.as_ptr(), &mut err) };
        if err != CL_SUCCESS || kernel.is_null() {
            return Err(format!("clCreateKernel({name}) failed: {err}"));
        }
        Ok(ClKernel {
            ctx: self.ctx,
            kernel,
            name: name.to_string(),
        })
    }
}

impl Drop for ClProgram<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.program.is_null() {
                (self.ctx.api.clReleaseProgram)(self.program);
            }
        }
    }
}

pub struct ClKernel<'a> {
    ctx: &'a ClContext,
    kernel: cl_kernel,
    name: String,
}

impl ClKernel<'_> {
    pub fn set_buf(&self, idx: cl_uint, buf: &ClBuffer<'_>) -> Result<(), String> {
        let mem = buf.mem;
        let err = unsafe {
            (self.ctx.api.clSetKernelArg)(
                self.kernel,
                idx,
                std::mem::size_of::<cl_mem>(),
                &mem as *const cl_mem as *const c_void,
            )
        };
        if err != CL_SUCCESS {
            return Err(format!("clSetKernelArg({}[{}]) failed: {err}", self.name, idx));
        }
        Ok(())
    }

    pub fn set_val<T: Sized>(&self, idx: cl_uint, val: &T) -> Result<(), String> {
        let err = unsafe {
            (self.ctx.api.clSetKernelArg)(
                self.kernel,
                idx,
                std::mem::size_of::<T>(),
                val as *const T as *const c_void,
            )
        };
        if err != CL_SUCCESS {
            return Err(format!("clSetKernelArg({}[{}]) failed: {err}", self.name, idx));
        }
        Ok(())
    }

    pub fn dispatch_1d(&self, global: usize, local: Option<usize>) -> Result<(), String> {
        if global == 0 {
            return Ok(());
        }
        let local_ptr = match local.as_ref() {
            Some(l) => l as *const usize,
            None => ptr::null(),
        };
        let err = unsafe {
            (self.ctx.api.clEnqueueNDRangeKernel)(
                self.ctx.queue,
                self.kernel,
                1,
                ptr::null(),
                &global,
                local_ptr,
                0,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS {
            return Err(format!("clEnqueueNDRangeKernel({}) failed: {err}", self.name));
        }
        Ok(())
    }

    pub fn dispatch_2d(&self, global: [usize; 2], local: Option<[usize; 2]>) -> Result<(), String> {
        if global[0] == 0 || global[1] == 0 {
            return Ok(());
        }
        let local_ptr = match local.as_ref() {
            Some(l) => l.as_ptr(),
            None => ptr::null(),
        };
        let err = unsafe {
            (self.ctx.api.clEnqueueNDRangeKernel)(
                self.ctx.queue,
                self.kernel,
                2,
                ptr::null(),
                global.as_ptr(),
                local_ptr,
                0,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if err != CL_SUCCESS {
            return Err(format!("clEnqueueNDRangeKernel({}) failed: {err}", self.name));
        }
        Ok(())
    }
}

impl Drop for ClKernel<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.kernel.is_null() {
                (self.ctx.api.clReleaseKernel)(self.kernel);
            }
        }
    }
}

/// Stages a 1..=3 byte slice into a zero-padded 4-byte stack buffer so OpenCL
/// `clCreateBuffer(..., size=4, CL_MEM_COPY_HOST_PTR, ...)` never reads past
/// the end of the caller's slice.
#[inline]
fn stage_small_copy(src: &[u8]) -> [u8; 4] {
    let mut padded = [0u8; 4];
    let n = src.len().min(4);
    padded[..n].copy_from_slice(&src[..n]);
    padded
}

/// Computes the OpenCL buffer allocation size and whether staging is needed.
#[inline]
fn copy_buffer_layout(raw_bytes: usize) -> (usize, bool) {
    if raw_bytes == 0 {
        (4, false)
    } else if raw_bytes < 4 {
        (4, true)
    } else {
        (raw_bytes, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_small_copy_pads_1_to_3_bytes_with_zeros() {
        assert_eq!(stage_small_copy(&[]), [0, 0, 0, 0]);
        assert_eq!(stage_small_copy(&[0xAB]), [0xAB, 0, 0, 0]);
        assert_eq!(stage_small_copy(&[1, 2]), [1, 2, 0, 0]);
        assert_eq!(stage_small_copy(&[3, 4, 5]), [3, 4, 5, 0]);
        assert_eq!(stage_small_copy(&[6, 7, 8, 9]), [6, 7, 8, 9]);
    }

    #[test]
    fn copy_buffer_layout_handles_empty_small_and_normal_slices() {
        assert_eq!(copy_buffer_layout(0), (4, false));
        assert_eq!(copy_buffer_layout(1), (4, true));
        assert_eq!(copy_buffer_layout(2), (4, true));
        assert_eq!(copy_buffer_layout(3), (4, true));
        assert_eq!(copy_buffer_layout(4), (4, false));
        assert_eq!(copy_buffer_layout(64), (64, false));
    }
}
