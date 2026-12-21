use crate::cuda_ffi::{CudaBuffer, CudaContext, CudaEvent, CudaKernel, CudaProgram};
use crate::opencl_ffi::{ClBuffer, ClContext, ClEvent, ClKernel, ClProgram};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    OpenCl,
    Cuda,
}

pub struct GpuDeviceInfo {
    pub name: String,
    pub vendor: String,
    pub is_gpu: bool,
    pub is_discrete: bool,
    pub vram_mb: u64,
    pub compute_units: u32,
    pub max_work_group_size: usize,
    pub compute_cap: Option<(i32, i32)>,
    pub extensions: String,
    pub nvrtc_path: Option<String>,
}

pub enum GpuContext {
    OpenCl(ClContext),
    Cuda(CudaContext),
}

impl GpuContext {
    pub fn kind(&self) -> BackendKind {
        match self {
            GpuContext::OpenCl(_) => BackendKind::OpenCl,
            GpuContext::Cuda(_) => BackendKind::Cuda,
        }
    }

    pub fn device_info(&self) -> GpuDeviceInfo {
        match self {
            GpuContext::OpenCl(c) => GpuDeviceInfo {
                name: c.device.display_name().to_string(),
                vendor: c.device.vendor.clone(),
                is_gpu: c.device.is_gpu,
                is_discrete: c.device.is_discrete,
                vram_mb: c.device.vram_mb,
                compute_units: c.device.compute_units,
                max_work_group_size: c.device.max_work_group_size,
                compute_cap: None,
                extensions: c.device.extensions.clone(),
                nvrtc_path: None,
            },
            GpuContext::Cuda(c) => GpuDeviceInfo {
                name: c.device.display_name().to_string(),
                vendor: c.device.vendor.clone(),
                is_gpu: c.device.is_gpu,
                is_discrete: c.device.is_discrete,
                vram_mb: c.device.vram_mb,
                compute_units: c.device.compute_units,
                max_work_group_size: c.device.max_work_group_size,
                compute_cap: Some(c.device.compute_cap),
                extensions: String::new(),
                nvrtc_path: Some(c.device.nvrtc_path.clone()),
            },
        }
    }

    pub fn build_opencl(&self, source: &str, opts: &str) -> Result<GpuProgram<'_>, String> {
        match self {
            GpuContext::OpenCl(c) => Ok(GpuProgram::OpenCl(c.build_program(source, opts)?)),
            GpuContext::Cuda(_) => Err("internal error: build_opencl called on CUDA context".into()),
        }
    }

    pub fn build_cuda(&self, source: &str, opts: &[String]) -> Result<GpuProgram<'_>, String> {
        match self {
            GpuContext::Cuda(c) => Ok(GpuProgram::Cuda(c.build_program(source, opts)?)),
            GpuContext::OpenCl(_) => Err("internal error: build_cuda called on OpenCL context".into()),
        }
    }

    pub fn alloc_rw(&self, bytes: usize) -> Result<GpuBuffer<'_>, String> {
        match self {
            GpuContext::OpenCl(c) => Ok(GpuBuffer::OpenCl(c.alloc_rw(bytes)?)),
            GpuContext::Cuda(c) => Ok(GpuBuffer::Cuda(c.alloc_rw(bytes)?)),
        }
    }

    pub fn alloc_rw_copy<T>(&self, data: &[T]) -> Result<GpuBuffer<'_>, String> {
        match self {
            GpuContext::OpenCl(c) => Ok(GpuBuffer::OpenCl(c.alloc_rw_copy(data)?)),
            GpuContext::Cuda(c) => Ok(GpuBuffer::Cuda(c.alloc_rw_copy(data)?)),
        }
    }

    pub fn alloc_ro_copy<T>(&self, data: &[T]) -> Result<GpuBuffer<'_>, String> {
        match self {
            GpuContext::OpenCl(c) => Ok(GpuBuffer::OpenCl(c.alloc_ro_copy(data)?)),
            GpuContext::Cuda(c) => Ok(GpuBuffer::Cuda(c.alloc_ro_copy(data)?)),
        }
    }

    pub unsafe fn write_slice_async<T>(
        &self,
        buf: &GpuBuffer<'_>,
        offset_bytes: usize,
        data: &[T],
    ) -> Result<Option<GpuEvent<'_>>, String> {
        match (self, buf) {
            (GpuContext::OpenCl(c), GpuBuffer::OpenCl(b)) => {
                Ok(c.write_slice_async(b, offset_bytes, data)?.map(GpuEvent::OpenCl))
            }
            (GpuContext::Cuda(c), GpuBuffer::Cuda(b)) => {
                Ok(c.write_slice_async(b, offset_bytes, data)?.map(GpuEvent::Cuda))
            }
            _ => Err("mismatched GPU backend buffer".into()),
        }
    }

    pub fn read_slice<T>(
        &self,
        buf: &GpuBuffer<'_>,
        offset_bytes: usize,
        data: &mut [T],
    ) -> Result<(), String> {
        match (self, buf) {
            (GpuContext::OpenCl(c), GpuBuffer::OpenCl(b)) => c.read_slice(b, offset_bytes, data),
            (GpuContext::Cuda(c), GpuBuffer::Cuda(b)) => c.read_slice(b, offset_bytes, data),
            _ => Err("mismatched GPU backend buffer".into()),
        }
    }

    pub unsafe fn read_slice_async<T>(
        &self,
        buf: &GpuBuffer<'_>,
        offset_bytes: usize,
        data: &mut [T],
    ) -> Result<Option<GpuEvent<'_>>, String> {
        match (self, buf) {
            (GpuContext::OpenCl(c), GpuBuffer::OpenCl(b)) => {
                Ok(c.read_slice_async(b, offset_bytes, data)?.map(GpuEvent::OpenCl))
            }
            (GpuContext::Cuda(c), GpuBuffer::Cuda(b)) => {
                Ok(c.read_slice_async(b, offset_bytes, data)?.map(GpuEvent::Cuda))
            }
            _ => Err("mismatched GPU backend buffer".into()),
        }
    }

    pub fn flush(&self) -> Result<(), String> {
        match self {
            GpuContext::OpenCl(c) => c.flush(),
            GpuContext::Cuda(c) => c.flush(),
        }
    }

    pub fn finish(&self) -> Result<(), String> {
        match self {
            GpuContext::OpenCl(c) => c.finish(),
            GpuContext::Cuda(c) => c.finish(),
        }
    }
}

pub enum GpuBuffer<'a> {
    OpenCl(ClBuffer<'a>),
    Cuda(CudaBuffer<'a>),
}

pub enum GpuEvent<'a> {
    OpenCl(ClEvent<'a>),
    Cuda(CudaEvent<'a>),
}

impl GpuEvent<'_> {
    pub fn wait(&self) -> Result<(), String> {
        match self {
            GpuEvent::OpenCl(e) => e.wait(),
            GpuEvent::Cuda(e) => e.wait(),
        }
    }

    pub fn is_complete(&self) -> bool {
        match self {
            GpuEvent::OpenCl(e) => e.is_complete(),
            GpuEvent::Cuda(e) => e.is_complete(),
        }
    }
}

pub enum GpuProgram<'a> {
    OpenCl(ClProgram<'a>),
    Cuda(CudaProgram<'a>),
}

impl<'a> GpuProgram<'a> {
    pub fn kernel(&self, name: &str) -> Result<GpuKernel<'a>, String> {
        match self {
            GpuProgram::OpenCl(p) => Ok(GpuKernel::OpenCl(p.kernel(name)?)),
            GpuProgram::Cuda(p) => Ok(GpuKernel::Cuda(p.kernel(name)?)),
        }
    }
}

pub enum GpuKernel<'a> {
    OpenCl(ClKernel<'a>),
    Cuda(CudaKernel<'a>),
}

impl GpuKernel<'_> {
    pub fn set_buf(&self, idx: u32, buf: &GpuBuffer<'_>) -> Result<(), String> {
        match (self, buf) {
            (GpuKernel::OpenCl(k), GpuBuffer::OpenCl(b)) => k.set_buf(idx, b),
            (GpuKernel::Cuda(k), GpuBuffer::Cuda(b)) => k.set_buf(idx, b),
            _ => Err("mismatched GPU backend kernel/buffer".into()),
        }
    }

    pub fn set_val<T: Sized>(&self, idx: u32, val: &T) -> Result<(), String> {
        match self {
            GpuKernel::OpenCl(k) => k.set_val(idx, val),
            GpuKernel::Cuda(k) => k.set_val(idx, val),
        }
    }

    pub fn dispatch_1d(&self, global: usize, local: Option<usize>) -> Result<(), String> {
        match self {
            GpuKernel::OpenCl(k) => k.dispatch_1d(global, local),
            GpuKernel::Cuda(k) => k.dispatch_1d(global, local),
        }
    }

    pub fn dispatch_2d(&self, global: [usize; 2], local: Option<[usize; 2]>) -> Result<(), String> {
        match self {
            GpuKernel::OpenCl(k) => k.dispatch_2d(global, local),
            GpuKernel::Cuda(k) => k.dispatch_2d(global, local),
        }
    }
}
