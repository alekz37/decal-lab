# Graph Report - forza-painter-fh6-main  (2026-12-13)

## Corpus Check
- 181 files · ~230,051 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1437 file(s) not represented in the graph (top: (none) 1404, .ini 15, .toml 9)
- WARNING: 1437 of 3026 files seen (47%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 2664 nodes · 6682 edges · 139 communities (112 shown, 27 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 424 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `18136167`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TextTab
- SelectionController
- generator_backend.py
- stroke_trace.py
- fh6_shape_catalog.py
- char_libraries.py
- asset_workspace.py
- pixel_art_geometry.py
- fh6_probe.py
- RegionTab
- bench_generators.py
- make_device
- run
- ._log_line
- GenerateTab
- load_ui_preferences
- app.py
- StateManager
- geometry_json.py
- self_updater.py
- main.py
- fh6_typecode_import.py
- GpuShape
- README.md
- geometry.py
- .init
- DrawTab
- ._emit
- crop_tools.py
- curved_trace.py
- prepare_generation_copies
- preview_renderer.py
- test_draw_export.py
- Changelog
- sys
- CropModal
- re
- opencl_ffi.rs
- struct
- test_geometry_json.py
- steps
- fh6_typecode_probe.py
- FH6 Layer Dump/Restore Development Notes
- fh6_layer_dump_restore.py
- benchmark_probes.py
- callApi
- _attach_drag_drop
- pathlib
- DiscoveredFont
- TestColor
- import_template.py
- test_new_primitives.py
- geometry.py
- region_mixin.py
- fh6_vinyl_resources.py
- LiquidGlassController
- main.rs
- find_font_for_text
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- ExportMixin
- InGamePreviewModal
- gpu_engine.rs
- metrics.rs
- image_io.rs
- ClKernel
- estimate_typed_text_layers
- TestTurboBinaryContracts
- Feature Specification: [FEATURE NAME]
- Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)
- Core Principles
- Benchmark Report: `006-turbo-extreme-speed` (v0.3)
- Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)
- Core Principles
- Implementation Plan: [FEATURE]
- image_io.rs
- load_cv2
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
- mandarin_chars.py
- Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades
- forza_fonts.py
- RegionPaintMixin
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- .get_initial_state
- main.py
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- json_io.rs
- ctypes
- fonts.py
- cl_uint
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- read_process_memory
- test_turbo_engine_contract.py
- text_mixin.py
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- presets.py
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- forza_colors.py
- workflow.py
- .create_best_gpu
- cl_bitfield
- Technical Design
- cli.rs
- build_typecode_payload_from_mask
- SharedColorPalette
- PrimitiveBandit
- test_ui_preferences.py
- test_app_paths.py
- shared_color_palette.py
- test_generation_outputs.py
- build_generator_env
- Shape
- drawable_shape_count

## God Nodes (most connected - your core abstractions)
1. `LiquidGlassController` - 119 edges
2. `tr()` - 57 edges
3. `callApi()` - 54 edges
4. `DrawTab` - 41 edges
5. `StateManager` - 38 edges
6. `InGamePreviewModal` - 35 edges
7. `prepare_generation_copies()` - 33 edges
8. `GenerateTab` - 32 edges
9. `TextTab` - 30 edges
10. `Changelog` - 30 edges

## Surprising Connections (you probably didn't know these)
- `v1.9.2 / 2026-06-21` --references--> `prepare_first_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `v2.0.3 / 2026-12-13` --references--> `finalize_first_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `v2.0.3 / 2026-12-13` --references--> `finalize_region_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `Technical Design` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/controller.py
- `Tasks: Liquid Glass UI` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/tasks.md → src/ui_bridge/controller.py

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (139 total, 27 thin omitted)

### Community 1 - "SelectionController"
Cohesion: 0.12
Nodes (8): FakeProc, _make_image(), _patch_out_dir(), run_generation(), SelectionController, StoppingProc, TestGenerationSuccessSelection, TestImportListSelection

### Community 2 - "generator_backend.py"
Cohesion: 0.14
Nodes (20): best_geometry_jsons(), build_generator_command(), generated_preview_files(), generator_output_dir(), generator_preview_path(), geometry_shape_count(), _get_preprocess_mode(), _json_belongs_to_image() (+12 more)

### Community 3 - "stroke_trace.py"
Cohesion: 0.07
Nodes (49): _angle_diff(), _bar_max_width(), _bar_run_coverage(), build_stroke_typecode_shapes(), _clamp_bar_thickness(), _column_has_pixel(), _component_bounds(), _connected_components() (+41 more)

### Community 4 - "fh6_shape_catalog.py"
Cohesion: 0.15
Nodes (15): _candidate_catalog_paths(), catalog_csv_path(), _classify_preview_style(), get_primitive_type_code(), get_square_type_code(), is_known_type_code(), known_type_codes(), load_catalog() (+7 more)

### Community 5 - "char_libraries.py"
Cohesion: 0.10
Nodes (23): _chars_in_ranges(), filter_library(), filtered_char_count(), hangul_library(), hanzi_library(), hiragana_library(), _is_kana_char(), _is_kanji_char() (+15 more)

### Community 6 - "asset_workspace.py"
Cohesion: 0.06
Nodes (56): canonicalize_generator_json_outputs(), clear_all_filter_previews(), clear_all_tier1(), clear_all_tier2(), _clear_directory(), clear_legacy_ephemeral(), clear_legacy_session_cache(), _clear_tree() (+48 more)

### Community 7 - "pixel_art_geometry.py"
Cohesion: 0.09
Nodes (41): _analyze_payload_shapes(), analyze_pixel_art(), analyze_pixel_art_json(), build_typecode_json_from_grid(), build_typecode_json_from_path(), build_typecode_payload(), _clamp_byte(), _color_key() (+33 more)

### Community 8 - "fh6_probe.py"
Cohesion: 0.15
Nodes (33): collect_count_addresses(), collect_memory_transition_matches(), compare_count_snapshot(), compare_memory_snapshot(), default_transition_candidates_path(), find_count_candidates(), find_first_pattern_in_typed_regions(), format_bytes() (+25 more)

### Community 10 - "bench_generators.py"
Cohesion: 0.12
Nodes (21): is_text_vinyl_typecode_json(), load_session_location(), typecode_shape_count(), load_geometry_payload(), _build_bench_ini(), compute_quality_metrics(), generate_benchmark_images(), main() (+13 more)

### Community 11 - "make_device"
Cohesion: 0.08
Nodes (16): device_env_overrides(), _device_number(), _enumerate_devices(), find_device(), find_device_by_label(), GpuDevice, _info_text(), list_gpu_devices() (+8 more)

### Community 12 - "run"
Cohesion: 0.11
Nodes (5): FakeController, run(), TestIncompleteResults, TestOutcomeAggregation, TestWorkerExceptions

### Community 13 - "._log_line"
Cohesion: 0.17
Nodes (5): _is_generation_stopped(), _worker(), _handle_line(), _reader(), _job_runner()

### Community 15 - "load_ui_preferences"
Cohesion: 0.20
Nodes (6): _default_preferences(), load_ui_preferences(), save_ui_preferences(), TestGeneratorGpuDevice, TestGeneratorParallelJobs, TestUiLanguage

### Community 16 - "app.py"
Cohesion: 0.09
Nodes (29): draw_preview_ellipse_pillow(), draw_preview_rotated_rect_pillow(), extract_changelog_section(), _fallback_typecode_polygons(), game_processes(), is_typecode_json(), is_typecode_payload(), main() (+21 more)

### Community 17 - "StateManager"
Cohesion: 0.08
Nodes (6): StateManager, finalize(), get_status(), prepare_region_pass(), restore_checkpoint(), test_state_manager_restore_preserves_checkpoint_and_truncates_on_branch()

### Community 18 - "geometry_json.py"
Cohesion: 0.16
Nodes (12): Architecture, Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), _extract_shapes(), _infer_size(), _looks_like_background(), _normalize_data(), normalize_geometry_payload(), _normalize_shape() (+4 more)

### Community 19 - "self_updater.py"
Cohesion: 0.08
Nodes (28): Architecture Overview, Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`), _app_helpers(), build_frozen_updater_ps1(), build_source_relaunch_ps1(), _can_auto_install(), check_github_update(), cleanup_stale_updates() (+20 more)

### Community 20 - "main.py"
Cohesion: 0.11
Nodes (15): calculate_CLivery(), diagnose_livery(), find_livery_signature(), _check_zero(), close_all_processes(), close_process(), dereference_pointer(), _get_handle() (+7 more)

### Community 21 - "fh6_typecode_import.py"
Cohesion: 0.15
Nodes (28): clamp_color(), close_handle(), decode(), decode_partial(), hx(), infer_font_block(), is_transparent_canvas_sentinel(), legacy_geometry_shape() (+20 more)

### Community 22 - "GpuShape"
Cohesion: 0.11
Nodes (15): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch() (+7 more)

### Community 23 - "README.md"
Cohesion: 0.07
Nodes (24): 1. Architectural & Functional Comparison, 2. Real Benchmarks (NVIDIA GeForce RTX 4080 SUPER), 3. Building & Testing the Fork, Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project, Full `balanced` Preset (1800 layers at `1400×1400`), Build & Test the Native Turbo Engine, Build the Standalone One-File EXE, Building from Source & Development (+16 more)

### Community 24 - "geometry.py"
Cohesion: 0.11
Nodes (17): main(), parse_color(), find_cjk_font(), build_typecode_from_text(), contains_cjk(), estimate_layer_count(), is_text_typecode_payload(), template_hint_for_shape_mode() (+9 more)

### Community 27 - "._emit"
Cohesion: 0.15
Nodes (8): Tasks: `007-self-updater`, tr(), _worker(), _on_status(), _worker(), _worker(), _run_import_guarded(), test_controller_check_updates_force_and_busy_guard()

### Community 28 - "crop_tools.py"
Cohesion: 0.08
Nodes (38): _build_live_fh6_boundary_masks(), _clamp_crop_rect(), crop_geometry_json_file(), crop_image_file(), _crop_typecode_payload(), _process_shape(), _intersects_crop(), _live_fh6_shape_preview_aabb() (+30 more)

### Community 29 - "curved_trace.py"
Cohesion: 0.12
Nodes (19): build_curved_typecode_shapes(), count_curved_shapes_from_mask(), _decompose_grid_rectangles(), extra_shape_type_codes(), find_convex_corners(), _grid_get(), _make_shape(), _mask_to_grid() (+11 more)

### Community 30 - "prepare_generation_copies"
Cohesion: 0.16
Nodes (9): final_output_json(), generated_jsons(), generator_output_base(), image_identity(), prepare_generation_copies(), TestExactJsonOwnership, TestLegacyOutFolder, TestPrepareGenerationCopies (+1 more)

### Community 31 - "preview_renderer.py"
Cohesion: 0.12
Nodes (11): _copy_exe_preview(), _draw_shapes_to_canvas(), load_shapes_from_json(), _make_shape_alpha_f32(), _make_shape_mask_f32(), render_preview(), render_preview_high_quality(), render_shapes_to_array() (+3 more)

### Community 32 - "test_draw_export.py"
Cohesion: 0.12
Nodes (8): decode_png_data_url(), DrawMixin, _sanitize_png_filename(), _unique_path(), _DummyController, _sample_png_data_url(), test_decode_png_data_url_validation(), test_save_drawing_png_and_queue_integration()

### Community 33 - "Changelog"
Cohesion: 0.06
Nodes (32): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+24 more)

### Community 34 - "sys"
Cohesion: 0.16
Nodes (10): add_colorbar(), build_accumulator(), generate_standalone_heatmap(), main(), render_comparison(), render_heatmap_image(), render_overlay(), render_preview() (+2 more)

### Community 36 - "re"
Cohesion: 0.17
Nodes (8): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector()

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.10
Nodes (30): CL_CONTEXT_PLATFORM, cl_event, cl_int, CL_SUCCESS, cl_ulong, FnBuildProgram, FnCreateBuffer, FnCreateCommandQueue (+22 more)

### Community 38 - "struct"
Cohesion: 0.23
Nodes (19): close_handle(), content_hash(), decode_layer(), finite(), hx(), layer_fingerprint_item(), log(), main() (+11 more)

### Community 39 - "test_geometry_json.py"
Cohesion: 0.16
Nodes (5): _normalize_color(), clamp_byte(), TestClampByte, TestNormalizeColor, TestShapeTypeEnum

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

### Community 41 - "fh6_typecode_probe.py"
Cohesion: 0.23
Nodes (16): build_contains(), close_handle(), find_pid(), finite(), hx(), is_rw(), iter_regions(), layer_summary() (+8 more)

### Community 42 - "FH6 Layer Dump/Restore Development Notes"
Cohesion: 0.11
Nodes (16): Commands, Current Status, FH6 Layer Dump/Restore Development Notes, Known Stable Fields, Main App Boundary, Next Research Steps, Shape Findings, Unsafe Or Failed Approaches (+8 more)

### Community 43 - "fh6_layer_dump_restore.py"
Cohesion: 0.28
Nodes (17): build_parser(), compare_dumps(), copy_shape_from_layer(), export_dump(), fh6_modules(), find_pid(), iter_layer_pointers(), load_dump_blobs() (+9 more)

### Community 44 - "benchmark_probes.py"
Cohesion: 0.15
Nodes (8): benchmark_texts_for_script(), japanese_benchmark_examples(), JapaneseBenchmarkExample, primary_benchmark_text(), random_benchmark_text(), test_benchmark_texts_for_script(), test_random_benchmark_text_japanese(), test_random_benchmark_text_latin_pool()

### Community 45 - "callApi"
Cohesion: 0.14
Nodes (10): callApi(), listeners, onEvent(), waitForApi(), HANDLES, recommendTemplate(), STANDARD_TEMPLATES, QUICK_SWATCHES (+2 more)

### Community 46 - "_attach_drag_drop"
Cohesion: 0.29
Nodes (3): _apply_win32_dark_titlebar(), _attach_drag_drop(), _on_started()

### Community 47 - "pathlib"
Cohesion: 0.22
Nodes (9): drop_duplicate_image_names(), image_name_key(), is_duplicate_image_name(), test_bmp_duplicates_are_rejected_like_other_supported_images(), test_different_extension_is_allowed(), test_drop_keeps_first_occurrence_and_unsupported_files(), test_extension_case_is_normalized(), test_same_stem_and_extension_is_a_duplicate_regardless_of_folder() (+1 more)

### Community 48 - "DiscoveredFont"
Cohesion: 0.13
Nodes (16): _count_text_chars(), DiscoveredFont, _font_covers_text(), FontRecommendation, _fonts_for_recommendation(), missing_glyphs(), rank_fonts_for_text(), recommend_font_for_text() (+8 more)

### Community 51 - "import_template.py"
Cohesion: 0.13
Nodes (13): attach_text_generation_metadata(), dominant_template_shape_byte(), _parse_shape_type_code(), required_template_shape_byte(), template_shape_byte_for_generation(), uses_square_template(), test_attach_text_generation_metadata(), test_dominant_template_shape_byte_from_mask_payload() (+5 more)

### Community 52 - "test_new_primitives.py"
Cohesion: 0.23
Nodes (7): _drawable_count_payload(), _psnr(), _render_fh6_mesh(), test_gate1_pixel_parity_all_v4_primitives_and_skew(), test_gate1_pixel_parity_triangle_and_half_circle(), test_geometry_json_and_fh6_import_support_triangle_and_half_circle(), test_turbo_generates_new_primitives_end_to_end()

### Community 53 - "geometry.py"
Cohesion: 0.19
Nodes (21): build_geometry_from_mask(), build_geometry_from_text(), build_geometry_from_text_image(), build_typecode_from_text_image(), _fh6_type_code_for_shape_mode(), _glyph_bbox(), _load_pillow(), _load_text_font() (+13 more)

### Community 54 - "region_mixin.py"
Cohesion: 0.10
Nodes (11): apply_selection_mask(), create_blank_mask(), _draw_shape_on_mask(), mask_from_canvas_shapes(), prune_shapes_for_region(), finalize_region_pass(), test_finalize_region_pass_preserves_v4_shapes_and_no_duplicate_bg(), test_mask_from_canvas_shapes_applies_rotated_exclude() (+3 more)

### Community 56 - "fh6_vinyl_resources.py"
Cohesion: 0.70
Nodes (4): load_vinyl_polygons(), resource_path_for_type_code(), type_code_to_resource(), vinyl_resource_roots()

### Community 59 - "LiquidGlassController"
Cohesion: 0.09
Nodes (7): Tasks: Liquid Glass UI, _app_helpers(), LiquidGlassController, _drain(), _merged_translations(), test_ingame_preview_data_includes_triangle_and_half_circle(), TestLiquidGlassController

### Community 63 - "main.rs"
Cohesion: 0.10
Nodes (14): NUM_PRIMS, save_preview_rgba_png(), BatchJob, BatchManifest, default_output_prefix(), flush_stdout(), JobResult, main() (+6 more)

### Community 64 - "find_font_for_text"
Cohesion: 0.22
Nodes (18): find_font_for_text(), render_text_mask(), count_stroke_layers_from_mask(), fit_stroke_rectangles_from_mask(), _mask_pixels(), _prepare_mask(), _nearest_cardinal_angle(), test_overlap_latin_string_uses_cardinal_angles_only() (+10 more)

### Community 65 - "common.ps1"
Cohesion: 0.16
Nodes (20): ConvertTo-AsciiJson(), Find-SpecifyRoot(), Format-SpecKitCommand(), Get-CurrentBranch(), Get-FeaturePathsEnv(), Get-InvokeSeparator(), Get-NormalizedPriority(), Get-Python3Command() (+12 more)

### Community 66 - "Tasks: [FEATURE NAME]"
Cohesion: 0.07
Nodes (26): Dependencies & Execution Order, Format: `[ID] [P?] [Story] Description`, Implementation for User Story 1, Implementation for User Story 2, Implementation for User Story 3, Implementation Strategy, Incremental Delivery, MVP First (User Story 1 Only) (+18 more)

### Community 67 - "ClContext"
Cohesion: 0.14
Nodes (8): cl_command_queue, cl_context, cl_mem, cl_program, ClBuffer, ClContext, ClProgram, info_string()

### Community 68 - "ExportMixin"
Cohesion: 0.26
Nodes (3): _app_helpers(), ExportMixin, _run_export_guarded()

### Community 69 - "InGamePreviewModal"
Cohesion: 0.16
Nodes (4): Feature Specification: UI Studio Tools (`009-ui-studio-tools`), Invariants, Overview, InGamePreviewModal

### Community 70 - "gpu_engine.rs"
Cohesion: 0.25
Nodes (13): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), EVAL_WG_SIZE, gpu_shape_to_record(), MAX_CANDIDATES_PER_STEP, MAX_HC_MUTANTS_PER_SEED, REDUCE_CHUNK (+5 more)

### Community 71 - "metrics.rs"
Cohesion: 0.33
Nodes (9): compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab(), srgb_to_linear_lut() (+1 more)

### Community 72 - "image_io.rs"
Cohesion: 0.23
Nodes (3): GeneratorSettings, parse_bool(), parses_all_ini_keys()

### Community 73 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 74 - "estimate_typed_text_layers"
Cohesion: 0.15
Nodes (16): build_typecode_from_text_with_options(), count_drawable_trace_layers_from_mask(), count_trace_layers_from_mask(), estimate_traced_text_layers(), estimate_typed_text_layers(), normalize_text_trace_method(), resolve_cell_size_for_layer_budget(), resolve_text_trace_pipeline() (+8 more)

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
Cohesion: 0.11
Nodes (26): ALPHA_OPAQUE_THRESHOLD, black_matted_thin_stroke_far_from_solid_is_unpremultiplied(), black_matted_white_shape_rim_is_decontaminated(), bleed_rgb_from_alpha_threshold(), bleed_transparent_rgb(), bleed_transparent_rgb_propagates_interior_color(), bleed_transparent_rgb_reaches_pixels_beyond_four_pixels(), clamp_opaque_rim_overshoot() (+18 more)

### Community 84 - "load_cv2"
Cohesion: 0.25
Nodes (13): image_to_photo(), pil_to_photo(), preview_scale(), preview_size_tuple(), render_geometry_json(), render_geometry_json_pillow(), render_geometry_json_rgba(), render_source_image() (+5 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 87 - "controller.py"
Cohesion: 0.09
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

### Community 96 - "mandarin_chars.py"
Cohesion: 0.18
Nodes (6): filter_mandarin_library(), gb2312_hanzi_chars(), gb2312_level1_chars(), is_cjk_char(), is_hangul_char(), text_scripts()

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 98 - "forza_fonts.py"
Cohesion: 0.14
Nodes (18): build_typecode_from_forza_font(), estimate_forza_font_layer_count(), forza_font_family(), forza_font_label(), _glyph_keys_for_char(), _glyph_lookup_index(), _glyph_shape(), is_forza_latin_text() (+10 more)

### Community 99 - "RegionPaintMixin"
Cohesion: 0.21
Nodes (3): resolve_generator_exe(), _encode_png_data_url(), RegionPaintMixin

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 103 - ".get_initial_state"
Cohesion: 0.19
Nodes (3): turbo_generator_available(), _serialize_device(), _serialize_setting()

### Community 104 - "main.py"
Cohesion: 0.19
Nodes (12): v2.0.3 / 2026-12-13, _polygon_points_for_shape(), GameProfile, get_profile(), iter_profiles(), draw_memory_shape(), get_pid(), load_geometry() (+4 more)

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 107 - "json_io.rs"
Cohesion: 0.13
Nodes (4): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic()

### Community 108 - "ctypes"
Cohesion: 0.38
Nodes (8): close_handle(), hx(), log(), main(), open_process(), parse_int(), read_memory(), write_memory()

### Community 109 - "fonts.py"
Cohesion: 0.11
Nodes (32): _all_font_entries(), default_font_path_for_script(), default_fonts_for_script(), add(), discover_cjk_fonts(), discover_fonts_for_script(), discover_latin_fonts(), _discovered_font_from_path() (+24 more)

### Community 111 - "cl_uint"
Cohesion: 0.13
Nodes (15): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+7 more)

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 114 - "read_process_memory"
Cohesion: 0.29
Nodes (18): auto_locate_count_table(), find_best_table_near_count(), find_best_table_near_count_fast(), find_table_at_known_group_delta(), is_private_writable_address(), is_user_pointer(), locate_clivery_groups_by_layout_count(), locate_clivery_groups_by_rtti() (+10 more)

### Community 115 - "test_turbo_engine_contract.py"
Cohesion: 0.14
Nodes (3): TestBackendEngineResolution, TestEnginePreferences, TestEngineScopedPresets

### Community 116 - "text_mixin.py"
Cohesion: 0.20
Nodes (9): coverage_message_key(), discover_fonts_for_script_cached(), format_missing_chars(), open_system_font_settings(), validate_text_coverage(), text_contains_hangul(), test_open_system_font_settings_falls_back_to_fonts_folder(), test_open_system_font_settings_uses_windows_settings_uri() (+1 more)

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 118 - "presets.py"
Cohesion: 0.22
Nodes (8): get_preset(), normalize_preset_id(), TextVinylPreset, test_cjk_presets_fit_layer_budget_and_cap_layers(), test_efficient_cjk_uses_rectangles(), test_normalize_preset_id_migrates_legacy_ids(), test_smooth_cjk_extra_enables_extra_shapes(), test_soft_cjk_uses_ellipses()

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

### Community 122 - "forza_colors.py"
Cohesion: 0.27
Nodes (9): average_rgb(), ColorFormats, describe_color(), hex_to_rgb(), rgb_to_forza_hsb(), rgb_to_hex(), rgb_to_hsb(), rgb_to_hsl() (+1 more)

### Community 123 - "workflow.py"
Cohesion: 0.23
Nodes (4): _filter_save_at(), modify_ini(), _p(), prepare_first_pass()

### Community 124 - ".create_best_gpu"
Cohesion: 0.32
Nodes (6): cl_device_id, cl_platform_id, device_u32(), device_u64(), device_usize(), DeviceDescriptor

### Community 125 - "cl_bitfield"
Cohesion: 0.29
Nodes (7): cl_bitfield, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_MEM_COPY_HOST_PTR, CL_MEM_READ_ONLY, CL_MEM_READ_WRITE, CL_MEM_WRITE_ONLY

### Community 126 - "Technical Design"
Cohesion: 0.25
Nodes (6): Implementation Plan: Liquid Glass UI, Technical Design, Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2), Functional Requirements, Goal, Success Criteria

### Community 127 - "cli.rs"
Cohesion: 0.43
Nodes (6): clamps_batch_k_and_rejects_non_finite_importance_ratio(), CliArgs, parse_args(), parses_go_compatible_flags(), parses_metrics_and_batch_manifest_without_positional_image(), print_usage()

### Community 128 - "build_typecode_payload_from_mask"
Cohesion: 0.21
Nodes (8): build_typecode_payload_from_mask(), coerce_text_shape_mode_for_ui(), test_build_typecode_from_mask_circles(), test_build_typecode_from_mask_rectangles_use_square(), test_build_typecode_from_mask_triangles(), test_coerce_text_shape_mode_for_ui_maps_hidden_modes(), test_scaled_trace_preview_upright_orientation(), test_text_shape_mode_ui_choices_are_rectangles_ellipses_circles()

### Community 130 - "PrimitiveBandit"
Cohesion: 0.36
Nodes (5): prim_index(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), PrimitiveBandit, .PRIOR_WEIGHTS

### Community 131 - "test_ui_preferences.py"
Cohesion: 0.20
Nodes (3): prefs_file(), TestDefaults, TestUiGlassMode

### Community 132 - "test_app_paths.py"
Cohesion: 0.31
Nodes (5): resolve_app_paths(), test_resolve_app_paths_frozen_desktop_redirects_to_local_appdata(), test_resolve_app_paths_frozen_env_override_takes_precedence(), test_resolve_app_paths_frozen_portable_flag_keeps_data_beside_exe(), test_resolve_app_paths_non_frozen_returns_repo_root()

### Community 133 - "shared_color_palette.py"
Cohesion: 0.36
Nodes (6): _clamp_channel(), get_last_color(), load_saved_colors(), _normalize_entry(), save_palette(), _serialize_rgba()

### Community 134 - "test_generation_outputs.py"
Cohesion: 0.25
Nodes (4): dirs(), TestConcurrentCopyAllocation, run(), run()

### Community 135 - "build_generator_env"
Cohesion: 0.36
Nodes (3): build_generator_env(), _filtered_path(), TestGeneratorEnv

## Knowledge Gaps
- **2 isolated node(s):** `ClProgram<'a>`, `forza-painter-turbo`
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 685 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **27 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClProgram` connect `ClContext` to `opencl_ffi.rs`, `main.rs`, `gpu_engine.rs`, `GpuShape`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **Are the 9 inferred relationships involving `LiquidGlassController` (e.g. with `Technical Design` and `Tasks: Liquid Glass UI`) actually correct?**
  _`LiquidGlassController` has 9 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ClProgram<'a>`, `forza-painter-turbo` to the rest of the system?**
  _2 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `SelectionController` be split into smaller, more focused modules?**
  _Cohesion score 0.12096774193548387 - nodes in this community are weakly interconnected._
- **Why does `LiquidGlassController` connect `LiquidGlassController` to `test_draw_export.py`, `SelectionController`, `RegionPaintMixin`, `ExportMixin`, `asset_workspace.py`, `.get_initial_state`, `.stop_generate`, `run`, `._log_line`, `_attach_drag_drop`, `load_ui_preferences`, `app.py`, `Any`, `.start_generate`, `controller.py`, `._emit`, `crop_tools.py`, `Technical Design`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `tr()` (e.g. with `.test_failed_run_does_not_import_anything()` and `.test_stopped_run_does_not_import_anything()`) actually correct?**
  _`tr()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `generator_backend.py` be split into smaller, more focused modules?**
  _Cohesion score 0.13978494623655913 - nodes in this community are weakly interconnected._