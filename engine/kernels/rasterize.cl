// Batched rasterization, Sobel gradient precomputation, occlusion culling, preview downsample, and canvas setup kernels.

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

    target_lab[idx] = (float4)(rgb255_to_oklab(tr, tg, tb), 1.0f);
    target_alpha[idx] = ta;

    float alpha = bg_a * (1.0f / 255.0f);
    float cr = bg_r * alpha;
    float cg = bg_g * alpha;
    float cb = bg_b * alpha;
    canvas_rgb[idx] = (float4)(cr, cg, cb, 0.0f);
    canvas_lab[idx] = (float4)(rgb255_to_oklab(cr, cg, cb), 0.0f);
}

__kernel void compute_target_gradients(
    __global const float4 *target_lab,
    __global const uchar *target_alpha,
    __global float *grad_angle_deg,
    __global float *grad_mag,
    int img_w,
    int img_h
) {
    int px = get_global_id(0);
    int py = get_global_id(1);
    if (px >= img_w || py >= img_h) return;

    int idx = py * img_w + px;
    if (px == 0 || py == 0 || px >= img_w - 1 || py >= img_h - 1 || target_alpha[idx] < 128) {
        grad_angle_deg[idx] = 0.0f;
        grad_mag[idx] = 0.0f;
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
        grad_angle_deg[idx] = 0.0f;
        grad_mag[idx] = 0.0f;
        return;
    }

    float l00 = target_lab[ym * img_w + xm].x;
    float l01 = target_lab[ym * img_w + px].x;
    float l02 = target_lab[ym * img_w + xp].x;
    float l10 = target_lab[py * img_w + xm].x;
    float l12 = target_lab[py * img_w + xp].x;
    float l20 = target_lab[yp * img_w + xm].x;
    float l21 = target_lab[yp * img_w + px].x;
    float l22 = target_lab[yp * img_w + xp].x;

    float gx = (l02 + 2.0f * l12 + l22) - (l00 + 2.0f * l10 + l20);
    float gy = (l20 + 2.0f * l21 + l22) - (l00 + 2.0f * l01 + l02);
    float mag = native_sqrt(gx * gx + gy * gy) * 0.25f;
    float ang = (mag > 1e-4f) ? (atan2(gy, gx) * (180.0f / M_PI_F)) : 0.0f;

    grad_mag[idx] = mag;
    grad_angle_deg[idx] = ang;
}

__kernel void compute_pixel_weights(
    __global float4 *target_lab,
    __global const uchar *target_alpha,
    __global const float *grad_mag,
    __global const float *trans_dist,
    int img_w,
    int img_h,
    float perceptual_weight
) {
    int px = get_global_id(0);
    int py = get_global_id(1);
    if (px >= img_w || py >= img_h) return;

    int idx = py * img_w + px;
    if (target_alpha[idx] < 128) {
        float td = trans_dist[idx];
        target_lab[idx].w = -(1.0f + 0.65f * td * td);
        return;
    }
    if (perceptual_weight <= 0.0f) {
        target_lab[idx].w = 1.0f;
        return;
    }

    float e_norm = clamp(grad_mag[idx] * (1.0f / 12.0f), 0.0f, 1.0f);
    float3 c_lab = target_lab[idx].xyz;
    float csum = 0.0f;
    int ncount = 0;
    if (px > 0) {
        int n_idx = idx - 1;
        if (target_alpha[n_idx] >= 128) {
            csum += oklab_dist(c_lab, target_lab[n_idx].xyz);
            ncount++;
        }
    }
    if (px + 1 < img_w) {
        int n_idx = idx + 1;
        if (target_alpha[n_idx] >= 128) {
            csum += oklab_dist(c_lab, target_lab[n_idx].xyz);
            ncount++;
        }
    }
    if (py > 0) {
        int n_idx = idx - img_w;
        if (target_alpha[n_idx] >= 128) {
            csum += oklab_dist(c_lab, target_lab[n_idx].xyz);
            ncount++;
        }
    }
    if (py + 1 < img_h) {
        int n_idx = idx + img_w;
        if (target_alpha[n_idx] >= 128) {
            csum += oklab_dist(c_lab, target_lab[n_idx].xyz);
            ncount++;
        }
    }

    float c_norm = (ncount > 0)
        ? clamp((csum / (float)ncount) * (1.0f / 15.0f), 0.0f, 1.0f)
        : 0.0f;
    float saliency = clamp(0.65f * e_norm + 0.35f * c_norm, 0.0f, 1.0f);
    target_lab[idx].w = 1.0f + perceptual_weight * 2.5f * saliency;
}

__kernel void reduce_pixel_weight_sums(
    __global const float4 *target_lab,
    int total_pixels,
    __global float *partial_sums,
    __global float *partial_counts
) {
    int lid = get_local_id(0);
    int gid = get_group_id(0);
    int stride = get_num_groups(0) * 256;

    __local float l_sum[256];
    __local float l_cnt[256];

    float acc_sum = 0.0f;
    float acc_cnt = 0.0f;
    for (int i = gid * 256 + lid; i < total_pixels; i += stride) {
        float w = target_lab[i].w;
        if (w > 0.0f) {
            acc_sum += w;
            acc_cnt += 1.0f;
        }
    }
    l_sum[lid] = acc_sum;
    l_cnt[lid] = acc_cnt;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = 128; off > 0; off >>= 1) {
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

__kernel void refresh_canvas_errors(
    __global const float4 *target_lab,
    __global float4 *canvas_lab,
    int total_pixels
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;
    float4 tl = target_lab[idx];
    float4 cl = canvas_lab[idx];
    cl.w = (tl.w > 0.0f) ? (tl.w * perceptual_energy(cl.xyz, tl.xyz)) : 0.0f;
    canvas_lab[idx] = cl;
}

__kernel void reset_canvas_to_bg(
    __global float4 *canvas_rgb,
    __global float4 *canvas_lab,
    __global const float4 *target_lab,
    int total_pixels,
    float bg_r,
    float bg_g,
    float bg_b,
    float bg_a
) {
    int idx = get_global_id(0);
    if (idx >= total_pixels) return;
    float alpha = bg_a * (1.0f / 255.0f);
    float cr = bg_r * alpha;
    float cg = bg_g * alpha;
    float cb = bg_b * alpha;
    float3 clab = rgb255_to_oklab(cr, cg, cb);
    float4 tl = target_lab[idx];
    float w_e0 = (tl.w > 0.0f) ? (tl.w * perceptual_energy(clab, tl.xyz)) : 0.0f;
    canvas_rgb[idx] = (float4)(cr, cg, cb, 0.0f);
    canvas_lab[idx] = (float4)(clab, w_e0);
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
    int uy1
) {
    __local float l_sn[64];
    __local float l_cs[64];
    __local float l_iw2[64];
    __local float l_ih2[64];

    int lid = get_local_id(1) * get_local_size(0) + get_local_id(0);
    if (lid < num_shapes && lid < 64) {
        GpuShape sh = shapes[lid];
        if (sh.shape_type == 16 || sh.shape_type == 2 || sh.shape_type == 4 || sh.shape_type == 32) {
            float theta = (float)sh.rot_deg * (M_PI_F / 180.0f);
            l_sn[lid] = sin(theta);
            l_cs[lid] = cos(theta);
            float fw = max(1.0f, (float)sh.w);
            float fh = max(1.0f, (float)sh.h);
            if (sh.shape_type == 2) {
                l_iw2[lid] = fw;
                l_ih2[lid] = fh;
            } else if (sh.shape_type == 4 || sh.shape_type == 32) {
                l_iw2[lid] = 1.0f / fw;
                l_ih2[lid] = 1.0f / fh;
            } else {
                l_iw2[lid] = 1.0f / (fw * fw);
                l_ih2[lid] = 1.0f / (fh * fh);
            }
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
    bool touched = false;

    for (int s_i = 0; s_i < num_shapes; ++s_i) {
        GpuShape sh = shapes[s_i];
        if (sh.a == 0) continue;
        if (px < sh.bx0 || px > sh.bx1 || py < sh.by0 || py > sh.by1) continue;

        bool hit = false;
        if (sh.shape_type == 1) {
            float hw = 0.5f * (float)sh.w;
            float hh = 0.5f * (float)sh.h;
            float fpx = (float)px;
            float fpy = (float)py;
            hit = (fpx >= (float)sh.x - hw) && (fpx <= (float)sh.x + hw)
               && (fpy >= (float)sh.y - hh) && (fpy <= (float)sh.y + hh);
        } else if (sh.shape_type == 2 || sh.shape_type == 4 || sh.shape_type == 16 || sh.shape_type == 32) {
            hit = inside_fh6_shape(sh.shape_type, px, py, sh.x, sh.y, l_iw2[s_i], l_ih2[s_i], l_sn[s_i], l_cs[s_i]);
        }

        if (hit) {
            if (!touched) {
                float4 c4 = canvas_rgb[idx];
                cr = c4.x;
                cg = c4.y;
                cb = c4.z;
                touched = true;
            }
            float alpha = (float)sh.a * (1.0f / 255.0f);
            float inv_a = 1.0f - alpha;
            cr = inv_a * cr + alpha * (float)sh.r;
            cg = inv_a * cg + alpha * (float)sh.g;
            cb = inv_a * cb + alpha * (float)sh.b;
        }
    }

    if (touched) {
        canvas_rgb[idx] = (float4)(cr, cg, cb, 0.0f);
        float3 clab = rgb255_to_oklab(cr, cg, cb);
        float4 tl = target_lab[idx];
        float w_e0 = (tl.w > 0.0f) ? (tl.w * perceptual_energy(clab, tl.xyz)) : 0.0f;
        canvas_lab[idx] = (float4)(clab, w_e0);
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
        uchar a = (has_transparency != 0) ? target_rgba[out_idx].w : (uchar)255;
        preview_out[out_idx] = (uchar4)(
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
            sr += c4.x;
            sg += c4.y;
            sb += c4.z;
            if (has_transparency != 0) {
                sa += (float)target_rgba[idx].w;
            }
            cnt += 1.0f;
        }
    }
    float inv = 1.0f / max(1.0f, cnt);
    uchar a = (has_transparency != 0) ? (uchar)clamp(round(sa * inv), 0.0f, 255.0f) : (uchar)255;
    preview_out[out_idx] = (uchar4)(
        (uchar)clamp(round(sr * inv), 0.0f, 255.0f),
        (uchar)clamp(round(sg * inv), 0.0f, 255.0f),
        (uchar)clamp(round(sb * inv), 0.0f, 255.0f),
        a
    );
}

__kernel void mark_visible_shapes(
    __global const uchar *target_alpha,
    __global const GpuShape *shapes,
    int num_shapes,
    __global uint *vis_flags,
    int img_w,
    int img_h
) {
    int px = get_global_id(0);
    int py = get_global_id(1);
    if (px >= img_w || py >= img_h) return;
    int idx = py * img_w + px;
    if (target_alpha[idx] < 128) return;

    float trans = 1.0f;
    for (int s_i = num_shapes - 1; s_i >= 0; --s_i) {
        GpuShape sh = shapes[s_i];
        if (sh.a == 0) continue;
        if (px < sh.bx0 || px > sh.bx1 || py < sh.by0 || py > sh.by1) continue;

        bool hit = false;
        if (sh.shape_type == 1) {
            float hw = 0.5f * (float)sh.w;
            float hh = 0.5f * (float)sh.h;
            float fpx = (float)px;
            float fpy = (float)py;
            hit = (fpx >= (float)sh.x - hw) && (fpx <= (float)sh.x + hw)
               && (fpy >= (float)sh.y - hh) && (fpy <= (float)sh.y + hh);
        } else if (sh.shape_type == 2) {
            float theta = (float)sh.rot_deg * (M_PI_F / 180.0f);
            float sn = sin(theta);
            float cs = cos(theta);
            float fw = max(1.0f, (float)sh.w);
            float fh = max(1.0f, (float)sh.h);
            hit = inside_fh6_rotated_rect(px, py, sh.x, sh.y, fw, fh, sn, cs);
        } else if (sh.shape_type == 4) {
            float theta = (float)sh.rot_deg * (M_PI_F / 180.0f);
            float sn = sin(theta);
            float cs = cos(theta);
            float fw = max(1.0f, (float)sh.w);
            float fh = max(1.0f, (float)sh.h);
            hit = inside_fh6_rotated_triangle(px, py, sh.x, sh.y, 1.0f / fw, 1.0f / fh, sn, cs);
        } else if (sh.shape_type == 32) {
            float theta = (float)sh.rot_deg * (M_PI_F / 180.0f);
            float sn = sin(theta);
            float cs = cos(theta);
            float fw = max(1.0f, (float)sh.w);
            float fh = max(1.0f, (float)sh.h);
            hit = inside_fh6_half_circle(px, py, sh.x, sh.y, 1.0f / fw, 1.0f / fh, sn, cs);
        } else if (sh.shape_type == 16) {
            float theta = (float)sh.rot_deg * (M_PI_F / 180.0f);
            float sn = sin(theta);
            float cs = cos(theta);
            float fw = max(1.0f, (float)sh.w);
            float fh = max(1.0f, (float)sh.h);
            hit = inside_fh6_ellipse(px, py, sh.x, sh.y, 1.0f / (fw * fw), 1.0f / (fh * fh), sn, cs);
        }

        if (hit) {
            if (vis_flags[s_i] == 0u) {
                atomic_xchg(&vis_flags[s_i], 1u);
            }
            trans *= (1.0f - (float)sh.a * (1.0f / 255.0f));
            if (trans <= 0.004f) {
                break;
            }
        }
    }
}
