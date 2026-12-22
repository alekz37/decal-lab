// Common structs, RNG, color space, FH6 geometry + skew + gradient masks.

#ifndef EVAL_WG_SIZE
#define EVAL_WG_SIZE 64
#endif

#ifndef HC_WG_SIZE
#define HC_WG_SIZE EVAL_WG_SIZE
#endif

#if defined(USE_SUBGROUPS) && !defined(__CUDACC__)
#pragma OPENCL EXTENSION cl_khr_subgroups : enable
#endif

#ifndef __CUDACC__
#define F3(a, b, c) (float3)((a), (b), (c))
#define F4(a, b, c, d) (float4)((a), (b), (c), (d))
#define F4_31(v3, w) (float4)((v3), (w))
#define UC4(a, b, c, d) (uchar4)((a), (b), (c), (d))
#define US4(a, b, c, d) (ushort4)((a), (b), (c), (d))
#define XYZ(v) ((v).xyz)
#define EVAL_WARPS_PER_BLOCK 1
#define WARP_SYNC() barrier(CLK_LOCAL_MEM_FENCE)
#define LDG_F4(ptr, i) ((ptr)[(i)])
#define LDG_F(ptr, i) ((ptr)[(i)])
#define LDG_UC(ptr, i) ((ptr)[(i)])
#define __local_ptr __local
#ifdef USE_INTEL_REQD_SG
#define EVAL_SG_ATTR __attribute__((intel_reqd_sub_group_size(EVAL_WG_SIZE)))
#else
#define EVAL_SG_ATTR
#endif

inline float4 load_lab4(__global const half *buf, int idx) {
    return vload_half4((size_t)idx, buf);
}

inline float load_lab_w(__global const half *buf, int idx) {
    return vload_half((size_t)idx * 4u + 3u, buf);
}

inline void store_lab4(__global half *buf, int idx, float4 v) {
    v.w = clamp(v.w, -65000.0f, 65000.0f);
    vstore_half4(v, (size_t)idx, buf);
}

inline void store_lab_w(__global half *buf, int idx, float w) {
    vstore_half(clamp(w, -65000.0f, 65000.0f), (size_t)idx * 4u + 3u, buf);
}
#else
inline float4 load_lab4(__global const half *buf, int idx) {
    ushort4 q = __ldg(((const ushort4 *)buf) + idx);
    return F4(
        half_bits_to_float(q.x),
        half_bits_to_float(q.y),
        half_bits_to_float(q.z),
        half_bits_to_float(q.w)
    );
}

inline float load_lab_w(__global const half *buf, int idx) {
    ushort h = __ldg(buf + (size_t)idx * 4u + 3u);
    return half_bits_to_float(h);
}

inline void store_lab4(__global half *buf, int idx, float4 v) {
    v.w = clamp(v.w, -65000.0f, 65000.0f);
    ushort4 q = US4(
        float_to_half_bits(v.x),
        float_to_half_bits(v.y),
        float_to_half_bits(v.z),
        float_to_half_bits(v.w)
    );
    ((ushort4 *)buf)[idx] = q;
}

inline void store_lab_w(__global half *buf, int idx, float w) {
    buf[(size_t)idx * 4u + 3u] = float_to_half_bits(clamp(w, -65000.0f, 65000.0f));
}
#endif

#ifndef M_PI_F
#define M_PI_F 3.14159265358979323846f
#endif

#define NUM_PRIMS 10

// Shape type IDs:
//  1  = axis-aligned rectangle (background)
//  2  = rotated rectangle (0x0065)
//  4  = rotated triangle (0x0067)
// 16  = rotated ellipse (0x0066)
// 32  = half circle (0x006D)
// 64  = right triangle (0x0068)
// 65  = quarter circle (0x0082)
// 66  = concave corner / spandrel (0x008A)
// 67  = quarter arc (0x0081)
// 68  = radial gradient (0x00E4)
// 69  = linear gradient (0x00D5)

typedef struct __attribute__((aligned(16))) {
    float x;
    float y;
    float w;
    float h;
    float rot_deg;
    int shape_type;
    uchar r;
    uchar g;
    uchar b;
    uchar a;
    float delta;
    int bx0;
    int by0;
    int bx1;
    int by1;
    float skew;
    int _pad0;
    int _pad1;
    int _pad2;
} GpuShape;

inline bool is_gradient_shape(int stype) {
    return (stype == 68 || stype == 69);
}

inline bool supports_skew(int stype) {
    return (stype != 1 && stype != 16 && stype != 68);
}

inline int prim_index_from_type(int stype) {
    switch (stype) {
        case 16: return 0;
        case 2:  return 1;
        case 4:  return 2;
        case 32: return 3;
        case 64: return 4;
        case 65: return 5;
        case 66: return 6;
        case 67: return 7;
        case 68: return 8;
        case 69: return 9;
        default: return 0;
    }
}

inline int type_from_prim_index(int idx) {
    switch (idx) {
        case 0: return 16;
        case 1: return 2;
        case 2: return 4;
        case 3: return 32;
        case 4: return 64;
        case 5: return 65;
        case 6: return 66;
        case 7: return 67;
        case 8: return 68;
        case 9: return 69;
        default: return 16;
    }
}

inline uint pcg32_hash(uint state) {
    state = state * 747796405u + 2891336453u;
    uint word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

inline uint rng_next(uint *state) {
    *state = (*state) * 747796405u + 2891336453u;
    uint word = (((*state) >> (((*state) >> 28u) + 4u)) ^ (*state)) * 277803737u;
    return (word >> 22u) ^ word;
}

inline float rng_f01(uint *state) {
    return (float)(rng_next(state) & 0x00FFFFFFu) * (1.0f / 16777216.0f);
}

__constant float SRGB_TO_LIN_LUT[257] = {
    0.00000000e+00f, 3.03526984e-04f, 6.07053967e-04f, 9.10580951e-04f, 1.21410793e-03f, 1.51763492e-03f, 1.82116190e-03f, 2.12468888e-03f,
    2.42821587e-03f, 2.73174285e-03f, 3.03526984e-03f, 3.34653576e-03f, 3.67650732e-03f, 4.02471702e-03f, 4.39144204e-03f, 4.77695348e-03f,
    5.18151670e-03f, 5.60539162e-03f, 6.04883302e-03f, 6.51209079e-03f, 6.99541019e-03f, 7.49903204e-03f, 8.02319299e-03f, 8.56812562e-03f,
    9.13405870e-03f, 9.72121732e-03f, 1.03298230e-02f, 1.09600940e-02f, 1.16122452e-02f, 1.22864884e-02f, 1.29830323e-02f, 1.37020830e-02f,
    1.44438436e-02f, 1.52085144e-02f, 1.59962934e-02f, 1.68073758e-02f, 1.76419545e-02f, 1.85002201e-02f, 1.93823610e-02f, 2.02885631e-02f,
    2.12190104e-02f, 2.21738848e-02f, 2.31533662e-02f, 2.41576324e-02f, 2.51868596e-02f, 2.62412219e-02f, 2.73208916e-02f, 2.84260395e-02f,
    2.95568344e-02f, 3.07134437e-02f, 3.18960331e-02f, 3.31047666e-02f, 3.43398068e-02f, 3.56013149e-02f, 3.68894504e-02f, 3.82043716e-02f,
    3.95462353e-02f, 4.09151969e-02f, 4.23114106e-02f, 4.37350293e-02f, 4.51862044e-02f, 4.66650863e-02f, 4.81718242e-02f, 4.97065660e-02f,
    5.12694584e-02f, 5.28606470e-02f, 5.44802764e-02f, 5.61284900e-02f, 5.78054302e-02f, 5.95112382e-02f, 6.12460542e-02f, 6.30100177e-02f,
    6.48032667e-02f, 6.66259386e-02f, 6.84781698e-02f, 7.03600957e-02f, 7.22718507e-02f, 7.42135684e-02f, 7.61853815e-02f, 7.81874218e-02f,
    8.02198203e-02f, 8.22827071e-02f, 8.43762115e-02f, 8.65004620e-02f, 8.86555863e-02f, 9.08417112e-02f, 9.30589628e-02f, 9.53074666e-02f,
    9.75873471e-02f, 9.98987282e-02f, 1.02241733e-01f, 1.04616484e-01f, 1.07023103e-01f, 1.09461711e-01f, 1.11932428e-01f, 1.14435374e-01f,
    1.16970668e-01f, 1.19538428e-01f, 1.22138772e-01f, 1.24771818e-01f, 1.27437680e-01f, 1.30136477e-01f, 1.32868322e-01f, 1.35633330e-01f,
    1.38431615e-01f, 1.41263291e-01f, 1.44128471e-01f, 1.47027266e-01f, 1.49959790e-01f, 1.52926152e-01f, 1.55926464e-01f, 1.58960835e-01f,
    1.62029376e-01f, 1.65132195e-01f, 1.68269400e-01f, 1.71441101e-01f, 1.74647404e-01f, 1.77888416e-01f, 1.81164244e-01f, 1.84474995e-01f,
    1.87820772e-01f, 1.91201683e-01f, 1.94617830e-01f, 1.98069320e-01f, 2.01556254e-01f, 2.05078736e-01f, 2.08636870e-01f, 2.12230757e-01f,
    2.15860500e-01f, 2.19526200e-01f, 2.23227957e-01f, 2.26965874e-01f, 2.30740049e-01f, 2.34550582e-01f, 2.38397574e-01f, 2.42281122e-01f,
    2.46201327e-01f, 2.50158285e-01f, 2.54152094e-01f, 2.58182853e-01f, 2.62250658e-01f, 2.66355605e-01f, 2.70497791e-01f, 2.74677312e-01f,
    2.78894263e-01f, 2.83148740e-01f, 2.87440838e-01f, 2.91770650e-01f, 2.96138271e-01f, 3.00543794e-01f, 3.04987314e-01f, 3.09468923e-01f,
    3.13988713e-01f, 3.18546778e-01f, 3.23143209e-01f, 3.27778098e-01f, 3.32451536e-01f, 3.37163615e-01f, 3.41914425e-01f, 3.46704056e-01f,
    3.51532600e-01f, 3.56400144e-01f, 3.61306780e-01f, 3.66252596e-01f, 3.71237680e-01f, 3.76262123e-01f, 3.81326011e-01f, 3.86429434e-01f,
    3.91572478e-01f, 3.96755231e-01f, 4.01977780e-01f, 4.07240212e-01f, 4.12542613e-01f, 4.17885071e-01f, 4.23267670e-01f, 4.28690497e-01f,
    4.34153636e-01f, 4.39657174e-01f, 4.45201195e-01f, 4.50785783e-01f, 4.56411023e-01f, 4.62077000e-01f, 4.67783796e-01f, 4.73531496e-01f,
    4.79320183e-01f, 4.85149940e-01f, 4.91020850e-01f, 4.96932995e-01f, 5.02886458e-01f, 5.08881321e-01f, 5.14917665e-01f, 5.20995573e-01f,
    5.27115126e-01f, 5.33276404e-01f, 5.39479489e-01f, 5.45724461e-01f, 5.52011402e-01f, 5.58340390e-01f, 5.64711506e-01f, 5.71124829e-01f,
    5.77580440e-01f, 5.84078418e-01f, 5.90618841e-01f, 5.97201788e-01f, 6.03827339e-01f, 6.10495571e-01f, 6.17206562e-01f, 6.23960392e-01f,
    6.30757136e-01f, 6.37596874e-01f, 6.44479682e-01f, 6.51405637e-01f, 6.58374817e-01f, 6.65387298e-01f, 6.72443157e-01f, 6.79542470e-01f,
    6.86685312e-01f, 6.93871761e-01f, 7.01101892e-01f, 7.08375780e-01f, 7.15693501e-01f, 7.23055129e-01f, 7.30460740e-01f, 7.37910409e-01f,
    7.45404210e-01f, 7.52942217e-01f, 7.60524505e-01f, 7.68151147e-01f, 7.75822218e-01f, 7.83537792e-01f, 7.91297940e-01f, 7.99102738e-01f,
    8.06952258e-01f, 8.14846572e-01f, 8.22785754e-01f, 8.30769877e-01f, 8.38799012e-01f, 8.46873232e-01f, 8.54992608e-01f, 8.63157213e-01f,
    8.71367119e-01f, 8.79622397e-01f, 8.87923118e-01f, 8.96269353e-01f, 9.04661174e-01f, 9.13098652e-01f, 9.21581856e-01f, 9.30110858e-01f,
    9.38685728e-01f, 9.47306537e-01f, 9.55973353e-01f, 9.64686248e-01f, 9.73445290e-01f, 9.82250550e-01f, 9.91102097e-01f, 1.00000000e+00f,
    1.00000000e+00f
};

inline float srgb_to_linear_c(float u) {
    float uc = clamp(u, 0.0f, 255.0f);
    int idx = min(255, (int)uc);
    float frac = uc - (float)idx;
    float v0 = SRGB_TO_LIN_LUT[idx];
    float v1 = SRGB_TO_LIN_LUT[idx + 1];
    return fma(frac, v1 - v0, v0);
}

inline float fast_cbrt(float x) {
    if (x <= 1e-12f) return 0.0f;
    uint bits = as_uint(x);
    float y = as_float(mul_hi(bits, 0x55555556u) + 0x2a517d3cu);
    float y3 = y * y * y;
    y *= (y3 + 2.0f * x) * native_recip(2.0f * y3 + x);
    y = fma(0.66666667f, y, 0.33333334f * x * native_recip(y * y));
    return y;
}

#ifdef __CUDACC__
#define DL_STATIC_INLINE inline
#else
#define DL_STATIC_INLINE static inline
#endif

DL_STATIC_INLINE float3 rgb255_to_oklab(float r, float g, float b) {
    float lr = srgb_to_linear_c(r);
    float lg = srgb_to_linear_c(g);
    float lb = srgb_to_linear_c(b);

    float l = 0.4122214708f * lr + 0.5363325363f * lg + 0.0514459929f * lb;
    float m = 0.2119034982f * lr + 0.6806995451f * lg + 0.1073969566f * lb;
    float s = 0.0883024619f * lr + 0.2817188376f * lg + 0.6299787005f * lb;

    float l_ = fast_cbrt(l);
    float m_ = fast_cbrt(m);
    float s_ = fast_cbrt(s);

    float L = 0.2104542553f * l_ + 0.7936177850f * m_ - 0.0040720468f * s_;
    float A = 1.9779984951f * l_ - 2.4285922050f * m_ + 0.4505937099f * s_;
    float B = 0.0259040371f * l_ + 0.7827717662f * m_ - 0.8086757660f * s_;
    return F3(L * 100.0f, A * 100.0f, B * 100.0f);
}

inline float linear_to_srgb_c(float x) {
    float c = clamp(x, 0.0f, 1.0f);
    float s = (c <= 0.0031308f) ? (12.92f * c) : (1.055f * pow(c, 1.0f / 2.4f) - 0.055f);
    return clamp(s * 255.0f, 0.0f, 255.0f);
}

DL_STATIC_INLINE float3 oklab_to_rgb255(float3 lab) {
    float L = lab.x * 0.01f;
    float A = lab.y * 0.01f;
    float B = lab.z * 0.01f;

    float l_ = L + 0.3963377774f * A + 0.2158037573f * B;
    float m_ = L - 0.1055613458f * A - 0.0638541728f * B;
    float s_ = L - 0.0894841775f * A - 1.2914855480f * B;

    float l = l_ * l_ * l_;
    float m = m_ * m_ * m_;
    float s = s_ * s_ * s_;

    float lr =  4.0767416621f * l - 3.3077115913f * m + 0.2309699292f * s;
    float lg = -1.2684380046f * l + 2.6097574011f * m - 0.3413193965f * s;
    float lb = -0.0041960863f * l - 0.7034186147f * m + 1.7076147010f * s;

    return F3(linear_to_srgb_c(lr), linear_to_srgb_c(lg), linear_to_srgb_c(lb));
}

inline float oklab_dist(float3 a, float3 b) {
    float3 d = a - b;
    return native_sqrt(dot(d, d));
}

inline float perceptual_energy(float3 a, float3 b) {
    float d = oklab_dist(a, b);
    return d + 0.025f * d * d;
}

inline void ellipse_bbox_sc(
    int cx, int cy, int w, int h, float s, float c,
    int img_w, int img_h,
    int *bx0, int *by0, int *bx1, int *by1
) {
    float fw = (float)w;
    float fh = (float)h;
    int hx = (int)ceil(native_sqrt(fw * fw * c * c + fh * fh * s * s)) + 1;
    int hy = (int)ceil(native_sqrt(fw * fw * s * s + fh * fh * c * c)) + 1;
    *bx0 = max(0, cx - hx);
    *by0 = max(0, cy - hy);
    *bx1 = min(img_w - 1, cx + hx);
    *by1 = min(img_h - 1, cy + hy);
}

inline void sheared_box_bbox_sc(
    int cx, int cy, int hw, int hh, float s, float c, float skew,
    int img_w, int img_h,
    int *bx0, int *by0, int *bx1, int *by1
) {
    float fw = (float)hw;
    float fh = (float)hh;
    float sh = fabs(skew) * fh;
    float ex0 = fabs((fw + sh) * c - fh * s);
    float ex1 = fabs((fw + sh) * c + fh * s);
    float ey0 = fabs((fw + sh) * s + fh * c);
    float ey1 = fabs((fw + sh) * s - fh * c);
    int hx = (int)ceil(fmax(ex0, ex1)) + 1;
    int hy = (int)ceil(fmax(ey0, ey1)) + 1;
    *bx0 = max(0, cx - hx);
    *by0 = max(0, cy - hy);
    *bx1 = min(img_w - 1, cx + hx);
    *by1 = min(img_h - 1, cy + hy);
}

inline void shape_bbox_skew_sc(
    int shape_type, int cx, int cy, int w, int h, float s, float c, float skew,
    int img_w, int img_h,
    int *bx0, int *by0, int *bx1, int *by1
) {
    if (shape_type == 16) {
        ellipse_bbox_sc(cx, cy, w, h, s, c, img_w, img_h, bx0, by0, bx1, by1);
    } else {
        float eff_skew = (shape_type == 68) ? 0.0f : skew;
        sheared_box_bbox_sc(cx, cy, w, h, s, c, eff_skew, img_w, img_h, bx0, by0, bx1, by1);
    }
}

inline void shape_bbox_sc(
    int shape_type, int cx, int cy, int w, int h, float s, float c,
    int img_w, int img_h,
    int *bx0, int *by0, int *bx1, int *by1
) {
    shape_bbox_skew_sc(shape_type, cx, cy, w, h, s, c, 0.0f, img_w, img_h, bx0, by0, bx1, by1);
}

inline void shape_params_from_wh(
    int stype, int ew, int eh,
    __local_ptr float *w_param, __local_ptr float *h_param
) {
    float fw = max(1.0f, (float)ew);
    float fh = max(1.0f, (float)eh);
    if (stype == 16) {
        *w_param = 1.0f / (fw * fw);
        *h_param = 1.0f / (fh * fh);
    } else {
        *w_param = 1.0f / fw;
        *h_param = 1.0f / fh;
    }
}

// Unified analytic FH6 mask in [0.0f, 1.0f] with optional skew.
// For stype == 16: w_param = 1/(w*w), h_param = 1/(h*h).
// For all others:  w_param = 1/max(1, hw), h_param = 1/max(1, hh).
inline float shape_mask_fh6(
    int shape_type,
    int px, int py,
    float cx, float cy, float w_param, float h_param, float s, float c, float skew
) {
    float dx = (float)px - cx;
    float dy = (float)py - cy;
    if (shape_type == 16) {
        float uw = dx * c + dy * s;
        float uh = dx * s - dy * c;
        return ((uw * uw * w_param + uh * uh * h_param) <= 1.0f) ? 1.0f : 0.0f;
    }

    float lx = dx * c + dy * s;
    float ly = -dx * s + dy * c;
    float eff_skew = (shape_type == 68) ? 0.0f : skew;
    float u = (lx - eff_skew * ly) * w_param;
    float v = ly * h_param;

    if (shape_type == 68) {
        float r2 = u * u + v * v;
        if (r2 >= 1.0f) return 0.0f;
        return clamp(1.0f - native_sqrt(r2), 0.0f, 1.0f);
    }

    if (fabs(u) > 1.0f + 1e-4f || fabs(v) > 1.0f + 1e-4f) {
        return 0.0f;
    }

    if (shape_type == 2) {
        return 1.0f;
    } else if (shape_type == 4) {
        return (fabs(u) <= 0.5f * (v + 1.0f) + 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 32) {
        float t = 0.5f * (v + 1.0f);
        return ((u * u + t * t) <= 1.0f + 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 64) {
        return (v >= u - 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 65) {
        float du = u + 1.0f;
        float dv = v + 1.0f;
        return ((du * du + dv * dv) <= 4.0f + 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 66) {
        float du = u - 1.0f;
        float dv = v + 1.0f;
        return ((du * du + dv * dv) >= 4.0f - 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 67) {
        float du = u + 1.0f;
        float dv = v + 1.0f;
        float r2 = du * du + dv * dv;
        return (r2 <= 4.0f + 1e-4f && r2 >= 1.6889f - 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 69) {
        return clamp(0.5f * (1.0f - v), 0.0f, 1.0f);
    }
    return 0.0f;
}

inline float quantize_channel(float val, int posterize_levels) {
    (void)posterize_levels;
    return round(clamp(val, 0.0f, 255.0f));
}

inline void shape_affine_from_params(
    int stype, int cx, int cy, int ew, int eh, float sn, float cs, float skew,
    float *dudx, float *dudy, float *u0,
    float *dvdx, float *dvdy, float *v0
) {
    float iw = 1.0f / max(1.0f, (float)ew);
    float ih = 1.0f / max(1.0f, (float)eh);
    float dx_u, dy_u, dx_v, dy_v;
    if (stype == 16) {
        dx_u = cs * iw;
        dy_u = sn * iw;
        dx_v = sn * ih;
        dy_v = -cs * ih;
    } else {
        float eff_skew = (stype == 68) ? 0.0f : skew;
        dx_u = (cs + eff_skew * sn) * iw;
        dy_u = (sn - eff_skew * cs) * iw;
        dx_v = -sn * ih;
        dy_v = cs * ih;
    }
    *dudx = dx_u;
    *dudy = dy_u;
    *u0 = -((float)cx * dx_u + (float)cy * dy_u);
    *dvdx = dx_v;
    *dvdy = dy_v;
    *v0 = -((float)cx * dx_v + (float)cy * dy_v);
}

inline float shape_mask_uv(int shape_type, float u, float v) {
    if (shape_type == 16) {
        return (fma(u, u, v * v) <= 1.0f) ? 1.0f : 0.0f;
    }
    if (shape_type == 68) {
        float r2 = fma(u, u, v * v);
        if (r2 >= 1.0f) return 0.0f;
        return clamp(1.0f - native_sqrt(r2), 0.0f, 1.0f);
    }
    if (fabs(u) > 1.0f + 1e-4f || fabs(v) > 1.0f + 1e-4f) {
        return 0.0f;
    }
    if (shape_type == 2) {
        return 1.0f;
    } else if (shape_type == 4) {
        return (fabs(u) <= 0.5f * (v + 1.0f) + 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 32) {
        float t = 0.5f * (v + 1.0f);
        return (fma(u, u, t * t) <= 1.0f + 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 64) {
        return (v >= u - 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 65) {
        float du = u + 1.0f;
        float dv = v + 1.0f;
        return (fma(du, du, dv * dv) <= 4.0f + 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 66) {
        float du = u - 1.0f;
        float dv = v + 1.0f;
        return (fma(du, du, dv * dv) >= 4.0f - 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 67) {
        float du = u + 1.0f;
        float dv = v + 1.0f;
        float r2 = fma(du, du, dv * dv);
        return (r2 <= 4.0f + 1e-4f && r2 >= 1.6889f - 1e-4f) ? 1.0f : 0.0f;
    } else if (shape_type == 69) {
        return clamp(0.5f * (1.0f - v), 0.0f, 1.0f);
    }
    return 0.0f;
}

inline float eval_vertex_spill(
    __global const float4 *target_lab,
    int img_w,
    int img_h,
    int stype,
    int cx,
    int cy,
    int ew,
    int eh,
    float sn,
    float cs,
    float skew
) {
    float us[12];
    float vs[12];
    int npts = 0;

    if (stype == 16 || stype == 68) {
        const float k = 0.70710678f;
        us[0] =  1.0f; vs[0] =  0.0f;
        us[1] = -1.0f; vs[1] =  0.0f;
        us[2] =  0.0f; vs[2] =  1.0f;
        us[3] =  0.0f; vs[3] = -1.0f;
        us[4] =  k;    vs[4] =  k;
        us[5] = -k;    vs[5] =  k;
        us[6] =  k;    vs[6] = -k;
        us[7] = -k;    vs[7] = -k;
        npts = 8;
    } else if (stype == 2) {
        us[0] = -1.0f; vs[0] = -1.0f;
        us[1] =  1.0f; vs[1] = -1.0f;
        us[2] =  1.0f; vs[2] =  1.0f;
        us[3] = -1.0f; vs[3] =  1.0f;
        us[4] =  0.0f; vs[4] = -1.0f;
        us[5] =  1.0f; vs[5] =  0.0f;
        us[6] =  0.0f; vs[6] =  1.0f;
        us[7] = -1.0f; vs[7] =  0.0f;
        us[8] = -0.5f; vs[8] = -1.0f;
        us[9] =  0.5f; vs[9] = -1.0f;
        us[10] = -0.5f; vs[10] = 1.0f;
        us[11] =  0.5f; vs[11] = 1.0f;
        npts = 12;
    } else if (stype == 4) {
        us[0] =  0.0f; vs[0] = -1.0f;
        us[1] = -1.0f; vs[1] =  1.0f;
        us[2] =  1.0f; vs[2] =  1.0f;
        us[3] = -0.5f; vs[3] =  0.0f;
        us[4] =  0.5f; vs[4] =  0.0f;
        us[5] =  0.0f; vs[5] =  1.0f;
        npts = 6;
    } else if (stype == 64) {
        us[0] = -1.0f; vs[0] = -1.0f;
        us[1] = -1.0f; vs[1] =  1.0f;
        us[2] =  1.0f; vs[2] =  1.0f;
        us[3] = -1.0f; vs[3] =  0.0f;
        us[4] =  0.0f; vs[4] =  1.0f;
        us[5] =  0.0f; vs[5] =  0.0f;
        us[6] = -0.5f; vs[6] = -0.5f;
        us[7] =  0.5f; vs[7] =  0.5f;
        us[8] = -0.5f; vs[8] =  1.0f;
        us[9] =  0.5f; vs[9] =  1.0f;
        npts = 10;
    } else if (stype == 66) {
        us[0] = -1.0f; vs[0] = -1.0f;
        us[1] = -1.0f; vs[1] =  1.0f;
        us[2] =  1.0f; vs[2] =  1.0f;
        us[3] = -1.0f; vs[3] = -0.5f;
        us[4] =  0.5f; vs[4] =  1.0f;
        us[5] = -1.0f; vs[5] =  0.0f;
        us[6] =  0.0f; vs[6] =  1.0f;
        npts = 7;
    } else if (stype == 65) {
        us[0] = -1.0f;       vs[0] = -1.0f;
        us[1] =  1.0f;       vs[1] = -1.0f;
        us[2] = -1.0f;       vs[2] =  1.0f;
        us[3] =  0.41421356f; vs[3] =  0.41421356f;
        us[4] =  0.847759f;  vs[4] = -0.234633f;
        us[5] = -0.234633f;  vs[5] =  0.847759f;
        us[6] =  0.0f;       vs[6] = -1.0f;
        us[7] = -1.0f;       vs[7] =  0.0f;
        npts = 8;
    } else if (stype == 67) {
        us[0] =  1.0f;       vs[0] = -1.0f;
        us[1] = -1.0f;       vs[1] =  1.0f;
        us[2] =  0.41421356f; vs[2] =  0.41421356f;
        us[3] =  0.847759f;  vs[3] = -0.234633f;
        us[4] = -0.234633f;  vs[4] =  0.847759f;
        us[5] =  0.3f;       vs[5] = -1.0f;
        us[6] = -1.0f;       vs[6] =  0.3f;
        us[7] =  0.96f;      vs[7] = -0.6f;
        us[8] = -0.6f;      vs[8] =  0.96f;
        npts = 9;
    } else if (stype == 32) {
        us[0] = -1.0f;       vs[0] = -1.0f;
        us[1] =  1.0f;       vs[1] = -1.0f;
        us[2] =  0.0f;       vs[2] =  1.0f;
        us[3] = -0.70710678f; vs[3] =  0.41421356f;
        us[4] =  0.70710678f; vs[4] =  0.41421356f;
        us[5] =  0.0f;       vs[5] = -1.0f;
        us[6] = -0.5f;       vs[6] = -1.0f;
        us[7] =  0.5f;       vs[7] = -1.0f;
        npts = 8;
    } else {
        us[0] = -1.0f; vs[0] = -1.0f;
        us[1] =  1.0f; vs[1] = -1.0f;
        us[2] =  1.0f; vs[2] =  1.0f;
        us[3] = -1.0f; vs[3] =  1.0f;
        us[4] =  0.0f; vs[4] = -1.0f;
        us[5] =  0.0f; vs[5] =  1.0f;
        us[6] = -0.5f; vs[6] = -1.0f;
        us[7] =  0.5f; vs[7] = -1.0f;
        npts = 8;
    }

    float v_spill = 0.0f;
    float fw = (float)ew;
    float fh = (float)eh;
    float eff_skew = (stype == 68) ? 0.0f : skew;
    for (int i = 0; i < npts; ++i) {
        float dx, dy;
        if (stype == 16) {
            float uw = us[i] * fw;
            float uh = vs[i] * fh;
            dx = uw * cs + uh * sn;
            dy = uw * sn - uh * cs;
        } else {
            float ly = vs[i] * fh;
            float lx = us[i] * fw + eff_skew * ly;
            dx = lx * cs - ly * sn;
            dy = lx * sn + ly * cs;
        }
        int ix = cx + (int)round(dx);
        int iy = cy + (int)round(dy);
        if (ix >= 0 && ix < img_w && iy >= 0 && iy < img_h) {
            float vw = target_lab[iy * img_w + ix].w;
            if (vw < 0.0f) {
                float pen = -vw;
                v_spill += pen * pen;
            }
        }
    }
    return v_spill;
}
