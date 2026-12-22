// Batched rasterization, Multi-Scale Di Zenzo Color Structure Tensor,
// progressive perceptual weights, contribution visibility, and post-pass color polish.

#ifndef RED_WG_SIZE
#define RED_WG_SIZE 256
#endif

#define TILE_CULL_BATCH 256
#define TILE_CULL_WORDS 8

__kernel void init_target_and_canvas(
    __global const uchar *target_rgba,
    __global float4 *target_lab,
    __global uchar *target_alpha,
    __global float4 *canvas_rgb,
    __global float4 *canvas_lab,
    int total_pixels,
    float bg_r,
    float bg_g,
    float bg_b,
    float bg_a
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;

    float tr = (float)target_rgba[idx * 4 + 0];
    float tg = (float)target_rgba[idx * 4 + 1];
    float tb = (float)target_rgba[idx * 4 + 2];
    uchar ta = target_rgba[idx * 4 + 3];

    target_lab[idx] = F4_31(rgb255_to_oklab(tr, tg, tb), 1.0f);
    target_alpha[idx] = ta;

    float alpha = bg_a * (1.0f / 255.0f);
    float cr = bg_r * alpha;
    float cg = bg_g * alpha;
    float cb = bg_b * alpha;
    canvas_rgb[idx] = F4(cr, cg, cb, alpha);
    canvas_lab[idx] = F4_31(rgb255_to_oklab(cr, cg, cb), 0.0f);
}

// Multi-Scale Di Zenzo Color Structure Tensor on Oklab (L, A, B):
//   .x = fine tangent angle (deg)
//   .y = gradient energy sqrt(lambda1 + lambda2)
//   .z = coherence / anisotropy (lambda1 - lambda2) / (lambda1 + lambda2) in [0, 1]
//   .w = coarse (radius-3) tangent angle (deg)
__kernel void compute_target_gradients(
    __global const float4 *target_lab,
    __global const uchar *target_alpha,
    __global float4 *struct_tensor,
    int img_w,
    int img_h
) {
    int px = get_global_id(0);
    int py = get_global_id(1);
    if (px >= img_w || py >= img_h) return;

    int idx = py * img_w + px;
    if (px < 1 || py < 1 || px >= img_w - 1 || py >= img_h - 1 || target_alpha[idx] < 128) {
        struct_tensor[idx] = F4(0.0f, 0.0f, 0.0f, 0.0f);
        return;
    }

    int xm = px - 1, xp = px + 1;
    int ym = py - 1, yp = py + 1;
    bool a_ok =
        (target_alpha[ym * img_w + xm] >= 128) &&
        (target_alpha[ym * img_w + px] >= 128) &&
        (target_alpha[ym * img_w + xp] >= 128) &&
        (target_alpha[py * img_w + xm] >= 128) &&
        (target_alpha[py * img_w + xp] >= 128) &&
        (target_alpha[yp * img_w + xm] >= 128) &&
        (target_alpha[yp * img_w + px] >= 128) &&
        (target_alpha[yp * img_w + xp] >= 128);
    if (!a_ok) {
        float a00 = (float)target_alpha[ym * img_w + xm] * (1.0f / 255.0f);
        float a01 = (float)target_alpha[ym * img_w + px] * (1.0f / 255.0f);
        float a02 = (float)target_alpha[ym * img_w + xp] * (1.0f / 255.0f);
        float a10 = (float)target_alpha[py * img_w + xm] * (1.0f / 255.0f);
        float a12 = (float)target_alpha[py * img_w + xp] * (1.0f / 255.0f);
        float a20 = (float)target_alpha[yp * img_w + xm] * (1.0f / 255.0f);
        float a21 = (float)target_alpha[yp * img_w + px] * (1.0f / 255.0f);
        float a22 = (float)target_alpha[yp * img_w + xp] * (1.0f / 255.0f);

        float agx = ((a02 + 2.0f * a12 + a22) - (a00 + 2.0f * a10 + a20)) * 0.25f;
        float agy = ((a20 + 2.0f * a21 + a22) - (a00 + 2.0f * a01 + a02)) * 0.25f;
        float amag = native_sqrt(agx * agx + agy * agy);

        float agx_c = agx;
        float agy_c = agy;
        if (px >= 3 && py >= 3 && px < img_w - 3 && py < img_h - 3) {
            int xm3 = px - 3, xp3 = px + 3;
            int ym3 = py - 3, yp3 = py + 3;
            float axm3 = (float)target_alpha[py * img_w + xm3] * (1.0f / 255.0f);
            float axp3 = (float)target_alpha[py * img_w + xp3] * (1.0f / 255.0f);
            float aym3 = (float)target_alpha[ym3 * img_w + px] * (1.0f / 255.0f);
            float ayp3 = (float)target_alpha[yp3 * img_w + px] * (1.0f / 255.0f);
            agx_c += (axp3 - axm3) * 0.5f;
            agy_c += (ayp3 - aym3) * 0.5f;
        }
        float amag_c = native_sqrt(agx_c * agx_c + agy_c * agy_c);

        float energy = clamp(amag * 36.0f, 0.0f, 36.0f);
        float coh = (amag > 0.05f) ? clamp(amag * 1.35f, 0.45f, 0.98f) : 0.0f;
        float ang_fine = (amag > 1e-3f)
            ? (atan2(agy, agx) * (180.0f / M_PI_F) + 90.0f)
            : 0.0f;
        float ang_coarse = (amag_c > 1e-3f)
            ? (atan2(agy_c, agx_c) * (180.0f / M_PI_F) + 90.0f)
            : ang_fine;

        struct_tensor[idx] = F4(ang_fine, energy, coh, ang_coarse);
        return;
    }

    float3 c00 = XYZ(target_lab[ym * img_w + xm]);
    float3 c01 = XYZ(target_lab[ym * img_w + px]);
    float3 c02 = XYZ(target_lab[ym * img_w + xp]);
    float3 c10 = XYZ(target_lab[py * img_w + xm]);
    float3 c12 = XYZ(target_lab[py * img_w + xp]);
    float3 c20 = XYZ(target_lab[yp * img_w + xm]);
    float3 c21 = XYZ(target_lab[yp * img_w + px]);
    float3 c22 = XYZ(target_lab[yp * img_w + xp]);

    float3 gx = ((c02 + 2.0f * c12 + c22) - (c00 + 2.0f * c10 + c20)) * 0.25f;
    float3 gy = ((c20 + 2.0f * c21 + c22) - (c00 + 2.0f * c01 + c02)) * 0.25f;

    float Jxx = dot(gx, gx);
    float Jxy = dot(gx, gy);
    float Jyy = dot(gy, gy);
    float tr = Jxx + Jyy;

    // Coarse-scale structure tensor at radius 3 for smoother orientations
    float Jxx_c = Jxx, Jxy_c = Jxy, Jyy_c = Jyy;
    if (px >= 3 && py >= 3 && px < img_w - 3 && py < img_h - 3) {
        int xm3 = px - 3, xp3 = px + 3;
        int ym3 = py - 3, yp3 = py + 3;
        if (target_alpha[py * img_w + xm3] >= 128 && target_alpha[py * img_w + xp3] >= 128 &&
            target_alpha[ym3 * img_w + px] >= 128 && target_alpha[yp3 * img_w + px] >= 128) {
            float3 gxc = (XYZ(target_lab[py * img_w + xp3]) - XYZ(target_lab[py * img_w + xm3])) * 0.5f;
            float3 gyc = (XYZ(target_lab[yp3 * img_w + px]) - XYZ(target_lab[ym3 * img_w + px])) * 0.5f;
            Jxx_c += dot(gxc, gxc);
            Jxy_c += dot(gxc, gyc);
            Jyy_c += dot(gyc, gyc);
        } else if (tr < 4.0f) {
            float agxc = ((float)target_alpha[py * img_w + xp3] - (float)target_alpha[py * img_w + xm3]) * (0.5f / 255.0f);
            float agyc = ((float)target_alpha[yp3 * img_w + px] - (float)target_alpha[ym3 * img_w + px]) * (0.5f / 255.0f);
            Jxx_c += 18.0f * agxc * agxc;
            Jxy_c += 18.0f * agxc * agyc;
            Jyy_c += 18.0f * agyc * agyc;
        }
    }

    float diff = Jxx - Jyy;
    float disc = native_sqrt(diff * diff + 4.0f * Jxy * Jxy);
    float lam1 = 0.5f * (tr + disc);
    float lam2 = 0.5f * max(0.0f, tr - disc);
    float energy = native_sqrt(max(0.0f, tr));
    float coh = (tr > 1e-4f) ? clamp((lam1 - lam2) / tr, 0.0f, 1.0f) : 0.0f;

    // Principal gradient eigenvector angle + 90 deg = tangent orientation
    float ang_fine = (energy > 1e-3f)
        ? (0.5f * atan2(2.0f * Jxy, diff) * (180.0f / M_PI_F) + 90.0f)
        : 0.0f;

    float diff_c = Jxx_c - Jyy_c;
    float tr_c = Jxx_c + Jyy_c;
    float ang_coarse = (tr_c > 1e-4f)
        ? (0.5f * atan2(2.0f * Jxy_c, diff_c) * (180.0f / M_PI_F) + 90.0f)
        : ang_fine;

    struct_tensor[idx] = F4(ang_fine, energy, coh, ang_coarse);
}

// Compute base saliency [0, 1] and initial pixel weights.
__kernel void compute_pixel_weights(
    __global float4 *target_lab,
    __global const uchar *target_alpha,
    __global const float4 *struct_tensor,
    __global const float *trans_dist,
    __global float *saliency_out,
    int img_w,
    int img_h,
    float perceptual_weight,
    __global const float *subject_mask,
    int has_subject_mask,
    float fg_weight,
    float bg_weight,
    float stage_alpha
) {
    int px = get_global_id(0);
    int py = get_global_id(1);
    if (px >= img_w || py >= img_h) return;

    int idx = py * img_w + px;
    if (target_alpha[idx] < 128) {
        float td = trans_dist[idx];
        target_lab[idx].w = -(1.2f + 1.8f * td * td);
        saliency_out[idx] = 0.0f;
        return;
    }

    float4 st = struct_tensor[idx];
    float e_norm = clamp(st.y * (1.0f / 22.0f), 0.0f, 1.0f);
    float3 c_lab = XYZ(target_lab[idx]);
    float csum = 0.0f;
    int ncount = 0;
    if (px > 0 && target_alpha[idx - 1] >= 128) {
        csum += oklab_dist(c_lab, XYZ(target_lab[idx - 1]));
        ncount++;
    }
    if (px + 1 < img_w && target_alpha[idx + 1] >= 128) {
        csum += oklab_dist(c_lab, XYZ(target_lab[idx + 1]));
        ncount++;
    }
    if (py > 0 && target_alpha[idx - img_w] >= 128) {
        csum += oklab_dist(c_lab, XYZ(target_lab[idx - img_w]));
        ncount++;
    }
    if (py + 1 < img_h && target_alpha[idx + img_w] >= 128) {
        csum += oklab_dist(c_lab, XYZ(target_lab[idx + img_w]));
        ncount++;
    }

    float c_norm = (ncount > 0)
        ? clamp((csum / (float)ncount) * (1.0f / 15.0f), 0.0f, 1.0f)
        : 0.0f;
    // Keep saliency calibrated consistently with Phase 1 benchmark weights
    float saliency = clamp(0.65f * e_norm + 0.35f * c_norm, 0.0f, 1.0f);
    if (c_norm < 0.15f) {
        saliency = fmin(saliency, 0.35f);
    }
    saliency_out[idx] = saliency;
    float w = (perceptual_weight <= 0.0f)
        ? 1.0f
        : (1.0f + perceptual_weight * 2.5f * saliency);
    if (has_subject_mask != 0) {
        float m = clamp(subject_mask[idx], 0.0f, 1.0f);
        float sa = clamp(stage_alpha, 0.0f, 1.0f);
        float fg_eff = 1.0f + sa * (fg_weight - 1.0f);
        float bg_eff = 1.0f + sa * (bg_weight - 1.0f);
        float w_subj = bg_eff + (fg_eff - bg_eff) * m;
        float bg_edge = fmin(1.0f, bg_eff);
        float edge_scale = bg_edge + (1.0f - bg_edge) * m;
        float edge_term = (perceptual_weight <= 0.0f)
            ? 1.0f
            : (1.0f + perceptual_weight * 2.5f * saliency * edge_scale);
        w = fmax(0.05f, w_subj * edge_term);
    }
    target_lab[idx].w = w;
}

__kernel void update_perceptual_weights(
    __global float4 *target_lab,
    __global const uchar *target_alpha,
    __global const float *saliency_buf,
    int total_pixels,
    float perceptual_weight,
    __global const float *subject_mask,
    int has_subject_mask,
    float fg_weight,
    float bg_weight,
    float stage_alpha
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;
    if (target_alpha[idx] < 128) return;
    float saliency = saliency_buf[idx];
    float w = (perceptual_weight <= 0.0f)
        ? 1.0f
        : (1.0f + perceptual_weight * 2.5f * saliency);
    if (has_subject_mask != 0) {
        float m = clamp(subject_mask[idx], 0.0f, 1.0f);
        float sa = clamp(stage_alpha, 0.0f, 1.0f);
        float fg_eff = 1.0f + sa * (fg_weight - 1.0f);
        float bg_eff = 1.0f + sa * (bg_weight - 1.0f);
        float w_subj = bg_eff + (fg_eff - bg_eff) * m;
        float bg_edge = fmin(1.0f, bg_eff);
        float edge_scale = bg_edge + (1.0f - bg_edge) * m;
        float edge_term = (perceptual_weight <= 0.0f)
            ? 1.0f
            : (1.0f + perceptual_weight * 2.5f * saliency * edge_scale);
        w = fmax(0.05f, w_subj * edge_term);
    }
    target_lab[idx].w = w;
}

__kernel void reduce_pixel_weight_sums(
    __global const float4 *target_lab,
    int total_pixels,
    __global float *partial_sums,
    __global float *partial_counts
) {
    int lid = get_local_id(0);
    int gid = get_group_id(0);
    int stride = get_num_groups(0) * RED_WG_SIZE;

    __local float l_sum[RED_WG_SIZE];
    __local float l_cnt[RED_WG_SIZE];

    float acc_sum = 0.0f;
    float acc_cnt = 0.0f;
    for (int i = gid * RED_WG_SIZE + lid; i < total_pixels; i += stride) {
        float w = target_lab[i].w;
        if (w > 0.0f) {
            acc_sum += w;
            acc_cnt += 1.0f;
        }
    }
    l_sum[lid] = acc_sum;
    l_cnt[lid] = acc_cnt;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = RED_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            l_sum[lid] += l_sum[lid + off];
            l_cnt[lid] += l_cnt[lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }

    if (lid == 0) {
        partial_sums[gid] = l_sum[0];
        partial_counts[gid] = l_cnt[0];
    }
}

__kernel void scale_pixel_weights(
    __global float4 *target_lab,
    int total_pixels,
    float scale
) {
    int idx = get_global_id(0);
    if (idx < total_pixels) {
        float w = target_lab[idx].w;
        if (w > 0.0f) {
            target_lab[idx].w = w * scale;
        }
    }
}

__kernel void pack_lab_half_full(
    __global const float4 *src_lab,
    __global half *dst_lab_h,
    int total_pixels
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;
    store_lab4(dst_lab_h, idx, src_lab[idx]);
}

__kernel void refresh_canvas_errors(
    __global const float4 *target_lab,
    __global float4 *canvas_lab,
    int total_pixels,
    __global half *canvas_lab_h
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;
    float4 tl = target_lab[idx];
    float4 cl = canvas_lab[idx];
    cl.w = (tl.w > 0.0f) ? (tl.w * perceptual_energy(XYZ(cl), XYZ(tl))) : 0.0f;
    canvas_lab[idx] = cl;
    store_lab4(canvas_lab_h, idx, cl);
}

__kernel void reset_canvas_to_bg(
    __global float4 *canvas_rgb,
    __global float4 *canvas_lab,
    __global const float4 *target_lab,
    int total_pixels,
    float bg_r,
    float bg_g,
    float bg_b,
    float bg_a,
    __global half *canvas_lab_h
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;
    float alpha = bg_a * (1.0f / 255.0f);
    float cr = bg_r * alpha;
    float cg = bg_g * alpha;
    float cb = bg_b * alpha;
    float3 clab = rgb255_to_oklab(cr, cg, cb);
    float4 tl = target_lab[idx];
    float w_e0 = (tl.w > 0.0f) ? (tl.w * perceptual_energy(clab, XYZ(tl))) : 0.0f;
    float4 out_cl = F4_31(clab, w_e0);
    canvas_rgb[idx] = F4(cr, cg, cb, alpha);
    canvas_lab[idx] = out_cl;
    store_lab4(canvas_lab_h, idx, out_cl);
}

__kernel void rasterize_shapes_region(
    __global float4 *canvas_rgb,
    __global float4 *canvas_lab,
    __global const float4 *target_lab,
    __global const GpuShape *shapes,
    int num_shapes,
    int img_w,
    int ux0,
    int uy0,
    int ux1,
    int uy1,
    __global half *canvas_lab_h
) {
    __local float l_sn[64];
    __local float l_cs[64];
    __local float l_wp[64];
    __local float l_hp[64];
    __local float l_skew[64];

    int lid = get_local_id(1) * get_local_size(0) + get_local_id(0);
    if (lid < num_shapes && lid < 64) {
        GpuShape sh = shapes[lid];
        if (sh.shape_type != 1) {
            float theta = (float)sh.rot_deg * (M_PI_F / 180.0f);
            l_sn[lid] = sin(theta);
            l_cs[lid] = cos(theta);
            shape_params_from_wh(sh.shape_type, sh.w, sh.h, &l_wp[lid], &l_hp[lid]);
            l_skew[lid] = supports_skew(sh.shape_type) ? sh.skew : 0.0f;
        }
    }
    barrier(CLK_LOCAL_MEM_FENCE);

    int px = ux0 + get_global_id(0);
    int py = uy0 + get_global_id(1);
    if (px > ux1 || py > uy1) return;

    int idx = py * img_w + px;
    float cr = 0.0f;
    float cg = 0.0f;
    float cb = 0.0f;
    float ca = 0.0f;
    bool touched = false;

    for (int s_i = 0; s_i < num_shapes; ++s_i) {
        GpuShape sh = shapes[s_i];
        if (sh.a == 0) continue;
        if (px < sh.bx0 || px > sh.bx1 || py < sh.by0 || py > sh.by1) continue;

        float mask = 0.0f;
        if (sh.shape_type == 1) {
            float hw = 0.5f * (float)sh.w;
            float hh = 0.5f * (float)sh.h;
            float fpx = (float)px;
            float fpy = (float)py;
            bool hit = (fpx >= (float)sh.x - hw) && (fpx <= (float)sh.x + hw)
                    && (fpy >= (float)sh.y - hh) && (fpy <= (float)sh.y + hh);
            mask = hit ? 1.0f : 0.0f;
        } else {
            mask = shape_mask_fh6(sh.shape_type, px, py, sh.x, sh.y, l_wp[s_i], l_hp[s_i], l_sn[s_i], l_cs[s_i], l_skew[s_i]);
        }

        if (mask > 0.0f) {
            if (!touched) {
                float4 c4 = canvas_rgb[idx];
                cr = c4.x;
                cg = c4.y;
                cb = c4.z;
                ca = c4.w;
                touched = true;
            }
            float eff_a = ((float)sh.a * (1.0f / 255.0f)) * mask;
            float inv_a = 1.0f - eff_a;
            cr = inv_a * cr + eff_a * (float)sh.r;
            cg = inv_a * cg + eff_a * (float)sh.g;
            cb = inv_a * cb + eff_a * (float)sh.b;
            ca = ca + eff_a * (1.0f - ca);
        }
    }

    if (touched) {
        canvas_rgb[idx] = F4(cr, cg, cb, ca);
        float3 clab = rgb255_to_oklab(cr, cg, cb);
        float4 tl = target_lab[idx];
        float w_e0 = (tl.w > 0.0f) ? (tl.w * perceptual_energy(clab, XYZ(tl))) : 0.0f;
        float4 out_cl = F4_31(clab, w_e0);
        canvas_lab[idx] = out_cl;
        store_lab4(canvas_lab_h, idx, out_cl);
    }
}

__kernel void downsample_canvas_preview(
    __global const float4 *canvas_rgb,
    __global const uchar4 *target_rgba,
    int img_w,
    int img_h,
    int out_w,
    int out_h,
    int has_transparency,
    __global uchar4 *preview_out
) {
    int ox = get_global_id(0);
    int oy = get_global_id(1);
    if (ox >= out_w || oy >= out_h) return;

    int out_idx = oy * out_w + ox;
    if (out_w == img_w && out_h == img_h) {
        float4 c4 = canvas_rgb[out_idx];
        uchar a = (has_transparency != 0)
            ? (uchar)clamp(round(c4.w * 255.0f), 0.0f, 255.0f)
            : (uchar)255;
        preview_out[out_idx] = UC4(
            (uchar)clamp(round(c4.x), 0.0f, 255.0f),
            (uchar)clamp(round(c4.y), 0.0f, 255.0f),
            (uchar)clamp(round(c4.z), 0.0f, 255.0f),
            a
        );
        return;
    }

    int x0 = (ox * img_w) / out_w;
    int x1 = max(x0 + 1, ((ox + 1) * img_w) / out_w);
    int y0 = (oy * img_h) / out_h;
    int y1 = max(y0 + 1, ((oy + 1) * img_h) / out_h);
    int sx = max(1, (x1 - x0) / 4);
    int sy = max(1, (y1 - y0) / 4);

    float sr = 0.0f, sg = 0.0f, sb = 0.0f, sa = 0.0f;
    float cnt = 0.0f;
    for (int py = y0; py < y1; py += sy) {
        for (int px = x0; px < x1; px += sx) {
            int idx = py * img_w + px;
            float4 c4 = canvas_rgb[idx];
            if (has_transparency != 0) {
                float w = clamp(c4.w, 0.0f, 1.0f) * 255.0f;
                sr += c4.x * w;
                sg += c4.y * w;
                sb += c4.z * w;
                sa += w;
            } else {
                sr += c4.x;
                sg += c4.y;
                sb += c4.z;
            }
            cnt += 1.0f;
        }
    }
    float inv = 1.0f / max(1.0f, cnt);
    float rgb_inv = (has_transparency != 0 && sa > 1e-3f) ? (1.0f / sa) : inv;
    uchar a = (has_transparency != 0) ? (uchar)clamp(round(sa * inv), 0.0f, 255.0f) : (uchar)255;
    preview_out[out_idx] = UC4(
        (uchar)clamp(round(sr * rgb_inv), 0.0f, 255.0f),
        (uchar)clamp(round(sg * rgb_inv), 0.0f, 255.0f),
        (uchar)clamp(round(sb * rgb_inv), 0.0f, 255.0f),
        a
    );
}

// Compute per-layer transmittance-weighted visible contribution (quantized * 256)
// and visible pixel count with row-strip chunking and cooperative workgroup tile culling.
__kernel void compute_layer_visibility(
    __global const uchar *target_alpha,
    __global const GpuShape *shapes,
    __global const float4 *shape_precomp, // (sin, cos, w_param, h_param) per shape
    int num_shapes,
    __global uint *vis_contrib,
    __global uint *vis_pixels,
    int img_w,
    int img_h,
    int step_px,
    int y0,
    int y1
) {
    int gx = get_global_id(0);
    int gy = get_global_id(1);
    int ldx = get_local_id(0);
    int ldy = get_local_id(1);
    int lsx = (int)get_local_size(0);
    int lsy = (int)get_local_size(1);
    int lid = ldy * lsx + ldx;
    int lsize = lsx * lsy;

    int px = gx * step_px;
    int py = y0 + gy * step_px;
    int y_lim = min(y1, img_h);
    bool active = (px < img_w && py < y_lim);
    if (active) {
        int idx = py * img_w + px;
        if (target_alpha[idx] < 128) {
            active = false;
        }
    }

    int tbx0 = ((int)get_group_id(0) * lsx) * step_px;
    int tbx1 = min(img_w - 1, tbx0 + (lsx - 1) * step_px);
    int tby0 = y0 + ((int)get_group_id(1) * lsy) * step_px;
    int tby1 = min(y_lim - 1, tby0 + (lsy - 1) * step_px);

    __local uint l_mask[TILE_CULL_WORDS];
    __local int l_any_active;

    float trans = 1.0f;
    for (int batch_hi = num_shapes - 1; batch_hi >= 0; batch_hi -= TILE_CULL_BATCH) {
        if (lid == 0) l_any_active = 0;
        if (lid < TILE_CULL_WORDS) l_mask[lid] = 0u;
        barrier(CLK_LOCAL_MEM_FENCE);

        if (active) atomic_or(&l_any_active, 1);
        barrier(CLK_LOCAL_MEM_FENCE);
        if (l_any_active == 0) break;

        for (int j = lid; j < TILE_CULL_BATCH; j += lsize) {
            int s_i = batch_hi - j;
            if (s_i >= 0) {
                GpuShape sh = shapes[s_i];
                if (sh.a != 0 && !(sh.bx1 < tbx0 || sh.bx0 > tbx1 || sh.by1 < tby0 || sh.by0 > tby1)) {
                    atomic_or(&l_mask[j >> 5], 1u << (j & 31));
                }
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);

        if (active) {
            for (int w = 0; w < TILE_CULL_WORDS && active; ++w) {
                uint bits = l_mask[w];
                while (bits != 0u) {
                    uint lsb = bits & (uint)(-(int)bits);
                    int bit = 31 - clz(lsb);
                    bits ^= lsb;
                    int s_i = batch_hi - ((w << 5) | bit);
                    GpuShape sh = shapes[s_i];
                    if (px < sh.bx0 || px > sh.bx1 || py < sh.by0 || py > sh.by1) continue;

                    float mask = 0.0f;
                    if (sh.shape_type == 1) {
                        float hw = 0.5f * (float)sh.w;
                        float hh = 0.5f * (float)sh.h;
                        float fpx = (float)px;
                        float fpy = (float)py;
                        bool hit = (fpx >= (float)sh.x - hw) && (fpx <= (float)sh.x + hw)
                                && (fpy >= (float)sh.y - hh) && (fpy <= (float)sh.y + hh);
                        mask = hit ? 1.0f : 0.0f;
                    } else {
                        float4 pc = shape_precomp[s_i];
                        float sk = supports_skew(sh.shape_type) ? sh.skew : 0.0f;
                        mask = shape_mask_fh6(sh.shape_type, px, py, sh.x, sh.y, pc.z, pc.w, pc.x, pc.y, sk);
                    }

                    if (mask > 0.0f) {
                        float eff_a = ((float)sh.a * (1.0f / 255.0f)) * mask;
                        float contrib_f = trans * eff_a;
                        uint q = max(1u, (uint)round(contrib_f * 256.0f));
                        atomic_add(&vis_contrib[s_i], q);
                        atomic_inc(&vis_pixels[s_i]);
                        trans *= (1.0f - eff_a);
                        if (trans <= 0.004f) {
                            active = false;
                            break;
                        }
                    }
                }
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
}

// Compute top-4 contributing layers per pixel and their exact linear derivatives
// w_eff = trans_above * eff_a for multi-layer post-pass color polish and error-delta pruning,
// using row-strip chunking and cooperative workgroup tile culling.
__kernel void compute_top_contributors_map(
    __global const uchar *target_alpha,
    __global const GpuShape *shapes,
    __global const float4 *shape_precomp,
    int num_shapes,
    __global ushort4 *top_idx,
    __global uchar4 *top_weight,
    int img_w,
    int img_h,
    int y0,
    int y1
) {
    int gx = get_global_id(0);
    int gy = get_global_id(1);
    int ldx = get_local_id(0);
    int ldy = get_local_id(1);
    int lsx = (int)get_local_size(0);
    int lsy = (int)get_local_size(1);
    int lid = ldy * lsx + ldx;
    int lsize = lsx * lsy;

    int px = gx;
    int py = y0 + gy;
    int y_lim = min(y1, img_h);
    bool in_bounds = (px < img_w && py < y_lim);
    int idx = in_bounds ? (py * img_w + px) : 0;
    bool active = in_bounds;
    if (in_bounds && target_alpha[idx] < 128) {
        top_idx[idx] = US4(65535, 65535, 65535, 65535);
        top_weight[idx] = UC4(0, 0, 0, 0);
        active = false;
    }

    ushort idx4[4] = {65535, 65535, 65535, 65535};
    uchar w4[4] = {0, 0, 0, 0};
    int slot = 0;
    float trans = 1.0f;

    int tbx0 = (int)get_group_id(0) * lsx;
    int tbx1 = min(img_w - 1, tbx0 + (lsx - 1));
    int tby0 = y0 + (int)get_group_id(1) * lsy;
    int tby1 = min(y_lim - 1, tby0 + (lsy - 1));

    __local uint l_mask[TILE_CULL_WORDS];
    __local int l_any_active;

    int start_idx = min(num_shapes - 1, 65534);
    for (int batch_hi = start_idx; batch_hi >= 0; batch_hi -= TILE_CULL_BATCH) {
        if (lid == 0) l_any_active = 0;
        if (lid < TILE_CULL_WORDS) l_mask[lid] = 0u;
        barrier(CLK_LOCAL_MEM_FENCE);

        if (active) atomic_or(&l_any_active, 1);
        barrier(CLK_LOCAL_MEM_FENCE);
        if (l_any_active == 0) break;

        for (int j = lid; j < TILE_CULL_BATCH; j += lsize) {
            int s_i = batch_hi - j;
            if (s_i >= 0) {
                GpuShape sh = shapes[s_i];
                if (sh.a != 0 && !(sh.bx1 < tbx0 || sh.bx0 > tbx1 || sh.by1 < tby0 || sh.by0 > tby1)) {
                    atomic_or(&l_mask[j >> 5], 1u << (j & 31));
                }
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);

        if (active) {
            for (int w = 0; w < TILE_CULL_WORDS && active; ++w) {
                uint bits = l_mask[w];
                while (bits != 0u) {
                    uint lsb = bits & (uint)(-(int)bits);
                    int bit = 31 - clz(lsb);
                    bits ^= lsb;
                    int s_i = batch_hi - ((w << 5) | bit);
                    GpuShape sh = shapes[s_i];
                    if (px < sh.bx0 || px > sh.bx1 || py < sh.by0 || py > sh.by1) continue;

                    float mask = 0.0f;
                    if (sh.shape_type == 1) {
                        float hw = 0.5f * (float)sh.w;
                        float hh = 0.5f * (float)sh.h;
                        float fpx = (float)px;
                        float fpy = (float)py;
                        mask = ((fpx >= (float)sh.x - hw) && (fpx <= (float)sh.x + hw)
                             && (fpy >= (float)sh.y - hh) && (fpy <= (float)sh.y + hh)) ? 1.0f : 0.0f;
                    } else {
                        float4 pc = shape_precomp[s_i];
                        float sk = supports_skew(sh.shape_type) ? sh.skew : 0.0f;
                        mask = shape_mask_fh6(sh.shape_type, px, py, sh.x, sh.y, pc.z, pc.w, pc.x, pc.y, sk);
                    }

                    if (mask > 0.0f) {
                        float eff_a = ((float)sh.a * (1.0f / 255.0f)) * mask;
                        float w_eff = trans * eff_a;
                        if (slot == 0 || (w_eff >= 0.03f && slot < 4)) {
                            idx4[slot] = (ushort)s_i;
                            w4[slot] = (uchar)clamp(round(w_eff * 255.0f), 0.0f, 255.0f);
                            slot++;
                        }
                        trans *= (1.0f - eff_a);
                        if (trans <= 0.02f || slot >= 4) {
                            active = false;
                            break;
                        }
                    }
                }
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }

    if (in_bounds && target_alpha[idx] >= 128) {
        top_idx[idx] = US4(idx4[0], idx4[1], idx4[2], idx4[3]);
        top_weight[idx] = UC4(w4[0], w4[1], w4[2], w4[3]);
    }
}

inline float lookup_top_weight(ushort4 ti, uchar4 tw, int s_i) {
    if (s_i < 0 || s_i >= 65535) return 0.0f;
    if ((int)ti.x == s_i) return (float)tw.x * (1.0f / 255.0f);
    if ((int)ti.y == s_i) return (float)tw.y * (1.0f / 255.0f);
    if ((int)ti.z == s_i) return (float)tw.z * (1.0f / 255.0f);
    if ((int)ti.w == s_i) return (float)tw.w * (1.0f / 255.0f);
    return 0.0f;
}

// Re-solve optimal RGB color for opaque, semi-transparent, and gradient layers
// using Top-4 per-pixel contributor weights. Only accepts changes that strictly reduce Oklab error.
__kernel void polish_layer_colors_pass(
    __global const uchar4 *target_rgba,
    __global const float4 *target_lab,
    __global const float4 *canvas_rgb,
    __global const ushort4 *top_idx,
    __global const uchar4 *top_weight,
    __global GpuShape *shapes,
    int resume_prefix_len,
    int num_shapes,
    int img_w,
    int img_h,
    int posterize_levels,
    float semi_damp
) {
    int s_i = get_group_id(0) + resume_prefix_len;
    if (s_i >= num_shapes) return;
    int lid = get_local_id(0);

    GpuShape sh = shapes[s_i];
    if (sh.a == 0 || sh.shape_type == 1) return;

    int bx0 = max(0, sh.bx0);
    int by0 = max(0, sh.by0);
    int bx1 = min(img_w - 1, sh.bx1);
    int by1 = min(img_h - 1, sh.by1);
    int bw = bx1 - bx0 + 1;
    int bh = by1 - by0 + 1;
    if (bw <= 0 || bh <= 0) return;

    int area = bw * bh;
    int stride = (area > 8192) ? clamp((int)ceil(native_sqrt((float)area / 8192.0f)), 1, 8) : 1;
    int off_s = stride >> 1;
    int nx = (bw + stride - 1) / stride;
    int ny = (bh + stride - 1) / stride;
    int scount = nx * ny;
    float inv_nx = 1.0f / (float)nx;

    float3 old_rgb = F3((float)sh.r, (float)sh.g, (float)sh.b);

    float s_w2 = 0.0f;
    float s_wdR = 0.0f, s_wdG = 0.0f, s_wdB = 0.0f;
    float s_weff = 0.0f;
    float s_old_err = 0.0f;

    for (int k = lid; k < scount; k += HC_WG_SIZE) {
        int gy = (int)((float)k * inv_nx);
        int gx = k - gy * nx;
        while (gx >= nx) { gy++; gx -= nx; }
        while (gx < 0) { gy--; gx += nx; }
        int px = min(bx1, bx0 + gx * stride + off_s);
        int py = min(by1, by0 + gy * stride + off_s);
        int idx = py * img_w + px;
        float w_eff = lookup_top_weight(top_idx[idx], top_weight[idx], s_i);
        if (w_eff > 0.0f) {
            float4 tl = target_lab[idx];
            if (tl.w > 0.0f) {
                float4 crgb = canvas_rgb[idx];
                uchar4 trgba = target_rgba[idx];
                float pw = tl.w * w_eff;
                float pw2 = pw * w_eff;
                s_w2 += pw2;
                s_wdR += pw * ((float)trgba.x - crgb.x);
                s_wdG += pw * ((float)trgba.y - crgb.y);
                s_wdB += pw * ((float)trgba.z - crgb.z);
                s_weff += pw;
                s_old_err += tl.w * perceptual_energy(rgb255_to_oklab(crgb.x, crgb.y, crgb.z), XYZ(tl));
            }
        }
    }

    __local float smem[6][HC_WG_SIZE];
    smem[0][lid] = s_w2;
    smem[1][lid] = s_wdR;
    smem[2][lid] = s_wdG;
    smem[3][lid] = s_wdB;
    smem[4][lid] = s_weff;
    smem[5][lid] = s_old_err;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = HC_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            for (int c = 0; c < 6; ++c) {
                smem[c][lid] += smem[c][lid + off];
            }
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    float tot_w2 = smem[0][0];
    float tot_wdR = smem[1][0];
    float tot_wdG = smem[2][0];
    float tot_wdB = smem[3][0];
    float tot_weff = smem[4][0];
    float tot_old_err = smem[5][0];

    if (tot_w2 < 0.25f) return;

    float mean_w = tot_w2 / max(1e-5f, tot_weff);
    float damp = (mean_w >= 0.70f) ? 1.0f : semi_damp;
    float inv_w2 = damp / tot_w2;
    float3 new_rgb = F3(
        clamp(round(old_rgb.x + tot_wdR * inv_w2), 0.0f, 255.0f),
        clamp(round(old_rgb.y + tot_wdG * inv_w2), 0.0f, 255.0f),
        clamp(round(old_rgb.z + tot_wdB * inv_w2), 0.0f, 255.0f)
    );
    new_rgb.x = quantize_channel(new_rgb.x, posterize_levels);
    new_rgb.y = quantize_channel(new_rgb.y, posterize_levels);
    new_rgb.z = quantize_channel(new_rgb.z, posterize_levels);

    if (fabs(new_rgb.x - old_rgb.x) < 0.5f && fabs(new_rgb.y - old_rgb.y) < 0.5f && fabs(new_rgb.z - old_rgb.z) < 0.5f) {
        return;
    }

    float s_new_err = 0.0f;
    for (int k = lid; k < scount; k += HC_WG_SIZE) {
        int gy = (int)((float)k * inv_nx);
        int gx = k - gy * nx;
        while (gx >= nx) { gy++; gx -= nx; }
        while (gx < 0) { gy--; gx += nx; }
        int px = min(bx1, bx0 + gx * stride + off_s);
        int py = min(by1, by0 + gy * stride + off_s);
        int idx = py * img_w + px;
        float w_eff = lookup_top_weight(top_idx[idx], top_weight[idx], s_i);
        if (w_eff > 0.0f) {
            float4 tl = target_lab[idx];
            if (tl.w > 0.0f) {
                float4 crgb = canvas_rgb[idx];
                float3 nrgb = clamp(XYZ(crgb) + w_eff * (new_rgb - old_rgb), 0.0f, 255.0f);
                s_new_err += tl.w * perceptual_energy(rgb255_to_oklab(nrgb.x, nrgb.y, nrgb.z), XYZ(tl));
            }
        }
    }
    smem[0][lid] = s_new_err;
    barrier(CLK_LOCAL_MEM_FENCE);
    for (int off = HC_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            smem[0][lid] += smem[0][lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    float tot_new_err = smem[0][0];

    if (lid == 0 && tot_new_err < tot_old_err - 1e-3f) {
        sh.r = (uchar)clamp(new_rgb.x, 0.0f, 255.0f);
        sh.g = (uchar)clamp(new_rgb.y, 0.0f, 255.0f);
        sh.b = (uchar)clamp(new_rgb.z, 0.0f, 255.0f);
        shapes[s_i] = sh;
    }
}

__kernel void reduce_total_canvas_error(
    __global const float4 *target_lab,
    __global const float4 *canvas_lab,
    int total_pixels,
    __global float *partial_sums
) {
    int lid = get_local_id(0);
    int gid = get_group_id(0);
    int stride = get_num_groups(0) * RED_WG_SIZE;

    __local float l_sum[RED_WG_SIZE];
    float acc = 0.0f;
    for (int i = gid * RED_WG_SIZE + lid; i < total_pixels; i += stride) {
        if (target_lab[i].w > 0.0f) {
            acc += canvas_lab[i].w;
        }
    }
    l_sum[lid] = acc;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = RED_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            l_sum[lid] += l_sum[lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    if (lid == 0) {
        partial_sums[gid] = l_sum[0];
    }
}

// Estimate exact leave-one-out Oklab error delta when removing candidate weak layers.
// Negative or zero delta means removing the layer does not hurt (or improves) canvas accuracy.
__kernel void compute_layer_removal_deltas(
    __global const float4 *target_lab,
    __global const float4 *canvas_rgb,
    __global const float4 *canvas_lab,
    __global const ushort4 *top_idx,
    __global const uchar4 *top_weight,
    __global const GpuShape *shapes,
    int num_shapes,
    __global const int *cand_indices,
    __global const uint *expected_vis_px,
    int num_cands,
    __global float *deltas_out,
    int img_w,
    int img_h
) {
    int c = get_group_id(0);
    if (c >= num_cands) return;
    int lid = get_local_id(0);

    int s_i = cand_indices[c];
    if (s_i < 0 || s_i >= num_shapes || s_i >= 65535) {
        if (lid == 0) deltas_out[c] = 1e30f;
        return;
    }
    GpuShape sh = shapes[s_i];
    if (sh.a == 0 || sh.shape_type == 1 || (sh.a >= 254 && !is_gradient_shape(sh.shape_type))) {
        if (lid == 0) deltas_out[c] = 1e30f;
        return;
    }

    int bx0 = max(0, sh.bx0);
    int by0 = max(0, sh.by0);
    int bx1 = min(img_w - 1, sh.bx1);
    int by1 = min(img_h - 1, sh.by1);
    int bw = bx1 - bx0 + 1;
    int bh = by1 - by0 + 1;
    if (bw <= 0 || bh <= 0) {
        if (lid == 0) deltas_out[c] = 1e30f;
        return;
    }

    int area = bw * bh;
    int stride = (area > 16384) ? clamp((int)ceil(native_sqrt((float)area / 16384.0f)), 1, 8) : 1;
    int off_s = stride >> 1;
    int nx = (bw + stride - 1) / stride;
    int ny = (bh + stride - 1) / stride;
    int scount = nx * ny;
    float inv_nx = 1.0f / (float)nx;
    float3 sh_rgb = F3((float)sh.r, (float)sh.g, (float)sh.b);

    float s_delta = 0.0f;
    float s_seen_px = 0.0f;
    int s_flags = 0; // bit 1 = ambiguous (occluded or opaque)

    for (int k = lid; k < scount; k += HC_WG_SIZE) {
        int gy = (int)((float)k * inv_nx);
        int gx = k - gy * nx;
        while (gx >= nx) { gy++; gx -= nx; }
        while (gx < 0) { gy--; gx += nx; }
        int px = min(bx1, bx0 + gx * stride + off_s);
        int py = min(by1, by0 + gy * stride + off_s);
        int idx = py * img_w + px;
        ushort4 ti = top_idx[idx];
        uchar4 tw = top_weight[idx];
        if ((int)ti.x == s_i) {
            float w_eff = (float)tw.x * (1.0f / 255.0f);
            s_seen_px += 1.0f;
            if (w_eff >= 0.992f) {
                s_flags |= 2;
            } else if (w_eff > 0.0f) {
                float4 tl = target_lab[idx];
                if (tl.w > 0.0f) {
                    float4 crgb = canvas_rgb[idx];
                    float3 rgb_wo = clamp((XYZ(crgb) - w_eff * sh_rgb) / (1.0f - w_eff), 0.0f, 255.0f);
                    float e_wo = tl.w * perceptual_energy(rgb255_to_oklab(rgb_wo.x, rgb_wo.y, rgb_wo.z), XYZ(tl));
                    s_delta += (e_wo - canvas_lab[idx].w);
                }
            }
        } else if ((int)ti.y == s_i || (int)ti.z == s_i || (int)ti.w == s_i) {
            s_flags |= 2;
        }
    }

    __local float smem_d[HC_WG_SIZE];
    __local float smem_p[HC_WG_SIZE];
    __local int smem_f[HC_WG_SIZE];
    smem_d[lid] = s_delta;
    smem_p[lid] = s_seen_px;
    smem_f[lid] = s_flags;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = HC_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            smem_d[lid] += smem_d[lid + off];
            smem_p[lid] += smem_p[lid + off];
            smem_f[lid] |= smem_f[lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }
    float tot_delta = smem_d[0];
    float tot_seen = smem_p[0];
    int any_ambig = ((smem_f[0] & 2) != 0);

    if (lid == 0) {
        float area_scale = (float)area / max(1.0f, (float)scount);
        float est_seen = tot_seen * area_scale;
        if (any_ambig || tot_seen <= 0.0f || est_seen < 0.75f * (float)expected_vis_px[c]) {
            deltas_out[c] = 1e30f;
        } else {
            deltas_out[c] = tot_delta * area_scale;
        }
    }
}

// Build L2-resident 1/4-resolution half4 mip2 pyramid for coarse candidate screening.
__kernel void build_lab_mip2_region(
    __global const float4 *target_lab,
    __global const float4 *canvas_lab,
    __global half *target_lab_mip2,
    __global half *canvas_lab_mip2,
    int img_w,
    int img_h,
    int mip_w,
    int mip_h,
    int mx0,
    int my0,
    int mx1,
    int my1,
    int update_target
) {
    int mx = mx0 + get_global_id(0);
    int my = my0 + get_global_id(1);
    if (mx > mx1 || my > my1 || mx >= mip_w || my >= mip_h) return;

    int x0 = mx << 2;
    int y0 = my << 2;
    int x1 = min(img_w, x0 + 4);
    int y1 = min(img_h, y0 + 4);

    float3 cl_sum = F3(0.0f, 0.0f, 0.0f);
    float e0_sum = 0.0f;
    float3 tl_sum = F3(0.0f, 0.0f, 0.0f);
    float w_pos_sum = 0.0f;
    float w_neg_sum = 0.0f;
    int n_tot = 0;
    int n_pos = 0;

    for (int py = y0; py < y1; ++py) {
        int row = py * img_w;
        for (int px = x0; px < x1; ++px) {
            int idx = row + px;
            float4 tl = LDG_F4(target_lab, idx);
            float4 cl = LDG_F4(canvas_lab, idx);
            n_tot++;
            if (tl.w > 0.0f) {
                n_pos++;
                cl_sum += XYZ(cl);
                e0_sum += cl.w;
                if (update_target != 0) {
                    tl_sum += XYZ(tl);
                    w_pos_sum += tl.w;
                }
            } else if (update_target != 0) {
                w_neg_sum += tl.w;
            }
        }
    }

    int midx = my * mip_w + mx;
    float inv_tot = 1.0f / (float)max(1, n_tot);
    if (n_pos > 0) {
        float inv_pos = 1.0f / (float)n_pos;
        store_lab4(canvas_lab_mip2, midx, F4_31(cl_sum * inv_pos, e0_sum * inv_tot));
    } else {
        store_lab4(canvas_lab_mip2, midx, F4(0.0f, 0.0f, 0.0f, 0.0f));
    }

    if (update_target != 0) {
        if (w_neg_sum < 0.0f) {
            float3 avg_t = (n_pos > 0) ? (tl_sum / (float)n_pos) : F3(0.0f, 0.0f, 0.0f);
            store_lab4(target_lab_mip2, midx, F4_31(avg_t, w_neg_sum * inv_tot));
        } else if (n_pos > 0) {
            float inv_pos = 1.0f / (float)n_pos;
            store_lab4(target_lab_mip2, midx, F4_31(tl_sum * inv_pos, w_pos_sum * inv_tot));
        } else {
            store_lab4(target_lab_mip2, midx, F4(0.0f, 0.0f, 0.0f, 0.0f));
        }
    }
}

// Build L2-resident 1/2-resolution half4 mip1 pyramid for stride-2 candidate screening.
__kernel void build_lab_mip1_region(
    __global const float4 *target_lab,
    __global const float4 *canvas_lab,
    __global half *target_lab_mip1,
    __global half *canvas_lab_mip1,
    int img_w,
    int img_h,
    int mip_w,
    int mip_h,
    int mx0,
    int my0,
    int mx1,
    int my1,
    int update_target
) {
    int mx = mx0 + get_global_id(0);
    int my = my0 + get_global_id(1);
    if (mx > mx1 || my > my1 || mx >= mip_w || my >= mip_h) return;

    int x0 = mx << 1;
    int y0 = my << 1;
    int x1 = min(img_w, x0 + 2);
    int y1 = min(img_h, y0 + 2);

    float3 cl_sum = F3(0.0f, 0.0f, 0.0f);
    float e0_sum = 0.0f;
    float3 tl_sum = F3(0.0f, 0.0f, 0.0f);
    float w_pos_sum = 0.0f;
    float w_neg_sum = 0.0f;
    int n_tot = 0;
    int n_pos = 0;

    for (int py = y0; py < y1; ++py) {
        int row = py * img_w;
        for (int px = x0; px < x1; ++px) {
            int idx = row + px;
            float4 tl = LDG_F4(target_lab, idx);
            float4 cl = LDG_F4(canvas_lab, idx);
            n_tot++;
            if (tl.w > 0.0f) {
                n_pos++;
                cl_sum += XYZ(cl);
                e0_sum += cl.w;
                if (update_target != 0) {
                    tl_sum += XYZ(tl);
                    w_pos_sum += tl.w;
                }
            } else if (update_target != 0) {
                w_neg_sum += tl.w;
            }
        }
    }

    int midx = my * mip_w + mx;
    float inv_tot = 1.0f / (float)max(1, n_tot);
    if (n_pos > 0) {
        float inv_pos = 1.0f / (float)n_pos;
        store_lab4(canvas_lab_mip1, midx, F4_31(cl_sum * inv_pos, e0_sum * inv_tot));
    } else {
        store_lab4(canvas_lab_mip1, midx, F4(0.0f, 0.0f, 0.0f, 0.0f));
    }

    if (update_target != 0) {
        if (w_neg_sum < 0.0f) {
            float3 avg_t = (n_pos > 0) ? (tl_sum / (float)n_pos) : F3(0.0f, 0.0f, 0.0f);
            store_lab4(target_lab_mip1, midx, F4_31(avg_t, w_neg_sum * inv_tot));
        } else if (n_pos > 0) {
            float inv_pos = 1.0f / (float)n_pos;
            store_lab4(target_lab_mip1, midx, F4_31(tl_sum * inv_pos, w_pos_sum * inv_tot));
        } else {
            store_lab4(target_lab_mip1, midx, F4(0.0f, 0.0f, 0.0f, 0.0f));
        }
    }
}
