# Graph Report - forza-painter-fh6-enhanced  (2026-12-20)

## Corpus Check
- 118 files · ~124,024 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 24 file(s) not represented in the graph (top: .toml 9, .ini 7, (none) 4)

## Summary
- 1607 nodes · 3428 edges · 106 communities (83 shown, 23 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 113 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `291686c1`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- theme.rs
- gpu.rs
- src/draw.rs
- tabs/draw.rs
- metrics.rs
- preprocess.rs
- app.rs
- PrimitiveBandit
- GenerateAction
- ClKernel
- ClProgram
- cl_bitfield
- json
- workspace.rs
- lib.rs
- src/text.rs
- Path
- SubjectTool
- Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`)
- geometry.rs
- widgets.rs
- DrawTool
- GpuShape
- README.md
- SubjectAction
- apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill
- Changelog
- fh6_resources.rs
- opencl_ffi.rs
- steps
- Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`)
- src/subject.rs
- update.rs
- NativeDispatcher
- json_io.rs
- ForzaPainterApp
- 003-liquid-glass-ui/tasks.md
- engine/src/main.rs
- draw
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
- region.rs
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- subject.rs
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
- ClProgram
- Implementation Plan: Turbo Quality v5 (`011-turbo-quality-v5`)
- 011-turbo-quality-v5/tasks.md
- text.rs
- forza-painter-engine
- forza-painter-core
- generate.rs
- 007-self-updater/tasks.md
- ProcessMemory
- super
- ActiveTab
- runner.rs
- ShapeType

## God Nodes (most connected - your core abstractions)
1. `Theme` - 85 edges
2. `ForzaPainterApp` - 51 edges
3. `semibold_font()` - 34 edges
4. `draw_controls()` - 33 edges
5. `OpenClApi` - 33 edges
6. `Changelog` - 33 edges
7. `run_single_job()` - 31 edges
8. `draw()` - 28 edges
9. `ImageSlot` - 26 edges
10. `ClContext` - 26 edges

## Surprising Connections (you probably didn't know these)
- `enumerate_devices()` --calls--> `GetProcAddress()`  [INFERRED]
  core/src/gpu.rs → engine/src/opencl_ffi.rs
- `enumerate_devices()` --calls--> `LoadLibraryA()`  [INFERRED]
  core/src/gpu.rs → engine/src/opencl_ffi.rs
- `forza-painter-ui` --depends_on--> `forza-painter-core`  [EXTRACTED]
  ui/Cargo.toml → core/Cargo.toml
- `ensure_engine_exe()` --references--> `AppPaths`  [EXTRACTED]
  ui/src/embedded_assets.rs → core/src/paths.rs
- `ensure_u2netp_model()` --references--> `AppPaths`  [EXTRACTED]
  ui/src/embedded_assets.rs → core/src/paths.rs

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (106 total, 23 thin omitted)

### Community 0 - "theme.rs"
Cohesion: 0.09
Nodes (16): ANIM_FAST, ANIM_MED, base_fonts_include_cjk_fallbacks_when_available(), build_base_fonts(), CARD_PAD, CJK_LOADED, FONT_SEMIBOLD, install_cjk_fonts_once() (+8 more)

### Community 1 - "gpu.rs"
Cohesion: 0.19
Nodes (12): builds_multi_gpu_env_overrides(), device_env_overrides(), enumerate_devices(), find_device(), formats_label_and_classifies_vendor(), GPU_CACHE, GpuDevice, hide_env_value() (+4 more)

### Community 2 - "src/draw.rs"
Cohesion: 0.22
Nodes (8): decode_png_data_url(), DRAW_TMP_SEQ, PNG_PREFIX, PNG_SIG, sanitize_png_filename(), sanitizes_filenames_and_saves_unique_png(), save_drawing_png(), unique_path()

### Community 3 - "tabs/draw.rs"
Cohesion: 0.20
Nodes (3): DrawAction, Call, Log

### Community 4 - "metrics.rs"
Cohesion: 0.38
Nodes (9): compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab(), srgb_to_linear_lut() (+1 more)

### Community 5 - "preprocess.rs"
Cohesion: 0.26
Nodes (11): crop_image_file(), lab_f(), lab_f_inv(), lab_to_rgb(), linear_to_srgb(), luma_band(), luma_band_and_crop_work_without_opencv(), rgb_to_lab() (+3 more)

### Community 6 - "app.rs"
Cohesion: 0.13
Nodes (6): all_tabs_fit_without_horizontal_overflow_across_window_sizes(), raw_input(), read_json_canvas_dims(), SHELL_PAD_X, SHELL_PAD_Y, TOP_BAR_HEIGHT

### Community 7 - "PrimitiveBandit"
Cohesion: 0.42
Nodes (4): bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), PrimitiveBandit, .PRIOR_WEIGHTS

### Community 8 - "GenerateAction"
Cohesion: 0.29
Nodes (8): GenerateAction, AddLocalImages, Call, OpenCropJson, OpenSavePresetModal, OpenSubjectModal, SelectImage, open_image_picker()

### Community 9 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 10 - "ClProgram"
Cohesion: 0.33
Nodes (3): cl_program, ClProgram, info_string()

### Community 11 - "cl_bitfield"
Cohesion: 0.29
Nodes (7): cl_bitfield, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_MEM_COPY_HOST_PTR, CL_MEM_READ_ONLY, CL_MEM_READ_WRITE, CL_MEM_WRITE_ONLY

### Community 12 - "json"
Cohesion: 0.23
Nodes (3): RegionCheckpoint, RegionWorkflowState, tracks_and_restores_region_checkpoints()

### Community 13 - "workspace.rs"
Cohesion: 0.30
Nodes (10): build_image_manifest(), format_bytes(), generates_stable_workspace_ids_and_formats_bytes(), generator_json_output_base(), generator_live_preview_path(), hash8(), image_workspace_id(), read_manifest() (+2 more)

### Community 14 - "lib.rs"
Cohesion: 0.22
Nodes (6): APP_DISPLAY_NAME, APP_VERSION, compares_semver_strings(), is_newer_version(), SemVer, UpdateState

### Community 15 - "src/text.rs"
Cohesion: 0.33
Nodes (10): boundary_mask_center_specs(), classifies_multilingual_scripts_and_masks(), detect_text_scripts(), estimate_text_layers(), is_cjk_char(), is_hangul_char(), is_rtl_char(), MASK_ROLE_BOUNDARY (+2 more)

### Community 17 - "SubjectTool"
Cohesion: 0.29
Nodes (7): SubjectTool, BrushAdd, BrushSub, EllipseAdd, EllipseSub, RectAdd, RectSub

### Community 19 - "geometry.rs"
Cohesion: 0.09
Nodes (37): clamp_byte(), crop_geometry_json_file(), CROP_TMP_SEQ, CropJsonResult, crops_geometry_in_both_modes(), drawable_shape_count(), extract_shapes(), FH6_TEMPLATES (+29 more)

### Community 20 - "widgets.rs"
Cohesion: 0.05
Nodes (109): draw_checkerboard(), snap_rect_to_pixels(), draw(), draw(), draw(), SavePresetModal, SavePresetResult, None (+101 more)

### Community 21 - "DrawTool"
Cohesion: 0.29
Nodes (7): DrawTool, Brush, Ellipse, Eraser, Fill, Line, Rect

### Community 22 - "GpuShape"
Cohesion: 0.21
Nodes (4): adaptive_pad(), build_shape_precomp(), GpuSession<'a>, GpuShape

### Community 23 - "README.md"
Cohesion: 0.17
Nodes (11): Architecture & Native Rust Roadmap, Build Rust Workspace (`engine` + `ui`), Building from Source & Testing, Features, License, Prerequisites, Presets (`config/settings/`), Quick Start (+3 more)

### Community 25 - "SubjectAction"
Cohesion: 0.40
Nodes (5): SubjectAction, None, Redetect, Reset, Save

### Community 27 - "Changelog"
Cohesion: 0.06
Nodes (33): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+25 more)

### Community 32 - "fh6_resources.rs"
Cohesion: 0.29
Nodes (6): classify_preview_style(), formats_type_codes_and_loads_catalog_csv(), load_vinyl_polygons_from_dir(), ShapeCatalog, ShapeCatalogEntry, type_code_to_resource()

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.08
Nodes (36): cl_bool, CL_COMPLETE, CL_CONTEXT_PLATFORM, CL_FALSE, cl_int, CL_SUCCESS, CL_TRUE, cl_ulong (+28 more)

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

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
Cohesion: 0.15
Nodes (3): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json()

### Community 55 - "ForzaPainterApp"
Cohesion: 0.06
Nodes (35): ForzaPainterApp, PendingRpc, AsyncImageDecoder, CacheKey, decode_data_url(), decode_to_color_image(), DecodedImage, DecodeJob (+27 more)

### Community 63 - "engine/src/main.rs"
Cohesion: 0.10
Nodes (19): save_preview_rgba_png(), save_geometry_atomic(), BatchJob, BatchManifest, checkpoint_worker_saves_fifo_and_surfaces_errors(), CheckpointQueue, CheckpointWorker, default_output_prefix() (+11 more)

### Community 64 - "draw"
Cohesion: 0.21
Nodes (3): draw(), draw_canvas(), DrawState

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
Cohesion: 0.16
Nodes (19): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), ellipse_and_sheared_bboxes_clamp_to_image_bounds(), EVAL_WG_SIZE, gpu_shape_to_record(), MAX_CANDIDATES_PER_STEP, MAX_HC_MUTANTS_PER_SEED (+11 more)

### Community 73 - "cl_uint"
Cohesion: 0.12
Nodes (16): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+8 more)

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
Nodes (8): Core Principles, Development Workflow, Forza Painter FH6 Constitution, I. Single Native GPU Engine & FH6 Compatibility, II. Windows-Only Native Rust Direction (`egui` / `eframe`), III. Objective Benchmarks & Gated Progression, IV. Test-First & Contract Verification, V. Standalone Portability & TDR Safety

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

### Community 103 - "region.rs"
Cohesion: 0.27
Nodes (8): SettingProfile, draw(), draw_canvas(), RegionAction, Call, RegionCheckpoint, RegionState, triangulate()

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 109 - "subject.rs"
Cohesion: 0.23
Nodes (5): draw(), load_mask_and_error_transitions(), mask_to_overlay_color(), open_for_image_is_safe_before_mask_loads(), SubjectModal

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 115 - "crop.rs"
Cohesion: 0.06
Nodes (37): AspectLock, Free, Ratio3x2, Ratio4x3, Square, Wide16x9, CropAction, ApplyImage (+29 more)

### Community 116 - "json_renderer.rs"
Cohesion: 0.06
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
Cohesion: 0.28
Nodes (4): ImportState, JsonEntry, SHELL_GAP, SPLIT_GAP

### Community 137 - "c_void"
Cohesion: 0.52
Nodes (4): GetProcAddress(), load_opt_sym(), load_sym(), LoadLibraryA()

### Community 139 - "ClProgram"
Cohesion: 0.16
Nodes (5): GpuEngine, GpuSession, PendingPreview, StagingSlot, StagingSlot<'a, T>

### Community 144 - "text.rs"
Cohesion: 0.20
Nodes (10): draw(), draw_preview(), FontEntry, humanize_id(), script_label(), TextAction, Call, SendToImport (+2 more)

### Community 150 - "generate.rs"
Cohesion: 0.16
Nodes (8): CustomParams, draw(), GenerateState, GpuDevice, ImageEntry, SubjectDetailMode, Auto, Manual

### Community 158 - "ProcessMemory"
Cohesion: 0.15
Nodes (10): all_profiles(), COMMON_SCAN_REGIONS, find_signature(), GameProfile, get_profile(), KNOWN_LIVERY_SIGNATURE, ProcessMemory, PROFILE_FH5 (+2 more)

### Community 159 - "super"
Cohesion: 0.29
Nodes (8): adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch(), selects_non_overlapping_within_threshold()

### Community 171 - "ActiveTab"
Cohesion: 0.25
Nodes (8): ActiveTab, Draw, Export, Generate, Import, Region, Text, Tutorial

### Community 191 - "runner.rs"
Cohesion: 0.18
Nodes (12): format_eta_clock(), format_progress_with_eta(), format_remaining(), parse_progress_counts(), parse_progress_line(), parses_progress_stdout_line(), RunnerEvent, Finished (+4 more)

## Knowledge Gaps
- **113 isolated node(s):** `forza-painter-core`, `Rectangle`, `RotatedRectangle`, `RotatedTriangle`, `RotatedEllipse` (+108 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 528 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **23 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ForzaPainterApp` connect `ForzaPainterApp` to `theme.rs`, `app.rs`, `widgets.rs`, `update.rs`, `NativeDispatcher`, `draw`, `region.rs`, `subject.rs`, `crop.rs`, `json_renderer.rs`, `import.rs`, `text.rs`, `generate.rs`, `ActiveTab`?**
  _High betweenness centrality (0.056) - this node is a cross-community bridge._
- **Are the 24 inferred relationships involving `semibold_font()` (e.g. with `.draw_footer()` and `.draw_top_bar()`) actually correct?**
  _`semibold_font()` has 24 INFERRED edges - model-reasoned connections that need verification._
- **What connects `forza-painter-core`, `Rectangle`, `RotatedRectangle` to the rest of the system?**
  _113 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `theme.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0873015873015873 - nodes in this community are weakly interconnected._
- **Why does `Theme` connect `widgets.rs` to `theme.rs`, `tabs/draw.rs`, `app.rs`, `Stroke`, `apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill`, `update.rs`, `ForzaPainterApp`, `draw`, `region.rs`, `json_renderer.rs`, `import.rs`, `text.rs`, `generate.rs`?**
  _High betweenness centrality (0.035) - this node is a cross-community bridge._
- **Should `app.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.13333333333333333 - nodes in this community are weakly interconnected._
- **Why does `NativeDispatcher` connect `NativeDispatcher` to `app.rs`, `ForzaPainterApp`?**
  _High betweenness centrality (0.027) - this node is a cross-community bridge._