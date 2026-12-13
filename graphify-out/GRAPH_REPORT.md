# Graph Report - forza-painter-fh6-main  (2026-12-13)

## Corpus Check
- 192 files · ~247,889 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1439 file(s) not represented in the graph (top: (none) 1404, .ini 15, .toml 9)
- WARNING: 1439 of 3040 files seen (47%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 2842 nodes · 7236 edges · 134 communities (106 shown, 28 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 453 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `8cb903c9`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TextTab
- compute_window_geometry
- generator_backend.py
- stroke_trace.py
- SelectionController
- char_libraries.py
- fh6_shape_catalog.py
- pixel_art_geometry.py
- fh6_probe.py
- RegionTab
- subject_mask.py
- make_device
- run
- tr
- GenerateTab
- load_ui_preferences
- app.py
- json
- TextVinylMixin
- asset_workspace.py
- main.py
- fh6_typecode_import.py
- GpuShape
- README.md
- cli.py
- .init
- DrawTab
- SubjectModal
- crop_tools.py
- curved_trace.py
- prepare_generation_copies
- Path
- test_draw_export.py
- Changelog
- workflow.py
- CropModal
- .install_update
- opencl_ffi.rs
- struct
- ImportTab
- steps
- fh6_typecode_probe.py
- FH6 Layer Dump/Restore Development Notes
- fh6_layer_dump_restore.py
- benchmark_probes.py
- callApi
- shared_color_palette.py
- pathlib
- .start_import
- dataclasses
- Any
- normalize_text_shape_mode
- test_new_primitives.py
- geometry.py
- markdown_sections.py
- TestEngineScopedPresets
- self_updater.py
- LiquidGlassController
- main.rs
- luma_band
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- ExportMixin
- InGamePreviewModal
- gpu_engine.rs
- metrics.rs
- image_io.rs
- ClKernel
- TestTurboBinaryContracts
- Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project
- Feature Specification: [FEATURE NAME]
- Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)
- Core Principles
- Benchmark Report: `006-turbo-extreme-speed` (v0.3)
- Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)
- Core Principles
- Implementation Plan: [FEATURE]
- image_io.rs
- geometry_json.py
- Tasks: Native GPU Engine (`forza-painter-turbo.exe`)
- Implementation Plan: Dynamic Shape Selection
- controller.py
- load_sym
- Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Tasks: 004-dynamic-shape-selection
- [CHECKLIST TYPE] Checklist: [FEATURE NAME]
- cl_bool
- Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)
- forza-painter-turbo
- Implementation Plan: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Building from Source & Development
- Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades
- Core Workflows
- fonts.py
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- find_font_for_text
- compute_auto_subject_detail
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- json_io.rs
- mask_from_canvas_shapes
- test_app_paths.py
- cl_uint
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- _attach_drag_drop
- build_generator_env
- modify_ini
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- TestBackendEngineResolution
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- ctypes
- canonicalize_generator_json_outputs
- .create_best_gpu
- cl_bitfield
- cli.rs
- build_typecode_payload_from_mask
- Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)
- 010-turbo-subject-focus/tasks.md
- mandarin_chars.py
- PrimitiveBandit
- ClProgram
- StateManager

## God Nodes (most connected - your core abstractions)
1. `LiquidGlassController` - 130 edges
2. `callApi()` - 62 edges
3. `tr()` - 58 edges
4. `DrawTab` - 41 edges
5. `GenerateTab` - 40 edges
6. `StateManager` - 38 edges
7. `load_ui_preferences()` - 38 edges
8. `InGamePreviewModal` - 35 edges
9. `prepare_generation_copies()` - 33 edges
10. `TextVinylMixin` - 32 edges

## Surprising Connections (you probably didn't know these)
- `Technical Design` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/controller.py
- `Tasks: Liquid Glass UI` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/tasks.md → src/ui_bridge/controller.py
- `Technical Design` --references--> `RegionPaintMixin`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/region_mixin.py
- `Overview` --references--> `InGamePreviewModal`  [INFERRED]
  specs/009-ui-studio-tools/spec.md → src/webui/js/ingame_preview.js
- `Technical Design` --references--> `TextVinylMixin`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/text_mixin.py

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (134 total, 28 thin omitted)

### Community 1 - "compute_window_geometry"
Cohesion: 0.14
Nodes (11): _adaptive_min_size(), _clamp(), compute_window_geometry(), _extract_frame_rect(), get_logical_work_areas(), _parse_int(), _win32_primary_work_area(), WindowGeometry (+3 more)

### Community 2 - "generator_backend.py"
Cohesion: 0.11
Nodes (24): best_geometry_jsons(), build_generator_command(), generated_preview_files(), generator_output_base(), generator_output_dir(), generator_preview_path(), geometry_shape_count(), _get_preprocess_mode() (+16 more)

### Community 3 - "stroke_trace.py"
Cohesion: 0.07
Nodes (49): _angle_diff(), _bar_max_width(), _bar_run_coverage(), build_stroke_typecode_shapes(), _clamp_bar_thickness(), _column_has_pixel(), _component_bounds(), _connected_components() (+41 more)

### Community 4 - "SelectionController"
Cohesion: 0.12
Nodes (8): FakeProc, _make_image(), _patch_out_dir(), run_generation(), SelectionController, StoppingProc, TestGenerationSuccessSelection, TestImportListSelection

### Community 5 - "char_libraries.py"
Cohesion: 0.09
Nodes (25): _chars_in_ranges(), filter_library(), filtered_char_count(), hangul_library(), hanzi_library(), hiragana_library(), _is_kana_char(), _is_kanji_char() (+17 more)

### Community 6 - "fh6_shape_catalog.py"
Cohesion: 0.05
Nodes (47): _candidate_catalog_paths(), catalog_csv_path(), _classify_preview_style(), get_primitive_type_code(), get_square_type_code(), is_known_type_code(), known_type_codes(), load_catalog() (+39 more)

### Community 7 - "pixel_art_geometry.py"
Cohesion: 0.09
Nodes (41): _analyze_payload_shapes(), analyze_pixel_art(), analyze_pixel_art_json(), build_typecode_json_from_grid(), build_typecode_json_from_path(), build_typecode_payload(), _clamp_byte(), _color_key() (+33 more)

### Community 8 - "fh6_probe.py"
Cohesion: 0.13
Nodes (52): auto_locate_count_table(), collect_count_addresses(), collect_memory_transition_matches(), compare_count_snapshot(), compare_memory_snapshot(), default_transition_candidates_path(), find_best_table_near_count(), find_best_table_near_count_fast() (+44 more)

### Community 10 - "subject_mask.py"
Cohesion: 0.17
Nodes (24): _apply_alpha_and_feather(), _build_mask_payload(), _build_overlay_data_url(), _compute_coverage(), detect_subject_mask(), _detect_subject_mask_cv(), _detect_subject_mask_onnx(), _encode_gray_png_data_url() (+16 more)

### Community 11 - "make_device"
Cohesion: 0.08
Nodes (16): device_env_overrides(), _device_number(), _enumerate_devices(), find_device(), find_device_by_label(), GpuDevice, _info_text(), list_gpu_devices() (+8 more)

### Community 12 - "run"
Cohesion: 0.11
Nodes (5): FakeController, run(), TestIncompleteResults, TestOutcomeAggregation, TestWorkerExceptions

### Community 13 - "tr"
Cohesion: 0.16
Nodes (8): tr(), _is_generation_stopped(), _worker(), _handle_line(), _reader(), _job_runner(), _worker(), _run_import_guarded()

### Community 15 - "load_ui_preferences"
Cohesion: 0.08
Nodes (14): _merged_translations(), launch_liquid_glass_ui(), _on_closing(), _save_window_geometry(), _default_preferences(), load_ui_preferences(), _sanitize_opt_int(), save_ui_preferences() (+6 more)

### Community 16 - "app.py"
Cohesion: 0.08
Nodes (37): draw_preview_ellipse_pillow(), extract_changelog_section(), _fallback_typecode_polygons(), game_processes(), image_to_photo(), is_text_vinyl_typecode_json(), is_typecode_json(), is_typecode_payload() (+29 more)

### Community 17 - "json"
Cohesion: 0.11
Nodes (20): _apply_preprocess(), _make_shape_alpha_f32(), _build_bench_ini(), compute_quality_metrics(), generate_benchmark_images(), main(), make_logo_image(), make_scene_image() (+12 more)

### Community 18 - "TextVinylMixin"
Cohesion: 0.15
Nodes (7): text_vinyl_workspace(), _serialize_color(), _serialize_font(), TextVinylMixin, _worker(), _worker(), _worker()

### Community 19 - "asset_workspace.py"
Cohesion: 0.15
Nodes (25): clear_all_filter_previews(), clear_all_tier1(), clear_all_tier2(), _clear_directory(), clear_legacy_ephemeral(), clear_legacy_session_cache(), _clear_tree(), clear_workspace_tier1() (+17 more)

### Community 20 - "main.py"
Cohesion: 0.18
Nodes (16): GameProfile, get_profile(), iter_profiles(), calculate_CLivery(), diagnose_livery(), draw_memory_shape(), find_livery_signature(), get_pid() (+8 more)

### Community 21 - "fh6_typecode_import.py"
Cohesion: 0.12
Nodes (35): normalize_typecode_name(), parse_preview_int(), shape_has_typecode_marker(), typecode_preview_type_code(), typecode_preview_word(), clamp_color(), close_handle(), decode() (+27 more)

### Community 22 - "GpuShape"
Cohesion: 0.15
Nodes (14): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch() (+6 more)

### Community 23 - "README.md"
Cohesion: 0.18
Nodes (9): Custom Settings & Engine Controls, Important Rules & Runtime Files, Performance Benchmarks (NVIDIA GeForce RTX 4080 SUPER), Preview, Quick Start, Resources, Credits & License, Troubleshooting, Turbo Presets (`config/settings/turbo/`) (+1 more)

### Community 24 - "cli.py"
Cohesion: 0.20
Nodes (14): main(), parse_color(), discover_cjk_fonts(), resolve_font_path(), contains_cjk(), estimate_layer_count(), is_text_typecode_payload(), template_hint_for_shape_mode() (+6 more)

### Community 27 - "SubjectModal"
Cohesion: 0.22
Nodes (4): Architecture & Contracts, Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`), loadImageElement(), SubjectModal

### Community 28 - "crop_tools.py"
Cohesion: 0.06
Nodes (41): Architecture, Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), _build_live_fh6_boundary_masks(), _clamp_crop_rect(), crop_geometry_json_file(), crop_image_file(), _crop_typecode_payload(), _process_shape() (+33 more)

### Community 29 - "curved_trace.py"
Cohesion: 0.12
Nodes (19): build_curved_typecode_shapes(), count_curved_shapes_from_mask(), _decompose_grid_rectangles(), extra_shape_type_codes(), find_convex_corners(), _grid_get(), _make_shape(), _mask_to_grid() (+11 more)

### Community 30 - "prepare_generation_copies"
Cohesion: 0.13
Nodes (11): final_output_json(), generated_jsons(), prepare_generation_copies(), dirs(), TestConcurrentCopyAllocation, run(), run(), TestExactJsonOwnership (+3 more)

### Community 31 - "Path"
Cohesion: 0.13
Nodes (23): filter_preview_path(), folder_size_bytes(), generated_run_folder_label(), generator_json_output_base(), generator_live_preview_path(), _hash8(), image_workspace(), image_workspace_id() (+15 more)

### Community 32 - "test_draw_export.py"
Cohesion: 0.09
Nodes (9): decode_png_data_url(), DrawMixin, _sanitize_png_filename(), _unique_path(), _DummyController, _sample_png_data_url(), test_decode_png_data_url_validation(), test_save_drawing_png_and_queue_integration() (+1 more)

### Community 33 - "Changelog"
Cohesion: 0.08
Nodes (26): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+18 more)

### Community 34 - "workflow.py"
Cohesion: 0.08
Nodes (22): v2.0.3 / 2026-12-13, add_colorbar(), build_accumulator(), generate_standalone_heatmap(), main(), render_comparison(), render_heatmap_image(), render_overlay() (+14 more)

### Community 36 - ".install_update"
Cohesion: 0.13
Nodes (6): Tasks: `007-self-updater`, _worker(), _on_status(), _worker(), _serialize_device(), test_controller_check_updates_force_and_busy_guard()

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.10
Nodes (30): CL_CONTEXT_PLATFORM, cl_event, cl_int, CL_SUCCESS, cl_ulong, FnBuildProgram, FnCreateBuffer, FnCreateCommandQueue (+22 more)

### Community 38 - "struct"
Cohesion: 0.21
Nodes (19): close_handle(), content_hash(), decode_layer(), finite(), hx(), layer_fingerprint_item(), log(), main() (+11 more)

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

### Community 41 - "fh6_typecode_probe.py"
Cohesion: 0.21
Nodes (16): build_contains(), close_handle(), find_pid(), finite(), hx(), is_rw(), iter_regions(), layer_summary() (+8 more)

### Community 42 - "FH6 Layer Dump/Restore Development Notes"
Cohesion: 0.11
Nodes (16): Commands, Current Status, FH6 Layer Dump/Restore Development Notes, Known Stable Fields, Main App Boundary, Next Research Steps, Shape Findings, Unsafe Or Failed Approaches (+8 more)

### Community 43 - "fh6_layer_dump_restore.py"
Cohesion: 0.31
Nodes (17): build_parser(), compare_dumps(), copy_shape_from_layer(), export_dump(), fh6_modules(), find_pid(), iter_layer_pointers(), load_dump_blobs() (+9 more)

### Community 44 - "benchmark_probes.py"
Cohesion: 0.16
Nodes (8): benchmark_texts_for_script(), japanese_benchmark_examples(), JapaneseBenchmarkExample, primary_benchmark_text(), random_benchmark_text(), test_benchmark_texts_for_script(), test_random_benchmark_text_japanese(), test_random_benchmark_text_latin_pool()

### Community 45 - "callApi"
Cohesion: 0.18
Nodes (12): callApi(), listeners, onEvent(), waitForApi(), HANDLES, recommendTemplate(), STANDARD_TEMPLATES, QUICK_SWATCHES (+4 more)

### Community 46 - "shared_color_palette.py"
Cohesion: 0.17
Nodes (7): _clamp_channel(), get_last_color(), load_saved_colors(), _normalize_entry(), save_palette(), _serialize_rgba(), SharedColorPalette

### Community 47 - "pathlib"
Cohesion: 0.18
Nodes (10): drop_duplicate_image_names(), image_name_key(), is_duplicate_image_name(), PreprocessError, test_bmp_duplicates_are_rejected_like_other_supported_images(), test_different_extension_is_allowed(), test_drop_keeps_first_occurrence_and_unsupported_files(), test_extension_case_is_normalized() (+2 more)

### Community 49 - "dataclasses"
Cohesion: 0.06
Nodes (21): average_rgb(), ColorFormats, describe_color(), hex_to_rgb(), rgb_to_forza_hsb(), rgb_to_hex(), rgb_to_hsb(), rgb_to_hsl() (+13 more)

### Community 51 - "normalize_text_shape_mode"
Cohesion: 0.32
Nodes (7): coerce_text_shape_mode_for_ui(), _fh6_type_code_for_shape_mode(), normalize_text_shape_mode(), _rect_to_typecode_shape(), _typecode_rotation_for_rect(), test_normalize_strokes_mode(), test_coerce_text_shape_mode_for_ui_maps_hidden_modes()

### Community 52 - "test_new_primitives.py"
Cohesion: 0.14
Nodes (11): drawable_shape_count(), render_preview_high_quality(), TestDrawableShapeCount, _drawable_count_payload(), _psnr(), _render_fh6_mesh(), test_gate1_pixel_parity_all_v4_primitives_and_skew(), test_gate1_pixel_parity_triangle_and_half_circle() (+3 more)

### Community 53 - "geometry.py"
Cohesion: 0.14
Nodes (24): find_cjk_font(), build_geometry_from_mask(), build_geometry_from_text(), build_geometry_from_text_image(), build_typecode_from_text(), build_typecode_from_text_image(), build_typecode_from_text_with_options(), estimate_traced_text_layers() (+16 more)

### Community 54 - "markdown_sections.py"
Cohesion: 0.17
Nodes (8): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector()

### Community 56 - "self_updater.py"
Cohesion: 0.05
Nodes (40): Architecture Overview, Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`), load_vinyl_polygons(), _open_vinyl_zip(), _read_vinyl_payload(), resource_path_for_type_code(), type_code_to_resource(), vinyl_resource_roots() (+32 more)

### Community 59 - "LiquidGlassController"
Cohesion: 0.09
Nodes (6): Tasks: Liquid Glass UI, _app_helpers(), LiquidGlassController, _drain(), test_ingame_preview_data_includes_triangle_and_half_circle(), TestLiquidGlassController

### Community 63 - "main.rs"
Cohesion: 0.11
Nodes (12): save_preview_rgba_png(), BatchJob, BatchManifest, default_output_prefix(), flush_stdout(), main(), PreviewSlot, PreviewWorker (+4 more)

### Community 64 - "luma_band"
Cohesion: 0.33
Nodes (4): v1.6.1 / 2026-05-24, v1.6.6 / 2026-05-26, v1.9.7 / 2026-11-16, luma_band()

### Community 65 - "common.ps1"
Cohesion: 0.16
Nodes (20): ConvertTo-AsciiJson(), Find-SpecifyRoot(), Format-SpecKitCommand(), Get-CurrentBranch(), Get-FeaturePathsEnv(), Get-InvokeSeparator(), Get-NormalizedPriority(), Get-Python3Command() (+12 more)

### Community 66 - "Tasks: [FEATURE NAME]"
Cohesion: 0.07
Nodes (26): Dependencies & Execution Order, Format: `[ID] [P?] [Story] Description`, Implementation for User Story 1, Implementation for User Story 2, Implementation for User Story 3, Implementation Strategy, Incremental Delivery, MVP First (User Story 1 Only) (+18 more)

### Community 67 - "ClContext"
Cohesion: 0.15
Nodes (7): cl_command_queue, cl_context, cl_mem, cl_program, ClBuffer, ClContext, info_string()

### Community 68 - "ExportMixin"
Cohesion: 0.14
Nodes (9): Implementation Plan: Liquid Glass UI, Technical Design, Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2), Functional Requirements, Goal, Success Criteria, _app_helpers(), ExportMixin (+1 more)

### Community 69 - "InGamePreviewModal"
Cohesion: 0.16
Nodes (4): Feature Specification: UI Studio Tools (`009-ui-studio-tools`), Invariants, Overview, InGamePreviewModal

### Community 70 - "gpu_engine.rs"
Cohesion: 0.21
Nodes (14): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), EVAL_WG_SIZE, gpu_shape_to_record(), MAX_CANDIDATES_PER_STEP, MAX_HC_MUTANTS_PER_SEED, NUM_PRIMS (+6 more)

### Community 71 - "metrics.rs"
Cohesion: 0.33
Nodes (10): JobResult, compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab() (+2 more)

### Community 72 - "image_io.rs"
Cohesion: 0.22
Nodes (4): GeneratorSettings, parse_bool(), parses_all_ini_keys(), parses_subject_focus_ini_keys_and_clamps()

### Community 73 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 74 - "TestTurboBinaryContracts"
Cohesion: 0.13
Nodes (4): draw_preview_rotated_rect_pillow(), _draw_shapes_to_canvas(), _make_shape_mask_f32(), TestTurboBinaryContracts

### Community 75 - "Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project"
Cohesion: 0.33
Nodes (5): 1. Architectural & Functional Comparison, 2. Real Benchmarks (NVIDIA GeForce RTX 4080 SUPER), 3. Building & Testing the Fork, Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project, Full `balanced` Preset (1800 layers at `1400×1400`)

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
Nodes (8): Core Principles, Development Workflow, Forza Painter FH6 Constitution, I. Drop-In Compatibility, II. Non-Destructive Legacy Fallback, III. Objective Benchmarks & Gated Progression, IV. Test-First & Contract Verification, V. Standalone Portability & TDR Safety

### Community 82 - "Implementation Plan: [FEATURE]"
Cohesion: 0.22
Nodes (8): Complexity Tracking, Constitution Check, Documentation (this feature), Implementation Plan: [FEATURE], Project Structure, Source Code (repository root), Summary, Technical Context

### Community 83 - "image_io.rs"
Cohesion: 0.10
Nodes (28): ALPHA_OPAQUE_THRESHOLD, black_matted_thin_stroke_far_from_solid_is_unpremultiplied(), black_matted_white_shape_rim_is_decontaminated(), bleed_rgb_from_alpha_threshold(), bleed_transparent_rgb(), bleed_transparent_rgb_propagates_interior_color(), bleed_transparent_rgb_reaches_pixels_beyond_four_pixels(), clamp_opaque_rim_overshoot() (+20 more)

### Community 84 - "geometry_json.py"
Cohesion: 0.12
Nodes (14): _extract_shapes(), _infer_size(), load_geometry_payload(), _looks_like_background(), _normalize_color(), _normalize_data(), normalize_geometry_payload(), _normalize_shape() (+6 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 87 - "controller.py"
Cohesion: 0.08
Nodes (6): Theme, ui_font_name(), _is_windows_admin(), app_title(), isolated_prefs(), test_ui_theme_preference_defaults_and_persistence()

### Community 88 - "load_sym"
Cohesion: 0.52
Nodes (4): GetProcAddress(), load_opt_sym(), load_sym(), LoadLibraryA()

### Community 89 - "Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`), Scope, Summary

### Community 91 - "[CHECKLIST TYPE] Checklist: [FEATURE NAME]"
Cohesion: 0.40
Nodes (4): [Category 1], [Category 2], [CHECKLIST TYPE] Checklist: [FEATURE NAME], Notes

### Community 92 - "cl_bool"
Cohesion: 0.67
Nodes (3): cl_bool, CL_FALSE, CL_TRUE

### Community 93 - "Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 500-Layer Comparison (Gates 2, 3, and 4), Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers) on Turbo

### Community 96 - "Building from Source & Development"
Cohesion: 0.40
Nodes (5): Build & Test the Native Turbo Engine, Build the Standalone One-File EXE, Building from Source & Development, Prerequisites, Run Python Tests & Benchmarks

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 98 - "Core Workflows"
Cohesion: 0.40
Nodes (5): Core Workflows, Generate JSON, Import to FH6 & Full-Shape Export, Region Paint, Text Vinyl

### Community 99 - "fonts.py"
Cohesion: 0.06
Nodes (51): _all_font_entries(), _count_text_chars(), default_font_path_for_script(), default_fonts_for_script(), add(), discover_fonts_for_script(), discover_fonts_for_script_cached(), discover_latin_fonts() (+43 more)

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 103 - "find_font_for_text"
Cohesion: 0.23
Nodes (16): find_font_for_text(), count_stroke_layers_from_mask(), fit_stroke_rectangles_from_mask(), _mask_pixels(), _prepare_mask(), _nearest_cardinal_angle(), test_overlap_latin_string_uses_cardinal_angles_only(), test_overlap_mode_fewer_layers_than_grid_for_latin() (+8 more)

### Community 104 - "compute_auto_subject_detail"
Cohesion: 0.23
Nodes (8): _clamp(), compute_auto_subject_detail(), _parse_float(), _parse_int(), resolve_subject_detail_values(), test_auto_detail_adapts_across_all_bundled_turbo_presets(), test_auto_detail_adapts_to_extreme_subject_coverage(), test_auto_mode_reacts_to_setting_changes_while_manual_stays_locked()

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 107 - "json_io.rs"
Cohesion: 0.13
Nodes (5): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic(), ShapeRecord

### Community 108 - "mask_from_canvas_shapes"
Cohesion: 0.18
Nodes (5): apply_selection_mask(), create_blank_mask(), _draw_shape_on_mask(), mask_from_canvas_shapes(), test_mask_from_canvas_shapes_applies_rotated_exclude()

### Community 109 - "test_app_paths.py"
Cohesion: 0.31
Nodes (5): resolve_app_paths(), test_resolve_app_paths_frozen_desktop_redirects_to_local_appdata(), test_resolve_app_paths_frozen_env_override_takes_precedence(), test_resolve_app_paths_frozen_portable_flag_keeps_data_beside_exe(), test_resolve_app_paths_non_frozen_returns_repo_root()

### Community 111 - "cl_uint"
Cohesion: 0.13
Nodes (15): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+7 more)

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 114 - "_attach_drag_drop"
Cohesion: 0.22
Nodes (4): _apply_win32_dark_titlebar(), _apply_win32_window_icon(), _attach_drag_drop(), _on_started()

### Community 115 - "build_generator_env"
Cohesion: 0.36
Nodes (3): build_generator_env(), _filtered_path(), TestGeneratorEnv

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

### Community 122 - "ctypes"
Cohesion: 0.12
Nodes (16): close_handle(), hx(), log(), main(), open_process(), parse_int(), read_memory(), write_memory() (+8 more)

### Community 124 - ".create_best_gpu"
Cohesion: 0.32
Nodes (6): cl_device_id, cl_platform_id, device_u32(), device_u64(), device_usize(), DeviceDescriptor

### Community 125 - "cl_bitfield"
Cohesion: 0.29
Nodes (7): cl_bitfield, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_MEM_COPY_HOST_PTR, CL_MEM_READ_ONLY, CL_MEM_READ_WRITE, CL_MEM_WRITE_ONLY

### Community 127 - "cli.rs"
Cohesion: 0.39
Nodes (7): clamps_batch_k_and_rejects_non_finite_importance_ratio(), CliArgs, parse_args(), parses_and_clamps_subject_focus_flags(), parses_go_compatible_flags(), parses_metrics_and_batch_manifest_without_positional_image(), print_usage()

### Community 128 - "build_typecode_payload_from_mask"
Cohesion: 0.10
Nodes (22): build_typecode_payload_from_mask(), count_drawable_trace_layers_from_mask(), count_trace_layers_from_mask(), estimate_typed_text_layers(), normalize_text_trace_method(), rectangles_to_typecode_shapes(), resolve_cell_size_for_layer_budget(), resolve_text_trace_pipeline() (+14 more)

### Community 130 - "Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)"
Cohesion: 0.33
Nodes (5): Edge Cases & Compatibility, Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`), Functional Requirements, Hard Gates, Summary

### Community 136 - "mandarin_chars.py"
Cohesion: 0.21
Nodes (8): coverage_message_key(), format_missing_chars(), validate_text_coverage(), gb2312_level1_chars(), is_cjk_char(), is_hangul_char(), text_contains_hangul(), text_scripts()

### Community 138 - "PrimitiveBandit"
Cohesion: 0.36
Nodes (4): bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), PrimitiveBandit, .PRIOR_WEIGHTS

### Community 146 - "StateManager"
Cohesion: 0.06
Nodes (12): v1.9.2 / 2026-06-21, StateManager, finalize(), get_status(), _p(), prepare_first_pass(), prepare_region_pass(), restore_checkpoint() (+4 more)

## Knowledge Gaps
- **2 isolated node(s):** `ClProgram<'a>`, `forza-painter-turbo`
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 723 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **28 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `LiquidGlassController` connect `LiquidGlassController` to `test_draw_export.py`, `ExportMixin`, `.install_update`, `SelectionController`, `run`, `tr`, `load_ui_preferences`, `.start_import`, `Any`, `StateManager`, `TextVinylMixin`, `_attach_drag_drop`, `controller.py`, `crop_tools.py`?**
  _High betweenness centrality (0.075) - this node is a cross-community bridge._
- **Are the 9 inferred relationships involving `LiquidGlassController` (e.g. with `Technical Design` and `Tasks: Liquid Glass UI`) actually correct?**
  _`LiquidGlassController` has 9 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ClProgram<'a>`, `forza-painter-turbo` to the rest of the system?**
  _2 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compute_window_geometry` be split into smaller, more focused modules?**
  _Cohesion score 0.13763440860215054 - nodes in this community are weakly interconnected._
- **Why does `ClProgram` connect `ClProgram` to `ClContext`, `opencl_ffi.rs`, `gpu_engine.rs`, `main.rs`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `tr()` (e.g. with `.test_failed_run_does_not_import_anything()` and `.test_stopped_run_does_not_import_anything()`) actually correct?**
  _`tr()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `generator_backend.py` be split into smaller, more focused modules?**
  _Cohesion score 0.11025641025641025 - nodes in this community are weakly interconnected._