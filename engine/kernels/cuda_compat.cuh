// Single-source OpenCL -> CUDA/NVRTC compatibility shim.
// Zero external CUDA SDK headers required.

#ifndef DECAL_LAB_CUDA_COMPAT_CUH
#define DECAL_LAB_CUDA_COMPAT_CUH

typedef unsigned char uchar;
typedef unsigned short ushort;
typedef unsigned int uint;
typedef unsigned short half;

#define F3(a, b, c) make_float3((a), (b), (c))
#define F4(a, b, c, d) make_float4((a), (b), (c), (d))
#define F4_31(v3, w) make_float4((v3).x, (v3).y, (v3).z, (w))
#define UC4(a, b, c, d) make_uchar4((a), (b), (c), (d))
#define US4(a, b, c, d) make_ushort4((a), (b), (c), (d))
#define XYZ(v) make_float3((v).x, (v).y, (v).z)

#define EVAL_WARPS_PER_BLOCK 4
#define WARP_SYNC() __syncwarp(0xffffffffu)
#define LDG_F4(ptr, i) __ldg(&(ptr)[(i)])
#define LDG_F(ptr, i) __ldg(&(ptr)[(i)])
#define LDG_UC(ptr, i) __ldg(&(ptr)[(i)])

// float3 vector arithmetic matching OpenCL semantics
static __device__ __forceinline__ float3 operator+(float3 a, float3 b) {
    return make_float3(a.x + b.x, a.y + b.y, a.z + b.z);
}
static __device__ __forceinline__ float3 operator-(float3 a, float3 b) {
    return make_float3(a.x - b.x, a.y - b.y, a.z - b.z);
}
static __device__ __forceinline__ float3 operator-(float3 a) {
    return make_float3(-a.x, -a.y, -a.z);
}
static __device__ __forceinline__ float3 operator*(float3 a, float3 b) {
    return make_float3(a.x * b.x, a.y * b.y, a.z * b.z);
}
static __device__ __forceinline__ float3 operator*(float3 a, float s) {
    return make_float3(a.x * s, a.y * s, a.z * s);
}
static __device__ __forceinline__ float3 operator*(float s, float3 a) {
    return make_float3(s * a.x, s * a.y, s * a.z);
}
static __device__ __forceinline__ float3 operator/(float3 a, float s) {
    float inv = 1.0f / s;
    return make_float3(a.x * inv, a.y * inv, a.z * inv);
}
static __device__ __forceinline__ float3& operator+=(float3& a, float3 b) {
    a.x += b.x;
    a.y += b.y;
    a.z += b.z;
    return a;
}
static __device__ __forceinline__ float dot(float3 a, float3 b) {
    return fmaf(a.x, b.x, fmaf(a.y, b.y, a.z * b.z));
}
static __device__ __forceinline__ float3 round(float3 a) {
    return make_float3(rintf(a.x), rintf(a.y), rintf(a.z));
}

// OpenCL math / bit helpers
static __device__ __forceinline__ float clamp(float x, float lo, float hi) {
    return fminf(fmaxf(x, lo), hi);
}
static __device__ __forceinline__ int clamp(int x, int lo, int hi) {
    return x < lo ? lo : (x > hi ? hi : x);
}
static __device__ __forceinline__ float3 clamp(float3 v, float lo, float hi) {
    return make_float3(clamp(v.x, lo, hi), clamp(v.y, lo, hi), clamp(v.z, lo, hi));
}
static __device__ __forceinline__ int clz(uint x) {
    return __clz((int)x);
}
static __device__ __forceinline__ float mix(float a, float b, float t) {
    return fmaf(t, b - a, a);
}
static __device__ __forceinline__ float native_sqrt(float x) {
    return sqrtf(x);
}
static __device__ __forceinline__ float native_recip(float x) {
    float y;
    asm("rcp.approx.f32 %0, %1;" : "=f"(y) : "f"(x));
    return y;
}
static __device__ __forceinline__ float native_cos(float x) {
    return __cosf(x);
}
static __device__ __forceinline__ float native_sin(float x) {
    return __sinf(x);
}
static __device__ __forceinline__ uint mul_hi(uint a, uint b) {
    return __umulhi(a, b);
}
static __device__ __forceinline__ uint as_uint(float x) {
    return __float_as_uint(x);
}
static __device__ __forceinline__ float as_float(uint x) {
    return __uint_as_float(x);
}

// OpenCL work-item & synchronization helpers
static __device__ __forceinline__ int get_global_id(int dim) {
    if (dim == 0) return (int)(blockIdx.x * blockDim.x + threadIdx.x);
    if (dim == 1) return (int)(blockIdx.y * blockDim.y + threadIdx.y);
    return (int)(blockIdx.z * blockDim.z + threadIdx.z);
}
static __device__ __forceinline__ int get_local_id(int dim) {
    if (dim == 0) return (int)threadIdx.x;
    if (dim == 1) return (int)threadIdx.y;
    return (int)threadIdx.z;
}
static __device__ __forceinline__ int get_group_id(int dim) {
    if (dim == 0) return (int)blockIdx.x;
    if (dim == 1) return (int)blockIdx.y;
    return (int)blockIdx.z;
}
static __device__ __forceinline__ int get_local_size(int dim) {
    if (dim == 0) return (int)blockDim.x;
    if (dim == 1) return (int)blockDim.y;
    return (int)blockDim.z;
}
static __device__ __forceinline__ int get_num_groups(int dim) {
    if (dim == 0) return (int)gridDim.x;
    if (dim == 1) return (int)gridDim.y;
    return (int)gridDim.z;
}

#define CLK_LOCAL_MEM_FENCE 0
#define barrier(flags) __syncthreads()

static __device__ __forceinline__ uint atomic_add(uint* p, uint v) {
    return atomicAdd(p, v);
}
static __device__ __forceinline__ int atomic_or(int* p, int v) {
    return atomicOr(p, v);
}
static __device__ __forceinline__ uint atomic_or(uint* p, uint v) {
    return atomicOr(p, v);
}
static __device__ __forceinline__ uint atomic_inc(uint* p) {
    return atomicAdd(p, 1u);
}

// Warp-level subgroup reductions (all 32 lanes receive result, matching OpenCL sub_group_reduce_*)
#define USE_SUBGROUPS 1

static __device__ __forceinline__ float sub_group_reduce_add(float v) {
    v += __shfl_xor_sync(0xffffffffu, v, 16);
    v += __shfl_xor_sync(0xffffffffu, v, 8);
    v += __shfl_xor_sync(0xffffffffu, v, 4);
    v += __shfl_xor_sync(0xffffffffu, v, 2);
    v += __shfl_xor_sync(0xffffffffu, v, 1);
    return v;
}
static __device__ __forceinline__ float sub_group_reduce_max(float v) {
    v = fmaxf(v, __shfl_xor_sync(0xffffffffu, v, 16));
    v = fmaxf(v, __shfl_xor_sync(0xffffffffu, v, 8));
    v = fmaxf(v, __shfl_xor_sync(0xffffffffu, v, 4));
    v = fmaxf(v, __shfl_xor_sync(0xffffffffu, v, 2));
    v = fmaxf(v, __shfl_xor_sync(0xffffffffu, v, 1));
    return v;
}
static __device__ __forceinline__ int sub_group_reduce_max(int v) {
    int o;
    o = __shfl_xor_sync(0xffffffffu, v, 16); v = o > v ? o : v;
    o = __shfl_xor_sync(0xffffffffu, v, 8);  v = o > v ? o : v;
    o = __shfl_xor_sync(0xffffffffu, v, 4);  v = o > v ? o : v;
    o = __shfl_xor_sync(0xffffffffu, v, 2);  v = o > v ? o : v;
    o = __shfl_xor_sync(0xffffffffu, v, 1);  v = o > v ? o : v;
    return v;
}
static __device__ __forceinline__ float sub_group_reduce_min(float v) {
    v = fminf(v, __shfl_xor_sync(0xffffffffu, v, 16));
    v = fminf(v, __shfl_xor_sync(0xffffffffu, v, 8));
    v = fminf(v, __shfl_xor_sync(0xffffffffu, v, 4));
    v = fminf(v, __shfl_xor_sync(0xffffffffu, v, 2));
    v = fminf(v, __shfl_xor_sync(0xffffffffu, v, 1));
    return v;
}
static __device__ __forceinline__ float sub_group_broadcast(float v, uint lane) {
    return __shfl_sync(0xffffffffu, v, (int)lane);
}

// Inline PTX fp16 <-> fp32 helpers (zero external headers)
static __device__ __forceinline__ float half_bits_to_float(ushort h) {
    float f;
    asm("cvt.f32.f16 %0, %1;" : "=f"(f) : "h"(h));
    return f;
}
static __device__ __forceinline__ ushort float_to_half_bits(float f) {
    ushort h;
    asm("cvt.rn.f16.f32 %0, %1;" : "=h"(h) : "f"(f));
    return h;
}

// OpenCL qualifier macros (keep `inline` LAST so helpers above compile normally)
#define __kernel extern "C" __global__
#define __global
#define __local __shared__
#define __local_ptr
#define __constant __device__ __constant__
#define EVAL_SG_ATTR
#define inline static __device__ __forceinline__

#endif
