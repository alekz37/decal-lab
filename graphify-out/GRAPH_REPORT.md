# Graph Report - forza-painter-fh6-main  (2026-12-13)

## Corpus Check
- 189 files · ~240,461 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1437 file(s) not represented in the graph (top: (none) 1404, .ini 15, .toml 9)
- WARNING: 1437 of 3034 files seen (47%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 2785 nodes · 7091 edges · 134 communities (107 shown, 27 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 439 edges (avg confidence: 0.87)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `44dd001a`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TextTab
- SelectionController
- generator_backend.py
- stroke_trace.py
- subject_mask.py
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
- layer_masks.py
- self_updater.py
- main.py
- fh6_typecode_import.py
- GpuShape
- README.md
- geometry.py
- .init
- DrawTab
- SubjectModal
- geometry_json.py
- curved_trace.py
- prepare_generation_copies
- preview_renderer.py
- test_draw_export.py
- Changelog
- sys
- CropModal
- tr
- opencl_ffi.rs
- struct
- ImportTab
- steps
- fh6_typecode_probe.py
- FH6 Layer Dump/Restore Development Notes
- fh6_layer_dump_restore.py
- benchmark_probes.py
- callApi
- _attach_drag_drop
- pathlib
- Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project
- dataclasses
- Any
- fh6_shape_catalog.py
- test_new_primitives.py
- geometry.py
- region_mixin.py
- layer_masks.py
- fh6_vinyl_resources.py
- LiquidGlassController
- main.rs
- Building from Source & Development
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- ExportMixin
- InGamePreviewModal
- gpu_engine.rs
- metrics.rs
- image_io.rs
- ClKernel
- workflow.py
- markdown_sections.py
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
- compute_auto_subject_detail
- RegionPaintMixin
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- main.py
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- json_io.rs
- numpy
- fonts.py
- cl_uint
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- prepare_first_pass
- test_turbo_engine_contract.py
- Technical Design
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- FakeController
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- .create_best_gpu
- cl_bitfield
- TestEngineScopedPresets
- cli.rs
- build_typecode_payload_from_mask
- luma_band
- Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)
- dereference_pointer
- 010-turbo-subject-focus/tasks.md
- build_generator_env

## God Nodes (most connected - your core abstractions)
1. `LiquidGlassController` - 126 edges
2. `callApi()` - 62 edges
3. `tr()` - 57 edges
4. `DrawTab` - 41 edges
5. `GenerateTab` - 40 edges
6. `StateManager` - 39 edges
7. `InGamePreviewModal` - 35 edges
8. `prepare_generation_copies()` - 33 edges
9. `TextVinylMixin` - 32 edges
10. `load_ui_preferences()` - 31 edges

## Surprising Connections (you probably didn't know these)
- `v1.9.2 / 2026-06-21` --references--> `prepare_first_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `Architecture` --references--> `ShapeType`  [INFERRED]
  specs/008-turbo-intelligence-v4/plan.md → src/geometry_json.py
- `v1.6.1 / 2026-05-24` --references--> `luma_band()`  [INFERRED]
  CHANGELOG.md → src/preprocess/luma.py
- `v1.6.6 / 2026-05-26` --references--> `luma_band()`  [INFERRED]
  CHANGELOG.md → src/preprocess/luma.py
- `v1.9.7 / 2026-11-16` --references--> `luma_band()`  [INFERRED]
  CHANGELOG.md → src/preprocess/luma.py

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (134 total, 27 thin omitted)

### Community 1 - "SelectionController"
Cohesion: 0.12
Nodes (8): FakeProc, _make_image(), _patch_out_dir(), run_generation(), SelectionController, StoppingProc, TestGenerationSuccessSelection, TestImportListSelection

### Community 2 - "generator_backend.py"
Cohesion: 0.11
Nodes (23): best_geometry_jsons(), build_generator_command(), generated_preview_files(), generator_output_base(), generator_output_dir(), generator_preview_path(), geometry_shape_count(), _get_preprocess_mode() (+15 more)

### Community 3 - "stroke_trace.py"
Cohesion: 0.06
Nodes (64): _angle_diff(), _bar_max_width(), _bar_run_coverage(), build_stroke_typecode_shapes(), _clamp_bar_thickness(), _column_has_pixel(), _component_bounds(), _connected_components() (+56 more)

### Community 4 - "subject_mask.py"
Cohesion: 0.21
Nodes (21): _apply_alpha_and_feather(), _build_mask_payload(), _build_overlay_data_url(), _compute_coverage(), detect_subject_mask(), _detect_subject_mask_cv(), _detect_subject_mask_onnx(), _encode_gray_png_data_url() (+13 more)

### Community 5 - "char_libraries.py"
Cohesion: 0.09
Nodes (25): _chars_in_ranges(), filter_library(), filtered_char_count(), hangul_library(), hanzi_library(), hiragana_library(), _is_kana_char(), _is_kanji_char() (+17 more)

### Community 6 - "asset_workspace.py"
Cohesion: 0.06
Nodes (56): canonicalize_generator_json_outputs(), clear_all_filter_previews(), clear_all_tier1(), clear_all_tier2(), _clear_directory(), clear_legacy_ephemeral(), clear_legacy_session_cache(), _clear_tree() (+48 more)

### Community 7 - "pixel_art_geometry.py"
Cohesion: 0.10
Nodes (39): _analyze_payload_shapes(), analyze_pixel_art(), analyze_pixel_art_json(), build_typecode_json_from_grid(), build_typecode_json_from_path(), build_typecode_payload(), _clamp_byte(), _color_key() (+31 more)

### Community 8 - "fh6_probe.py"
Cohesion: 0.13
Nodes (51): auto_locate_count_table(), collect_count_addresses(), collect_memory_transition_matches(), compare_count_snapshot(), compare_memory_snapshot(), default_transition_candidates_path(), find_best_table_near_count(), find_best_table_near_count_fast() (+43 more)

### Community 10 - "bench_generators.py"
Cohesion: 0.15
Nodes (15): is_text_vinyl_typecode_json(), load_session_location(), typecode_shape_count(), _build_bench_ini(), compute_quality_metrics(), generate_benchmark_images(), main(), make_logo_image() (+7 more)

### Community 11 - "make_device"
Cohesion: 0.08
Nodes (16): device_env_overrides(), _device_number(), _enumerate_devices(), find_device(), find_device_by_label(), GpuDevice, _info_text(), list_gpu_devices() (+8 more)

### Community 12 - "run"
Cohesion: 0.16
Nodes (5): PreprocessError, run(), TestIncompleteResults, TestOutcomeAggregation, TestWorkerExceptions

### Community 13 - "._log_line"
Cohesion: 0.18
Nodes (4): _is_generation_stopped(), _handle_line(), _reader(), _job_runner()

### Community 15 - "load_ui_preferences"
Cohesion: 0.07
Nodes (17): _clamp_channel(), get_last_color(), load_saved_colors(), _normalize_entry(), save_palette(), _serialize_rgba(), SharedColorPalette, _default_preferences() (+9 more)

### Community 16 - "app.py"
Cohesion: 0.09
Nodes (29): draw_preview_ellipse_pillow(), draw_preview_rotated_rect_pillow(), extract_changelog_section(), _fallback_typecode_polygons(), game_processes(), is_typecode_json(), is_typecode_payload(), main() (+21 more)

### Community 17 - "StateManager"
Cohesion: 0.11
Nodes (6): StateManager, finalize(), get_status(), prepare_region_pass(), restore_checkpoint(), test_state_manager_restore_preserves_checkpoint_and_truncates_on_branch()

### Community 18 - "layer_masks.py"
Cohesion: 0.21
Nodes (11): decompose_mask_to_rectangles(), normalize_trace_cell_size(), make_fh6_mask_shape(), build_overflow_bitmap(), build_polish_mask_rectangles(), build_polish_mask_shapes(), estimate_polish_mask_layers(), _load_pillow() (+3 more)

### Community 19 - "self_updater.py"
Cohesion: 0.05
Nodes (39): Architecture Overview, Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`), resolve_app_paths(), _app_helpers(), build_frozen_updater_ps1(), build_source_relaunch_ps1(), _can_auto_install(), _check_directory_writable() (+31 more)

### Community 20 - "main.py"
Cohesion: 0.11
Nodes (17): close_handle(), hx(), log(), main(), open_process(), parse_int(), read_memory(), write_memory() (+9 more)

### Community 21 - "fh6_typecode_import.py"
Cohesion: 0.14
Nodes (30): clamp_color(), close_handle(), decode(), decode_partial(), hx(), infer_font_block(), is_transparent_canvas_sentinel(), legacy_geometry_shape() (+22 more)

### Community 22 - "GpuShape"
Cohesion: 0.11
Nodes (15): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch() (+7 more)

### Community 23 - "README.md"
Cohesion: 0.12
Nodes (14): Core Workflows, Custom Settings & Engine Controls, Generate JSON, Import to FH6 & Full-Shape Export, Important Rules & Runtime Files, Performance Benchmarks (NVIDIA GeForce RTX 4080 SUPER), Preview, Quick Start (+6 more)

### Community 24 - "geometry.py"
Cohesion: 0.14
Nodes (15): main(), parse_color(), find_cjk_font(), resolve_font_path(), contains_cjk(), template_hint_for_shape_mode(), text_shape_mode_choices(), default_writing_mode_for_script() (+7 more)

### Community 27 - "SubjectModal"
Cohesion: 0.22
Nodes (4): Architecture & Contracts, Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`), loadImageElement(), SubjectModal

### Community 28 - "geometry_json.py"
Cohesion: 0.05
Nodes (38): Architecture, Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), _build_live_fh6_boundary_masks(), _clamp_crop_rect(), crop_geometry_json_file(), crop_image_file(), _crop_typecode_payload(), _process_shape() (+30 more)

### Community 29 - "curved_trace.py"
Cohesion: 0.16
Nodes (15): build_curved_typecode_shapes(), count_curved_shapes_from_mask(), _decompose_grid_rectangles(), extra_shape_type_codes(), find_convex_corners(), _grid_get(), _make_shape(), _mask_to_grid() (+7 more)

### Community 30 - "prepare_generation_copies"
Cohesion: 0.12
Nodes (12): final_output_json(), generated_jsons(), prepare_generation_copies(), _preprocessed_image_path(), dirs(), TestConcurrentCopyAllocation, run(), run() (+4 more)

### Community 31 - "preview_renderer.py"
Cohesion: 0.14
Nodes (3): _draw_shapes_to_canvas(), _make_shape_mask_f32(), TestTurboBinaryContracts

### Community 32 - "test_draw_export.py"
Cohesion: 0.12
Nodes (8): decode_png_data_url(), DrawMixin, _sanitize_png_filename(), _unique_path(), _DummyController, _sample_png_data_url(), test_decode_png_data_url_validation(), test_save_drawing_png_and_queue_integration()

### Community 33 - "Changelog"
Cohesion: 0.08
Nodes (26): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+18 more)

### Community 34 - "sys"
Cohesion: 0.13
Nodes (13): add_colorbar(), build_accumulator(), generate_standalone_heatmap(), main(), render_comparison(), render_heatmap_image(), render_overlay(), render_preview() (+5 more)

### Community 36 - "tr"
Cohesion: 0.13
Nodes (9): Tasks: `007-self-updater`, tr(), _app_helpers(), _worker(), _worker(), _on_status(), _worker(), _worker() (+1 more)

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.10
Nodes (30): CL_CONTEXT_PLATFORM, cl_event, cl_int, CL_SUCCESS, cl_ulong, FnBuildProgram, FnCreateBuffer, FnCreateCommandQueue (+22 more)

### Community 38 - "struct"
Cohesion: 0.23
Nodes (19): close_handle(), content_hash(), decode_layer(), finite(), hx(), layer_fingerprint_item(), log(), main() (+11 more)

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

### Community 41 - "fh6_typecode_probe.py"
Cohesion: 0.22
Nodes (16): build_contains(), close_handle(), find_pid(), finite(), hx(), is_rw(), iter_regions(), layer_summary() (+8 more)

### Community 42 - "FH6 Layer Dump/Restore Development Notes"
Cohesion: 0.11
Nodes (16): Commands, Current Status, FH6 Layer Dump/Restore Development Notes, Known Stable Fields, Main App Boundary, Next Research Steps, Shape Findings, Unsafe Or Failed Approaches (+8 more)

### Community 43 - "fh6_layer_dump_restore.py"
Cohesion: 0.28
Nodes (17): build_parser(), compare_dumps(), copy_shape_from_layer(), export_dump(), fh6_modules(), find_pid(), iter_layer_pointers(), load_dump_blobs() (+9 more)

### Community 44 - "benchmark_probes.py"
Cohesion: 0.16
Nodes (8): benchmark_texts_for_script(), japanese_benchmark_examples(), JapaneseBenchmarkExample, primary_benchmark_text(), random_benchmark_text(), test_benchmark_texts_for_script(), test_random_benchmark_text_japanese(), test_random_benchmark_text_latin_pool()

### Community 45 - "callApi"
Cohesion: 0.18
Nodes (12): callApi(), listeners, onEvent(), waitForApi(), HANDLES, recommendTemplate(), STANDARD_TEMPLATES, QUICK_SWATCHES (+4 more)

### Community 46 - "_attach_drag_drop"
Cohesion: 0.20
Nodes (4): _apply_win32_dark_titlebar(), _attach_drag_drop(), launch_liquid_glass_ui(), _on_started()

### Community 47 - "pathlib"
Cohesion: 0.22
Nodes (9): drop_duplicate_image_names(), image_name_key(), is_duplicate_image_name(), test_bmp_duplicates_are_rejected_like_other_supported_images(), test_different_extension_is_allowed(), test_drop_keeps_first_occurrence_and_unsupported_files(), test_extension_case_is_normalized(), test_same_stem_and_extension_is_a_duplicate_regardless_of_folder() (+1 more)

### Community 48 - "Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project"
Cohesion: 0.33
Nodes (5): 1. Architectural & Functional Comparison, 2. Real Benchmarks (NVIDIA GeForce RTX 4080 SUPER), 3. Building & Testing the Fork, Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project, Full `balanced` Preset (1800 layers at `1400×1400`)

### Community 49 - "dataclasses"
Cohesion: 0.06
Nodes (21): average_rgb(), ColorFormats, describe_color(), hex_to_rgb(), rgb_to_forza_hsb(), rgb_to_hex(), rgb_to_hsb(), rgb_to_hsl() (+13 more)

### Community 50 - "Any"
Cohesion: 0.12
Nodes (3): _merged_translations(), _serialize_device(), _serialize_setting()

### Community 51 - "fh6_shape_catalog.py"
Cohesion: 0.05
Nodes (45): _candidate_catalog_paths(), catalog_csv_path(), _classify_preview_style(), get_primitive_type_code(), get_square_type_code(), is_known_type_code(), known_type_codes(), load_catalog() (+37 more)

### Community 52 - "test_new_primitives.py"
Cohesion: 0.21
Nodes (8): _drawable_count_payload(), _psnr(), _render_fh6_mesh(), test_gate1_pixel_parity_all_v4_primitives_and_skew(), test_gate1_pixel_parity_triangle_and_half_circle(), test_geometry_json_and_fh6_import_support_triangle_and_half_circle(), test_main_draw_memory_shape_writes_zero_skew_and_u16_shape_id(), test_turbo_generates_new_primitives_end_to_end()

### Community 53 - "geometry.py"
Cohesion: 0.10
Nodes (40): estimate_forza_font_layer_count(), build_geometry_from_mask(), build_geometry_from_text_image(), build_typecode_from_text_image(), build_typecode_from_text_with_options(), count_drawable_trace_layers_from_mask(), count_trace_layers_from_mask(), estimate_layer_count() (+32 more)

### Community 54 - "region_mixin.py"
Cohesion: 0.14
Nodes (5): apply_selection_mask(), create_blank_mask(), _draw_shape_on_mask(), mask_from_canvas_shapes(), test_mask_from_canvas_shapes_applies_rotated_exclude()

### Community 55 - "layer_masks.py"
Cohesion: 0.14
Nodes (14): append_text_masks_to_payload(), boundary_mask_center_specs(), build_boundary_mask_shapes(), is_fh6_mask_shape(), partition_payload_shapes(), shape_mask_enabled(), shape_mask_role(), summarize_payload_layers() (+6 more)

### Community 56 - "fh6_vinyl_resources.py"
Cohesion: 0.70
Nodes (4): load_vinyl_polygons(), resource_path_for_type_code(), type_code_to_resource(), vinyl_resource_roots()

### Community 59 - "LiquidGlassController"
Cohesion: 0.09
Nodes (5): Tasks: Liquid Glass UI, LiquidGlassController, _drain(), test_ingame_preview_data_includes_triangle_and_half_circle(), TestLiquidGlassController

### Community 63 - "main.rs"
Cohesion: 0.09
Nodes (16): save_preview_rgba_png(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), BatchJob, BatchManifest, default_output_prefix(), flush_stdout(), main() (+8 more)

### Community 64 - "Building from Source & Development"
Cohesion: 0.40
Nodes (5): Build & Test the Native Turbo Engine, Build the Standalone One-File EXE, Building from Source & Development, Prerequisites, Run Python Tests & Benchmarks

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

### Community 74 - "workflow.py"
Cohesion: 0.16
Nodes (9): _copy_exe_preview(), load_shapes_from_json(), render_preview(), render_preview_high_quality(), render_shapes_to_array(), _scale_shape_data(), finalize_first_pass(), finalize_region_pass() (+1 more)

### Community 75 - "markdown_sections.py"
Cohesion: 0.17
Nodes (8): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector()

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

### Community 84 - "load_cv2"
Cohesion: 0.24
Nodes (13): image_to_photo(), pil_to_photo(), preview_scale(), preview_size_tuple(), render_geometry_json(), render_geometry_json_pillow(), render_geometry_json_rgba(), render_source_image() (+5 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 87 - "controller.py"
Cohesion: 0.11
Nodes (5): Theme, ui_font_name(), _is_windows_admin(), app_title(), isolated_prefs()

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
Cohesion: 0.19
Nodes (10): coverage_message_key(), format_missing_chars(), validate_text_coverage(), build_geometry_from_text(), build_typecode_from_text(), gb2312_level1_chars(), is_cjk_char(), is_hangul_char() (+2 more)

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 98 - "compute_auto_subject_detail"
Cohesion: 0.23
Nodes (8): _clamp(), compute_auto_subject_detail(), _parse_float(), _parse_int(), resolve_subject_detail_values(), test_auto_detail_adapts_across_all_bundled_turbo_presets(), test_auto_detail_adapts_to_extreme_subject_coverage(), test_auto_mode_reacts_to_setting_changes_while_manual_stays_locked()

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 104 - "main.py"
Cohesion: 0.20
Nodes (12): v2.0.3 / 2026-12-13, _polygon_points_for_shape(), GameProfile, get_profile(), iter_profiles(), draw_memory_shape(), get_pid(), load_geometry() (+4 more)

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 107 - "json_io.rs"
Cohesion: 0.13
Nodes (5): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic(), ShapeRecord

### Community 108 - "numpy"
Cohesion: 0.27
Nodes (7): _apply_preprocess(), _make_shape_alpha_f32(), _make_transparent_png(), test_source_preview_preserves_png_alpha(), test_turbo_does_not_bleed_into_transparent_png_regions(), test_turbo_no_halo_bleed_on_concave_transparent_png(), test_turbo_upscales_small_transparent_png_without_stippling()

### Community 109 - "fonts.py"
Cohesion: 0.06
Nodes (53): _all_font_entries(), _count_text_chars(), default_font_path_for_script(), default_fonts_for_script(), add(), discover_cjk_fonts(), discover_fonts_for_script(), discover_fonts_for_script_cached() (+45 more)

### Community 111 - "cl_uint"
Cohesion: 0.13
Nodes (15): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+7 more)

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 114 - "prepare_first_pass"
Cohesion: 0.17
Nodes (5): _filter_save_at(), modify_ini(), _p(), prepare_first_pass(), test_finalize_region_pass_preserves_v4_shapes_and_no_duplicate_bg()

### Community 115 - "test_turbo_engine_contract.py"
Cohesion: 0.18
Nodes (5): test_transparent_rgba_zeroes_transparent_margin_in_mask(), test_turbo_exe_runs_end_to_end_with_subject_mask(), _write_synthetic_subject_image(), TestBackendEngineResolution, TestEnginePreferences

### Community 116 - "Technical Design"
Cohesion: 0.25
Nodes (6): Implementation Plan: Liquid Glass UI, Technical Design, Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2), Functional Requirements, Goal, Success Criteria

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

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
Cohesion: 0.21
Nodes (8): build_typecode_payload_from_mask(), coerce_text_shape_mode_for_ui(), test_build_typecode_from_mask_circles(), test_build_typecode_from_mask_rectangles_use_square(), test_build_typecode_from_mask_triangles(), test_coerce_text_shape_mode_for_ui_maps_hidden_modes(), test_scaled_trace_preview_upright_orientation(), test_text_shape_mode_ui_choices_are_rectangles_ellipses_circles()

### Community 129 - "luma_band"
Cohesion: 0.33
Nodes (4): v1.6.1 / 2026-05-24, v1.6.6 / 2026-05-26, v1.9.7 / 2026-11-16, luma_band()

### Community 130 - "Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)"
Cohesion: 0.33
Nodes (5): Edge Cases & Compatibility, Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`), Functional Requirements, Hard Gates, Summary

### Community 131 - "dereference_pointer"
Cohesion: 0.47
Nodes (6): calculate_CLivery(), diagnose_livery(), find_livery_signature(), dereference_pointer(), read_long(), scan_block()

### Community 135 - "build_generator_env"
Cohesion: 0.36
Nodes (3): build_generator_env(), _filtered_path(), TestGeneratorEnv

## Knowledge Gaps
- **2 isolated node(s):** `forza-painter-turbo`, `ClProgram<'a>`
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 711 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **27 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClProgram` connect `ClContext` to `opencl_ffi.rs`, `main.rs`, `gpu_engine.rs`, `GpuShape`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Are the 11 inferred relationships involving `LiquidGlassController` (e.g. with `Technical Design` and `Tasks: Liquid Glass UI`) actually correct?**
  _`LiquidGlassController` has 11 INFERRED edges - model-reasoned connections that need verification._
- **What connects `forza-painter-turbo`, `ClProgram<'a>` to the rest of the system?**
  _2 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `SelectionController` be split into smaller, more focused modules?**
  _Cohesion score 0.12096774193548387 - nodes in this community are weakly interconnected._
- **Why does `LiquidGlassController` connect `LiquidGlassController` to `test_draw_export.py`, `SelectionController`, `generator_backend.py`, `RegionPaintMixin`, `tr`, `ExportMixin`, `asset_workspace.py`, `._log_line`, `run`, `._log_line`, `_attach_drag_drop`, `load_ui_preferences`, `Any`, `self_updater.py`, `Technical Design`, `controller.py`, `Path`, `geometry_json.py`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `tr()` (e.g. with `.test_failed_run_does_not_import_anything()` and `.test_stopped_run_does_not_import_anything()`) actually correct?**
  _`tr()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `generator_backend.py` be split into smaller, more focused modules?**
  _Cohesion score 0.11379800853485064 - nodes in this community are weakly interconnected._