# Graph Report - forza-painter-fh6-main  (2026-12-12)

## Corpus Check
- 176 files · ~218,425 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1437 file(s) not represented in the graph (top: (none) 1404, .ini 15, .toml 9)
- WARNING: 1437 of 3021 files seen (48%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 2617 nodes · 6354 edges · 128 communities (107 shown, 21 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 406 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7e4bda64`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TextTab
- SelectionController
- generator_backend.py
- stroke_trace.py
- import_template.py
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
- forza_fonts.py
- render_text_mask
- layer_masks.py
- curved_trace.py
- prepare_generation_copies
- 변경 기록
- 更新日志
- Changelog
- sys
- Changelog
- TextVinylMixin
- opencl_ffi.rs
- struct
- luma_band
- steps
- fh6_typecode_probe.py
- FH6 Layer Dump/Restore Development Notes
- fh6_layer_dump_restore.py
- benchmark_probes.py
- callApi
- launch_liquid_glass_ui
- pathlib
- image_processor.py
- dataclasses
- Any
- fh6_shape_catalog.py
- test_new_primitives.py
- README.es-MX.md
- DiscoveredFont
- README.zh-CN.md
- README.ko-KR.md
- LiquidGlassController
- main.rs
- estimate_typed_text_layers
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- ExportMixin
- InGamePreviewModal
- gpu_engine.rs
- metrics.rs
- image_io.rs
- ClKernel
- SharedColorPalette
- TestTurboBinaryContracts
- Feature Specification: [FEATURE NAME]
- Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)
- Core Principles
- Benchmark Report: `006-turbo-extreme-speed` (v0.3)
- Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)
- Core Principles
- Implementation Plan: [FEATURE]
- image_io.rs
- forza_colors.py
- Tasks: Native GPU Engine (`forza-painter-turbo.exe`)
- Implementation Plan: Dynamic Shape Selection
- controller.py
- load_sym
- Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Tasks: 004-dynamic-shape-selection
- [CHECKLIST TYPE] Checklist: [FEATURE NAME]
- find_font_for_text
- Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)
- forza-painter-turbo
- Implementation Plan: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- text_mixin.py
- Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades
- batch_select.rs
- build_typecode_payload_from_mask
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- tr
- test_text_fonts.py
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- json_io.rs
- ctypes
- fonts.py
- cl_uint
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- build_generator_env
- TestEngineScopedPresets
- fh6_vinyl_resources.py
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- .get_initial_state
- pathlib
- .create_best_gpu
- cl_bitfield
- Technical Design
- cli.rs
- cl_bool

## God Nodes (most connected - your core abstractions)
1. `LiquidGlassController` - 109 edges
2. `tr()` - 56 edges
3. `callApi()` - 47 edges
4. `StateManager` - 37 edges
5. `prepare_generation_copies()` - 33 edges
6. `GenerateTab` - 32 edges
7. `InGamePreviewModal` - 31 edges
8. `OpenClApi` - 30 edges
9. `TextTab` - 30 edges
10. `TextVinylMixin` - 30 edges

## Surprising Connections (you probably didn't know these)
- `v1.9.2 / 2026-06-21` --references--> `prepare_first_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `Technical Design` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/controller.py
- `Tasks: Liquid Glass UI` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/tasks.md → src/ui_bridge/controller.py
- `Technical Design` --references--> `RegionPaintMixin`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/region_mixin.py
- `Architecture` --references--> `ShapeType`  [INFERRED]
  specs/008-turbo-intelligence-v4/plan.md → src/geometry_json.py

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (128 total, 21 thin omitted)

### Community 1 - "SelectionController"
Cohesion: 0.12
Nodes (8): FakeProc, _make_image(), _patch_out_dir(), run_generation(), SelectionController, StoppingProc, TestGenerationSuccessSelection, TestImportListSelection

### Community 2 - "generator_backend.py"
Cohesion: 0.13
Nodes (21): best_geometry_jsons(), build_generator_command(), generated_preview_files(), generator_output_base(), generator_output_dir(), generator_preview_path(), geometry_shape_count(), _get_preprocess_mode() (+13 more)

### Community 3 - "stroke_trace.py"
Cohesion: 0.07
Nodes (56): _angle_diff(), _bar_max_width(), _bar_run_coverage(), build_stroke_typecode_shapes(), _clamp_bar_thickness(), _column_has_pixel(), _component_bounds(), _connected_components() (+48 more)

### Community 4 - "import_template.py"
Cohesion: 0.13
Nodes (14): attach_text_generation_metadata(), dominant_template_shape_byte(), _parse_shape_type_code(), required_template_shape_byte(), template_shape_byte_for_generation(), type_code_to_template_shape_byte(), uses_square_template(), test_attach_text_generation_metadata() (+6 more)

### Community 5 - "char_libraries.py"
Cohesion: 0.09
Nodes (25): _chars_in_ranges(), filter_library(), filtered_char_count(), hangul_library(), hanzi_library(), hiragana_library(), _is_kana_char(), _is_kanji_char() (+17 more)

### Community 6 - "asset_workspace.py"
Cohesion: 0.08
Nodes (50): canonicalize_generator_json_outputs(), clear_all_filter_previews(), clear_all_tier1(), clear_all_tier2(), _clear_directory(), clear_legacy_ephemeral(), clear_legacy_session_cache(), _clear_tree() (+42 more)

### Community 7 - "pixel_art_geometry.py"
Cohesion: 0.10
Nodes (40): _analyze_payload_shapes(), analyze_pixel_art(), analyze_pixel_art_json(), build_typecode_json_from_grid(), build_typecode_json_from_path(), build_typecode_payload(), _clamp_byte(), _color_key() (+32 more)

### Community 8 - "fh6_probe.py"
Cohesion: 0.13
Nodes (52): auto_locate_count_table(), collect_count_addresses(), collect_memory_transition_matches(), compare_count_snapshot(), compare_memory_snapshot(), default_transition_candidates_path(), find_best_table_near_count(), find_best_table_near_count_fast() (+44 more)

### Community 10 - "bench_generators.py"
Cohesion: 0.10
Nodes (24): is_text_vinyl_typecode_json(), load_session_location(), typecode_shape_count(), load_geometry_payload(), _apply_preprocess(), _make_shape_alpha_f32(), PreprocessError, _build_bench_ini() (+16 more)

### Community 11 - "make_device"
Cohesion: 0.08
Nodes (16): device_env_overrides(), _device_number(), _enumerate_devices(), find_device(), find_device_by_label(), GpuDevice, _info_text(), list_gpu_devices() (+8 more)

### Community 12 - "run"
Cohesion: 0.11
Nodes (5): FakeController, run(), TestIncompleteResults, TestOutcomeAggregation, TestWorkerExceptions

### Community 13 - "._log_line"
Cohesion: 0.14
Nodes (7): _is_generation_stopped(), _worker(), _worker(), _on_status(), _handle_line(), _reader(), _job_runner()

### Community 15 - "load_ui_preferences"
Cohesion: 0.09
Nodes (15): _clamp_channel(), get_last_color(), load_saved_colors(), _normalize_entry(), save_palette(), _serialize_rgba(), _default_preferences(), load_ui_preferences() (+7 more)

### Community 16 - "app.py"
Cohesion: 0.09
Nodes (33): draw_preview_ellipse_pillow(), draw_preview_rotated_rect_pillow(), _fallback_typecode_polygons(), game_processes(), image_to_photo(), is_typecode_json(), is_typecode_payload(), main() (+25 more)

### Community 17 - "StateManager"
Cohesion: 0.06
Nodes (11): v1.9.2 / 2026-06-21, resolve_generator_exe(), StateManager, finalize(), get_status(), _p(), prepare_first_pass(), prepare_region_pass() (+3 more)

### Community 18 - "geometry_json.py"
Cohesion: 0.09
Nodes (17): Architecture, Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), _extract_shapes(), _infer_size(), _looks_like_background(), _normalize_color(), _normalize_data(), normalize_geometry_payload() (+9 more)

### Community 19 - "self_updater.py"
Cohesion: 0.06
Nodes (33): Architecture Overview, Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`), resolve_app_paths(), _app_helpers(), build_frozen_updater_ps1(), build_source_relaunch_ps1(), _can_auto_install(), check_github_update() (+25 more)

### Community 20 - "main.py"
Cohesion: 0.09
Nodes (24): GameProfile, get_profile(), iter_profiles(), calculate_CLivery(), diagnose_livery(), draw_memory_shape(), find_livery_signature(), get_pid() (+16 more)

### Community 21 - "fh6_typecode_import.py"
Cohesion: 0.07
Nodes (48): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector() (+40 more)

### Community 22 - "GpuShape"
Cohesion: 0.15
Nodes (7): adaptive_pad(), build_shape_precomp(), GpuEngine, GpuSession, GpuShape, evaluate_and_verify_wave(), is_compact_shape()

### Community 23 - "README.md"
Cohesion: 0.08
Nodes (24): 1. Architectural & Functional Comparison, 2. Real Benchmarks (NVIDIA GeForce RTX 4080 SUPER), 3. Building & Testing the Fork, Forza Painter FH6 — Turbo GPU Fork: Comparison with the Original Project, Full `balanced` Preset (1800 layers at `1400×1400`), Build & Test the Native Turbo Engine, Build the Standalone One-File EXE, Building from Source & Development (+16 more)

### Community 24 - "geometry.py"
Cohesion: 0.18
Nodes (25): build_geometry_from_mask(), build_geometry_from_text(), build_geometry_from_text_image(), build_typecode_from_text_image(), estimate_layer_count(), _fh6_type_code_for_shape_mode(), _glyph_bbox(), is_text_typecode_payload() (+17 more)

### Community 26 - "forza_fonts.py"
Cohesion: 0.15
Nodes (19): ShapeCatalogEntry, build_typecode_from_forza_font(), estimate_forza_font_layer_count(), forza_font_family(), forza_font_label(), _glyph_keys_for_char(), _glyph_lookup_index(), _glyph_shape() (+11 more)

### Community 27 - "render_text_mask"
Cohesion: 0.13
Nodes (17): main(), parse_color(), find_cjk_font(), format_missing_chars(), resolve_font_path(), build_typecode_from_text(), contains_cjk(), template_hint_for_shape_mode() (+9 more)

### Community 28 - "layer_masks.py"
Cohesion: 0.12
Nodes (19): append_text_masks_to_payload(), boundary_mask_center_specs(), build_boundary_mask_shapes(), is_fh6_mask_shape(), make_fh6_mask_shape(), partition_payload_shapes(), shape_mask_enabled(), shape_mask_role() (+11 more)

### Community 29 - "curved_trace.py"
Cohesion: 0.12
Nodes (19): build_curved_typecode_shapes(), count_curved_shapes_from_mask(), _decompose_grid_rectangles(), extra_shape_type_codes(), find_convex_corners(), _grid_get(), _make_shape(), _mask_to_grid() (+11 more)

### Community 30 - "prepare_generation_copies"
Cohesion: 0.12
Nodes (12): final_output_json(), generated_jsons(), prepare_generation_copies(), _preprocessed_image_path(), dirs(), TestConcurrentCopyAllocation, run(), run() (+4 more)

### Community 31 - "변경 기록"
Cohesion: 0.08
Nodes (26): v1.1.1 / 2026-05-20, v1.2.0 / 2026-05-20, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22 (+18 more)

### Community 32 - "更新日志"
Cohesion: 0.08
Nodes (26): v1.1.1 / 2026-05-20, v1.2.0 / 2026-05-20, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22 (+18 more)

### Community 33 - "Changelog"
Cohesion: 0.08
Nodes (25): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+17 more)

### Community 34 - "sys"
Cohesion: 0.18
Nodes (9): add_colorbar(), build_accumulator(), generate_standalone_heatmap(), main(), render_comparison(), render_heatmap_image(), render_overlay(), render_preview() (+1 more)

### Community 35 - "Changelog"
Cohesion: 0.08
Nodes (25): Changelog, v1.1.1 / 2026-05-20, v1.2.0 / 2026-05-20, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22 (+17 more)

### Community 36 - "TextVinylMixin"
Cohesion: 0.13
Nodes (11): text_vinyl_workspace(), write_manifest(), coverage_message_key(), discover_fonts_for_script_cached(), text_contains_hangul(), _serialize_color(), _serialize_font(), TextVinylMixin (+3 more)

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.10
Nodes (30): CL_CONTEXT_PLATFORM, cl_event, cl_int, CL_SUCCESS, cl_ulong, FnBuildProgram, FnCreateBuffer, FnCreateCommandQueue (+22 more)

### Community 38 - "struct"
Cohesion: 0.23
Nodes (19): close_handle(), content_hash(), decode_layer(), finite(), hx(), layer_fingerprint_item(), log(), main() (+11 more)

### Community 39 - "luma_band"
Cohesion: 0.17
Nodes (10): v1.6.1 / 2026-05-24, v1.6.6 / 2026-05-26, v1.9.7 / 2026-11-16, v1.6.1 / 2026-05-24, v1.6.6 / 2026-05-26, v1.6.1 / 2026-05-24, v1.6.6 / 2026-05-26, v1.6.1 / 2026-05-24 (+2 more)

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
Cohesion: 0.15
Nodes (8): benchmark_texts_for_script(), japanese_benchmark_examples(), JapaneseBenchmarkExample, primary_benchmark_text(), random_benchmark_text(), test_benchmark_texts_for_script(), test_random_benchmark_text_japanese(), test_random_benchmark_text_latin_pool()

### Community 45 - "callApi"
Cohesion: 0.18
Nodes (6): callApi(), listeners, onEvent(), waitForApi(), ExportTab, ImportTab

### Community 46 - "launch_liquid_glass_ui"
Cohesion: 0.20
Nodes (4): _apply_win32_dark_titlebar(), _attach_drag_drop(), launch_liquid_glass_ui(), _on_started()

### Community 47 - "pathlib"
Cohesion: 0.21
Nodes (9): drop_duplicate_image_names(), image_name_key(), is_duplicate_image_name(), test_bmp_duplicates_are_rejected_like_other_supported_images(), test_different_extension_is_allowed(), test_drop_keeps_first_occurrence_and_unsupported_files(), test_extension_case_is_normalized(), test_same_stem_and_extension_is_a_duplicate_regardless_of_folder() (+1 more)

### Community 48 - "image_processor.py"
Cohesion: 0.13
Nodes (9): apply_selection_mask(), create_blank_mask(), _draw_shape_on_mask(), mask_from_canvas_shapes(), prune_shapes_for_region(), test_mask_from_canvas_shapes_applies_rotated_exclude(), test_prune_shapes_counts_drawable_type1_and_excludes_bg(), test_prune_shapes_for_region_keeps_elongated_rotated_ellipse() (+1 more)

### Community 49 - "dataclasses"
Cohesion: 0.08
Nodes (12): Color, Shape, get_preset(), normalize_preset_id(), TextVinylPreset, TestColor, TestShape, test_cjk_presets_fit_layer_budget_and_cap_layers() (+4 more)

### Community 50 - "Any"
Cohesion: 0.13
Nodes (4): Tasks: `007-self-updater`, _worker(), _serialize_device(), test_controller_check_updates_force_and_busy_guard()

### Community 51 - "fh6_shape_catalog.py"
Cohesion: 0.17
Nodes (13): _candidate_catalog_paths(), catalog_csv_path(), _classify_preview_style(), get_primitive_type_code(), get_square_type_code(), is_known_type_code(), known_type_codes(), load_catalog() (+5 more)

### Community 52 - "test_new_primitives.py"
Cohesion: 0.20
Nodes (8): render_preview_high_quality(), _drawable_count_payload(), _psnr(), _render_fh6_mesh(), test_gate1_pixel_parity_all_v4_primitives_and_skew(), test_gate1_pixel_parity_triangle_and_half_circle(), test_geometry_json_and_fh6_import_support_triangle_and_half_circle(), test_turbo_generates_new_primitives_end_to_end()

### Community 53 - "README.es-MX.md"
Cohesion: 0.18
Nodes (9): Archivos de ejecución, Generar JSON, Importar JSON, Inicio rápido, Pintura por Regiones Experimental (Region Paint), Recursos, Reglas importantes, Solución de problemas (+1 more)

### Community 54 - "DiscoveredFont"
Cohesion: 0.16
Nodes (14): discover_fonts_for_script(), DiscoveredFont, filter_font_labels(), filter_fonts_for_script(), font_matches_script(), FontRecommendation, _fonts_for_recommendation(), rank_fonts_for_text() (+6 more)

### Community 55 - "README.zh-CN.md"
Cohesion: 0.18
Nodes (10): 从源码构建, 实验性区域绘制 (Region Paint), 导入 JSON, 常见问题, 必须注意, 快速开始, 效果预览, 生成 JSON (+2 more)

### Community 56 - "README.ko-KR.md"
Cohesion: 0.20
Nodes (9): JSON 가져오기, JSON 생성, 런타임 파일 위치, 리소스, 문제 해결, 미리보기, 빠른 시작, 실험적 영역 페인트 (Region Paint) (+1 more)

### Community 59 - "LiquidGlassController"
Cohesion: 0.10
Nodes (5): Tasks: Liquid Glass UI, LiquidGlassController, _drain(), test_ingame_preview_data_includes_triangle_and_half_circle(), TestLiquidGlassController

### Community 63 - "main.rs"
Cohesion: 0.09
Nodes (19): MAX_CANDIDATES_PER_STEP, prim_index(), save_preview_rgba_png(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), BatchJob, BatchManifest, default_output_prefix() (+11 more)

### Community 64 - "estimate_typed_text_layers"
Cohesion: 0.18
Nodes (14): build_typecode_from_text_with_options(), count_drawable_trace_layers_from_mask(), count_trace_layers_from_mask(), estimate_typed_text_layers(), normalize_text_trace_method(), resolve_cell_size_for_layer_budget(), resolve_text_trace_pipeline(), text_trace_method_choices() (+6 more)

### Community 65 - "common.ps1"
Cohesion: 0.16
Nodes (20): ConvertTo-AsciiJson(), Find-SpecifyRoot(), Format-SpecKitCommand(), Get-CurrentBranch(), Get-FeaturePathsEnv(), Get-InvokeSeparator(), Get-NormalizedPriority(), Get-Python3Command() (+12 more)

### Community 66 - "Tasks: [FEATURE NAME]"
Cohesion: 0.07
Nodes (26): Dependencies & Execution Order, Format: `[ID] [P?] [Story] Description`, Implementation for User Story 1, Implementation for User Story 2, Implementation for User Story 3, Implementation Strategy, Incremental Delivery, MVP First (User Story 1 Only) (+18 more)

### Community 67 - "ClContext"
Cohesion: 0.14
Nodes (8): cl_command_queue, cl_context, cl_mem, cl_program, ClBuffer, ClContext, ClProgram, info_string()

### Community 70 - "gpu_engine.rs"
Cohesion: 0.25
Nodes (13): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), EVAL_WG_SIZE, gpu_shape_to_record(), MAX_HC_MUTANTS_PER_SEED, NUM_PRIMS, REDUCE_CHUNK (+5 more)

### Community 71 - "metrics.rs"
Cohesion: 0.33
Nodes (9): compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab(), srgb_to_linear_lut() (+1 more)

### Community 72 - "image_io.rs"
Cohesion: 0.23
Nodes (3): GeneratorSettings, parse_bool(), parses_all_ini_keys()

### Community 73 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 75 - "TestTurboBinaryContracts"
Cohesion: 0.14
Nodes (3): _draw_shapes_to_canvas(), _make_shape_mask_f32(), TestTurboBinaryContracts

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
Cohesion: 0.15
Nodes (13): ALPHA_OPAQUE_THRESHOLD, bleed_transparent_rgb(), bleed_transparent_rgb_propagates_interior_color(), compute_outside_distance_field(), compute_outside_distance_field_measures_chamfer_distance(), load_target_image(), load_target_image_respects_allow_upscale(), load_target_image_with_dims() (+5 more)

### Community 84 - "forza_colors.py"
Cohesion: 0.27
Nodes (9): average_rgb(), ColorFormats, describe_color(), hex_to_rgb(), rgb_to_forza_hsb(), rgb_to_hex(), rgb_to_hsb(), rgb_to_hsl() (+1 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 87 - "controller.py"
Cohesion: 0.11
Nodes (4): Theme, ui_font_name(), app_title(), isolated_prefs()

### Community 88 - "load_sym"
Cohesion: 0.52
Nodes (4): GetProcAddress(), load_opt_sym(), load_sym(), LoadLibraryA()

### Community 89 - "Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`), Scope, Summary

### Community 91 - "[CHECKLIST TYPE] Checklist: [FEATURE NAME]"
Cohesion: 0.40
Nodes (4): [Category 1], [Category 2], [CHECKLIST TYPE] Checklist: [FEATURE NAME], Notes

### Community 92 - "find_font_for_text"
Cohesion: 0.19
Nodes (12): find_font_for_text(), estimate_traced_text_layers(), count_stroke_layers_from_mask(), _nearest_cardinal_angle(), test_normalize_strokes_mode(), test_overlap_latin_string_uses_cardinal_angles_only(), test_overlap_mode_fewer_layers_than_grid_for_latin(), test_skeleton_trace_method_uses_stroke_payload() (+4 more)

### Community 93 - "Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 500-Layer Comparison (Gates 2, 3, and 4), Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers) on Turbo

### Community 96 - "text_mixin.py"
Cohesion: 0.29
Nodes (3): gb2312_level1_chars(), is_cjk_char(), text_scripts()

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 98 - "batch_select.rs"
Cohesion: 0.33
Nodes (8): adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), resolve_post_hc_overlaps(), select_disjoint_batch(), selects_non_overlapping_within_threshold()

### Community 99 - "build_typecode_payload_from_mask"
Cohesion: 0.24
Nodes (7): build_typecode_payload_from_mask(), coerce_text_shape_mode_for_ui(), test_build_typecode_from_mask_circles(), test_build_typecode_from_mask_rectangles_use_square(), test_build_typecode_from_mask_triangles(), test_coerce_text_shape_mode_for_ui_maps_hidden_modes(), test_text_shape_mode_ui_choices_are_rectangles_ellipses_circles()

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 103 - "tr"
Cohesion: 0.19
Nodes (3): tr(), _app_helpers(), _worker()

### Community 104 - "test_text_fonts.py"
Cohesion: 0.15
Nodes (9): _name_latin_tags(), _name_looks_latin(), open_system_font_settings(), test_missing_glyphs_checks_latin_characters(), test_name_looks_latin_accepts_text_faces(), test_name_looks_latin_rejects_icon_fonts(), test_open_system_font_settings_falls_back_to_fonts_folder(), test_open_system_font_settings_uses_windows_settings_uri() (+1 more)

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
Cohesion: 0.12
Nodes (29): _all_font_entries(), _count_text_chars(), default_font_path_for_script(), default_fonts_for_script(), add(), discover_cjk_fonts(), discover_latin_fonts(), _discovered_font_from_path() (+21 more)

### Community 111 - "cl_uint"
Cohesion: 0.13
Nodes (15): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+7 more)

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 114 - "build_generator_env"
Cohesion: 0.36
Nodes (3): build_generator_env(), _filtered_path(), TestGeneratorEnv

### Community 116 - "fh6_vinyl_resources.py"
Cohesion: 0.70
Nodes (4): load_vinyl_polygons(), resource_path_for_type_code(), type_code_to_resource(), vinyl_resource_roots()

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

### Community 122 - ".get_initial_state"
Cohesion: 0.12
Nodes (4): turbo_generator_available(), _is_windows_admin(), _merged_translations(), _serialize_setting()

### Community 123 - "pathlib"
Cohesion: 0.09
Nodes (11): _filter_save_at(), modify_ini(), _copy_exe_preview(), load_shapes_from_json(), render_preview(), render_shapes_to_array(), finalize_first_pass(), finalize_region_pass() (+3 more)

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

### Community 130 - "cl_bool"
Cohesion: 0.67
Nodes (3): cl_bool, CL_FALSE, CL_TRUE

## Knowledge Gaps
- **2 isolated node(s):** `ClProgram<'a>`, `forza-painter-turbo`
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 766 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **21 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `luma_band()` connect `luma_band` to `bench_generators.py`, `controller.py`?**
  _High betweenness centrality (0.052) - this node is a cross-community bridge._
- **Are the 9 inferred relationships involving `LiquidGlassController` (e.g. with `Technical Design` and `Tasks: Liquid Glass UI`) actually correct?**
  _`LiquidGlassController` has 9 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ClProgram<'a>`, `forza-painter-turbo` to the rest of the system?**
  _2 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `SelectionController` be split into smaller, more focused modules?**
  _Cohesion score 0.12096774193548387 - nodes in this community are weakly interconnected._
- **Why does `LiquidGlassController` connect `LiquidGlassController` to `SelectionController`, `generator_backend.py`, `ExportMixin`, `TextVinylMixin`, `tr`, `run`, `._log_line`, `launch_liquid_glass_ui`, `load_ui_preferences`, `StateManager`, `Any`, `controller.py`, `.get_initial_state`, `Technical Design`?**
  _High betweenness centrality (0.049) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `tr()` (e.g. with `.test_failed_run_does_not_import_anything()` and `.test_stopped_run_does_not_import_anything()`) actually correct?**
  _`tr()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `generator_backend.py` be split into smaller, more focused modules?**
  _Cohesion score 0.13257575757575757 - nodes in this community are weakly interconnected._