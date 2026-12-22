// Surgical proportional + deterministic compass GPU hill-climb,
// oriented primitive switching, skew refinement, and Oklab optimal color solver.

inline bool is_allowed_in_mode(int stype, int shape_mode, int enable_gradients) {
    if (shape_mode == 0) return stype == 16;
    if (shape_mode == 2) return stype == 2;
    if (shape_mode == 3) return stype == 4;
    if (shape_mode == 4) return stype == 32;
    if (shape_mode == 5) return stype == 64;
    if (shape_mode == 6) return stype == 65;
    if (shape_mode == 7) return stype == 66;
    if (shape_mode == 8) return stype == 67;
    if (shape_mode == 9) return (stype == 68 || stype == 69);
    if (shape_mode == 10) return !is_gradient_shape(stype);
    if (enable_gradients == 0 && is_gradient_shape(stype)) return false;
    return true;
}

__kernel void hill_climb_step(
    __global const uchar4 *target_rgba,
    __global const float4 *target_lab,
    __global const float4 *canvas_rgb,
    __global const float4 *canvas_lab,
    __global const GpuShape *seeds,
    int num_seeds,
    int mutations_per_seed,
    float round_scale,
    float max_drift,
    int polish_color,
    int img_w,
    int img_h,
    int force_opaque,
    int posterize_levels,
    uint rng_salt,
    __global GpuShape *mutants_out,
    int shape_mode,
    int enable_gradients,
    int enable_skew,
    int has_transparency
) {
    int g = get_group_id(0);
    int seed_idx = g / mutations_per_seed;
    int mut_idx = g - seed_idx * mutations_per_seed;
    if (seed_idx >= num_seeds) return;

    int lid = get_local_id(0);

    __local int l_cx, l_cy, l_w, l_h, l_rot, l_alpha, l_shape_type;
    __local int l_bx0, l_by0, l_bx1, l_by1, l_stride, l_nx, l_scount;
    __local float l_dudx, l_dudy, l_u0, l_dvdx, l_dvdy, l_v0, l_sn, l_cs, l_skew;
    __local float l_opt_r, l_opt_g, l_opt_b;
    __local float3 l_opaque_lab;
    __local int l_valid, l_fixed_color, l_coh, l_cand_id;
#ifdef USE_SUBGROUPS
    __local float wsmem[12][HC_WG_SIZE / 32];
#else
    __local float smem[12][HC_WG_SIZE];
#endif

    if (lid == 0) {
        GpuShape base = seeds[seed_idx];
        int cx = (int)round(base.x);
        int cy = (int)round(base.y);
        int ew = max(1, (int)round(base.w));
        int eh = max(1, (int)round(base.h));
        int rot = (((int)round(base.rot_deg) % 360) + 360) % 360;
        int al = (int)base.a;
        int stype = base.shape_type;
        l_coh = base._pad0;
        l_cand_id = base._pad1;
        float skew = supports_skew(stype) ? clamp(base.skew, -0.85f, 0.85f) : 0.0f;
        int fixed_color = 0;
        float fr = (float)base.r;
        float fg = (float)base.g;
        float fb = (float)base.b;

        if (mut_idx > 0) {
            if (round_scale < -0.5f) {
                fixed_color = 0;
                if (force_opaque) al = 255;
            } else if (round_scale <= 0.0f && mut_idx <= 3 && force_opaque == 0) {
                // Multi-alpha exact verification mode (eval_exact_batch with mutations_per_seed = 4)
                if (mut_idx == 1) al = max(12, (int)round((float)al * 0.72f));
                else if (mut_idx == 2) al = min(255, (int)round((float)al * 1.35f));
                else al = 255;
            } else if ((shape_mode == 1 || shape_mode == 9 || shape_mode == 10) && round_scale >= 0.99f && mut_idx >= 1 && mut_idx <= 10) {
                // Oriented primitive switching across candidate primitives & canonical angles
                uint srng = pcg32_hash(rng_salt ^ ((uint)seed_idx * 0x9E3779B9u) ^ ((uint)mut_idx * 0x517CC1B7u));
                int next_stype = stype;
                int ang_off = 0;
                if (mut_idx <= 3 && (stype == 4 || stype == 32 || stype == 64 || stype == 65 || stype == 66 || stype == 67 || stype == 69)) {
                    ang_off = mut_idx * 90;
                } else {
                    if (mut_idx == 4 && stype != 16 && is_allowed_in_mode(16, shape_mode, enable_gradients)) {
                        next_stype = 16;
                    } else if (mut_idx == 5 && stype != 2 && is_allowed_in_mode(2, shape_mode, enable_gradients)) {
                        next_stype = 2;
                    } else {
                        const int prims[10] = {16, 2, 4, 32, 64, 65, 66, 67, 68, 69};
                        int start_pi = (mut_idx + (int)(rng_next(&srng) % 10u)) % 10;
                        for (int t = 0; t < 10; ++t) {
                            int cand_t = prims[(start_pi + t) % 10];
                            if (cand_t != stype && is_allowed_in_mode(cand_t, shape_mode, enable_gradients)) {
                                next_stype = cand_t;
                                break;
                            }
                        }
                    }
                    ang_off = ((int)(rng_next(&srng) & 3u)) * 90;
                    if (stype == 16 && next_stype != 16) {
                        ew = clamp((int)round((float)ew * 0.95f), 1, img_w);
                        eh = clamp((int)round((float)eh * 0.95f), 1, img_h);
                    } else if (stype != 16 && next_stype == 16) {
                        ew = clamp((int)round((float)ew * 1.05f), 1, img_w);
                        eh = clamp((int)round((float)eh * 1.05f), 1, img_h);
                    }
                    if (!supports_skew(next_stype)) skew = 0.0f;
                }
                stype = next_stype;
                rot = (rot + ang_off) % 360;
            } else if (round_scale <= 0.16f && mut_idx >= 1 && mut_idx <= 26) {
                // Deterministic compass + single-edge + angle + alpha + skew fine polish
                int step_px = (round_scale <= 0.05f) ? 1 : 2;
                float th0 = (float)rot * (M_PI_F / 180.0f);
                float sn0 = sin(th0);
                float cs0 = cos(th0);
                switch (mut_idx) {
                    case 1: cx = clamp(cx + step_px, 0, img_w - 1); break;
                    case 2: cx = clamp(cx - step_px, 0, img_w - 1); break;
                    case 3: cy = clamp(cy + step_px, 0, img_h - 1); break;
                    case 4: cy = clamp(cy - step_px, 0, img_h - 1); break;
                    case 5: ew = clamp(ew + step_px, 1, img_w); break;
                    case 6: ew = clamp(ew - step_px, 1, img_w); break;
                    case 7: eh = clamp(eh + step_px, 1, img_h); break;
                    case 8: eh = clamp(eh - step_px, 1, img_h); break;
                    case 9: rot = (rot + 1) % 360; break;
                    case 10: rot = (rot + 359) % 360; break;
                    case 11: rot = (rot + 3) % 360; break;
                    case 12: rot = (rot + 357) % 360; break;
                    // Single-edge shifts (move one edge while anchoring opposite edge)
                    case 13: {
                        int nw = clamp(ew + step_px, 1, img_w);
                        float d = (float)(nw - ew);
                        ew = nw;
                        cx = clamp(cx + (int)round(cs0 * d), 0, img_w - 1);
                        cy = clamp(cy + (int)round(sn0 * d), 0, img_h - 1);
                        break;
                    }
                    case 14: {
                        int nw = clamp(ew + step_px, 1, img_w);
                        float d = (float)(nw - ew);
                        ew = nw;
                        cx = clamp(cx - (int)round(cs0 * d), 0, img_w - 1);
                        cy = clamp(cy - (int)round(sn0 * d), 0, img_h - 1);
                        break;
                    }
                    case 15: {
                        int nh = clamp(eh + step_px, 1, img_h);
                        float d = (float)(nh - eh);
                        eh = nh;
                        cx = clamp(cx - (int)round(sn0 * d), 0, img_w - 1);
                        cy = clamp(cy + (int)round(cs0 * d), 0, img_h - 1);
                        break;
                    }
                    case 16: {
                        int nh = clamp(eh + step_px, 1, img_h);
                        float d = (float)(nh - eh);
                        eh = nh;
                        cx = clamp(cx + (int)round(sn0 * d), 0, img_w - 1);
                        cy = clamp(cy - (int)round(cs0 * d), 0, img_h - 1);
                        break;
                    }
                    case 17: {
                        int nw = clamp(ew - step_px, 1, img_w);
                        float d = (float)(ew - nw);
                        ew = nw;
                        cx = clamp(cx + (int)round(cs0 * d), 0, img_w - 1);
                        cy = clamp(cy + (int)round(sn0 * d), 0, img_h - 1);
                        break;
                    }
                    case 18: {
                        int nh = clamp(eh - step_px, 1, img_h);
                        float d = (float)(eh - nh);
                        eh = nh;
                        cx = clamp(cx - (int)round(sn0 * d), 0, img_w - 1);
                        cy = clamp(cy + (int)round(cs0 * d), 0, img_h - 1);
                        break;
                    }
                    case 19: if (!force_opaque) al = clamp(al + 10, 12, 255); break;
                    case 20: if (!force_opaque) al = clamp(al - 10, 12, 255); break;
                    case 21: if (!force_opaque) al = clamp(al + 26, 12, 255); break;
                    case 22: if (!force_opaque) al = clamp(al - 26, 12, 255); break;
                    case 23: if (enable_skew != 0 && supports_skew(stype)) skew = clamp(skew + 0.04f, -0.85f, 0.85f); break;
                    case 24: if (enable_skew != 0 && supports_skew(stype)) skew = clamp(skew - 0.04f, -0.85f, 0.85f); break;
                    case 25: skew = 0.0f; break;
                    case 26: if (!force_opaque) al = 255; break;
                    default: break;
                }
            } else {
                uint rng = pcg32_hash(rng_salt ^ ((uint)seed_idx * 0x9E3779B9u) ^ ((uint)mut_idx * 0x85EBCA6Bu));
                rng_next(&rng);

                float scale_r = clamp(0.18f * (float)max(ew, eh), 3.0f, max_drift);
                float pos_step = max(1.0f, scale_r * round_scale);
                float rad_step = max(1.0f, scale_r * round_scale);
                float rot_step = max(1.5f, 26.0f * round_scale);
                float alpha_step = max(4.0f, 44.0f * round_scale);
                float skew_step = max(0.03f, 0.35f * round_scale);

                int denom = max(1, mutations_per_seed - 1);
                int fam = ((mut_idx - 1) * 96) / denom;
                if (fam >= 96) fam = 95;

                if (polish_color != 0 && fam >= 76) {
                    fixed_color = 1;
                    fr = clamp(fr + round((rng_f01(&rng) * 2.0f - 1.0f) * 8.0f), 0.0f, 255.0f);
                    fg = clamp(fg + round((rng_f01(&rng) * 2.0f - 1.0f) * 8.0f), 0.0f, 255.0f);
                    fb = clamp(fb + round((rng_f01(&rng) * 2.0f - 1.0f) * 8.0f), 0.0f, 255.0f);
                    if (!force_opaque && (fam & 1) == 0) {
                        al = clamp(al + (int)round((rng_f01(&rng) * 2.0f - 1.0f) * 16.0f), 12, 255);
                    }
                } else if (fam < 16) {
                    float dx = (rng_f01(&rng) * 2.0f - 1.0f) * pos_step;
                    float dy = (rng_f01(&rng) * 2.0f - 1.0f) * pos_step;
                    cx = clamp(cx + (int)round(dx), 0, img_w - 1);
                    cy = clamp(cy + (int)round(dy), 0, img_h - 1);
                } else if (fam < 32) {
                    int sub = fam % 3;
                    if (sub != 1) {
                        ew = clamp(ew + (int)round((rng_f01(&rng) * 2.0f - 1.0f) * rad_step), 1, img_w);
                    }
                    if (sub != 0) {
                        eh = clamp(eh + (int)round((rng_f01(&rng) * 2.0f - 1.0f) * rad_step), 1, img_h);
                    }
                } else if (fam < 48) {
                    float th0 = (float)rot * (M_PI_F / 180.0f);
                    float sn0 = sin(th0);
                    float cs0 = cos(th0);
                    float d = (rng_f01(&rng) * 2.0f - 1.0f) * rad_step;
                    float sgn = (rng_f01(&rng) < 0.5f) ? 1.0f : -1.0f;
                    if ((fam & 1) == 0) {
                        int new_w = clamp(ew + (int)round(d), 1, img_w);
                        float dd = (float)(new_w - ew);
                        ew = new_w;
                        cx = clamp(cx + (int)round(sgn * cs0 * dd), 0, img_w - 1);
                        cy = clamp(cy + (int)round(sgn * sn0 * dd), 0, img_h - 1);
                    } else {
                        int new_h = clamp(eh + (int)round(d), 1, img_h);
                        float dd = (float)(new_h - eh);
                        eh = new_h;
                        cx = clamp(cx + (int)round(sgn * sn0 * dd), 0, img_w - 1);
                        cy = clamp(cy + (int)round(sgn * (-cs0) * dd), 0, img_h - 1);
                    }
                } else if (fam < 62) {
                    if ((fam & 1) == 0 || force_opaque) {
                        float dr = (rng_f01(&rng) * 2.0f - 1.0f) * rot_step;
                        rot = ((rot + (int)round(dr)) % 360 + 360) % 360;
                    } else {
                        float da = (rng_f01(&rng) * 2.0f - 1.0f) * alpha_step;
                        al = clamp(al + (int)round(da), 12, 255);
                    }
                } else if (fam < 70 && enable_skew != 0 && supports_skew(stype)) {
                    skew = clamp(skew + (rng_f01(&rng) * 2.0f - 1.0f) * skew_step, -0.85f, 0.85f);
                    if ((fam & 1) == 0) {
                        float dr = (rng_f01(&rng) * 2.0f - 1.0f) * (rot_step * 0.5f);
                        rot = ((rot + (int)round(dr)) % 360 + 360) % 360;
                    }
                } else {
                    float dx = (rng_f01(&rng) * 2.0f - 1.0f) * pos_step;
                    float dy = (rng_f01(&rng) * 2.0f - 1.0f) * pos_step;
                    float dw = (rng_f01(&rng) * 2.0f - 1.0f) * rad_step;
                    float dh = (rng_f01(&rng) * 2.0f - 1.0f) * rad_step;
                    float dr = (rng_f01(&rng) * 2.0f - 1.0f) * rot_step;
                    cx = clamp(cx + (int)round(dx), 0, img_w - 1);
                    cy = clamp(cy + (int)round(dy), 0, img_h - 1);
                    ew = clamp(ew + (int)round(dw), 1, img_w);
                    eh = clamp(eh + (int)round(dh), 1, img_h);
                    rot = ((rot + (int)round(dr)) % 360 + 360) % 360;
                    if (enable_skew != 0 && supports_skew(stype) && rng_f01(&rng) < 0.35f) {
                        skew = clamp(skew + (rng_f01(&rng) * 2.0f - 1.0f) * (skew_step * 0.6f), -0.85f, 0.85f);
                    }
                    if (!force_opaque) {
                        float da = (rng_f01(&rng) * 2.0f - 1.0f) * alpha_step;
                        al = clamp(al + (int)round(da), 12, 255);
                    } else {
                        al = 255;
                    }
                }
            }
        } else {
            if (polish_color != 0) {
                fixed_color = 1;
            }
            if (force_opaque) {
                al = 255;
            }
        }

        if (fabs(skew) < 0.005f || !supports_skew(stype)) skew = 0.0f;

        float theta = (float)rot * (M_PI_F / 180.0f);
        float sn = sin(theta);
        float cs = cos(theta);
        int bx0, by0, bx1, by1;
        shape_bbox_skew_sc(stype, cx, cy, ew, eh, sn, cs, skew, img_w, img_h, &bx0, &by0, &bx1, &by1);
        int bw = max(1, bx1 - bx0 + 1);
        int bh = max(1, by1 - by0 + 1);
        int area = bw * bh;
        int stride;
        if (round_scale < -0.5f) {
            stride = 1;
        } else {
            int max_px;
            if (round_scale <= 0.0f) {
                max_px = 32768;
            } else if (round_scale >= 0.50f) {
                max_px = 8192;
            } else if (round_scale >= 0.12f) {
                max_px = 16384;
            } else {
                max_px = 32768;
            }
            stride = (area > max_px) ? clamp((int)ceil(native_sqrt((float)area / (float)max_px)), 1, 8) : 1;
        }
        int nx = (bw + stride - 1) / stride;
        int ny = (bh + stride - 1) / stride;

        l_cx = cx;
        l_cy = cy;
        l_w = ew;
        l_h = eh;
        l_rot = rot;
        l_alpha = al;
        l_shape_type = stype;
        l_bx0 = bx0;
        l_by0 = by0;
        l_bx1 = bx1;
        l_by1 = by1;
        l_stride = stride;
        l_nx = nx;
        l_scount = nx * ny;
        float dudx, dudy, u0, dvdx, dvdy, v0;
        shape_affine_from_params(stype, cx, cy, ew, eh, sn, cs, skew, &dudx, &dudy, &u0, &dvdx, &dvdy, &v0);
        l_dudx = dudx;
        l_dudy = dudy;
        l_u0 = u0;
        l_dvdx = dvdx;
        l_dvdy = dvdy;
        l_v0 = v0;
        l_sn = sn;
        l_cs = cs;
        l_skew = skew;
        l_fixed_color = fixed_color;
        l_opt_r = fr;
        l_opt_g = fg;
        l_opt_b = fb;
        if (fixed_color != 0 && al == 255 && !is_gradient_shape(stype)) {
            l_opaque_lab = rgb255_to_oklab(fr, fg, fb);
        }
    }
    barrier(CLK_LOCAL_MEM_FENCE);

    int scount = l_scount;
    int nx = l_nx;
    float inv_nx = 1.0f / (float)nx;
    int stride = l_stride;
    int bx0 = l_bx0;
    int by0 = l_by0;
    int cx = l_cx;
    int cy = l_cy;
    int stype = l_shape_type;
    float dudx = l_dudx, dudy = l_dudy, u0 = l_u0;
    float dvdx = l_dvdx, dvdy = l_dvdy, v0 = l_v0;

    // Pass 1: Oklab mean for opaque solids, exact sRGB-blend solver for semi-transparent/gradients,
    // and fused single-pass error evaluation when l_fixed_color == 1.
    float s_m2 = 0.0f;
    float s_md0 = 0.0f, s_md1 = 0.0f, s_md2 = 0.0f;
    float s_m2c0 = 0.0f, s_m2c1 = 0.0f, s_m2c2 = 0.0f;
    float s_e0 = 0.0f, s_cnt = 0.0f, s_trans_cnt = 0.0f, s_unpainted = 0.0f, s_px_cnt = 0.0f;
    float s_e1_fused = 0.0f;
    bool solid_opaque = (l_alpha == 255 && !is_gradient_shape(stype));
    bool fixed_col = (l_fixed_color != 0);
    float af = (float)l_alpha * (1.0f / 255.0f);
    float opt_r = l_opt_r;
    float opt_g = l_opt_g;
    float opt_b = l_opt_b;
    float3 fixed_olab = l_opaque_lab;

    int off_s = stride >> 1;
    if (solid_opaque) {
        for (int k = lid; k < scount; k += HC_WG_SIZE) {
            int gy = (int)((float)k * inv_nx);
            int gx = k - gy * nx;
            while (gx >= nx) { gy++; gx -= nx; }
            while (gx < 0) { gy--; gx += nx; }
            int px = min(l_bx1, bx0 + gx * stride + off_s);
            int py = min(l_by1, by0 + gy * stride + off_s);
            float fpx = (float)px;
            float fpy = (float)py;
            float u = fma(fpx, dudx, fma(fpy, dudy, u0));
            float v = fma(fpx, dvdx, fma(fpy, dvdy, v0));
            float m = shape_mask_uv(stype, u, v);
            if (m > 0.0f) {
                int idx = py * img_w + px;
                float4 tl = LDG_F4(target_lab, idx);
                if (tl.w > 0.0f) {
                    float w = tl.w;
                    if (!fixed_col) {
                        s_m2 += w;
                        s_md0 += w * tl.x;
                        s_md1 += w * tl.y;
                        s_md2 += w * tl.z;
                    } else {
                        s_e1_fused += w * perceptual_energy(fixed_olab, XYZ(tl));
                    }
                    s_e0 += LDG_F4(canvas_lab, idx).w;
                    s_cnt += w;
                    s_px_cnt += 1.0f;
                } else {
                    s_trans_cnt += (-tl.w) * m;
                }
            }
        }
    } else {
        for (int k = lid; k < scount; k += HC_WG_SIZE) {
            int gy = (int)((float)k * inv_nx);
            int gx = k - gy * nx;
            while (gx >= nx) { gy++; gx -= nx; }
            while (gx < 0) { gy--; gx += nx; }
            int px = min(l_bx1, bx0 + gx * stride + off_s);
            int py = min(l_by1, by0 + gy * stride + off_s);
            float fpx = (float)px;
            float fpy = (float)py;
            float u = fma(fpx, dudx, fma(fpy, dudy, u0));
            float v = fma(fpx, dvdx, fma(fpy, dvdy, v0));
            float m = shape_mask_uv(stype, u, v);
            if (m > 0.0f) {
                int idx = py * img_w + px;
                float4 tl = LDG_F4(target_lab, idx);
                if (tl.w > 0.0f) {
                    float w = tl.w;
                    float4 crgb = LDG_F4(canvas_rgb, idx);
                    if (!fixed_col) {
                        uchar4 trgba = target_rgba[idx];
                        float dr = (float)trgba.x - crgb.x;
                        float dg = (float)trgba.y - crgb.y;
                        float db = (float)trgba.z - crgb.z;
                        float wm = w * m;
                        float wm2 = wm * m;
                        s_m2 += wm2;
                        s_md0 += wm * dr;
                        s_md1 += wm * dg;
                        s_md2 += wm * db;
                        s_m2c0 += wm2 * crgb.x;
                        s_m2c1 += wm2 * crgb.y;
                        s_m2c2 += wm2 * crgb.z;
                    } else {
                        float eff_a = af * m;
                        float inv_a = 1.0f - eff_a;
                        float nr = inv_a * crgb.x + eff_a * opt_r;
                        float ng = inv_a * crgb.y + eff_a * opt_g;
                        float nb = inv_a * crgb.z + eff_a * opt_b;
                        s_e1_fused += w * perceptual_energy(rgb255_to_oklab(nr, ng, nb), XYZ(tl));
                    }
                    s_unpainted += w * max(0.0f, 1.0f - crgb.w);
                    s_e0 += LDG_F4(canvas_lab, idx).w;
                    s_cnt += w;
                    s_px_cnt += 1.0f;
                } else {
                    s_trans_cnt += (-tl.w) * (is_gradient_shape(stype) ? fmax(m, 0.45f) : m);
                }
            }
        }
    }

#ifdef USE_SUBGROUPS
    int hc_wid = lid >> 5;
    int hc_lane = lid & 31;
    int hc_nwarps = HC_WG_SIZE >> 5;
    if (!fixed_col) {
        s_m2 = sub_group_reduce_add(s_m2);
        s_md0 = sub_group_reduce_add(s_md0);
        s_md1 = sub_group_reduce_add(s_md1);
        s_md2 = sub_group_reduce_add(s_md2);
        s_m2c0 = sub_group_reduce_add(s_m2c0);
        s_m2c1 = sub_group_reduce_add(s_m2c1);
        s_m2c2 = sub_group_reduce_add(s_m2c2);
        if (hc_lane == 0) {
            wsmem[0][hc_wid] = s_m2;
            wsmem[1][hc_wid] = s_md0;
            wsmem[2][hc_wid] = s_md1;
            wsmem[3][hc_wid] = s_md2;
            wsmem[4][hc_wid] = s_m2c0;
            wsmem[5][hc_wid] = s_m2c1;
            wsmem[6][hc_wid] = s_m2c2;
        }
    } else {
        s_e1_fused = sub_group_reduce_add(s_e1_fused);
        if (hc_lane == 0) wsmem[0][hc_wid] = s_e1_fused;
    }
    s_e0 = sub_group_reduce_add(s_e0);
    s_cnt = sub_group_reduce_add(s_cnt);
    s_trans_cnt = sub_group_reduce_add(s_trans_cnt);
    s_unpainted = sub_group_reduce_add(s_unpainted);
    s_px_cnt = sub_group_reduce_add(s_px_cnt);
    if (hc_lane == 0) {
        wsmem[7][hc_wid] = s_e0;
        wsmem[8][hc_wid] = s_cnt;
        wsmem[9][hc_wid] = s_trans_cnt;
        wsmem[10][hc_wid] = s_unpainted;
        wsmem[11][hc_wid] = s_px_cnt;
    }
    barrier(CLK_LOCAL_MEM_FENCE);
    if (hc_wid == 0) {
        float v0 = (hc_lane < hc_nwarps) ? wsmem[0][hc_lane] : 0.0f;
        float v1 = (!fixed_col && hc_lane < hc_nwarps) ? wsmem[1][hc_lane] : 0.0f;
        float v2 = (!fixed_col && hc_lane < hc_nwarps) ? wsmem[2][hc_lane] : 0.0f;
        float v3 = (!fixed_col && hc_lane < hc_nwarps) ? wsmem[3][hc_lane] : 0.0f;
        float v4 = (!fixed_col && hc_lane < hc_nwarps) ? wsmem[4][hc_lane] : 0.0f;
        float v5 = (!fixed_col && hc_lane < hc_nwarps) ? wsmem[5][hc_lane] : 0.0f;
        float v6 = (!fixed_col && hc_lane < hc_nwarps) ? wsmem[6][hc_lane] : 0.0f;
        float v7 = (hc_lane < hc_nwarps) ? wsmem[7][hc_lane] : 0.0f;
        float v8 = (hc_lane < hc_nwarps) ? wsmem[8][hc_lane] : 0.0f;
        float v9 = (hc_lane < hc_nwarps) ? wsmem[9][hc_lane] : 0.0f;
        float v10 = (hc_lane < hc_nwarps) ? wsmem[10][hc_lane] : 0.0f;
        float v11 = (hc_lane < hc_nwarps) ? wsmem[11][hc_lane] : 0.0f;
        v0 = sub_group_reduce_add(v0);
        if (!fixed_col) {
            v1 = sub_group_reduce_add(v1);
            v2 = sub_group_reduce_add(v2);
            v3 = sub_group_reduce_add(v3);
            v4 = sub_group_reduce_add(v4);
            v5 = sub_group_reduce_add(v5);
            v6 = sub_group_reduce_add(v6);
        }
        v7 = sub_group_reduce_add(v7);
        v8 = sub_group_reduce_add(v8);
        v9 = sub_group_reduce_add(v9);
        v10 = sub_group_reduce_add(v10);
        v11 = sub_group_reduce_add(v11);
        if (hc_lane == 0) {
            wsmem[0][0] = v0;
            if (!fixed_col) {
                wsmem[1][0] = v1;
                wsmem[2][0] = v2;
                wsmem[3][0] = v3;
                wsmem[4][0] = v4;
                wsmem[5][0] = v5;
                wsmem[6][0] = v6;
            }
            wsmem[7][0] = v7;
            wsmem[8][0] = v8;
            wsmem[9][0] = v9;
            wsmem[10][0] = v10;
            wsmem[11][0] = v11;
        }
    }
    barrier(CLK_LOCAL_MEM_FENCE);
    float tot_m2 = wsmem[0][0];
    float tot_md0 = wsmem[1][0];
    float tot_md1 = wsmem[2][0];
    float tot_md2 = wsmem[3][0];
    float tot_m2c0 = wsmem[4][0];
    float tot_m2c1 = wsmem[5][0];
    float tot_m2c2 = wsmem[6][0];
    float tot_e0 = wsmem[7][0];
    float tot_cnt = wsmem[8][0];
    float tot_trans = wsmem[9][0];
    float tot_unp = wsmem[10][0];
    float tot_px = wsmem[11][0];
    float tot_e1_fused = wsmem[0][0];
#else
    if (!fixed_col) {
        smem[0][lid] = s_m2;
        smem[1][lid] = s_md0;
        smem[2][lid] = s_md1;
        smem[3][lid] = s_md2;
        smem[4][lid] = s_m2c0;
        smem[5][lid] = s_m2c1;
        smem[6][lid] = s_m2c2;
    } else {
        smem[0][lid] = s_e1_fused;
    }
    smem[7][lid] = s_e0;
    smem[8][lid] = s_cnt;
    smem[9][lid] = s_trans_cnt;
    smem[10][lid] = s_unpainted;
    smem[11][lid] = s_px_cnt;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = HC_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            if (!fixed_col) {
                for (int c = 0; c < 7; ++c) {
                    smem[c][lid] += smem[c][lid + off];
                }
            } else {
                smem[0][lid] += smem[0][lid + off];
            }
            smem[7][lid] += smem[7][lid + off];
            smem[8][lid] += smem[8][lid + off];
            smem[9][lid] += smem[9][lid + off];
            smem[10][lid] += smem[10][lid + off];
            smem[11][lid] += smem[11][lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    float tot_m2 = smem[0][0];
    float tot_md0 = smem[1][0];
    float tot_md1 = smem[2][0];
    float tot_md2 = smem[3][0];
    float tot_m2c0 = smem[4][0];
    float tot_m2c1 = smem[5][0];
    float tot_m2c2 = smem[6][0];
    float tot_e0 = smem[7][0];
    float tot_cnt = smem[8][0];
    float tot_trans = smem[9][0];
    float tot_unp = smem[10][0];
    float tot_px = smem[11][0];
    float tot_e1_fused = smem[0][0];
#endif

    if (tot_cnt < 1e-3f || (!fixed_col && tot_m2 < 1e-4f) || (stride > 1 && tot_px < 4.0f)) {
        if (lid == 0) {
            GpuShape bad;
            bad.delta = 1e30f;
            bad.a = 0;
            bad.bx0 = l_bx0;
            bad.by0 = l_by0;
            bad.bx1 = l_bx1;
            bad.by1 = l_by1;
            bad._pad0 = l_coh;
            bad._pad1 = l_cand_id;
            bad._pad2 = 2;
            mutants_out[g] = bad;
        }
        return;
    }

    float tot_e1 = tot_e1_fused;
    if (!fixed_col) {
        if (lid == 0) {
            if (solid_opaque) {
                float3 s_lab = F3(tot_md0, tot_md1, tot_md2) / max(1e-5f, tot_m2);
                float3 rgb = round(oklab_to_rgb255(s_lab));
                l_opt_r = quantize_channel(rgb.x, posterize_levels);
                l_opt_g = quantize_channel(rgb.y, posterize_levels);
                l_opt_b = quantize_channel(rgb.z, posterize_levels);
                l_opaque_lab = rgb255_to_oklab(l_opt_r, l_opt_g, l_opt_b);
            } else {
                float denom = max(1e-5f, af * tot_m2);
                l_opt_r = quantize_channel((tot_md0 + af * tot_m2c0) / denom, posterize_levels);
                l_opt_g = quantize_channel((tot_md1 + af * tot_m2c1) / denom, posterize_levels);
                l_opt_b = quantize_channel((tot_md2 + af * tot_m2c2) / denom, posterize_levels);
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);

        opt_r = l_opt_r;
        opt_g = l_opt_g;
        opt_b = l_opt_b;
        float e1 = 0.0f;

        if (solid_opaque) {
            float3 olab = l_opaque_lab;
            for (int k = lid; k < scount; k += HC_WG_SIZE) {
                int gy = (int)((float)k * inv_nx);
                int gx = k - gy * nx;
                while (gx >= nx) { gy++; gx -= nx; }
                while (gx < 0) { gy--; gx += nx; }
                int px = min(l_bx1, bx0 + gx * stride + off_s);
                int py = min(l_by1, by0 + gy * stride + off_s);
                float fpx = (float)px;
                float fpy = (float)py;
                float u = fma(fpx, dudx, fma(fpy, dudy, u0));
                float v = fma(fpx, dvdx, fma(fpy, dvdy, v0));
                if (shape_mask_uv(stype, u, v) > 0.0f) {
                    float4 tl = LDG_F4(target_lab, py * img_w + px);
                    if (tl.w > 0.0f) {
                        e1 += tl.w * perceptual_energy(olab, XYZ(tl));
                    }
                }
            }
        } else {
            for (int k = lid; k < scount; k += HC_WG_SIZE) {
                int gy = (int)((float)k * inv_nx);
                int gx = k - gy * nx;
                while (gx >= nx) { gy++; gx -= nx; }
                while (gx < 0) { gy--; gx += nx; }
                int px = min(l_bx1, bx0 + gx * stride + off_s);
                int py = min(l_by1, by0 + gy * stride + off_s);
                float fpx = (float)px;
                float fpy = (float)py;
                float u = fma(fpx, dudx, fma(fpy, dudy, u0));
                float v = fma(fpx, dvdx, fma(fpy, dvdy, v0));
                float m = shape_mask_uv(stype, u, v);
                if (m > 0.0f) {
                    int idx = py * img_w + px;
                    float4 tl = LDG_F4(target_lab, idx);
                    if (tl.w > 0.0f) {
                        float eff_a = af * m;
                        float inv_a = 1.0f - eff_a;
                        float4 crgb = LDG_F4(canvas_rgb, idx);
                        float nr = inv_a * crgb.x + eff_a * opt_r;
                        float ng = inv_a * crgb.y + eff_a * opt_g;
                        float nb = inv_a * crgb.z + eff_a * opt_b;
                        e1 += tl.w * perceptual_energy(rgb255_to_oklab(nr, ng, nb), XYZ(tl));
                    }
                }
            }
        }

#ifdef USE_SUBGROUPS
        e1 = sub_group_reduce_add(e1);
        if (hc_lane == 0) wsmem[0][hc_wid] = e1;
        barrier(CLK_LOCAL_MEM_FENCE);
        if (hc_wid == 0) {
            float v = (hc_lane < hc_nwarps) ? wsmem[0][hc_lane] : 0.0f;
            v = sub_group_reduce_add(v);
            if (hc_lane == 0) wsmem[0][0] = v;
        }
        barrier(CLK_LOCAL_MEM_FENCE);
        tot_e1 = wsmem[0][0];
#else
        smem[0][lid] = e1;
        barrier(CLK_LOCAL_MEM_FENCE);
        for (int off = HC_WG_SIZE >> 1; off > 0; off >>= 1) {
            if (lid < off) {
                smem[0][lid] += smem[0][lid + off];
            }
            barrier(CLK_LOCAL_MEM_FENCE);
        }
        tot_e1 = smem[0][0];
#endif
    }

    if (lid == 0) {
        float area_scale = ((float)(l_bx1 - l_bx0 + 1) * (float)(l_by1 - l_by0 + 1)) / max(1.0f, (float)scount);
        float spill_alpha = 0.85f + 0.15f * af;
        float v_spill = (has_transparency != 0)
            ? eval_vertex_spill(target_lab, img_w, img_h, l_shape_type, cx, cy, l_w, l_h, l_sn, l_cs, l_skew)
            : 0.0f;
        float spill = tot_trans * spill_alpha * 420.0f;
        float v_pen = v_spill * 220.0f;
        float sliver_pen = ((tot_trans > 0.0f || v_spill > 0.0f) && min(l_w, l_h) <= 1 && (is_gradient_shape(l_shape_type) || l_shape_type == 67 || fabs(l_skew) > 0.35f)) ? 600.0f : 0.0f;
        float uncov_pen = tot_unp * (1.0f - af) * 85.0f * area_scale;
        float delta = (tot_e1 + spill - tot_e0) * area_scale + v_pen + uncov_pen + sliver_pen;
        GpuShape out_sh;
        out_sh.x = (float)cx;
        out_sh.y = (float)cy;
        out_sh.w = (float)l_w;
        out_sh.h = (float)l_h;
        out_sh.rot_deg = (float)l_rot;
        out_sh.shape_type = stype;
        out_sh.r = (uchar)clamp(opt_r, 0.0f, 255.0f);
        out_sh.g = (uchar)clamp(opt_g, 0.0f, 255.0f);
        out_sh.b = (uchar)clamp(opt_b, 0.0f, 255.0f);
        out_sh.a = (uchar)l_alpha;
        out_sh.delta = delta;
        out_sh.bx0 = l_bx0;
        out_sh.by0 = l_by0;
        out_sh.bx1 = l_bx1;
        out_sh.by1 = l_by1;
        out_sh.skew = l_skew;
        out_sh._pad0 = l_coh;
        out_sh._pad1 = l_cand_id;
        out_sh._pad2 = 0;
        mutants_out[g] = out_sh;
    }
}

__kernel void reduce_hc_winners(
    __global const GpuShape *mutants,
    __global GpuShape *seeds,
    __global const int *orig_boxes,
    int num_seeds,
    int mutations_per_seed,
    int enforce_pad
) {
    int seed_idx = get_group_id(0);
    if (seed_idx >= num_seeds) return;
    int lid = get_local_id(0);

    int obx0 = 0, oby0 = 0, obx1 = 0, oby1 = 0;
    if (enforce_pad != 0) {
        obx0 = orig_boxes[seed_idx * 4 + 0];
        oby0 = orig_boxes[seed_idx * 4 + 1];
        obx1 = orig_boxes[seed_idx * 4 + 2];
        oby1 = orig_boxes[seed_idx * 4 + 3];
    }

    int base = seed_idx * mutations_per_seed;
    float best_d = 1e30f;
    int best_i = -1;
    for (int i = lid; i < mutations_per_seed; i += HC_WG_SIZE) {
        GpuShape m = mutants[base + i];
        if (m.a > 0
            && isfinite(m.delta)
            && (enforce_pad == 0 || (m.bx0 >= obx0 && m.by0 >= oby0 && m.bx1 <= obx1 && m.by1 <= oby1)))
        {
            if (m.delta < best_d) {
                best_d = m.delta;
                best_i = i;
            }
        }
    }

#ifdef USE_SUBGROUPS
    int rw_wid = lid >> 5;
    int rw_lane = lid & 31;
    int rw_nwarps = HC_WG_SIZE >> 5;
    __local float lw_delta[HC_WG_SIZE / 32];
    __local int lw_idx[HC_WG_SIZE / 32];
    float wmin = sub_group_reduce_min(best_d);
    int widx = sub_group_reduce_max((best_i >= 0 && best_d == wmin) ? best_i : -1);
    if (rw_lane == 0) {
        lw_delta[rw_wid] = wmin;
        lw_idx[rw_wid] = widx;
    }
    barrier(CLK_LOCAL_MEM_FENCE);
    int win_i = -1;
    if (rw_wid == 0) {
        float d = (rw_lane < rw_nwarps) ? lw_delta[rw_lane] : 1e30f;
        int ix = (rw_lane < rw_nwarps) ? lw_idx[rw_lane] : -1;
        float gmin = sub_group_reduce_min(d);
        win_i = sub_group_reduce_max((ix >= 0 && d == gmin) ? ix : -1);
    }
#else
    __local float l_delta[HC_WG_SIZE];
    __local int l_idx[HC_WG_SIZE];
    l_delta[lid] = best_d;
    l_idx[lid] = best_i;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = HC_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            if (l_delta[lid + off] < l_delta[lid]) {
                l_delta[lid] = l_delta[lid + off];
                l_idx[lid] = l_idx[lid + off];
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    int win_i = l_idx[0];
#endif

    if (lid == 0 && win_i >= 0) {
        seeds[seed_idx] = mutants[base + win_i];
    }
}
