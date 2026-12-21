# Graph Report - decal-lab  (2026-12-21)

## Corpus Check
- 118 files · ~129,954 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 24 file(s) not represented in the graph (top: .toml 9, .ini 7, (none) 4)

## Summary
- 1640 nodes · 3493 edges · 111 communities (86 shown, 25 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 114 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `53f1ffc8`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- theme.rs
- gpu.rs
- DecalLabApp
- .draw_footer
- metrics.rs
- preprocess.rs
- tabs/region.rs
- tabs/draw.rs
- ImageSlot
- ClKernel
- src/text.rs
- cl_bitfield
- json
- workspace.rs
- updater.rs
- image_util.rs
- Path
- src/draw.rs
- Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`)
- geometry.rs
- Ui
- primary_button
- GpuShape
- README.md
- app.rs
- compute_split_layout
- QueueRowAction
- Changelog
- .new
- CropModal
- DragHandle
- decal-lab-core
- fh6_resources.rs
- decal-lab-engine
- ClProgram
- AspectLock
- ui/src/main.rs
- opencl_ffi.rs
- CropAction
- PendingPreview
- steps
- CropBanner
- CropKind
- Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`)
- src/subject.rs
- update.rs
- NativeDispatcher
- json_io.rs
- 003-liquid-glass-ui/tasks.md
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
- super
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- modals/subject.rs
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- crop.rs
- json_renderer.rs
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- prefs.rs
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- cli.rs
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
- ActiveTab
- ShapeType

## God Nodes (most connected - your core abstractions)
1. `Theme` - 86 edges
2. `DecalLabApp` - 51 edges
3. `draw_controls()` - 34 edges
4. `semibold_font()` - 34 edges
5. `run_single_job()` - 33 edges
6. `OpenClApi` - 33 edges
7. `draw()` - 28 edges
8. `ImageSlot` - 26 edges
9. `ClContext` - 26 edges
10. `draw()` - 24 edges

## Surprising Connections (you probably didn't know these)
- `enumerate_devices()` --calls--> `GetProcAddress()`  [INFERRED]
  core/src/gpu.rs → engine/src/opencl_ffi.rs
- `enumerate_devices()` --calls--> `LoadLibraryA()`  [INFERRED]
  core/src/gpu.rs → engine/src/opencl_ffi.rs
- `ensure_engine_exe()` --references--> `AppPaths`  [EXTRACTED]
  ui/src/embedded_assets.rs → core/src/paths.rs
- `ensure_u2netp_model()` --references--> `AppPaths`  [EXTRACTED]
  ui/src/embedded_assets.rs → core/src/paths.rs
- `run_single_job()` --calls--> `effective_batch_limit()`  [INFERRED]
  engine/src/main.rs → engine/src/batch_select.rs

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (111 total, 25 thin omitted)

### Community 0 - "theme.rs"
Cohesion: 0.07
Nodes (20): ANIM_FAST, ANIM_MED, apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill(), base_fonts_include_cjk_fallbacks_when_available(), build_base_fonts(), CARD_PAD, CJK_LOADED, FONT_SEMIBOLD (+12 more)

### Community 1 - "gpu.rs"
Cohesion: 0.19
Nodes (12): builds_multi_gpu_env_overrides(), device_env_overrides(), enumerate_devices(), find_device(), formats_label_and_classifies_vendor(), GPU_CACHE, GpuDevice, hide_env_value() (+4 more)

### Community 4 - "metrics.rs"
Cohesion: 0.33
Nodes (10): JobResult, compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab() (+2 more)

### Community 5 - "preprocess.rs"
Cohesion: 0.26
Nodes (11): crop_image_file(), lab_f(), lab_f_inv(), lab_to_rgb(), linear_to_srgb(), luma_band(), luma_band_and_crop_work_without_opencv(), rgb_to_lab() (+3 more)

### Community 6 - "tabs/region.rs"
Cohesion: 0.18
Nodes (9): SettingProfile, draw(), draw_canvas(), RegionAction, Call, RegionCheckpoint, RegionState, triangulate() (+1 more)

### Community 7 - "tabs/draw.rs"
Cohesion: 0.13
Nodes (14): draw(), draw_canvas(), draw_controls(), DrawAction, Call, Log, DrawState, DrawTool (+6 more)

### Community 8 - "ImageSlot"
Cohesion: 0.11
Nodes (17): PendingRpc, AsyncImageDecoder, CacheKey, DecodedImage, DecodeOutcome, FallbackJsonRpc, ImageSlot, CropJsonPreview (+9 more)

### Community 9 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 10 - "src/text.rs"
Cohesion: 0.33
Nodes (10): boundary_mask_center_specs(), classifies_multilingual_scripts_and_masks(), detect_text_scripts(), estimate_text_layers(), is_cjk_char(), is_hangul_char(), is_rtl_char(), MASK_ROLE_BOUNDARY (+2 more)

### Community 11 - "cl_bitfield"
Cohesion: 0.29
Nodes (7): cl_bitfield, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_MEM_COPY_HOST_PTR, CL_MEM_READ_ONLY, CL_MEM_READ_WRITE, CL_MEM_WRITE_ONLY

### Community 12 - "json"
Cohesion: 0.23
Nodes (3): RegionCheckpoint, RegionWorkflowState, tracks_and_restores_region_checkpoints()

### Community 13 - "workspace.rs"
Cohesion: 0.30
Nodes (10): build_image_manifest(), format_bytes(), generates_stable_workspace_ids_and_formats_bytes(), generator_json_output_base(), generator_live_preview_path(), hash8(), image_workspace_id(), read_manifest() (+2 more)

### Community 14 - "updater.rs"
Cohesion: 0.06
Nodes (37): format_eta_clock(), format_progress_with_eta(), format_remaining(), parse_progress_counts(), parse_progress_line(), parses_progress_stdout_line(), RunnerCommand, Pause (+29 more)

### Community 15 - "image_util.rs"
Cohesion: 0.13
Nodes (9): DecodeJob, DecodeSource, DataUrl, Path, VinylJsonFile, VinylJsonParsed, draw_checkerboard_circle(), encode_rgba_png_data_url() (+1 more)

### Community 17 - "src/draw.rs"
Cohesion: 0.22
Nodes (8): decode_png_data_url(), DRAW_TMP_SEQ, PNG_PREFIX, PNG_SIG, sanitize_png_filename(), sanitizes_filenames_and_saves_unique_png(), save_drawing_png(), unique_path()

### Community 19 - "geometry.rs"
Cohesion: 0.09
Nodes (37): clamp_byte(), crop_geometry_json_file(), CROP_TMP_SEQ, CropJsonResult, crops_geometry_in_both_modes(), drawable_shape_count(), extract_shapes(), FH6_TEMPLATES (+29 more)

### Community 20 - "Ui"
Cohesion: 0.14
Nodes (45): draw(), draw(), draw(), lerp_color(), semibold_font(), Theme, badge_pill(), bounded_right_card() (+37 more)

### Community 21 - "primary_button"
Cohesion: 0.19
Nodes (13): draw_checkerboard(), snap_rect_to_pixels(), draw(), draw_controls(), draw_preview(), ExportAction, AddToImport, Call (+5 more)

### Community 22 - "GpuShape"
Cohesion: 0.17
Nodes (4): build_shape_precomp(), GpuSession<'a>, GpuShape, StagingSlot<'a, T>

### Community 23 - "README.md"
Cohesion: 0.15
Nodes (12): Architecture, Build, Building from Source, Credits, Features, License, Prerequisites, Presets (`config/settings/`) (+4 more)

### Community 24 - "app.rs"
Cohesion: 0.07
Nodes (17): all_tabs_fit_without_horizontal_overflow_across_window_sizes(), raw_input(), read_json_canvas_dims(), draw(), SavePresetModal, SavePresetResult, None, Save (+9 more)

### Community 25 - "compute_split_layout"
Cohesion: 0.18
Nodes (12): compute_split_layout(), compute_split_layout_stacks_below_breakpoint_without_overflow(), responsive_split_is_one_third_two_thirds_on_wide_screens(), responsive_split_never_overflows_at_any_width(), responsive_split_protects_left_controls_on_medium_windows(), responsive_split_transitions_smoothly_without_jumps(), responsive_split_widths(), should_stack_columns() (+4 more)

### Community 26 - "QueueRowAction"
Cohesion: 0.33
Nodes (6): QueueRowAction, Crop, DoubleClick, None, Remove, Select

### Community 27 - "Changelog"
Cohesion: 0.06
Nodes (33): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+25 more)

### Community 28 - ".new"
Cohesion: 0.25
Nodes (4): decode_to_color_image(), Ready, load_texture_from_bytes(), load_texture_from_path()

### Community 30 - "DragHandle"
Cohesion: 0.18
Nodes (11): DragHandle, B, BL, BR, L, Move, New, R (+3 more)

### Community 32 - "fh6_resources.rs"
Cohesion: 0.26
Nodes (6): classify_preview_style(), formats_type_codes_and_loads_catalog_csv(), load_vinyl_polygons_from_dir(), ShapeCatalog, ShapeCatalogEntry, type_code_to_resource()

### Community 34 - "ClProgram"
Cohesion: 0.33
Nodes (3): cl_program, ClProgram, info_string()

### Community 35 - "AspectLock"
Cohesion: 0.33
Nodes (6): AspectLock, Free, Ratio3x2, Ratio4x3, Square, Wide16x9

### Community 36 - "ui/src/main.rs"
Cohesion: 0.50
Nodes (3): APP_ICON_PNG, load_app_icon(), main()

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.08
Nodes (36): cl_bool, CL_COMPLETE, CL_CONTEXT_PLATFORM, CL_FALSE, cl_int, CL_SUCCESS, CL_TRUE, cl_ulong (+28 more)

### Community 38 - "CropAction"
Cohesion: 0.40
Nodes (5): CropAction, ApplyImage, ApplyJson, None, OpenInImport

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

### Community 41 - "CropBanner"
Cohesion: 0.67
Nodes (3): CropBanner, Error, OkJson

### Community 42 - "CropKind"
Cohesion: 0.67
Nodes (3): CropKind, Image, Json

### Community 48 - "src/subject.rs"
Cohesion: 0.07
Nodes (39): AUTO_BG_MAX, AUTO_BG_MIN, auto_subject_detail_matches_python_formula(), AUTO_SUBJECT_MAX, AUTO_SUBJECT_MIN, box_blur_f32(), CachedPlan, clamp() (+31 more)

### Community 51 - "update.rs"
Cohesion: 0.14
Nodes (18): is_horizontal_rule(), MdSpan, Bold, Code, Italic, Link, Text, parse_inline_markdown() (+10 more)

### Community 52 - "NativeDispatcher"
Cohesion: 0.05
Nodes (32): APP_DATA_DIR_NAME, AppPaths, find_dev_root(), is_dev_checkout(), PORTABLE_FLAG_NAME, resolves_data_dir_override(), resolves_dev_checkout(), resolves_portable_mode() (+24 more)

### Community 53 - "json_io.rs"
Cohesion: 0.12
Nodes (8): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic(), ShapeRecord, checkpoint_worker_saves_fifo_and_surfaces_errors(), CheckpointQueue, CheckpointWorker

### Community 63 - "engine/src/main.rs"
Cohesion: 0.10
Nodes (19): save_preview_rgba_png(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), BatchJob, BatchManifest, default_output_prefix(), evaluate_and_verify_wave(), flush_stdout() (+11 more)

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
Cohesion: 0.13
Nodes (21): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), ellipse_and_sheared_bboxes_clamp_to_image_bounds(), EVAL_WG_SIZE, gpu_shape_to_record(), GpuEngine, GpuSession (+13 more)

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

### Community 99 - "super"
Cohesion: 0.27
Nodes (4): GeneratorSettings, parse_bool(), parses_all_ini_keys(), parses_subject_focus_ini_keys_and_clamps()

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 109 - "modals/subject.rs"
Cohesion: 0.12
Nodes (17): draw(), load_mask_and_error_transitions(), mask_to_overlay_color(), open_for_image_is_safe_before_mask_loads(), SubjectAction, None, Redetect, Reset (+9 more)

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 115 - "crop.rs"
Cohesion: 0.21
Nodes (8): cursor_for_handle(), estimate_vector_layers(), estimate_vector_layers_distinguishes_mask_edge_and_inside_only(), hit_test_covers_corners_edges_move_and_new(), hit_test_handle(), recommend_template(), recommend_template_matches_html_thresholds(), STANDARD_TEMPLATES

### Community 116 - "json_renderer.rs"
Cohesion: 0.07
Nodes (43): arc_segments(), build_vinyl_vector_mesh(), ellipse_uses_fh6_minus_90_angle_and_swapped_axes(), FH6_TYPE_CODE_BASE, is_typecode_payload(), map_uv_to_screen(), paint_vinyl_vector(), parse_color() (+35 more)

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

### Community 127 - "cli.rs"
Cohesion: 0.46
Nodes (7): clamps_batch_k_and_rejects_non_finite_importance_ratio(), CliArgs, parse_args(), parses_and_clamps_subject_focus_flags(), parses_go_compatible_flags(), parses_metrics_and_batch_manifest_without_positional_image(), print_usage()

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
Cohesion: 0.52
Nodes (4): GetProcAddress(), load_opt_sym(), load_sym(), LoadLibraryA()

### Community 144 - "text.rs"
Cohesion: 0.16
Nodes (17): draw_controls(), draw(), draw_controls(), draw_preview(), FontEntry, humanize_id(), script_label(), TextAction (+9 more)

### Community 150 - "generate.rs"
Cohesion: 0.13
Nodes (21): CustomParams, draw(), draw_controls(), draw_preview(), GenerateAction, AddLocalImages, Call, OpenCropImage (+13 more)

### Community 158 - "ProcessMemory"
Cohesion: 0.15
Nodes (10): all_profiles(), COMMON_SCAN_REGIONS, find_signature(), GameProfile, get_profile(), KNOWN_LIVERY_SIGNATURE, ProcessMemory, PROFILE_FH5 (+2 more)

### Community 159 - "super"
Cohesion: 0.26
Nodes (9): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch() (+1 more)

### Community 171 - "ActiveTab"
Cohesion: 0.25
Nodes (8): ActiveTab, Draw, Export, Generate, Import, Region, Text, Tutorial

## Knowledge Gaps
- **118 isolated node(s):** `Pause`, `Resume`, `Stop`, `Progress`, `Paused` (+113 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 539 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **25 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Theme` connect `Ui` to `theme.rs`, `DecalLabApp`, `.draw_footer`, `tabs/region.rs`, `tabs/draw.rs`, `primary_button`, `app.rs`, `update.rs`, `json_renderer.rs`, `import.rs`, `text.rs`, `generate.rs`?**
  _High betweenness centrality (0.029) - this node is a cross-community bridge._
- **Are the 24 inferred relationships involving `semibold_font()` (e.g. with `.draw_footer()` and `.draw_top_bar()`) actually correct?**
  _`semibold_font()` has 24 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Pause`, `Resume`, `Stop` to the rest of the system?**
  _118 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `theme.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06984126984126984 - nodes in this community are weakly interconnected._
- **Why does `DecalLabApp` connect `DecalLabApp` to `.draw_footer`, `tabs/region.rs`, `tabs/draw.rs`, `ImageSlot`, `Ui`, `primary_button`, `app.rs`, `.new`, `CropModal`, `ui/src/main.rs`, `update.rs`, `NativeDispatcher`, `modals/subject.rs`, `json_renderer.rs`, `import.rs`, `text.rs`, `generate.rs`, `ActiveTab`?**
  _High betweenness centrality (0.027) - this node is a cross-community bridge._
- **Should `tabs/draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.1319073083778966 - nodes in this community are weakly interconnected._
- **Should `ImageSlot` be split into smaller, more focused modules?**
  _Cohesion score 0.11396011396011396 - nodes in this community are weakly interconnected._