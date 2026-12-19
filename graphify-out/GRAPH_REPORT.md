# Graph Report - forza-painter-fh6-enhanced  (2026-12-19)

## Corpus Check
- 231 files · ~299,313 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1431 file(s) not represented in the graph (top: (none) 1404, .toml 9, .ini 8)
- WARNING: 1431 of 3071 files seen (47%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 3658 nodes · 9330 edges · 161 communities (128 shown, 33 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 648 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f649ed76`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TextTab
- compute_window_geometry
- text_mixin.py
- stroke_trace.py
- geometry_json.py
- char_libraries.py
- forza_fonts.py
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
- prepare_generation_copies
- asset_workspace.py
- TextVinylMixin
- theme.rs
- fh6_typecode_import.py
- GpuShape
- README.md
- heatmap.py
- .init
- DrawTab
- Changelog
- fonts.py
- curved_trace.py
- generator_backend.py
- geometry.py
- preview_renderer.py
- Any
- import_template.py
- CropModal
- image_util.rs
- opencl_ffi.rs
- struct
- ImportTab
- steps
- fh6_typecode_probe.py
- FH6 Layer Dump/Restore Development Notes
- fh6_layer_dump_restore.py
- benchmark_probes.py
- callApi
- self_updater.py
- utils.py
- tr
- dataclasses
- draw
- json_io.rs
- rpc.rs
- json
- RegionPaintMixin
- image_util.rs
- test_self_updater.py
- LiquidGlassController
- main.rs
- draw
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- ExportMixin
- InGamePreviewModal
- gpu_engine.rs
- metrics.rs
- main
- cl_uint
- fh6_shape_catalog.py
- app.rs
- Feature Specification: [FEATURE NAME]
- Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)
- Core Principles
- Benchmark Report: `006-turbo-extreme-speed` (v0.3)
- Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)
- Core Principles
- Implementation Plan: [FEATURE]
- image_io.rs
- crop_tools.py
- Tasks: Native GPU Engine (`forza-painter-turbo.exe`)
- Implementation Plan: Dynamic Shape Selection
- pathlib
- SharedColorPalette
- Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Tasks: 004-dynamic-shape-selection
- [CHECKLIST TYPE] Checklist: [FEATURE NAME]
- test_modules_hardening.py
- Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)
- runner.rs
- Implementation Plan: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- build_typecode_payload_from_mask
- Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades
- compute_auto_subject_detail
- super
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- SelectionController
- test_core_hardening.py
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- ctypes
- preprocess.rs
- subject.rs
- ClKernel
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- webview_host.py
- crop.rs
- json_renderer.rs
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- region.rs
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- main.py
- TestPreviewPollingAndLocks
- get_preset
- build_generator_env
- fh6_vinyl_resources.py
- cli.rs
- .create_best_gpu
- presets.rs
- Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)
- StagingSlot<'_, T>
- 010-turbo-subject-focus/tasks.md
- ForzaPainterApp
- Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)
- Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)
- draw
- c_void
- widgets.rs
- SubjectModal
- Implementation Plan: Turbo Quality v5 (`011-turbo-quality-v5`)
- 011-turbo-quality-v5/tasks.md
- batch_select.rs
- text.rs
- ingame_preview.rs
- StateManager
- forza-painter-engine
- StatusKind
- forza-painter-core
- test_new_primitives.py
- ShapeType
- test_app_paths.py
- cl_bitfield
- test_draw_export.py
- ui/src/main.rs
- QueueRowAction

## God Nodes (most connected - your core abstractions)
1. `LiquidGlassController` - 140 edges
2. `callApi()` - 61 edges
3. `tr()` - 57 edges
4. `ForzaPainterApp` - 49 edges
5. `DrawTab` - 41 edges
6. `StateManager` - 41 edges
7. `GenerateTab` - 39 edges
8. `draw()` - 38 edges
9. `load_ui_preferences()` - 38 edges
10. `InGamePreviewModal` - 35 edges

## Surprising Connections (you probably didn't know these)
- `v1.9.2 / 2026-06-21` --references--> `prepare_first_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `Technical Design` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/controller.py
- `Tasks: Liquid Glass UI` --references--> `LiquidGlassController`  [INFERRED]
  specs/003-liquid-glass-ui/tasks.md → src/ui_bridge/controller.py
- `Technical Design` --references--> `RegionPaintMixin`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/region_mixin.py
- `Technical Design` --references--> `TextVinylMixin`  [INFERRED]
  specs/003-liquid-glass-ui/plan.md → src/ui_bridge/text_mixin.py

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (161 total, 33 thin omitted)

### Community 1 - "compute_window_geometry"
Cohesion: 0.14
Nodes (11): _adaptive_min_size(), _clamp(), compute_window_geometry(), _extract_frame_rect(), get_logical_work_areas(), _parse_int(), _win32_primary_work_area(), WindowGeometry (+3 more)

### Community 2 - "text_mixin.py"
Cohesion: 0.14
Nodes (15): average_rgb(), ColorFormats, describe_color(), hex_to_rgb(), rgb_to_forza_hsb(), rgb_to_hex(), rgb_to_hsb(), rgb_to_hsl() (+7 more)

### Community 3 - "stroke_trace.py"
Cohesion: 0.05
Nodes (68): _angle_diff(), _bar_max_width(), _bar_run_coverage(), build_stroke_typecode_shapes(), _circular_mean_deg_180(), _clamp_bar_thickness(), _column_has_pixel(), _component_bounds() (+60 more)

### Community 4 - "geometry_json.py"
Cohesion: 0.09
Nodes (16): drawable_shape_count(), _extract_shapes(), _infer_size(), _looks_like_background(), _normalize_color(), _normalize_data(), normalize_geometry_payload(), _normalize_shape() (+8 more)

### Community 5 - "char_libraries.py"
Cohesion: 0.09
Nodes (25): _chars_in_ranges(), filter_library(), filtered_char_count(), hangul_library(), hanzi_library(), hiragana_library(), _is_kana_char(), _is_kanji_char() (+17 more)

### Community 6 - "forza_fonts.py"
Cohesion: 0.12
Nodes (21): ShapeCatalogEntry, build_typecode_from_forza_font(), estimate_forza_font_layer_count(), forza_font_family(), forza_font_label(), _glyph_keys_for_char(), _glyph_lookup_index(), _glyph_shape() (+13 more)

### Community 7 - "pixel_art_geometry.py"
Cohesion: 0.09
Nodes (41): _analyze_payload_shapes(), analyze_pixel_art(), analyze_pixel_art_json(), build_typecode_json_from_grid(), build_typecode_json_from_path(), build_typecode_payload(), _clamp_byte(), _color_key() (+33 more)

### Community 8 - "fh6_probe.py"
Cohesion: 0.13
Nodes (52): auto_locate_count_table(), collect_count_addresses(), collect_memory_transition_matches(), compare_count_snapshot(), compare_memory_snapshot(), default_transition_candidates_path(), find_best_table_near_count(), find_best_table_near_count_fast() (+44 more)

### Community 10 - "subject_mask.py"
Cohesion: 0.08
Nodes (43): _apply_alpha_and_feather(), _build_mask_payload(), _build_overlay_data_url(), _compute_coverage(), detect_subject_mask(), _detect_subject_mask_cv(), _detect_subject_mask_onnx(), _encode_gray_png_data_url() (+35 more)

### Community 11 - "make_device"
Cohesion: 0.08
Nodes (16): device_env_overrides(), _device_number(), _enumerate_devices(), find_device(), find_device_by_label(), GpuDevice, _info_text(), list_gpu_devices() (+8 more)

### Community 12 - "run"
Cohesion: 0.10
Nodes (5): FakeController, run(), TestIncompleteResults, TestOutcomeAggregation, TestWorkerExceptions

### Community 13 - "tr"
Cohesion: 0.15
Nodes (11): _is_generation_stopped(), _handle_line(), _drain(), _reader(), _job_runner(), _drain(), _finalize_job(), _flush_pending() (+3 more)

### Community 15 - "load_ui_preferences"
Cohesion: 0.08
Nodes (19): _clamp_channel(), get_last_color(), load_saved_colors(), _normalize_entry(), save_palette(), _serialize_rgba(), launch_liquid_glass_ui(), _on_closing() (+11 more)

### Community 16 - "app.py"
Cohesion: 0.09
Nodes (37): draw_preview_ellipse_pillow(), draw_preview_rotated_rect_pillow(), _fallback_typecode_polygons(), game_processes(), image_to_photo(), is_typecode_json(), is_typecode_payload(), main() (+29 more)

### Community 17 - "prepare_generation_copies"
Cohesion: 0.13
Nodes (11): final_output_json(), generated_jsons(), prepare_generation_copies(), dirs(), TestConcurrentCopyAllocation, run(), run(), TestExactJsonOwnership (+3 more)

### Community 18 - "asset_workspace.py"
Cohesion: 0.09
Nodes (47): canonicalize_generator_json_outputs(), clear_all_filter_previews(), clear_all_tier1(), clear_all_tier2(), _clear_directory(), clear_legacy_ephemeral(), clear_legacy_session_cache(), _clear_tree() (+39 more)

### Community 19 - "TextVinylMixin"
Cohesion: 0.14
Nodes (9): text_vinyl_workspace(), workspace_source_file(), write_manifest(), _serialize_color(), _serialize_font(), TextVinylMixin, _worker(), _worker() (+1 more)

### Community 20 - "theme.rs"
Cohesion: 0.07
Nodes (22): ANIM_FAST, ANIM_MED, apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill(), base_fonts_include_cjk_fallbacks_when_available(), build_base_fonts(), CARD_PAD, CJK_LOADED, FONT_SEMIBOLD (+14 more)

### Community 21 - "fh6_typecode_import.py"
Cohesion: 0.05
Nodes (46): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector() (+38 more)

### Community 22 - "GpuShape"
Cohesion: 0.13
Nodes (5): build_shape_precomp(), GpuSession<'a>, GpuShape, PendingPreview, StagingSlot<'a, T>

### Community 23 - "README.md"
Cohesion: 0.17
Nodes (11): Architecture & Native Rust Roadmap, Build Rust Workspace (`engine` + `ui`), Building from Source & Testing, Features, License, Prerequisites, Presets (`config/settings/`), Quick Start (+3 more)

### Community 24 - "heatmap.py"
Cohesion: 0.09
Nodes (9): add_colorbar(), generate_standalone_heatmap(), main(), render_comparison(), render_heatmap_image(), render_overlay(), load_normalized_geometry(), TestEngineScopedPresets (+1 more)

### Community 27 - "Changelog"
Cohesion: 0.06
Nodes (36): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+28 more)

### Community 28 - "fonts.py"
Cohesion: 0.06
Nodes (58): _all_font_entries(), _count_text_chars(), default_font_path_for_script(), default_fonts_for_script(), add(), discover_cjk_fonts(), discover_fonts_for_script(), discover_fonts_for_script_cached() (+50 more)

### Community 29 - "curved_trace.py"
Cohesion: 0.16
Nodes (15): build_curved_typecode_shapes(), count_curved_shapes_from_mask(), _decompose_grid_rectangles(), extra_shape_type_codes(), find_convex_corners(), _grid_get(), _make_shape(), _mask_to_grid() (+7 more)

### Community 30 - "generator_backend.py"
Cohesion: 0.10
Nodes (25): best_geometry_jsons(), build_generator_command(), generated_preview_files(), generator_available(), generator_output_base(), generator_output_dir(), generator_preview_path(), geometry_shape_count() (+17 more)

### Community 31 - "geometry.py"
Cohesion: 0.09
Nodes (44): main(), parse_color(), find_cjk_font(), format_missing_chars(), validate_text_coverage(), build_geometry_from_mask(), build_geometry_from_text(), build_geometry_from_text_image() (+36 more)

### Community 32 - "preview_renderer.py"
Cohesion: 0.09
Nodes (18): v2.0.3 / 2026-12-13, build_accumulator(), render_preview(), _copy_exe_preview(), _draw_shapes_to_canvas(), load_shapes_from_json(), _make_shape_alpha_f32(), _make_shape_mask_f32() (+10 more)

### Community 33 - "Any"
Cohesion: 0.09
Nodes (3): _merged_translations(), _serialize_device(), _serialize_setting()

### Community 34 - "import_template.py"
Cohesion: 0.13
Nodes (14): attach_text_generation_metadata(), dominant_template_shape_byte(), _parse_shape_type_code(), required_template_shape_byte(), template_shape_byte_for_generation(), type_code_to_template_shape_byte(), uses_square_template(), test_attach_text_generation_metadata() (+6 more)

### Community 36 - "image_util.rs"
Cohesion: 0.11
Nodes (7): DecodeJob, DecodeSource, Path, VinylJsonFile, VinylJsonParsed, draw_checkerboard_circle(), ensure_checker_texture()

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.08
Nodes (36): cl_bool, CL_COMPLETE, CL_CONTEXT_PLATFORM, CL_FALSE, cl_int, CL_SUCCESS, CL_TRUE, cl_ulong (+28 more)

### Community 38 - "struct"
Cohesion: 0.23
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

### Community 46 - "self_updater.py"
Cohesion: 0.11
Nodes (32): Architecture Overview, Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`), fetch_text_url(), _app_helpers(), build_frozen_updater_ps1(), build_source_relaunch_ps1(), _can_auto_install(), _check_directory_writable() (+24 more)

### Community 47 - "utils.py"
Cohesion: 0.21
Nodes (9): drop_duplicate_image_names(), image_name_key(), is_duplicate_image_name(), test_bmp_duplicates_are_rejected_like_other_supported_images(), test_different_extension_is_allowed(), test_drop_keeps_first_occurrence_and_unsupported_files(), test_extension_case_is_normalized(), test_same_stem_and_extension_is_a_duplicate_regardless_of_folder() (+1 more)

### Community 48 - "tr"
Cohesion: 0.12
Nodes (11): Tasks: `007-self-updater`, tr(), _app_helpers(), _worker(), _worker(), _on_status(), _worker(), _worker() (+3 more)

### Community 49 - "dataclasses"
Cohesion: 0.12
Nodes (5): Color, Shape, draw_memory_shape(), TestColor, TestShape

### Community 50 - "draw"
Cohesion: 0.13
Nodes (13): draw(), SavePresetModal, SavePresetResult, None, Save, validate_preset_name(), draw(), UpdateAction (+5 more)

### Community 51 - "json_io.rs"
Cohesion: 0.09
Nodes (10): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic(), ShapeRecord, checkpoint_worker_saves_fifo_and_surfaces_errors(), CheckpointQueue, CheckpointWorker (+2 more)

### Community 52 - "rpc.rs"
Cohesion: 0.12
Nodes (6): BackendMsg, Disconnected, Event, Response, find_python_and_server(), RpcClient

### Community 53 - "json"
Cohesion: 0.13
Nodes (14): is_text_vinyl_typecode_json(), load_session_location(), _typecode_preview_shapes(), typecode_shape_count(), load_geometry_payload(), finalize_region_pass(), test_curved_trace_half_circle_range(), test_finalize_region_pass_empty_output_preserves_state() (+6 more)

### Community 55 - "image_util.rs"
Cohesion: 0.10
Nodes (19): PendingRpc, AsyncImageDecoder, CacheKey, decode_to_color_image(), DecodedImage, DecodeOutcome, FallbackJsonRpc, Ready (+11 more)

### Community 56 - "test_self_updater.py"
Cohesion: 0.08
Nodes (5): _FakeHttpResponse, test_cleanup_stale_updates_respects_min_age_and_writable_check(), test_detect_bootloader_pid_ignores_access_denied(), test_download_update_asset_verifies_sha256_and_rejects_untrusted(), test_spawn_detached_powershell_flags_and_path()

### Community 59 - "LiquidGlassController"
Cohesion: 0.08
Nodes (4): Tasks: Liquid Glass UI, LiquidGlassController, test_ingame_preview_data_includes_triangle_and_half_circle(), TestLiquidGlassController

### Community 63 - "main.rs"
Cohesion: 0.11
Nodes (18): resolve_post_hc_overlaps(), prim_index(), save_preview_rgba_png(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), BatchJob, BatchManifest, default_output_prefix() (+10 more)

### Community 64 - "draw"
Cohesion: 0.09
Nodes (15): encode_rgba_png_data_url(), draw(), DrawAction, Call, Log, DrawState, DrawTool, Brush (+7 more)

### Community 65 - "common.ps1"
Cohesion: 0.16
Nodes (20): ConvertTo-AsciiJson(), Find-SpecifyRoot(), Format-SpecKitCommand(), Get-CurrentBranch(), Get-FeaturePathsEnv(), Get-InvokeSeparator(), Get-NormalizedPriority(), Get-Python3Command() (+12 more)

### Community 66 - "Tasks: [FEATURE NAME]"
Cohesion: 0.07
Nodes (26): Dependencies & Execution Order, Format: `[ID] [P?] [Story] Description`, Implementation for User Story 1, Implementation for User Story 2, Implementation for User Story 3, Implementation Strategy, Incremental Delivery, MVP First (User Story 1 Only) (+18 more)

### Community 67 - "ClContext"
Cohesion: 0.10
Nodes (13): cl_command_queue, cl_context, cl_event, cl_mem, cl_program, ClBuffer, ClContext, ClEvent (+5 more)

### Community 68 - "ExportMixin"
Cohesion: 0.08
Nodes (11): Implementation Plan: Liquid Glass UI, Technical Design, Feature Specification: Liquid Glass UI (`pywebview` + Edge WebView2), Functional Requirements, Goal, Success Criteria, _app_helpers(), ExportMixin (+3 more)

### Community 69 - "InGamePreviewModal"
Cohesion: 0.16
Nodes (4): Feature Specification: UI Studio Tools (`009-ui-studio-tools`), Invariants, Overview, InGamePreviewModal

### Community 70 - "gpu_engine.rs"
Cohesion: 0.13
Nodes (21): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), ellipse_and_sheared_bboxes_clamp_to_image_bounds(), EVAL_WG_SIZE, gpu_shape_to_record(), GpuEngine, GpuSession (+13 more)

### Community 71 - "metrics.rs"
Cohesion: 0.33
Nodes (10): JobResult, compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab() (+2 more)

### Community 72 - "main"
Cohesion: 0.16
Nodes (5): _call(), main(), _worker(), _RpcWindowShim, _StdoutWriter

### Community 73 - "cl_uint"
Cohesion: 0.12
Nodes (16): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+8 more)

### Community 74 - "fh6_shape_catalog.py"
Cohesion: 0.17
Nodes (13): _candidate_catalog_paths(), catalog_csv_path(), _classify_preview_style(), get_primitive_type_code(), get_square_type_code(), is_known_type_code(), known_type_codes(), load_catalog() (+5 more)

### Community 75 - "app.rs"
Cohesion: 0.04
Nodes (25): ActiveTab, Draw, Export, Generate, Import, Region, Text, Tutorial (+17 more)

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
Cohesion: 0.10
Nodes (32): ALPHA_OPAQUE_THRESHOLD, black_matted_thin_stroke_far_from_solid_is_unpremultiplied(), black_matted_white_shape_rim_is_decontaminated(), bleed_rgb_from_alpha_threshold(), bleed_transparent_rgb(), bleed_transparent_rgb_propagates_interior_color(), bleed_transparent_rgb_reaches_pixels_beyond_four_pixels(), clamp_opaque_rim_overshoot() (+24 more)

### Community 84 - "crop_tools.py"
Cohesion: 0.11
Nodes (26): _build_live_fh6_boundary_masks(), _clamp_crop_rect(), crop_geometry_json_file(), crop_image_file(), _crop_typecode_payload(), _process_shape(), _intersects_crop(), _live_fh6_shape_preview_aabb() (+18 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 87 - "pathlib"
Cohesion: 0.07
Nodes (10): Theme, ui_font_name(), _is_windows_admin(), app_title(), TestBackendEngineResolution, TestEnginePreferences, isolated_prefs(), isolated_prefs() (+2 more)

### Community 89 - "Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`), Scope, Summary

### Community 91 - "[CHECKLIST TYPE] Checklist: [FEATURE NAME]"
Cohesion: 0.40
Nodes (4): [Category 1], [Category 2], [CHECKLIST TYPE] Checklist: [FEATURE NAME], Notes

### Community 92 - "test_modules_hardening.py"
Cohesion: 0.16
Nodes (6): apply_selection_mask(), create_blank_mask(), _draw_shape_on_mask(), mask_from_canvas_shapes(), test_image_processor_normalizes_inverted_coords_and_multiplies_alpha(), test_mask_from_canvas_shapes_applies_rotated_exclude()

### Community 93 - "Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 500-Layer Comparison (Gates 2, 3, and 4), Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers) on Turbo

### Community 94 - "runner.rs"
Cohesion: 0.16
Nodes (10): parse_progress_line(), parses_progress_stdout_line(), RunnerEvent, Finished, Log, Preview, Progress, spawn_engine() (+2 more)

### Community 96 - "build_typecode_payload_from_mask"
Cohesion: 0.06
Nodes (40): build_typecode_payload_from_mask(), coerce_text_shape_mode_for_ui(), count_drawable_trace_layers_from_mask(), count_trace_layers_from_mask(), decompose_mask_to_rectangles(), estimate_typed_text_layers(), normalize_text_trace_method(), normalize_trace_cell_size() (+32 more)

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 98 - "compute_auto_subject_detail"
Cohesion: 0.23
Nodes (8): _clamp(), compute_auto_subject_detail(), _parse_float(), _parse_int(), resolve_subject_detail_values(), test_auto_detail_adapts_across_all_bundled_turbo_presets(), test_auto_detail_adapts_to_extreme_subject_coverage(), test_auto_mode_reacts_to_setting_changes_while_manual_stays_locked()

### Community 99 - "super"
Cohesion: 0.24
Nodes (4): GeneratorSettings, parse_bool(), parses_all_ini_keys(), parses_subject_focus_ini_keys_and_clamps()

### Community 100 - "Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 300-Layer & 500-Layer Comparison, Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers)

### Community 102 - "Architecture Overview"
Cohesion: 0.22
Nodes (8): 1. OpenCL Kernels (`engine/kernels/`), 2. Rust Engine (`engine/src/`), 3. Python Backend & Presets, Architecture Overview, Implementation Plan: Turbo Quality v3, Phase 1: Perceptual Edge & Saliency Error Weighting (Current Implementation Scope), Phase 2: Contribution-Threshold Occlusion Pruning & Post-Pass Re-Optimization (Planned Next), Phase 3: Additional FH6 Primitives (Planned Future)

### Community 103 - "SelectionController"
Cohesion: 0.12
Nodes (8): FakeProc, _make_image(), _patch_out_dir(), run_generation(), SelectionController, StoppingProc, TestGenerationSuccessSelection, TestImportListSelection

### Community 104 - "test_core_hardening.py"
Cohesion: 0.06
Nodes (6): _apply_preprocess(), PreprocessError, test_ensure_u2netp_model_url_validation_and_sha256(), test_fh6_typecode_import_rejects_oob_and_backs_up_before_write(), test_generator_backend_custom_ini_atomic_and_stat_safe(), test_self_updater_source_zip_fallback_skips_sha256_requirement()

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 107 - "ctypes"
Cohesion: 0.12
Nodes (16): close_handle(), hx(), log(), main(), open_process(), parse_int(), read_memory(), write_memory() (+8 more)

### Community 108 - "preprocess.rs"
Cohesion: 0.22
Nodes (11): crop_image_file(), lab_f(), lab_f_inv(), lab_to_rgb(), linear_to_srgb(), luma_band(), luma_band_and_crop_work_without_opencv(), rgb_to_lab() (+3 more)

### Community 109 - "subject.rs"
Cohesion: 0.12
Nodes (15): draw(), mask_to_overlay_color(), SubjectAction, None, Redetect, Reset, Save, SubjectModal (+7 more)

### Community 111 - "ClKernel"
Cohesion: 0.22
Nodes (3): cl_kernel, ClKernel, ClProgram<'a>

### Community 112 - "Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives), Phase 1 Requirements, Summary

### Community 113 - "Tasks: 005-turbo-quality-v3"
Cohesion: 0.40
Nodes (4): Phase 1 — Perceptual Edge & Saliency Error Weighting, Phase 2 — Contribution-Threshold Occlusion Pruning & Refinement, Phase 3 — Additional FH6 Primitives, Tasks: 005-turbo-quality-v3

### Community 114 - "webview_host.py"
Cohesion: 0.12
Nodes (5): _apply_win32_dark_titlebar(), _apply_win32_window_icon(), _attach_drag_drop(), _on_started(), TestWebviewHostHelpers

### Community 115 - "crop.rs"
Cohesion: 0.06
Nodes (38): AspectLock, Free, Ratio3x2, Ratio4x3, Square, Wide16x9, CropAction, ApplyImage (+30 more)

### Community 116 - "json_renderer.rs"
Cohesion: 0.27
Nodes (15): ellipse_uses_fh6_minus_90_angle_and_swapped_axes(), FH6_TYPE_CODE_BASE, is_typecode_payload(), parse_color(), parse_shape_object(), parse_standard_and_compact_payloads_match(), parse_vinyl_from_compact_payload(), parse_vinyl_json_file() (+7 more)

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 118 - "region.rs"
Cohesion: 0.25
Nodes (6): draw(), RegionAction, Call, RegionCheckpoint, RegionState, triangulate()

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

### Community 122 - "main.py"
Cohesion: 0.15
Nodes (17): GameProfile, get_profile(), iter_profiles(), calculate_CLivery(), diagnose_livery(), find_livery_signature(), get_pid(), load_geometry() (+9 more)

### Community 124 - "get_preset"
Cohesion: 0.22
Nodes (8): get_preset(), normalize_preset_id(), TextVinylPreset, test_cjk_presets_fit_layer_budget_and_cap_layers(), test_efficient_cjk_uses_rectangles(), test_normalize_preset_id_migrates_legacy_ids(), test_smooth_cjk_extra_enables_extra_shapes(), test_soft_cjk_uses_ellipses()

### Community 125 - "build_generator_env"
Cohesion: 0.36
Nodes (3): build_generator_env(), _filtered_path(), TestGeneratorEnv

### Community 126 - "fh6_vinyl_resources.py"
Cohesion: 0.32
Nodes (7): load_vinyl_polygons(), _open_vinyl_zip(), _read_vinyl_payload(), resource_path_for_type_code(), type_code_to_resource(), vinyl_resource_roots(), vinyl_resource_zip_paths()

### Community 127 - "cli.rs"
Cohesion: 0.46
Nodes (7): clamps_batch_k_and_rejects_non_finite_importance_ratio(), CliArgs, parse_args(), parses_and_clamps_subject_focus_flags(), parses_go_compatible_flags(), parses_metrics_and_batch_manifest_without_positional_image(), print_usage()

### Community 128 - ".create_best_gpu"
Cohesion: 0.32
Nodes (6): cl_device_id, cl_platform_id, device_u32(), device_u64(), device_usize(), DeviceDescriptor

### Community 129 - "presets.rs"
Cohesion: 0.33
Nodes (7): INI_TMP_SEQ, label_from_stem(), load_settings(), parse_ini(), parses_and_roundtrips_ini(), SettingProfile, write_ini_atomic()

### Community 130 - "Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)"
Cohesion: 0.33
Nodes (5): Edge Cases & Compatibility, Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`), Functional Requirements, Hard Gates, Summary

### Community 133 - "ForzaPainterApp"
Cohesion: 0.18
Nodes (4): ForzaPainterApp, decode_data_url(), load_texture_from_bytes(), load_texture_from_path()

### Community 134 - "Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)"
Cohesion: 0.40
Nodes (4): Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`), Per-Workload A/B Results (v0.4 Baseline vs v0.5 Post-Fix), Post-Fix Hardening Applied (BUG-1 through BUG-6), Verification Gates

### Community 135 - "Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)"
Cohesion: 0.40
Nodes (4): Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`), Functional Requirements, Hard Gates, Summary

### Community 136 - "draw"
Cohesion: 0.09
Nodes (18): CustomParams, GenerateAction, AddLocalImages, Call, OpenCropImage, OpenCropJson, OpenInGamePreview, OpenSavePresetModal (+10 more)

### Community 137 - "c_void"
Cohesion: 0.52
Nodes (4): GetProcAddress(), load_opt_sym(), load_sym(), LoadLibraryA()

### Community 138 - "widgets.rs"
Cohesion: 0.16
Nodes (48): draw_checkerboard(), draw(), draw(), draw(), draw(), lerp_color(), semibold_font(), badge_pill() (+40 more)

### Community 139 - "SubjectModal"
Cohesion: 0.23
Nodes (4): Architecture & Contracts, Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`), loadImageElement(), SubjectModal

### Community 143 - "batch_select.rs"
Cohesion: 0.38
Nodes (8): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), select_disjoint_batch(), selects_non_overlapping_within_threshold()

### Community 144 - "text.rs"
Cohesion: 0.20
Nodes (9): draw(), FontEntry, humanize_id(), script_label(), TextAction, Call, SendToImport, TextPresetEntry (+1 more)

### Community 145 - "ingame_preview.rs"
Cohesion: 0.09
Nodes (18): draw_adaptive_fh6_grid(), draw_car_gloss_overlay(), draw_studio_background(), IgpAction, CropImage, CropJson, None, OpenFile (+10 more)

### Community 146 - "StateManager"
Cohesion: 0.06
Nodes (10): _filter_save_at(), modify_ini(), StateManager, finalize(), get_status(), _p(), prepare_first_pass(), prepare_region_pass() (+2 more)

### Community 148 - "StatusKind"
Cohesion: 0.33
Nodes (5): StatusKind, Error, Ready, Running, Stopped

### Community 150 - "test_new_primitives.py"
Cohesion: 0.18
Nodes (9): render_preview_high_quality(), _drawable_count_payload(), _psnr(), _render_fh6_mesh(), test_gate1_pixel_parity_all_v4_primitives_and_skew(), test_gate1_pixel_parity_triangle_and_half_circle(), test_geometry_json_and_fh6_import_support_triangle_and_half_circle(), test_main_draw_memory_shape_writes_zero_skew_and_u16_shape_id() (+1 more)

### Community 153 - "ShapeType"
Cohesion: 0.40
Nodes (3): Architecture, Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), ShapeType

### Community 154 - "test_app_paths.py"
Cohesion: 0.31
Nodes (5): resolve_app_paths(), test_resolve_app_paths_frozen_desktop_redirects_to_local_appdata(), test_resolve_app_paths_frozen_env_override_takes_precedence(), test_resolve_app_paths_frozen_portable_flag_keeps_data_beside_exe(), test_resolve_app_paths_non_frozen_returns_repo_root()

### Community 155 - "cl_bitfield"
Cohesion: 0.29
Nodes (7): cl_bitfield, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_MEM_COPY_HOST_PTR, CL_MEM_READ_ONLY, CL_MEM_READ_WRITE, CL_MEM_WRITE_ONLY

### Community 159 - "test_draw_export.py"
Cohesion: 0.12
Nodes (8): decode_png_data_url(), DrawMixin, _sanitize_png_filename(), _unique_path(), _DummyController, _sample_png_data_url(), test_decode_png_data_url_validation(), test_save_drawing_png_and_queue_integration()

### Community 163 - "ui/src/main.rs"
Cohesion: 0.50
Nodes (3): APP_ICON_PNG, load_app_icon(), main()

### Community 164 - "QueueRowAction"
Cohesion: 0.33
Nodes (6): QueueRowAction, Crop, DoubleClick, None, Remove, Select

## Knowledge Gaps
- **97 isolated node(s):** `Progress`, `Finished`, `Generate`, `Import`, `Region` (+92 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 948 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **33 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `v2.0.6 / 2026-12-19` connect `Changelog` to `fh6_typecode_import.py`, `preview_renderer.py`, `Any`, `self_updater.py`, `main.py`, `SubjectModal`?**
  _High betweenness centrality (0.115) - this node is a cross-community bridge._
- **Are the 9 inferred relationships involving `LiquidGlassController` (e.g. with `Technical Design` and `Tasks: Liquid Glass UI`) actually correct?**
  _`LiquidGlassController` has 9 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Progress`, `Finished`, `Generate` to the rest of the system?**
  _97 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compute_window_geometry` be split into smaller, more focused modules?**
  _Cohesion score 0.13763440860215054 - nodes in this community are weakly interconnected._
- **Why does `LiquidGlassController` connect `LiquidGlassController` to `run`, `tr`, `load_ui_preferences`, `TextVinylMixin`, `Any`, `tr`, `RegionPaintMixin`, `ExportMixin`, `main`, `crop_tools.py`, `pathlib`, `SelectionController`, `webview_host.py`, `TestPreviewPollingAndLocks`, `.test_sequential_turbo_multi_image_uses_batch_manifest`, `.test_turbo_batch_generations_stop_mid_run`, `test_draw_export.py`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Should `text_mixin.py` be split into smaller, more focused modules?**
  _Cohesion score 0.14 - nodes in this community are weakly interconnected._
- **Why does `SubjectModal` connect `SubjectModal` to `.init`, `callApi`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._