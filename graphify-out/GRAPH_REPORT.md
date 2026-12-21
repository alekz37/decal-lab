# Graph Report - decal-lab  (2026-12-21)

## Corpus Check
- 125 files · ~150,632 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 24 file(s) not represented in the graph (top: .toml 9, .ini 7, (none) 4)

## Summary
- 1969 nodes · 4133 edges · 120 communities (94 shown, 26 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 120 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a32e3492`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- theme.rs
- gpu.rs
- DecalLabApp
- StatusKind
- metrics.rs
- preprocess.rs
- tabs/draw.rs
- cuda_ffi.rs
- ImageSlot
- ClKernel
- src/text.rs
- cl_bitfield
- json
- workspace.rs
- updater.rs
- draw_preview
- Path
- src/draw.rs
- Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`)
- geometry.rs
- Ui
- app.rs
- GpuShape
- README.md
- ActiveTab
- widgets.rs
- QueueRowAction
- Changelog
- crop.rs
- draw
- ai_seg.rs
- decal-lab-core
- fh6_resources.rs
- decal-lab-engine
- ClProgram
- fs
- compute_auto_subject_detail
- opencl_ffi.rs
- .update
- GpuContext
- steps
- paths.rs
- cli.rs
- cuda_compat.cuh
- CudaContext
- ui/src/main.rs
- Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`)
- presets.rs
- src/subject.rs
- tutorial.rs
- c_int
- update.rs
- NativeDispatcher
- json_io.rs
- CudaKernel
- Feature Specification: Optional CUDA / NVRTC Backend (NVIDIA RTX)
- Implementation Plan: Optional CUDA / NVRTC Backend
- 012-cuda-backend/tasks.md
- 003-liquid-glass-ui/tasks.md
- detect_best_subject_mask
- engine/src/main.rs
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2)
- Feature Specification: UI Studio Tools (`009-ui-studio-tools`)
- gpu_engine.rs
- cl_uint
- Feature Specification: [FEATURE NAME]
- Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)
- Core Principles
- Benchmark Report: `006-turbo-extreme-speed` (v0.3)
- Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)
- Core Principles
- Implementation Plan: [FEATURE]
- image_io.rs
- Tasks: Native GPU Engine (`forza-painter-turbo.exe`)
- Implementation Plan: Dynamic Shape Selection
- Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Tasks: 004-dynamic-shape-selection
- [CHECKLIST TYPE] Checklist: [FEATURE NAME]
- Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)
- Implementation Plan: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades
- AppPaths
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- tabs/draw.rs
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- json_renderer.rs
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- prefs.rs
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- .create_best_gpu
- markdown_sections.py
- Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)
- StagingSlot<'_, T>
- 010-turbo-subject-focus/tasks.md
- Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)
- Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)
- import.rs
- c_void
- Implementation Plan: Turbo Quality v5 (`011-turbo-quality-v5`)
- 011-turbo-quality-v5/tasks.md
- text.rs
- generate.rs
- 007-self-updater/tasks.md
- ProcessMemory
- super
- ShapeType

## God Nodes (most connected - your core abstractions)
1. `Theme` - 91 edges
2. `DecalLabApp` - 51 edges
3. `draw()` - 45 edges
4. `CudaApi` - 42 edges
5. `SubjectModal` - 40 edges
6. `run_single_job()` - 35 edges
7. `draw_controls()` - 34 edges
8. `semibold_font()` - 34 edges
9. `OpenClApi` - 33 edges
10. `CudaContext` - 28 edges

## Surprising Connections (you probably didn't know these)
- `enumerate_devices()` --calls--> `GetProcAddress()`  [INFERRED]
  core/src/gpu.rs → engine/src/cuda_ffi.rs
- `enumerate_devices()` --calls--> `LoadLibraryA()`  [INFERRED]
  core/src/gpu.rs → engine/src/cuda_ffi.rs
- `load_bundled_presets()` --references--> `SettingProfile`  [EXTRACTED]
  ui/src/embedded_assets.rs → core/src/presets.rs
- `NativeDispatcher` --references--> `AppPaths`  [EXTRACTED]
  ui/src/native_dispatch.rs → core/src/paths.rs
- `ensure_engine_exe()` --references--> `AppPaths`  [EXTRACTED]
  ui/src/embedded_assets.rs → core/src/paths.rs

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (120 total, 26 thin omitted)

### Community 0 - "theme.rs"
Cohesion: 0.06
Nodes (19): ANIM_FAST, ANIM_MED, apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill(), base_fonts_include_cjk_fallbacks_when_available(), build_base_fonts(), CARD_PAD, CJK_LOADED, FONT_SEMIBOLD (+11 more)

### Community 1 - "gpu.rs"
Cohesion: 0.19
Nodes (12): builds_multi_gpu_env_overrides(), device_env_overrides(), enumerate_devices(), find_device(), formats_label_and_classifies_vendor(), GPU_CACHE, GpuDevice, hide_env_value() (+4 more)

### Community 3 - "StatusKind"
Cohesion: 0.33
Nodes (5): StatusKind, Error, Ready, Running, Stopped

### Community 4 - "metrics.rs"
Cohesion: 0.33
Nodes (10): JobResult, compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab() (+2 more)

### Community 5 - "preprocess.rs"
Cohesion: 0.26
Nodes (11): crop_image_file(), lab_f(), lab_f_inv(), lab_to_rgb(), linear_to_srgb(), luma_band(), luma_band_and_crop_work_without_opencv(), rgb_to_lab() (+3 more)

### Community 6 - "tabs/draw.rs"
Cohesion: 0.11
Nodes (19): draw_controls(), DrawAction, Call, Log, draw(), draw_canvas(), draw_controls(), RegionAction (+11 more)

### Community 7 - "cuda_ffi.rs"
Cohesion: 0.08
Nodes (47): CU_EVENT_DISABLE_TIMING, CU_STREAM_NON_BLOCKING, CUDA_SUCCESS, CudaApi, CUresult, FnCuCtxCreateV2, FnCuCtxDestroyV2, FnCuCtxSetCurrent (+39 more)

### Community 8 - "ImageSlot"
Cohesion: 0.06
Nodes (32): PendingRpc, AsyncImageDecoder, CacheKey, decode_data_url(), decode_to_color_image(), DecodedImage, DecodeJob, DecodeOutcome (+24 more)

### Community 9 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 10 - "src/text.rs"
Cohesion: 0.11
Nodes (21): boundary_mask_center_specs(), check_font_coverage(), CHINESE_BENCHMARKS, classifies_multilingual_scripts_and_masks(), detect_text_scripts(), encode_rgba_data_url(), estimate_text_layers(), find_default_system_font() (+13 more)

### Community 11 - "cl_bitfield"
Cohesion: 0.29
Nodes (7): cl_bitfield, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_MEM_COPY_HOST_PTR, CL_MEM_READ_ONLY, CL_MEM_READ_WRITE, CL_MEM_WRITE_ONLY

### Community 12 - "json"
Cohesion: 0.19
Nodes (3): RegionCheckpoint, RegionWorkflowState, tracks_and_restores_region_checkpoints()

### Community 13 - "workspace.rs"
Cohesion: 0.30
Nodes (10): build_image_manifest(), format_bytes(), generates_stable_workspace_ids_and_formats_bytes(), generator_json_output_base(), generator_live_preview_path(), hash8(), image_workspace_id(), read_manifest() (+2 more)

### Community 14 - "updater.rs"
Cohesion: 0.10
Nodes (23): build_engine_args(), builds_engine_args_with_subject_focus_flags(), format_eta_clock(), format_progress_with_eta(), format_remaining(), parse_progress_counts(), parse_progress_line(), parses_progress_stdout_line() (+15 more)

### Community 15 - "draw_preview"
Cohesion: 0.24
Nodes (11): draw(), draw_controls(), draw_preview(), ExportAction, AddToImport, Call, OpenInGamePreview, ExportState (+3 more)

### Community 17 - "src/draw.rs"
Cohesion: 0.20
Nodes (8): decode_png_data_url(), DRAW_TMP_SEQ, PNG_PREFIX, PNG_SIG, sanitize_png_filename(), sanitizes_filenames_and_saves_unique_png(), save_drawing_png(), unique_path()

### Community 19 - "geometry.rs"
Cohesion: 0.09
Nodes (37): clamp_byte(), crop_geometry_json_file(), CROP_TMP_SEQ, CropJsonResult, crops_geometry_in_both_modes(), drawable_shape_count(), extract_shapes(), FH6_TEMPLATES (+29 more)

### Community 20 - "Ui"
Cohesion: 0.13
Nodes (46): draw(), draw(), draw(), lerp_color(), lerp_color_preserves_endpoints_and_midpoint(), semibold_font(), Theme, badge_pill() (+38 more)

### Community 21 - "app.rs"
Cohesion: 0.10
Nodes (14): all_tabs_fit_without_horizontal_overflow_across_window_sizes(), raw_input(), draw(), SavePresetModal, SavePresetResult, None, Save, validate_preset_name() (+6 more)

### Community 22 - "GpuShape"
Cohesion: 0.14
Nodes (5): build_shape_precomp(), GpuSession<'a>, GpuShape, PendingPreview, StagingSlot<'a, T>

### Community 23 - "README.md"
Cohesion: 0.15
Nodes (12): Architecture, Build, Building from Source, Credits, Features, License, Prerequisites, Presets (`config/settings/`) (+4 more)

### Community 24 - "ActiveTab"
Cohesion: 0.25
Nodes (8): ActiveTab, Draw, Export, Generate, Import, Region, Text, Tutorial

### Community 25 - "widgets.rs"
Cohesion: 0.18
Nodes (14): bounded_right_card(), compute_split_layout(), compute_split_layout_stacks_below_breakpoint_without_overflow(), responsive_split_is_one_third_two_thirds_on_wide_screens(), responsive_split_never_overflows_at_any_width(), responsive_split_protects_left_controls_on_medium_windows(), responsive_split_transitions_smoothly_without_jumps(), responsive_split_widths() (+6 more)

### Community 26 - "QueueRowAction"
Cohesion: 0.33
Nodes (6): QueueRowAction, Crop, DoubleClick, None, Remove, Select

### Community 27 - "Changelog"
Cohesion: 0.06
Nodes (33): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+25 more)

### Community 28 - "crop.rs"
Cohesion: 0.06
Nodes (37): AspectLock, Free, Ratio3x2, Ratio4x3, Square, Wide16x9, CropAction, ApplyImage (+29 more)

### Community 29 - "draw"
Cohesion: 0.06
Nodes (38): color_dist_redmean(), draw(), draw_sign_badge(), draw_tool_icon(), draw_undo_redo_icon(), icon_button(), load_mask_and_error_transitions(), mask_to_overlay_color() (+30 more)

### Community 30 - "ai_seg.rs"
Cohesion: 0.05
Nodes (48): BIREFNET_CACHE, BIREFNET_FILENAME, BIREFNET_SIZE, BIREFNET_URL, build_session(), CREATE_NO_WINDOW, decode_edgesam_prompts(), detect_subject_mask_birefnet() (+40 more)

### Community 32 - "fh6_resources.rs"
Cohesion: 0.26
Nodes (6): classify_preview_style(), formats_type_codes_and_loads_catalog_csv(), load_vinyl_polygons_from_dir(), ShapeCatalog, ShapeCatalogEntry, type_code_to_resource()

### Community 34 - "ClProgram"
Cohesion: 0.33
Nodes (3): cl_program, ClProgram, info_string()

### Community 35 - "fs"
Cohesion: 0.31
Nodes (4): GeneratorSettings, parse_bool(), parses_all_ini_keys(), parses_subject_focus_ini_keys_and_clamps()

### Community 36 - "compute_auto_subject_detail"
Cohesion: 0.31
Nodes (9): auto_subject_detail_matches_python_formula(), clamp(), compute_auto_subject_detail(), compute_auto_subject_detail_from_strings(), parse_float(), parse_int(), resolve_subject_detail_values(), round2() (+1 more)

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.09
Nodes (36): cl_bool, CL_COMPLETE, CL_CONTEXT_PLATFORM, CL_FALSE, cl_int, CL_SUCCESS, CL_TRUE, cl_ulong (+28 more)

### Community 39 - "GpuContext"
Cohesion: 0.08
Nodes (20): GpuBuffer, Cuda, OpenCl, GpuContext, Cuda, OpenCl, GpuDeviceInfo, GpuEvent (+12 more)

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

### Community 41 - "paths.rs"
Cohesion: 0.36
Nodes (8): APP_DATA_DIR_NAME, find_dev_root(), is_dev_checkout(), PORTABLE_FLAG_NAME, resolves_data_dir_override(), resolves_dev_checkout(), resolves_portable_mode(), temp_dir()

### Community 42 - "cli.rs"
Cohesion: 0.42
Nodes (8): clamps_batch_k_and_rejects_non_finite_importance_ratio(), CliArgs, parse_args(), parses_and_clamps_subject_focus_flags(), parses_cuda_and_auto_backends(), parses_go_compatible_flags(), parses_metrics_and_batch_manifest_without_positional_image(), print_usage()

### Community 43 - "cuda_compat.cuh"
Cohesion: 0.08
Nodes (16): as_float(), atomic_add(), atomic_inc(), atomic_or(), clamp(), clz(), dot(), half (+8 more)

### Community 44 - "CudaContext"
Cohesion: 0.12
Nodes (9): CUcontext, CudaBuffer, CudaContext, CudaEvent, CudaProgram, CUdeviceptr, CUevent, CUmodule (+1 more)

### Community 45 - "ui/src/main.rs"
Cohesion: 0.50
Nodes (3): APP_ICON_PNG, load_app_icon(), main()

### Community 47 - "presets.rs"
Cohesion: 0.31
Nodes (9): INI_TMP_SEQ, label_from_stem(), load_all_settings(), load_dir(), load_settings(), parse_ini(), parses_and_roundtrips_ini(), SettingProfile (+1 more)

### Community 48 - "src/subject.rs"
Cohesion: 0.10
Nodes (26): apply_feather(), AUTO_BG_MAX, AUTO_BG_MIN, AUTO_SUBJECT_MAX, AUTO_SUBJECT_MIN, box_blur_f32(), CachedPlan, color_dist_sq() (+18 more)

### Community 50 - "c_int"
Cohesion: 0.20
Nodes (8): CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR, CU_DEVICE_ATTRIBUTE_INTEGRATED, CU_DEVICE_ATTRIBUTE_MAX_THREADS_PER_BLOCK, CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT, CudaDeviceDescriptor, CUdevice, device_attr()

### Community 51 - "update.rs"
Cohesion: 0.20
Nodes (13): is_horizontal_rule(), MdSpan, Bold, Code, Italic, Link, Text, parse_inline_markdown() (+5 more)

### Community 52 - "NativeDispatcher"
Cohesion: 0.11
Nodes (7): NATIVE_ID_BASE, NativeDispatcher, parse_rgba_arg(), BackendMsg, Disconnected, Event, Response

### Community 53 - "json_io.rs"
Cohesion: 0.13
Nodes (8): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic(), ShapeRecord, checkpoint_worker_saves_fifo_and_surfaces_errors(), CheckpointQueue, CheckpointWorker

### Community 54 - "CudaKernel"
Cohesion: 0.29
Nodes (3): CudaKernel, CudaProgram<'a>, CUfunction

### Community 55 - "Feature Specification: Optional CUDA / NVRTC Backend (NVIDIA RTX)"
Cohesion: 0.29
Nodes (6): Acceptance Criteria / Gates, Baseline & OpenCL Tuning Results (`assets/imgs/ayylmao.png`, `768x768`, `3. Balanced`, `-seed 42`), Context & Current Environment Findings, Feature Specification: Optional CUDA / NVRTC Backend (NVIDIA RTX), Objective, OpenCL vs CUDA/NVRTC A/B Results (`-seed 42`)

### Community 56 - "Implementation Plan: Optional CUDA / NVRTC Backend"
Cohesion: 0.33
Nodes (5): Implementation Plan: Optional CUDA / NVRTC Backend, Phase 1 — OpenCL NVIDIA Quick Wins (Done / Immediate), Phase 2 — Prerequisite: NVRTC Runtime Availability, Phase 3 — Dynamic CUDA / NVRTC Backend (`engine/src/cuda_ffi.rs` & `engine/src/cuda_engine.rs`), Phase 4 — Quality & Performance Gate

### Community 62 - "detect_best_subject_mask"
Cohesion: 0.36
Nodes (9): birefnet_model_path(), detect_best_subject_mask(), detect_subject_mask_json(), detects_centered_subject_fallback(), ensure_subject_mask_file(), is_cache_fresh(), mask_cache_path(), mask_coverage() (+1 more)

### Community 63 - "engine/src/main.rs"
Cohesion: 0.10
Nodes (20): prim_index(), save_preview_rgba_png(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), BatchJob, BatchManifest, default_output_prefix(), evaluate_and_verify_wave() (+12 more)

### Community 65 - "common.ps1"
Cohesion: 0.16
Nodes (20): ConvertTo-AsciiJson(), Find-SpecifyRoot(), Format-SpecKitCommand(), Get-CurrentBranch(), Get-FeaturePathsEnv(), Get-InvokeSeparator(), Get-NormalizedPriority(), Get-Python3Command() (+12 more)

### Community 66 - "Tasks: [FEATURE NAME]"
Cohesion: 0.07
Nodes (26): Dependencies & Execution Order, Format: `[ID] [P?] [Story] Description`, Implementation for User Story 1, Implementation for User Story 2, Implementation for User Story 3, Implementation Strategy, Incremental Delivery, MVP First (User Story 1 Only) (+18 more)

### Community 67 - "ClContext"
Cohesion: 0.12
Nodes (11): cl_command_queue, cl_context, cl_event, cl_mem, ClBuffer, ClContext, ClEvent, copy_buffer_layout() (+3 more)

### Community 68 - "Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2)"
Cohesion: 0.25
Nodes (6): Implementation Plan: Liquid Glass UI, Technical Design, Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2), Functional Requirements, Goal, Success Criteria

### Community 69 - "Feature Specification: UI Studio Tools (`009-ui-studio-tools`)"
Cohesion: 0.50
Nodes (3): Feature Specification: UI Studio Tools (`009-ui-studio-tools`), Invariants, Overview

### Community 70 - "gpu_engine.rs"
Cohesion: 0.12
Nodes (20): BackendKind, Cuda, OpenCl, CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), ellipse_and_sheared_bboxes_clamp_to_image_bounds(), EVAL_WG_SIZE (+12 more)

### Community 73 - "cl_uint"
Cohesion: 0.12
Nodes (17): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_EXTENSIONS, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE (+9 more)

### Community 76 - "Feature Specification: [FEATURE NAME]"
Cohesion: 0.15
Nodes (12): Assumptions, Edge Cases, Feature Specification: [FEATURE NAME], Functional Requirements, Key Entities *(include if feature involves data)*, Measurable Outcomes, Requirements *(mandatory)*, Success Criteria *(mandatory)* (+4 more)

### Community 77 - "Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.15
Nodes (11): Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`), Project Structure, Summary, Technical Context, Feature Specification: Native GPU Engine (`forza-painter-turbo.exe`), Functional Requirements, Success Criteria, User Scenarios & Testing (+3 more)

### Community 78 - "Core Principles"
Cohesion: 0.18
Nodes (10): Core Principles, Governance, [PRINCIPLE_1_NAME], [PRINCIPLE_2_NAME], [PRINCIPLE_3_NAME], [PRINCIPLE_4_NAME], [PRINCIPLE_5_NAME], [PROJECT_NAME] Constitution (+2 more)

### Community 79 - "Benchmark Report: `006-turbo-extreme-speed` (v0.3)"
Cohesion: 0.29
Nodes (6): 1. Synthetic Benchmark Suite (`tests/benchmarks/bench_generators.py`), 2. High-Detail Real Asset (`image/png/melo 4k.png`), 3. Verification Summary, 500-Layer Comparison, Benchmark Report: `006-turbo-extreme-speed` (v0.3), Full 1800-Layer Comparison (`c. balanced`)

### Community 80 - "Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)"
Cohesion: 0.40
Nodes (4): Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle), Mathematical & FH6 Contracts, Quality & Performance Gates, Summary

### Community 81 - "Core Principles"
Cohesion: 0.22
Nodes (8): Core Principles, decal-lab Constitution, Development Workflow, I. Single Native GPU Engine & FH6 Compatibility, II. Windows-Only Native Rust Direction (`egui` / `eframe`), III. Objective Benchmarks & Gated Progression, IV. Test-First & Contract Verification, V. Standalone Portability & TDR Safety

### Community 82 - "Implementation Plan: [FEATURE]"
Cohesion: 0.22
Nodes (8): Complexity Tracking, Constitution Check, Documentation (this feature), Implementation Plan: [FEATURE], Project Structure, Source Code (repository root), Summary, Technical Context

### Community 83 - "image_io.rs"
Cohesion: 0.12
Nodes (32): ALPHA_OPAQUE_THRESHOLD, black_matted_thin_stroke_far_from_solid_is_unpremultiplied(), black_matted_white_shape_rim_is_decontaminated(), bleed_rgb_from_alpha_threshold(), bleed_transparent_rgb(), bleed_transparent_rgb_propagates_interior_color(), bleed_transparent_rgb_reaches_pixels_beyond_four_pixels(), clamp_opaque_rim_overshoot() (+24 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 89 - "Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`), Scope, Summary

### Community 91 - "[CHECKLIST TYPE] Checklist: [FEATURE NAME]"
Cohesion: 0.40
Nodes (4): [Category 1], [Category 2], [CHECKLIST TYPE] Checklist: [FEATURE NAME], Notes

### Community 93 - "Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 500-Layer Comparison (Gates 2, 3, and 4), Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers) on Turbo

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 99 - "AppPaths"
Cohesion: 0.13
Nodes (9): AppPaths, EMBEDDED_ENGINE_EXE, EMBEDDED_PRESETS, EMBEDDED_U2NETP_ONNX, ensure_engine_exe(), ensure_u2netp_model(), label_from_filename(), load_bundled_presets() (+1 more)

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 109 - "tabs/draw.rs"
Cohesion: 0.13
Nodes (10): draw(), draw_canvas(), DrawState, DrawTool, Brush, Ellipse, Eraser, Fill (+2 more)

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 116 - "json_renderer.rs"
Cohesion: 0.07
Nodes (42): arc_segments(), build_vinyl_vector_mesh(), ellipse_uses_fh6_minus_90_angle_and_swapped_axes(), FH6_TYPE_CODE_BASE, is_typecode_payload(), map_uv_to_screen(), paint_vinyl_vector(), parse_color() (+34 more)

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 118 - "prefs.rs"
Cohesion: 0.16
Nodes (12): default_glass_mode(), default_subject_detail_mode(), default_ui_theme(), load_ui_preferences(), PREF_TMP_SEQ, roundtrips_preserving_unknown_fields(), sanitizes_invalid_values(), save_ui_preferences_atomic() (+4 more)

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

### Community 128 - ".create_best_gpu"
Cohesion: 0.32
Nodes (6): cl_device_id, cl_platform_id, device_u32(), device_u64(), device_usize(), DeviceDescriptor

### Community 129 - "markdown_sections.py"
Cohesion: 0.14
Nodes (8): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector()

### Community 130 - "Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)"
Cohesion: 0.33
Nodes (5): Edge Cases & Compatibility, Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`), Functional Requirements, Hard Gates, Summary

### Community 134 - "Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)"
Cohesion: 0.40
Nodes (4): Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`), Per-Workload A/B Results (v0.4 Baseline vs v0.5 Post-Fix), Post-Fix Hardening Applied (BUG-1 through BUG-6), Verification Gates

### Community 135 - "Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)"
Cohesion: 0.40
Nodes (4): Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`), Functional Requirements, Hard Gates, Summary

### Community 136 - "import.rs"
Cohesion: 0.31
Nodes (10): draw(), draw_controls(), draw_preview(), ImportAction, Call, OpenCropJson, OpenInGamePreview, SelectJson (+2 more)

### Community 137 - "c_void"
Cohesion: 0.26
Nodes (12): find_nvrtc_in_dir(), GetProcAddress(), load_nvrtc_library(), load_opt_sym(), load_sym(), LoadLibraryA(), LoadLibraryExA(), SetDllDirectoryA() (+4 more)

### Community 144 - "text.rs"
Cohesion: 0.22
Nodes (11): draw(), draw_controls(), draw_preview(), FontEntry, humanize_id(), script_label(), TextAction, Call (+3 more)

### Community 150 - "generate.rs"
Cohesion: 0.13
Nodes (21): CustomParams, draw(), draw_controls(), draw_preview(), GenerateAction, AddLocalImages, Call, OpenCropImage (+13 more)

### Community 158 - "ProcessMemory"
Cohesion: 0.09
Nodes (29): all_profiles(), COMMON_SCAN_REGIONS, crc32_ieee(), export_fh6_layer_table_to_json(), find_signature(), FULL_LAYER_SIZE, GameProfile, get_profile() (+21 more)

### Community 159 - "super"
Cohesion: 0.26
Nodes (9): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch() (+1 more)

## Knowledge Gaps
- **140 isolated node(s):** `Generate`, `Import`, `Region`, `Draw`, `Text` (+135 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 638 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **26 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Theme` connect `Ui` to `theme.rs`, `DecalLabApp`, `tabs/draw.rs`, `draw_preview`, `app.rs`, `widgets.rs`, `crop.rs`, `draw`, `tutorial.rs`, `update.rs`, `tabs/draw.rs`, `json_renderer.rs`, `import.rs`, `text.rs`, `generate.rs`?**
  _High betweenness centrality (0.043) - this node is a cross-community bridge._
- **What connects `Generate`, `Import`, `Region` to the rest of the system?**
  _140 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `theme.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06477732793522267 - nodes in this community are weakly interconnected._
- **Why does `CudaKernel` connect `CudaKernel` to `cuda_ffi.rs`, `GpuContext`, `CudaContext`?**
  _High betweenness centrality (0.021) - this node is a cross-community bridge._
- **Should `tabs/draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.10588235294117647 - nodes in this community are weakly interconnected._
- **Why does `GpuKernel` connect `GpuContext` to `ClKernel`, `CudaContext`, `CudaKernel`, `gpu_engine.rs`?**
  _High betweenness centrality (0.019) - this node is a cross-community bridge._
- **Should `cuda_ffi.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07653061224489796 - nodes in this community are weakly interconnected._