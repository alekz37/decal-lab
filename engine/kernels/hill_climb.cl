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
    int enable_skew
) {
    int g = get_group_id(0);
    int seed_idx = g / mutations_per_seed;
    int mut_idx = g - seed_idx * mutations_per_seed;
    if (seed_idx >= num_seeds) return;

    int lid = get_local_id(0);

    __local int l_cx, l_cy, l_w, l_h, l_rot, l_alpha, l_shape_type;
    __local int l_bx0, l_by0, l_bx1, l_by1, l_stride, l_nx, l_scount;
    __local float l_wp, l_hp, l_sn, l_cs, l_skew;
    __local float l_opt_r, l_opt_g, l_opt_b;
    __local float3 l_opaque_lab, l_ref_lab;
    __local int l_valid, l_fixed_color, l_coh;
    __local float smem[12][EVAL_WG_SIZE];

    if (lid == 0) {
        GpuShape base = seeds[seed_idx];
        int cx = base.x;
        int cy = base.y;
        int ew = max(1, base.w);
        int eh = max(1, base.h);
        int rot = ((base.rot_deg % 360) + 360) % 360;
        int al = (int)base.a;
        int stype = base.shape_type;
        l_coh = base._pad0;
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
        shape_params_from_wh(stype, ew, eh, &l_wp, &l_hp);
        l_sn = sn;
        l_cs = cs;
        l_skew = skew;
        l_fixed_color = fixed_color;
        l_opt_r = fr;
        l_opt_g = fg;
        l_opt_b = fb;
        l_ref_lab = target_lab[cy * img_w + cx].xyz;
    }
    barrier(CLK_LOCAL_MEM_FENCE);

    int scount = l_scount;
    int nx = l_nx;
    int stride = l_stride;
    int bx0 = l_bx0;
    int by0 = l_by0;
    int cx = l_cx;
    int cy = l_cy;
    int stype = l_shape_type;
    float wp = l_wp;
    float hp = l_hp;
    float sn = l_sn;
    float cs = l_cs;
    float skew = l_skew;
    float3 ref_lab = l_ref_lab;

    // Pass 1: Oklab mean for opaque solids, exact sRGB-blend solver for semi-transparent/gradients
    float s_m2 = 0.0f;
    float s_md0 = 0.0f, s_md1 = 0.0f, s_md2 = 0.0f;
    float s_m2c0 = 0.0f, s_m2c1 = 0.0f, s_m2c2 = 0.0f;
    float s_e0 = 0.0f, s_cnt = 0.0f, s_trans_cnt = 0.0f, s_unpainted = 0.0f, s_px_cnt = 0.0f;
    bool solid_opaque = (l_alpha == 255 && !is_gradient_shape(stype));

    int off_s = stride >> 1;
    for (int k = lid; k < scount; k += EVAL_WG_SIZE) {
        int gy = k / nx;
        int gx = k - gy * nx;
        int px = min(l_bx1, bx0 + gx * stride + off_s);
        int py = min(l_by1, by0 + gy * stride + off_s);
        float m = shape_mask_fh6(stype, px, py, cx, cy, wp, hp, sn, cs, skew);
        if (m > 0.0f) {
            int idx = py * img_w + px;
            float4 tl = target_lab[idx];
            if (tl.w > 0.0f) {
                float w = tl.w;
                float4 crgb = canvas_rgb[idx];
                if (l_fixed_color == 0) {
                    if (solid_opaque) {
                        float3 d_lab = tl.xyz - ref_lab;
                        s_m2 += w;
                        s_md0 += w * d_lab.x;
                        s_md1 += w * d_lab.y;
                        s_md2 += w * d_lab.z;
                    } else {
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
                    }
                }
                s_e0 += canvas_lab[idx].w;
                s_cnt += w;
                s_unpainted += w * max(0.0f, 1.0f - crgb.w);
                s_px_cnt += 1.0f;
            } else {
                s_trans_cnt += (-tl.w) * (is_gradient_shape(stype) ? fmax(m, 0.45f) : m);
            }
        }
    }

    if (l_fixed_color == 0) {
        smem[0][lid] = s_m2;
        smem[1][lid] = s_md0;
        smem[2][lid] = s_md1;
        smem[3][lid] = s_md2;
        smem[4][lid] = s_m2c0;
        smem[5][lid] = s_m2c1;
        smem[6][lid] = s_m2c2;
    }
    smem[7][lid] = s_e0;
    smem[8][lid] = s_cnt;
    smem[9][lid] = s_trans_cnt;
    smem[10][lid] = s_unpainted;
    smem[11][lid] = s_px_cnt;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            if (l_fixed_color == 0) {
                for (int c = 0; c < 7; ++c) {
                    smem[c][lid] += smem[c][lid + off];
                }
            }
            smem[7][lid] += smem[7][lid + off];
            smem[8][lid] += smem[8][lid + off];
            smem[9][lid] += smem[9][lid + off];
            smem[10][lid] += smem[10][lid + off];
            smem[11][lid] += smem[11][lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }

    if (lid == 0) {
        float cnt = smem[8][0];
        float m2 = smem[0][0];
        if (cnt < 1e-3f || (l_fixed_color == 0 && m2 < 1e-4f) || (stride > 1 && smem[11][0] < 4.0f)) {
            l_valid = 0;
        } else {
            l_valid = 1;
            if (l_fixed_color == 0) {
                if (solid_opaque) {
                    float3 s_lab = ref_lab + (float3)(smem[1][0], smem[2][0], smem[3][0]) / max(1e-5f, m2);
                    float3 rgb = round(oklab_to_rgb255(s_lab));
                    l_opt_r = quantize_channel(rgb.x, posterize_levels);
                    l_opt_g = quantize_channel(rgb.y, posterize_levels);
                    l_opt_b = quantize_channel(rgb.z, posterize_levels);
                } else {
                    float af = (float)l_alpha * (1.0f / 255.0f);
                    float denom = max(1e-5f, af * m2);
                    l_opt_r = quantize_channel((smem[1][0] + af * smem[4][0]) / denom, posterize_levels);
                    l_opt_g = quantize_channel((smem[2][0] + af * smem[5][0]) / denom, posterize_levels);
                    l_opt_b = quantize_channel((smem[3][0] + af * smem[6][0]) / denom, posterize_levels);
                }
            }
            if (l_alpha == 255 && !is_gradient_shape(stype)) {
                l_opaque_lab = rgb255_to_oklab(l_opt_r, l_opt_g, l_opt_b);
            }
        }
    }
    barrier(CLK_LOCAL_MEM_FENCE);

    if (l_valid == 0) {
        if (lid == 0) {
            GpuShape bad;
            bad.delta = 1e30f;
            bad.a = 0;
            mutants_out[g] = bad;
        }
        return;
    }

    float af = (float)l_alpha * (1.0f / 255.0f);
    float opt_r = l_opt_r;
    float opt_g = l_opt_g;
    float opt_b = l_opt_b;
    float e1 = 0.0f;

    if (l_alpha == 255 && !is_gradient_shape(stype)) {
        float3 olab = l_opaque_lab;
        for (int k = lid; k < scount; k += EVAL_WG_SIZE) {
            int gy = k / nx;
            int gx = k - gy * nx;
            int px = min(l_bx1, bx0 + gx * stride + off_s);
            int py = min(l_by1, by0 + gy * stride + off_s);
            if (shape_mask_fh6(stype, px, py, cx, cy, wp, hp, sn, cs, skew) > 0.0f) {
                float4 tl = target_lab[py * img_w + px];
                if (tl.w > 0.0f) {
                    e1 += tl.w * perceptual_energy(olab, tl.xyz);
                }
            }
        }
    } else {
        for (int k = lid; k < scount; k += EVAL_WG_SIZE) {
            int gy = k / nx;
            int gx = k - gy * nx;
            int px = min(l_bx1, bx0 + gx * stride + off_s);
            int py = min(l_by1, by0 + gy * stride + off_s);
            float m = shape_mask_fh6(stype, px, py, cx, cy, wp, hp, sn, cs, skew);
            if (m > 0.0f) {
                int idx = py * img_w + px;
                float4 tl = target_lab[idx];
                if (tl.w > 0.0f) {
                    float eff_a = af * m;
                    float inv_a = 1.0f - eff_a;
                    float4 crgb = canvas_rgb[idx];
                    float nr = inv_a * crgb.x + eff_a * opt_r;
                    float ng = inv_a * crgb.y + eff_a * opt_g;
                    float nb = inv_a * crgb.z + eff_a * opt_b;
                    e1 += tl.w * perceptual_energy(rgb255_to_oklab(nr, ng, nb), tl.xyz);
                }
            }
        }
    }

    smem[0][lid] = e1;
    barrier(CLK_LOCAL_MEM_FENCE);
    for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            smem[0][lid] += smem[0][lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }

    if (lid == 0) {
        float area_scale = ((float)(l_bx1 - l_bx0 + 1) * (float)(l_by1 - l_by0 + 1)) / max(1.0f, (float)scount);
        float spill_alpha = 0.85f + 0.15f * af;
        float v_spill = eval_vertex_spill(target_lab, img_w, img_h, l_shape_type, cx, cy, l_w, l_h, l_sn, l_cs, l_skew);
        float spill = smem[9][0] * spill_alpha * 420.0f;
        float v_pen = v_spill * 220.0f;
        float sliver_pen = ((smem[9][0] > 0.0f || v_spill > 0.0f) && min(l_w, l_h) <= 1 && (is_gradient_shape(l_shape_type) || l_shape_type == 67 || fabs(l_skew) > 0.35f)) ? 600.0f : 0.0f;
        float uncov_pen = smem[10][0] * (1.0f - af) * 85.0f * area_scale;
        float delta = (smem[0][0] + spill - smem[7][0]) * area_scale + v_pen + uncov_pen + sliver_pen;
        GpuShape out_sh;
        out_sh.x = cx;
        out_sh.y = cy;
        out_sh.w = l_w;
        out_sh.h = l_h;
        out_sh.rot_deg = l_rot;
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
        out_sh._pad1 = 0;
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
    for (int i = lid; i < mutations_per_seed; i += EVAL_WG_SIZE) {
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

    __local float l_delta[EVAL_WG_SIZE];
    __local int l_idx[EVAL_WG_SIZE];
    l_delta[lid] = best_d;
    l_idx[lid] = best_i;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            if (l_delta[lid + off] < l_delta[lid]) {
                l_delta[lid] = l_delta[lid + off];
                l_idx[lid] = l_idx[lid + off];
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }

    if (lid == 0 && l_idx[0] >= 0) {
        seeds[seed_idx] = mutants[base + l_idx[0]];
    }
}
