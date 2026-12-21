// GPU error grid computation, dirty bbox incremental update, and prefix-sum CDF.

#define CDF_WG_SIZE 256

__kernel EVAL_SG_ATTR void compute_error_grid_cells(
    __global const float4 *canvas_lab,
    __global float *error_grid,
    int grid_size,
    int img_w,
    int img_h,
    int dirty_only,
    __global const int *dirty_boxes,
    int num_dirty
) {
    int cell_id = get_group_id(0);
    int total_cells = grid_size * grid_size;
    if (cell_id >= total_cells) return;

    int gy = cell_id / grid_size;
    int gx = cell_id - gy * grid_size;
    int x0 = (gx * img_w) / grid_size;
    int x1 = max(x0 + 1, ((gx + 1) * img_w) / grid_size);
    int y0 = (gy * img_h) / grid_size;
    int y1 = max(y0 + 1, ((gy + 1) * img_h) / grid_size);

    if (dirty_only != 0) {
        bool touches = false;
        for (int i = 0; i < num_dirty; ++i) {
            int bx0 = dirty_boxes[i * 4 + 0];
            int by0 = dirty_boxes[i * 4 + 1];
            int bx1 = dirty_boxes[i * 4 + 2];
            int by1 = dirty_boxes[i * 4 + 3];
            if (!(bx1 < x0 || bx0 >= x1 || by1 < y0 || by0 >= y1)) {
                touches = true;
                break;
            }
        }
        if (!touches) return;
    }

    int lid = get_local_id(0);
    int cw = x1 - x0;
    int ch = y1 - y0;
    int total = cw * ch;
    float inv_cw = 1.0f / (float)cw;

    float acc = 0.0f;
    for (int k = lid; k < total; k += EVAL_WG_SIZE) {
        int dy = (int)((float)k * inv_cw);
        int dx = k - dy * cw;
        while (dx >= cw) { dy++; dx -= cw; }
        while (dx < 0) { dy--; dx += cw; }
        int px = x0 + dx;
        int py = y0 + dy;
        acc += canvas_lab[py * img_w + px].w;
    }
#ifdef USE_SUBGROUPS
    float total_acc = sub_group_reduce_add(acc);
    if (lid == 0) {
        error_grid[cell_id] = total_acc;
    }
#else
    __local float l_sum[EVAL_WG_SIZE];
    l_sum[lid] = acc;
    barrier(CLK_LOCAL_MEM_FENCE);

    for (int off = EVAL_WG_SIZE >> 1; off > 0; off >>= 1) {
        if (lid < off) {
            l_sum[lid] += l_sum[lid + off];
        }
        barrier(CLK_LOCAL_MEM_FENCE);
    }

    if (lid == 0) {
        error_grid[cell_id] = l_sum[0];
    }
#endif
}

__kernel void build_error_cdf(
    __global const float *error_grid,
    __global float *error_cdf,
    int total_cells
) {
    int lid = get_local_id(0);
    __local float chunk_sums[CDF_WG_SIZE];
    __local float chunk_offsets[CDF_WG_SIZE];
    __local float total_err;

    int per_thread = (total_cells + CDF_WG_SIZE - 1) / CDF_WG_SIZE;
    int start = lid * per_thread;
    int end = min(total_cells, start + per_thread);

    float local_sum = 0.0f;
    for (int i = start; i < end; ++i) {
        local_sum += max(0.0f, error_grid[i]);
    }
    chunk_sums[lid] = local_sum;
    barrier(CLK_LOCAL_MEM_FENCE);

    if (lid == 0) {
        float run = 0.0f;
        for (int t = 0; t < CDF_WG_SIZE; ++t) {
            chunk_offsets[t] = run;
            run += chunk_sums[t];
        }
        total_err = run;
    }
    barrier(CLK_LOCAL_MEM_FENCE);

    float denom = total_err;
    if (denom <= 1e-6f) {
        float inv_n = 1.0f / (float)max(1, total_cells);
        for (int i = start; i < end; ++i) {
            error_cdf[i] = (float)(i + 1) * inv_n;
        }
    } else {
        float inv_d = 1.0f / denom;
        float run = chunk_offsets[lid];
        for (int i = start; i < end; ++i) {
            run += max(0.0f, error_grid[i]);
            error_cdf[i] = min(1.0f, run * inv_d);
        }
    }
    if (lid == 0 && total_cells > 0) {
        error_cdf[total_cells - 1] = 1.0f;
    }
}
