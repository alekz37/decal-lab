// GPU-side cooperative smart residual proposals (peak snapping + 8-ray fitting),
// Di Zenzo orientation & coherence-conditioned primitive bandit,
// masked inverse-Oklab algebraic color solver, and 10-level + refined opacity search.

inline float eval_masked_oklab_delta(
    float a_u8,
    float S_w,
    float S_m2,
    float3 S_md,
    float3 S_m2c,
    float S_dd,
    float S_mdc,
    float S_m2cc,
    float trans_cnt,
    float v_spill,
    float sliver_pen,
    float area_scale,
    float3 ref_lab,
    int posterize_levels,
    float3 *out_rgb
) {
    float af = a_u8 * (1.0f / 255.0f);
    float3 u = S_md + af * S_m2c;
    float3 s_lab = ref_lab + u / max(1e-5f, af * S_m2);
    float3 rgb = round(oklab_to_rgb255(s_lab));
    rgb.x = quantize_channel(rgb.x, posterize_levels);
    rgb.y = quantize_channel(rgb.y, posterize_levels);
    rgb.z = quantize_channel(rgb.z, posterize_levels);

    float3 s_hat = rgb255_to_oklab(rgb.x, rgb.y, rgb.z) - ref_lab;
    float e1_sq = max(
        0.0f,
        S_dd
        + 2.0f * af * S_mdc
        + (af * af) * S_m2cc
        - 2.0f * af * dot(s_hat, u)
        + (af * af) * S_m2 * dot(s_hat, s_hat)
    );
    float e0_l2 = native_sqrt(S_w * S_dd) + 0.025f * S_dd;
    float e1_l2 = native_sqrt(S_w * e1_sq) + 0.025f * e1_sq;
    float spill_alpha = 0.85f + 0.15f * af;
    float spill = trans_cnt * spill_alpha * 420.0f;
    float v_pen = v_spill * 220.0f;
    float s_pen = (trans_cnt > 0.0f || v_spill > 0.0f) ? sliver_pen : 0.0f;
    *out_rgb = rgb;
    return (e1_l2 + spill - e0_l2) * area_scale + v_pen + s_pen;
}

inline int pick_prim_from_cdf(__global const float *prim_cdf, int bin_idx, float u) {
    int base = bin_idx * NUM_PRIMS;
    for (int i = 0; i < NUM_PRIMS - 1; ++i) {
        if (u <= prim_cdf[base + i]) {
            return type_from_prim_index(i);
        }
    }
    return type_from_prim_index(NUM_PRIMS - 1);
}

__kernel EVAL_SG_ATTR void generate_and_eval_candidates(
    __global const float4 *target_lab,
    __global const float4 *canvas_lab,
    __global const float *error_cdf,
    __global const float4 *struct_tensor,
    __global const float *prim_cdf,
    int grid_size,
    float importance_ratio,
    int img_w,
    int img_h,
    int cur_layer,
    int stop_at,
    int force_opaque,
    int posterize_levels,
    uint seed_lo,
    uint seed_hi,
    int candidate_offset,
    __global GpuShape *candidates_out,
    int shape_mode,
    int enable_gradients,
    int enable_skew,
    int has_transparency,
    __global const half *target_lab_mip2,
    __global const half *canvas_lab_mip2,
    int mip_w,
    int mip_h,
    __global const half *target_lab_mip1,
    __global const half *canvas_lab_mip1,
    int mip1_w,
    int mip1_h,
    __global const half *target_lab_h,
    __global const half *canvas_lab_h,
    __global const int *dirty_boxes,
    int num_dirty_boxes,
    int cache_valid_len,
    int refresh_start,
    int refresh_len,
    int total_candidates
) {
    int g = get_group_id(0);
    int lid = get_local_id(0);
#if EVAL_WARPS_PER_BLOCK > 1
    int wid = lid >> 5;
    int lane = lid & 31;
    int cand_id = candidate_offset + g * EVAL_WARPS_PER_BLOCK + wid;
#else
    int wid = 0;
    int lane = lid;
    int cand_id = candidate_offset + g;
#endif
    if (cand_id >= total_candidates) return;

    __local int l_skip[EVAL_WARPS_PER_BLOCK];
    __local int l_cx[EVAL_WARPS_PER_BLOCK], l_cy[EVAL_WARPS_PER_BLOCK];
    __local int l_w[EVAL_WARPS_PER_BLOCK], l_h[EVAL_WARPS_PER_BLOCK];
    __local int l_rot[EVAL_WARPS_PER_BLOCK], l_shape_type[EVAL_WARPS_PER_BLOCK];
    __local int l_bx0[EVAL_WARPS_PER_BLOCK], l_by0[EVAL_WARPS_PER_BLOCK];
    __local int l_bx1[EVAL_WARPS_PER_BLOCK], l_by1[EVAL_WARPS_PER_BLOCK];
    __local int l_stride[EVAL_WARPS_PER_BLOCK], l_nx[EVAL_WARPS_PER_BLOCK], l_sample_count[EVAL_WARPS_PER_BLOCK];
    __local int l_mbx0[EVAL_WARPS_PER_BLOCK], l_mby0[EVAL_WARPS_PER_BLOCK];
    __local int l_mbx1[EVAL_WARPS_PER_BLOCK], l_mby1[EVAL_WARPS_PER_BLOCK];
    __local int l_mip_mode[EVAL_WARPS_PER_BLOCK], l_is_coarse[EVAL_WARPS_PER_BLOCK];
    __local int l_x0[EVAL_WARPS_PER_BLOCK], l_y0[EVAL_WARPS_PER_BLOCK];
    __local int l_cw[EVAL_WARPS_PER_BLOCK], l_ch[EVAL_WARPS_PER_BLOCK];
    __local int l_do_snap[EVAL_WARPS_PER_BLOCK], l_smart_prop[EVAL_WARPS_PER_BLOCK], l_coh_q[EVAL_WARPS_PER_BLOCK];
    __local float l_dudx[EVAL_WARPS_PER_BLOCK], l_dudy[EVAL_WARPS_PER_BLOCK], l_u0[EVAL_WARPS_PER_BLOCK];
    __local float l_dvdx[EVAL_WARPS_PER_BLOCK], l_dvdy[EVAL_WARPS_PER_BLOCK], l_v0[EVAL_WARPS_PER_BLOCK];
    __local float l_skew[EVAL_WARPS_PER_BLOCK], l_v_spill[EVAL_WARPS_PER_BLOCK];
    __local float l_base_ang[EVAL_WARPS_PER_BLOCK], l_tol[EVAL_WARPS_PER_BLOCK], l_r_probe_max[EVAL_WARPS_PER_BLOCK];
    __local float3 l_ref_lab[EVAL_WARPS_PER_BLOCK];
    __local uint l_seed_rng[EVAL_WARPS_PER_BLOCK];

#ifdef USE_SUBGROUPS
    __local float smem_ray[EVAL_WARPS_PER_BLOCK][32];
#else
    __local float smem[12][EVAL_WG_SIZE];
#endif

    if (lane == 0) {
        int skip = 0;
        if (cand_id < cache_valid_len) {
            int dist = cand_id - refresh_start;
            if (dist < 0) dist += total_candidates;
            if (dist >= refresh_len) {
                GpuShape cached = candidates_out[cand_id];
                bool overlaps = false;
                if (cached.a > 0) {
                    for (int d = 0; d < num_dirty_boxes; ++d) {
                        int dx0 = dirty_boxes[d * 4 + 0];
                        int dy0 = dirty_boxes[d * 4 + 1];
                        int dx1 = dirty_boxes[d * 4 + 2];
                        int dy1 = dirty_boxes[d * 4 + 3];
                        if (!(cached.bx1 < dx0 || dx1 < cached.bx0 || cached.by1 < dy0 || dy1 < cached.by0)) {
                            overlaps = true;
                            break;
                        }
                    }
                }
                if (!overlaps) {
                    skip = 1;
                }
            }
        }
        l_skip[wid] = skip;
    }
    WARP_SYNC();
    if (l_skip[wid] != 0) return;

    if (lane == 0) {
        uint rng = pcg32_hash(seed_lo ^ ((uint)cur_layer * 0x9E3779B9u) ^ ((uint)cand_id * 0x85EBCA6Bu));
        rng ^= pcg32_hash(seed_hi ^ ((uint)cand_id * 0xC2B2AE35u));
        rng_next(&rng);

        float use_imp = rng_f01(&rng);
        int cx = 0, cy = 0;
        int do_snap = 0;
        int x0 = 0, y0 = 0, cw = img_w, ch = img_h;
        if (grid_size > 0 && use_imp < importance_ratio) {
            float u = rng_f01(&rng);
            int total_cells = grid_size * grid_size;
            int lo = 0;
            int hi = total_cells - 1;
            while (lo < hi) {
                int mid = (lo + hi) >> 1;
                if (error_cdf[mid] < u) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            int cell_y = lo / grid_size;
            int cell_x = lo - cell_y * grid_size;
            x0 = (cell_x * img_w) / grid_size;
            int x1 = max(x0 + 1, ((cell_x + 1) * img_w) / grid_size);
            y0 = (cell_y * img_h) / grid_size;
            int y1 = max(y0 + 1, ((cell_y + 1) * img_h) / grid_size);
            cw = max(1, x1 - x0);
            ch = max(1, y1 - y0);
            cx = clamp(x0 + (int)(rng_f01(&rng) * (float)cw), 0, img_w - 1);
            cy = clamp(y0 + (int)(rng_f01(&rng) * (float)ch), 0, img_h - 1);
            do_snap = (rng_f01(&rng) < 0.78f) ? 1 : 0;
        } else {
            cx = clamp((int)(rng_f01(&rng) * (float)img_w), 0, img_w - 1);
            cy = clamp((int)(rng_f01(&rng) * (float)img_h), 0, img_h - 1);
        }

        l_cx[wid] = cx;
        l_cy[wid] = cy;
        l_x0[wid] = x0;
        l_y0[wid] = y0;
        l_cw[wid] = cw;
        l_ch[wid] = ch;
        l_do_snap[wid] = (do_snap != 0 && rng_f01(&rng) < 0.32f) ? 1 : 0;
        l_smart_prop[wid] = (rng_f01(&rng) < 0.28f) ? 1 : 0;
        l_seed_rng[wid] = rng;
    }
    WARP_SYNC();

    // Cooperative sub-cell peak snapping
    if (l_do_snap[wid] != 0) {
        uint prng = pcg32_hash(l_seed_rng[wid] ^ ((uint)lane * 0x27D4EB2Du));
        int qx = clamp(l_x0[wid] + (int)(rng_f01(&prng) * (float)l_cw[wid]), 0, img_w - 1);
        int qy = clamp(l_y0[wid] + (int)(rng_f01(&prng) * (float)l_ch[wid]), 0, img_h - 1);
        int qidx = qy * img_w + qx;
        float qtw = load_lab_w(target_lab_h, qidx);
        float qerr = (qtw > 0.0f) ? (load_lab_w(canvas_lab_h, qidx) / max(0.25f, qtw)) : -1.0f;
#ifdef USE_SUBGROUPS
        float max_err = sub_group_reduce_max(qerr);
        int best_idx = sub_group_reduce_max((qerr == max_err && max_err > 0.0f) ? qidx : -1);
        if (lane == 0 && best_idx >= 0) {
            l_cy[wid] = best_idx / img_w;
            l_cx[wid] = best_idx - l_cy[wid] * img_w;
        }
#else
        smem[0][lane] = qerr;
        smem[1][lane] = as_float((uint)qidx);
        WARP_SYNC();

        for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
            if (lane < off) {
                if (smem[0][lane + off] > smem[0][lane]) {
                    smem[0][lane] = smem[0][lane + off];
                    smem[1][lane] = smem[1][lane + off];
                }
            }
            WARP_SYNC();
        }
        if (lane == 0 && smem[0][0] > 0.0f) {
            int best_idx = (int)as_uint(smem[1][0]);
            l_cy[wid] = best_idx / img_w;
            l_cx[wid] = best_idx - l_cy[wid] * img_w;
        }
#endif
        WARP_SYNC();
    }

    // Cooperative 8-ray residual & color-coherence marching for Smart Proposals
    if (l_smart_prop[wid] != 0) {
        if (lane == 0) {
            uint rng = l_seed_rng[wid];
            float progress = (stop_at > 0) ? clamp((float)cur_layer / (float)stop_at, 0.0f, 1.0f) : 0.0f;
            float max_dim = (float)max(img_w, img_h);
            int p_idx = l_cy[wid] * img_w + l_cx[wid];
            float4 st = LDG_F4(struct_tensor, p_idx);
            l_ref_lab[wid] = XYZ(load_lab4(target_lab_h, p_idx));
            float base_ang = (st.z > 0.35f) ? st.x : ((st.y > 2.0f) ? st.w : (rng_f01(&rng) * 360.0f));
            if (rng_f01(&rng) < 0.20f) {
                base_ang += (rng_f01(&rng) * 2.0f - 1.0f) * 18.0f;
            }
            l_base_ang[wid] = base_ang;
            l_tol[wid] = mix(13.0f, 4.5f, progress) + rng_f01(&rng) * 7.0f;
            float r_min_p = max(1.5f, max_dim * mix(0.0022f, 0.0012f, progress));
            float u_scale = rng_f01(&rng);
            float scale_cap = (u_scale < 0.12f)
                ? max(12.0f, max_dim * 0.36f)
                : max(6.0f, max_dim * mix(0.20f, 0.032f, progress));
            float log_pmin = log(r_min_p);
            float log_pmax = log(max(r_min_p + 1.0f, scale_cap));
            l_r_probe_max[wid] = exp(mix(log_pmin, log_pmax, rng_f01(&rng)));
            l_seed_rng[wid] = rng;
        }
        WARP_SYNC();

        if (lane < 32) {
            int ray = lane >> 2;
            int step = lane & 3;
            const float fracs[4] = {0.14f, 0.30f, 0.58f, 1.00f};
            float dist = l_r_probe_max[wid] * fracs[step];
            float ang = (l_base_ang[wid] + (float)ray * 45.0f) * (M_PI_F / 180.0f);
            int qx = l_cx[wid] + (int)round(dist * cos(ang));
            int qy = l_cy[wid] + (int)round(dist * sin(ang));
            bool ok = false;
            if (qx >= 0 && qx < img_w && qy >= 0 && qy < img_h) {
                int qidx = qy * img_w + qx;
                float4 qtl = load_lab4(target_lab_h, qidx);
                if (qtl.w > 0.0f && oklab_dist(XYZ(qtl), l_ref_lab[wid]) <= l_tol[wid]) {
                    ok = true;
                }
            }
#ifdef USE_SUBGROUPS
            smem_ray[wid][lane] = ok ? dist : -1.0f;
#else
            smem[0][lane] = ok ? dist : -1.0f;
#endif
        }
        WARP_SYNC();
    }

    if (lane == 0) {
        uint rng = l_seed_rng[wid];
        int cx = l_cx[wid];
        int cy = l_cy[wid];
        int p_idx = cy * img_w + cx;
        float4 st = LDG_F4(struct_tensor, p_idx);
        float coh = st.z;
        float gmag = st.y;
        float progress = (stop_at > 0) ? clamp((float)cur_layer / (float)stop_at, 0.0f, 1.0f) : 0.0f;
        float max_dim = (float)max(img_w, img_h);
        float r_min = (progress < 0.70f)
            ? max(1.5f, max_dim * 0.0025f)
            : max(1.0f, max_dim * 0.0015f);

        int ew, eh, rot, stype;
        float skew = 0.0f;
        bool edge_aligned = false;

        if (l_smart_prop[wid] != 0) {
            float rays[8];
            float min_r = max(2.0f, 0.06f * l_r_probe_max[wid]);
            for (int r_i = 0; r_i < 8; ++r_i) {
                float best_d = min_r;
                for (int s_i = 0; s_i < 4; ++s_i) {
#ifdef USE_SUBGROUPS
                    float val = smem_ray[wid][r_i * 4 + s_i];
#else
                    float val = smem[0][r_i * 4 + s_i];
#endif
                    if (val < 0.0f) break;
                    best_d = val;
                }
                rays[r_i] = best_d;
            }
            float ang_deg = l_base_ang[wid];
            float ang_rad = ang_deg * (M_PI_F / 180.0f);
            float cb = cos(ang_rad);
            float sb = sin(ang_rad);

            float shift_par = 0.35f * (rays[0] - rays[4]);
            float shift_perp = 0.35f * (rays[2] - rays[6]);
            cx = clamp(cx + (int)round(shift_par * cb - shift_perp * sb), 0, img_w - 1);
            cy = clamp(cy + (int)round(shift_par * sb + shift_perp * cb), 0, img_h - 1);
            p_idx = cy * img_w + cx;
            st = LDG_F4(struct_tensor, p_idx);
            coh = st.z;

            float fit_w = max(r_min, 0.5f * (rays[0] + rays[4]) * mix(0.75f, 1.35f, rng_f01(&rng)));
            float fit_h = max(1.0f, 0.5f * (rays[2] + rays[6]) * mix(0.75f, 1.35f, rng_f01(&rng)));
            if (fit_h > fit_w * 1.4f && rng_f01(&rng) < 0.65f) {
                float tmp = fit_w;
                fit_w = fit_h;
                fit_h = tmp;
                ang_deg += 90.0f;
            }
            ew = max(2, (int)round(fit_w));
            eh = max(1, (int)round(fit_h));
            float jitter = (rng_f01(&rng) * 2.0f - 1.0f) * 8.0f;
            int qflip = ((int)(rng_f01(&rng) * 4.0f)) * 90;
            rot = (((int)round(ang_deg + jitter)) + qflip) % 360;
            if (rot < 0) rot += 360;

            float asym_perp = fabs(rays[2] - rays[6]) / max(1.0f, rays[2] + rays[6]);
            float diag_ratio = (rays[1] + rays[3] + rays[5] + rays[7]) / max(1.0f, rays[0] + rays[2] + rays[4] + rays[6]);
            int coh_bin = (coh > 0.38f) ? 1 : 0;

            if (shape_mode == 1 || shape_mode == 10) {
                float u_hint = rng_f01(&rng);
                if (asym_perp > 0.45f && u_hint < 0.25f) {
                    const int asym_prims[4] = {32, 64, 4, 69};
                    int lim = (shape_mode == 1 && enable_gradients != 0) ? 4 : 3;
                    stype = asym_prims[(int)(rng_f01(&rng) * (float)lim) % lim];
                } else if (diag_ratio < 0.72f && u_hint < 0.22f) {
                    const int corner_prims[4] = {4, 64, 65, 66};
                    stype = corner_prims[(int)(rng_f01(&rng) * 4.0f) & 3];
                } else if (coh > 0.60f && ew > eh * 2 && u_hint < 0.42f) {
                    const int edge_prims[5] = {2, 2, 16, 32, 65};
                    stype = edge_prims[(int)(rng_f01(&rng) * 5.0f) % 5];
                } else {
                    stype = pick_prim_from_cdf(prim_cdf, coh_bin, rng_f01(&rng));
                }
            } else {
                stype = 16;
            }
        } else {
            float mode_u = rng_f01(&rng);
            float r_max;
            if (mode_u < 0.10f) {
                r_max = max(12.0f, max_dim * 0.45f);
            } else if (mode_u < 0.55f) {
                r_max = max(8.0f, max_dim * mix(0.35f, 0.08f, progress));
            } else {
                r_max = max(6.0f, max_dim * mix(0.12f, 0.025f, progress));
            }
            float log_min = log(r_min);
            float log_max = log(max(r_min + 1.0f, r_max));

            edge_aligned = (gmag > 2.5f && rng_f01(&rng) < 0.55f);
            if (edge_aligned) {
                float gang = (coh > 0.35f) ? st.x : st.w;
                float jitter = (rng_f01(&rng) * 2.0f - 1.0f) * 10.0f;
                int qflip = (rng_f01(&rng) < 0.5f) ? 180 : 0;
                rot = (((int)round(gang + jitter + (float)qflip)) % 360 + 360) % 360;
                ew = max(2, (int)round(exp(mix(log_min, log_max, rng_f01(&rng)))));
                float ratio = mix(0.07f, 0.45f, rng_f01(&rng));
                eh = max(1, (int)round((float)ew * ratio));
            } else {
                ew = max(1, (int)round(exp(mix(log_min, log_max, rng_f01(&rng)))));
                eh = max(1, (int)round(exp(mix(log_min, log_max, rng_f01(&rng)))));
                rot = ((int)(rng_f01(&rng) * 360.0f)) % 360;
            }

            if (shape_mode == 1 || shape_mode == 10) {
                if (edge_aligned && coh > 0.65f && rng_f01(&rng) < 0.40f) {
                    const int smooth_prims[4] = {2, 16, 32, 65};
                    stype = smooth_prims[(int)(rng_f01(&rng) * 4.0f) & 3];
                } else {
                    int coh_bin = (coh > 0.38f || edge_aligned) ? 1 : 0;
                    stype = pick_prim_from_cdf(prim_cdf, coh_bin, rng_f01(&rng));
                }
            } else {
                stype = 16;
            }
        }

        // Enforce explicit shape_mode overrides
        if (shape_mode == 0) stype = 16;
        else if (shape_mode == 2) stype = 2;
        else if (shape_mode == 3) stype = 4;
        else if (shape_mode == 4) stype = 32;
        else if (shape_mode == 5) stype = 64;
        else if (shape_mode == 6) stype = 65;
        else if (shape_mode == 7) stype = 66;
        else if (shape_mode == 8) stype = 67;
        else if (shape_mode == 9) {
            stype = (rng_f01(&rng) < 0.55f) ? 68 : 69;
        } else if ((shape_mode == 10 || enable_gradients == 0) && is_gradient_shape(stype)) {
            const int fallback_solids[8] = {16, 2, 4, 32, 64, 65, 66, 67};
            stype = fallback_solids[(int)(rng_f01(&rng) * 8.0f) & 7];
        } else if (shape_mode == 1 && stype == 68 && coh >= 0.45f) {
            const int sharp_solids[6] = {16, 2, 4, 64, 65, 66};
            stype = sharp_solids[(int)(rng_f01(&rng) * 6.0f) % 6];
        }

        if (enable_skew != 0 && supports_skew(stype) && rng_f01(&rng) < 0.25f) {
            skew = clamp((rng_f01(&rng) * 2.0f - 1.0f) * 0.55f, -0.80f, 0.80f);
        } else {
            skew = 0.0f;
        }

        float theta = (float)rot * (M_PI_F / 180.0f);
        float sn = sin(theta);
        float cs = cos(theta);
        int bx0, by0, bx1, by1;
        shape_bbox_skew_sc(stype, cx, cy, ew, eh, sn, cs, skew, img_w, img_h, &bx0, &by0, &bx1, &by1);
        int bw = max(1, bx1 - bx0 + 1);
        int bh = max(1, by1 - by0 + 1);
        int area = bw * bh;
        int stride = 1;
        if (area > 4096) {
            stride = clamp((int)ceil(native_sqrt((float)area / 4096.0f)), 1, 12);
        }
        int mip_mode = 0;
        if (mip_w > 0 && stride >= 3) {
            mip_mode = 2;
        } else if (mip1_w > 0 && stride == 2) {
            mip_mode = 1;
        }
        int is_coarse = (mip_mode != 0 || stride > 1) ? 1 : 0;
        int nx, ny, eff_stride, mbx0 = 0, mby0 = 0, mbx1 = 0, mby1 = 0;
        if (mip_mode == 2) {
            mbx0 = bx0 >> 2;
            mby0 = by0 >> 2;
            mbx1 = min(mip_w - 1, bx1 >> 2);
            mby1 = min(mip_h - 1, by1 >> 2);
            int mbw = max(1, mbx1 - mbx0 + 1);
            int mbh = max(1, mby1 - mby0 + 1);
            int m_area = mbw * mbh;
            eff_stride = (m_area > 1024) ? clamp((int)ceil(native_sqrt((float)m_area / 1024.0f)), 1, 4) : 1;
            nx = (mbw + eff_stride - 1) / eff_stride;
            ny = (mbh + eff_stride - 1) / eff_stride;
        } else if (mip_mode == 1) {
            mbx0 = bx0 >> 1;
            mby0 = by0 >> 1;
            mbx1 = min(mip1_w - 1, bx1 >> 1);
            mby1 = min(mip1_h - 1, by1 >> 1);
            int mbw = max(1, mbx1 - mbx0 + 1);
            int mbh = max(1, mby1 - mby0 + 1);
            eff_stride = 1;
            nx = mbw;
            ny = mbh;
        } else {
            eff_stride = stride;
            nx = (bw + eff_stride - 1) / eff_stride;
            ny = (bh + eff_stride - 1) / eff_stride;
        }

        l_cx[wid] = cx;
        l_cy[wid] = cy;
        l_w[wid] = ew;
        l_h[wid] = eh;
        l_rot[wid] = rot;
        l_shape_type[wid] = stype;
        l_bx0[wid] = bx0;
        l_by0[wid] = by0;
        l_bx1[wid] = bx1;
        l_by1[wid] = by1;
        l_mbx0[wid] = mbx0;
        l_mby0[wid] = mby0;
        l_mbx1[wid] = mbx1;
        l_mby1[wid] = mby1;
        l_mip_mode[wid] = mip_mode;
        l_is_coarse[wid] = is_coarse;
        l_stride[wid] = eff_stride;
        l_nx[wid] = nx;
        l_sample_count[wid] = nx * ny;
        l_ref_lab[wid] = XYZ(load_lab4(target_lab_h, p_idx));
        float dudx, dudy, u0, dvdx, dvdy, v0;
        shape_affine_from_params(stype, cx, cy, ew, eh, sn, cs, skew, &dudx, &dudy, &u0, &dvdx, &dvdy, &v0);
        l_dudx[wid] = dudx;
        l_dudy[wid] = dudy;
        l_u0[wid] = u0;
        l_dvdx[wid] = dvdx;
        l_dvdy[wid] = dvdy;
        l_v0[wid] = v0;
        l_skew[wid] = skew;
        l_coh_q[wid] = (int)round(coh * 1000.0f);
        l_v_spill[wid] = (has_transparency != 0)
            ? eval_vertex_spill(target_lab, img_w, img_h, stype, cx, cy, ew, eh, sn, cs, skew)
            : 0.0f;
    }
    WARP_SYNC();

    int scount = l_sample_count[wid];
    int nx = l_nx[wid];
    float inv_nx = 1.0f / (float)nx;
    int stride = l_stride[wid];
    int mip_mode = l_mip_mode[wid];
    int is_coarse = l_is_coarse[wid];
    int mip_w_cur = (mip_mode == 2) ? mip_w : mip1_w;
    int mip_shift = mip_mode;
    int mip_off = (mip_mode == 2) ? 2 : 1;
    __global const half *t_mip = (mip_mode == 2) ? target_lab_mip2 : target_lab_mip1;
    __global const half *c_mip = (mip_mode == 2) ? canvas_lab_mip2 : canvas_lab_mip1;
    int bx0 = l_bx0[wid];
    int by0 = l_by0[wid];
    int bx1 = l_bx1[wid];
    int mbx0 = l_mbx0[wid];
    int mby0 = l_mby0[wid];
    int mbx1 = l_mbx1[wid];
    int mby1 = l_mby1[wid];
    int stype = l_shape_type[wid];
    float dudx = l_dudx[wid], dudy = l_dudy[wid], u0 = l_u0[wid];
    float dvdx = l_dvdx[wid], dvdy = l_dvdy[wid], v0 = l_v0[wid];
    float3 ref_lab = l_ref_lab[wid];

    float s_w = 0.0f;
    float s_m2 = 0.0f;
    float s_mdX = 0.0f, s_mdY = 0.0f, s_mdZ = 0.0f;
    float s_m2cX = 0.0f, s_m2cY = 0.0f, s_m2cZ = 0.0f;
    float s_dd = 0.0f, s_mdc = 0.0f, s_m2cc = 0.0f;
    float s_trans = 0.0f;

    int off_s = stride >> 1;
    bool is_grad = is_gradient_shape(stype);
    if (!is_grad) {
        for (int k = lane; k < scount; k += EVAL_WG_SIZE) {
            int gy = (int)((float)k * inv_nx);
            int gx = k - gy * nx;
            while (gx >= nx) { gy++; gx -= nx; }
            while (gx < 0) { gy--; gx += nx; }
            int px, py, mx = 0, my = 0;
            if (mip_mode != 0) {
                mx = min(mbx1, mbx0 + gx * stride + off_s);
                my = min(mby1, mby0 + gy * stride + off_s);
                px = min(img_w - 1, (mx << mip_shift) + mip_off);
                py = min(img_h - 1, (my << mip_shift) + mip_off);
            } else {
                px = min(bx1, bx0 + gx * stride + off_s);
                py = min(l_by1[wid], by0 + gy * stride + off_s);
            }
            float fpx = (float)px;
            float fpy = (float)py;
            float u = fma(fpx, dudx, fma(fpy, dudy, u0));
            float v = fma(fpx, dvdx, fma(fpy, dvdy, v0));
            if (shape_mask_uv(stype, u, v) > 0.0f) {
                float4 tl, cl;
                if (mip_mode != 0) {
                    int midx = my * mip_w_cur + mx;
                    tl = load_lab4(t_mip, midx);
                    cl = load_lab4(c_mip, midx);
                } else {
                    int idx = py * img_w + px;
                    tl = load_lab4(target_lab_h, idx);
                    cl = load_lab4(canvas_lab_h, idx);
                }
                if (tl.w > 0.0f) {
                    float w = tl.w;
                    float3 t = XYZ(tl) - ref_lab;
                    float3 c = XYZ(cl) - ref_lab;
                    float3 d = t - c;
                    s_w += w;
                    s_mdX += w * d.x;
                    s_mdY += w * d.y;
                    s_mdZ += w * d.z;
                    s_m2cX += w * c.x;
                    s_m2cY += w * c.y;
                    s_m2cZ += w * c.z;
                    s_dd += w * dot(d, d);
                    s_mdc += w * dot(d, c);
                    s_m2cc += w * dot(c, c);
                } else {
                    s_trans += -tl.w;
                }
            }
        }
        s_m2 = s_w;
    } else {
        for (int k = lane; k < scount; k += EVAL_WG_SIZE) {
            int gy = (int)((float)k * inv_nx);
            int gx = k - gy * nx;
            while (gx >= nx) { gy++; gx -= nx; }
            while (gx < 0) { gy--; gx += nx; }
            int px, py, mx = 0, my = 0;
            if (mip_mode != 0) {
                mx = min(mbx1, mbx0 + gx * stride + off_s);
                my = min(mby1, mby0 + gy * stride + off_s);
                px = min(img_w - 1, (mx << mip_shift) + mip_off);
                py = min(img_h - 1, (my << mip_shift) + mip_off);
            } else {
                px = min(bx1, bx0 + gx * stride + off_s);
                py = min(l_by1[wid], by0 + gy * stride + off_s);
            }
            float fpx = (float)px;
            float fpy = (float)py;
            float u = fma(fpx, dudx, fma(fpy, dudy, u0));
            float v = fma(fpx, dvdx, fma(fpy, dvdy, v0));
            float m = shape_mask_uv(stype, u, v);
            if (m > 0.0f) {
                float4 tl, cl;
                if (mip_mode != 0) {
                    int midx = my * mip_w_cur + mx;
                    tl = load_lab4(t_mip, midx);
                    cl = load_lab4(c_mip, midx);
                } else {
                    int idx = py * img_w + px;
                    tl = load_lab4(target_lab_h, idx);
                    cl = load_lab4(canvas_lab_h, idx);
                }
                if (tl.w > 0.0f) {
                    float w = tl.w;
                    float3 t = XYZ(tl) - ref_lab;
                    float3 c = XYZ(cl) - ref_lab;
                    float3 d = t - c;
                    float wm = w * m;
                    float wm2 = wm * m;
                    s_w += w;
                    s_m2 += wm2;
                    s_mdX += wm * d.x;
                    s_mdY += wm * d.y;
                    s_mdZ += wm * d.z;
                    s_m2cX += wm2 * c.x;
                    s_m2cY += wm2 * c.y;
                    s_m2cZ += wm2 * c.z;
                    s_dd += w * dot(d, d);
                    s_mdc += wm * dot(d, c);
                    s_m2cc += wm2 * dot(c, c);
                } else {
                    s_trans += (-tl.w) * fmax(m, 0.45f);
                }
            }
        }
    }

#ifdef USE_SUBGROUPS
    float S_w = sub_group_reduce_add(s_w);
    float S_m2 = is_grad ? sub_group_reduce_add(s_m2) : S_w;
    float S_mdX = sub_group_reduce_add(s_mdX);
    float S_mdY = sub_group_reduce_add(s_mdY);
    float S_mdZ = sub_group_reduce_add(s_mdZ);
    float S_m2cX = sub_group_reduce_add(s_m2cX);
    float S_m2cY = sub_group_reduce_add(s_m2cY);
    float S_m2cZ = sub_group_reduce_add(s_m2cZ);
    float S_dd = sub_group_reduce_add(s_dd);
    float S_mdc = sub_group_reduce_add(s_mdc);
    float S_m2cc = sub_group_reduce_add(s_m2cc);
    float trans_cnt = sub_group_reduce_add(s_trans);
#else
    smem[0][lane] = s_w;
    smem[1][lane] = s_m2;
    smem[2][lane] = s_mdX;
    smem[3][lane] = s_mdY;
    smem[4][lane] = s_mdZ;
    smem[5][lane] = s_m2cX;
    smem[6][lane] = s_m2cY;
    smem[7][lane] = s_m2cZ;
    smem[8][lane] = s_dd;
    smem[9][lane] = s_mdc;
    smem[10][lane] = s_m2cc;
    smem[11][lane] = s_trans;
    WARP_SYNC();

    for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lane < off) {
            for (int c = 0; c < 12; ++c) {
                smem[c][lane] += smem[c][lane + off];
            }
        }
        WARP_SYNC();
    }

    float S_w = smem[0][0];
    float S_m2 = smem[1][0];
    float S_mdX = smem[2][0];
    float S_mdY = smem[3][0];
    float S_mdZ = smem[4][0];
    float S_m2cX = smem[5][0];
    float S_m2cY = smem[6][0];
    float S_m2cZ = smem[7][0];
    float S_dd = smem[8][0];
    float S_mdc = smem[9][0];
    float S_m2cc = smem[10][0];
    float trans_cnt = smem[11][0];
#endif

    int cx = l_cx[wid];
    int cy = l_cy[wid];
    float skew = l_skew[wid];
    float min_sw = (is_coarse != 0) ? fmax(6.0f, 3.0f * (float)stride) : 1e-3f;
    float min_sm2 = (is_coarse != 0 && is_grad) ? fmax(3.0f, 1.5f * (float)stride) : 1e-4f;
    if (S_w < min_sw || S_m2 < min_sm2) {
        if (lane == 0) {
            GpuShape empty_sh;
            empty_sh.x = (float)cx;
            empty_sh.y = (float)cy;
            empty_sh.w = (float)l_w[wid];
            empty_sh.h = (float)l_h[wid];
            empty_sh.rot_deg = (float)l_rot[wid];
            empty_sh.shape_type = stype;
            empty_sh.r = 0;
            empty_sh.g = 0;
            empty_sh.b = 0;
            empty_sh.a = 0;
            empty_sh.delta = 1e30f;
            empty_sh.bx0 = l_bx0[wid];
            empty_sh.by0 = l_by0[wid];
            empty_sh.bx1 = l_bx1[wid];
            empty_sh.by1 = l_by1[wid];
            empty_sh.skew = skew;
            empty_sh._pad0 = 0;
            empty_sh._pad1 = cand_id;
            empty_sh._pad2 = 0;
            candidates_out[cand_id] = empty_sh;
        }
        return;
    }

    float3 S_md = F3(S_mdX, S_mdY, S_mdZ);
    float3 S_m2c = F3(S_m2cX, S_m2cY, S_m2cZ);
    float v_spill = l_v_spill[wid];
    float sliver_pen = (min(l_w[wid], l_h[wid]) <= 1 && (is_grad || stype == 67 || fabs(skew) > 0.35f)) ? 600.0f : 0.0f;
    float area_scale = ((float)(l_bx1[wid] - l_bx0[wid] + 1) * (float)(l_by1[wid] - l_by0[wid] + 1)) / max(1.0f, (float)scount);

    float best_delta = 1e30f;
    float3 best_rgb = F3(0.0f, 0.0f, 0.0f);
    float best_a = 255.0f;

    if (force_opaque != 0) {
        if (lane == 0) {
            best_delta = eval_masked_oklab_delta(
                255.0f, S_w, S_m2, S_md, S_m2c, S_dd, S_mdc, S_m2cc,
                trans_cnt, v_spill, sliver_pen, area_scale, ref_lab, posterize_levels, &best_rgb
            );
            best_a = 255.0f;
        }
    } else {
        const float cand_a[10] = {16.0f, 32.0f, 52.0f, 76.0f, 104.0f, 136.0f, 172.0f, 208.0f, 236.0f, 255.0f};
        float min_screen_a = (is_coarse != 0 || is_grad) ? 48.0f : 12.0f;
#ifdef USE_SUBGROUPS
        float d_lane = 1e30f;
        float3 rgb_lane = F3(0.0f, 0.0f, 0.0f);
        if (lane < 10 && cand_a[lane] >= min_screen_a) {
            d_lane = eval_masked_oklab_delta(
                cand_a[lane], S_w, S_m2, S_md, S_m2c, S_dd, S_mdc, S_m2cc,
                trans_cnt, v_spill, sliver_pen, area_scale, ref_lab, posterize_levels, &rgb_lane
            );
        }
        float min_d = sub_group_reduce_min(d_lane);
        int best_idx = sub_group_reduce_max((lane < 10 && d_lane == min_d) ? lane : -1);
        if (best_idx < 0) best_idx = 9;
        float best_rx = sub_group_broadcast(rgb_lane.x, (uint)best_idx);
        float best_ry = sub_group_broadcast(rgb_lane.y, (uint)best_idx);
        float best_rz = sub_group_broadcast(rgb_lane.z, (uint)best_idx);
        if (lane == 0) {
            best_delta = min_d;
            best_rgb = F3(best_rx, best_ry, best_rz);
            best_a = cand_a[best_idx];
            float lo_a = (best_idx > 0) ? fmax(min_screen_a, cand_a[best_idx - 1]) : min_screen_a;
            float hi_a = (best_idx < 9) ? cand_a[best_idx + 1] : 255.0f;
            float probes[2] = {round(0.5f * (lo_a + best_a)), round(0.5f * (best_a + hi_a))};
            for (int p = 0; p < 2; ++p) {
                float pa = clamp(probes[p], min_screen_a, 255.0f);
                if (fabs(pa - best_a) >= 2.0f) {
                    float3 rgb_p;
                    float d = eval_masked_oklab_delta(
                        pa, S_w, S_m2, S_md, S_m2c, S_dd, S_mdc, S_m2cc,
                        trans_cnt, v_spill, sliver_pen, area_scale, ref_lab, posterize_levels, &rgb_p
                    );
                    if (d < best_delta) {
                        best_delta = d;
                        best_rgb = rgb_p;
                        best_a = pa;
                    }
                }
            }
        }
#else
        WARP_SYNC();
        if (lane < 10) {
            if (cand_a[lane] < min_screen_a) {
                smem[0][lane] = 1e30f;
                smem[1][lane] = 0.0f;
                smem[2][lane] = 0.0f;
                smem[3][lane] = 0.0f;
            } else {
                float3 rgb_m;
                float d = eval_masked_oklab_delta(
                    cand_a[lane], S_w, S_m2, S_md, S_m2c, S_dd, S_mdc, S_m2cc,
                    trans_cnt, v_spill, sliver_pen, area_scale, ref_lab, posterize_levels, &rgb_m
                );
                smem[0][lane] = d;
                smem[1][lane] = rgb_m.x;
                smem[2][lane] = rgb_m.y;
                smem[3][lane] = rgb_m.z;
            }
        }
        WARP_SYNC();
        if (lane == 0) {
            int best_idx = 9;
            for (int m = 0; m < 10; ++m) {
                float d = smem[0][m];
                if (d < best_delta) {
                    best_delta = d;
                    best_rgb = F3(smem[1][m], smem[2][m], smem[3][m]);
                    best_a = cand_a[m];
                    best_idx = m;
                }
            }
            // 2-step local refinement around best grid opacity
            float lo_a = (best_idx > 0) ? fmax(min_screen_a, cand_a[best_idx - 1]) : min_screen_a;
            float hi_a = (best_idx < 9) ? cand_a[best_idx + 1] : 255.0f;
            float probes[2] = {round(0.5f * (lo_a + best_a)), round(0.5f * (best_a + hi_a))};
            for (int p = 0; p < 2; ++p) {
                float pa = clamp(probes[p], min_screen_a, 255.0f);
                if (fabs(pa - best_a) >= 2.0f) {
                    float3 rgb_p;
                    float d = eval_masked_oklab_delta(
                        pa, S_w, S_m2, S_md, S_m2c, S_dd, S_mdc, S_m2cc,
                        trans_cnt, v_spill, sliver_pen, area_scale, ref_lab, posterize_levels, &rgb_p
                    );
                    if (d < best_delta) {
                        best_delta = d;
                        best_rgb = rgb_p;
                        best_a = pa;
                    }
                }
            }
        }
#endif
    }

    if (lane == 0) {
        GpuShape out_sh;
        out_sh.x = (float)cx;
        out_sh.y = (float)cy;
        out_sh.w = (float)l_w[wid];
        out_sh.h = (float)l_h[wid];
        out_sh.rot_deg = (float)l_rot[wid];
        out_sh.shape_type = stype;
        out_sh.r = (uchar)clamp(best_rgb.x, 0.0f, 255.0f);
        out_sh.g = (uchar)clamp(best_rgb.y, 0.0f, 255.0f);
        out_sh.b = (uchar)clamp(best_rgb.z, 0.0f, 255.0f);
        out_sh.a = (uchar)clamp(round(best_a), 1.0f, 255.0f);
        out_sh.delta = best_delta;
        out_sh.bx0 = l_bx0[wid];
        out_sh.by0 = l_by0[wid];
        out_sh.bx1 = l_bx1[wid];
        out_sh.by1 = l_by1[wid];
        out_sh.skew = skew;
        out_sh._pad0 = l_coh_q[wid];
        out_sh._pad1 = cand_id;
        out_sh._pad2 = 0;
        candidates_out[cand_id] = out_sh;
    }
}

__kernel void scatter_exact_candidates(
    __global const GpuShape *exact_shapes,
    int num_shapes,
    int max_candidates,
    __global GpuShape *candidates_out
) {
    int i = get_global_id(0);
    if (i >= num_shapes) return;
    GpuShape sh = exact_shapes[i];
    if (sh._pad1 >= 0 && sh._pad1 < max_candidates) {
        candidates_out[sh._pad1] = sh;
    }
}

// Reduce N candidates to Top-M best per chunk (2 slots per chunk: best overall + best compact <= 32768 px^2)
__kernel EVAL_SG_ATTR void reduce_best_per_chunk(
    __global const GpuShape *candidates,
    int total_candidates,
    int chunk_size,
    __global GpuShape *reduced_out
) {
    int g = get_group_id(0);
    int lid = get_local_id(0);
    int start = g * chunk_size;
    int end = min(total_candidates, start + chunk_size);

    float best_d = 1e30f;
    int best_i = -1;
    float best_cd = 1e30f;
    int best_ci = -1;
    for (int i = start + lid; i < end; i += EVAL_WG_SIZE) {
        GpuShape c = candidates[i];
        if (c.a > 0 && isfinite(c.delta)) {
            if (c.delta < best_d) {
                best_d = c.delta;
                best_i = i;
            }
            int bw = max(1, c.bx1 - c.bx0 + 1);
            int bh = max(1, c.by1 - c.by0 + 1);
            if ((long)bw * (long)bh <= 32768L && c.delta < best_cd) {
                best_cd = c.delta;
                best_ci = i;
            }
        }
    }
#ifdef USE_SUBGROUPS
    float min_d = sub_group_reduce_min(best_d);
    int win = sub_group_reduce_max((best_i >= 0 && best_d == min_d) ? best_i : -1);
    float min_cd = sub_group_reduce_min(best_cd);
    int cwin = sub_group_reduce_max((best_ci >= 0 && best_cd == min_cd) ? best_ci : -1);
#else
    __local float l_delta[EVAL_WG_SIZE];
    __local int l_idx[EVAL_WG_SIZE];
    __local float l_cdelta[EVAL_WG_SIZE];
    __local int l_cidx[EVAL_WG_SIZE];
    l_delta[lid] = best_d;
    l_idx[lid] = best_i;
    l_cdelta[lid] = best_cd;
    l_cidx[lid] = best_ci;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            if (l_delta[lid + off] < l_delta[lid]) {
                l_delta[lid] = l_delta[lid + off];
                l_idx[lid] = l_idx[lid + off];
            }
            if (l_cdelta[lid + off] < l_cdelta[lid]) {
                l_cdelta[lid] = l_cdelta[lid + off];
                l_cidx[lid] = l_cidx[lid + off];
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    int win = l_idx[0];
    int cwin = l_cidx[0];
#endif

    if (lid == 0) {
        if (win >= 0) {
            reduced_out[g * 2] = candidates[win];
        } else {
            GpuShape empty_sh;
            empty_sh.delta = 1e30f;
            empty_sh.a = 0;
            reduced_out[g * 2] = empty_sh;
        }
        if (cwin >= 0 && cwin != win) {
            reduced_out[g * 2 + 1] = candidates[cwin];
        } else {
            GpuShape empty_csh;
            empty_csh.delta = 1e30f;
            empty_csh.a = 0;
            reduced_out[g * 2 + 1] = empty_csh;
        }
    }
}
