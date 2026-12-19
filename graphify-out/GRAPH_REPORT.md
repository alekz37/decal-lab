# Graph Report - forza-painter-fh6-main  (2026-12-19)

## Corpus Check
- 244 files · ~314,590 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1431 file(s) not represented in the graph (top: (none) 1404, .toml 9, .ini 8)
- WARNING: 1431 of 3084 files seen (46%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 3937 nodes · 9906 edges · 197 communities (152 shown, 45 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 661 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `89ab2611`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TextTab
- prepare_generation_copies
- import_template.py
- Point
- geometry_json.py
- char_libraries.py
- build_typecode_payload_from_mask
- pixel_art_geometry.py
- fh6_probe.py
- RegionTab
- bench_generators.py
- make_device
- run
- tr
- GenerateTab
- load_ui_preferences
- app.py
- generator_backend.py
- ._emit
- geometry.rs
- theme.rs
- fh6_typecode_import.py
- GpuShape
- README.md
- crop_tools.py
- .init
- DrawTab
- Changelog
- fonts.py
- asset_workspace.py
- workflow.py
- test_text_stroke_trace.py
- fh6_resources.rs
- Any
- Path
- CropModal
- image_util.rs
- opencl_ffi.rs
- struct
- ImportTab
- steps
- struct
- FH6 Layer Dump/Restore Development Notes
- fh6_layer_dump_restore.py
- benchmark_probes.py
- callApi
- self_updater.py
- utils.py
- src/subject.rs
- subject_mask.py
- modify_ini
- update.rs
- rpc.rs
- json_io.rs
- TextVinylMixin
- image_util.rs
- test_self_updater.py
- TestLiquidGlassController
- engine/src/main.rs
- draw
- common.ps1
- Tasks: [FEATURE NAME]
- ClContext
- ExportMixin
- InGamePreviewModal
- gpu_engine.rs
- metrics.rs
- test_release_scripts.py
- cl_uint
- compute_auto_subject_detail
- draw
- Feature Specification: [FEATURE NAME]
- Implementation Plan: Native GPU Engine (`forza-painter-turbo.exe`)
- Core Principles
- Benchmark Report: `006-turbo-extreme-speed` (v0.3)
- Feature Specification: Dynamic Shape Selection (Rotated Ellipse + Rotated Rectangle)
- Core Principles
- Implementation Plan: [FEATURE]
- image_io.rs
- fh6_shape_catalog.py
- Tasks: Native GPU Engine (`forza-painter-turbo.exe`)
- Implementation Plan: Dynamic Shape Selection
- controller.py
- shared_color_palette.py
- Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- Tasks: 004-dynamic-shape-selection
- [CHECKLIST TYPE] Checklist: [FEATURE NAME]
- gpu.rs
- Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)
- RegionPaintMixin
- Implementation Plan: Turbo Extreme Speed (`006-turbo-extreme-speed`)
- layer_masks.py
- Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades
- test_draw_export.py
- super
- Benchmark Comparison: Legacy vs Turbo v0.1.0 vs Turbo v0.2.0 (RTX 4080 SUPER)
- 002-turbo-precision-quality/tasks.md
- Architecture Overview
- region.rs
- test_self_updater_source_zip_fallback_skips_sha256_requirement
- 006-turbo-extreme-speed/tasks.md
- Measured Results
- main.py
- preprocess.rs
- subject.rs
- curved_trace.py
- Feature Specification: Turbo Quality v3 (Perceptual Weighting, Occlusion Pruning & Additional FH6 Primitives)
- Tasks: 005-turbo-quality-v3
- webview_host.py
- crop.rs
- json_renderer.rs
- Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- prefs.rs
- Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)
- Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)
- 008-turbo-intelligence-v4/tasks.md
- ctypes
- TestPreviewPollingAndLocks
- dataclasses
- Path
- test_core_hardening.py
- cli.rs
- .create_best_gpu
- markdown_sections.py
- Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)
- StagingSlot<'_, T>
- 010-turbo-subject-focus/tasks.md
- ForzaPainterApp
- Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)
- Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)
- draw
- c_void
- widgets.rs
- ClProgram
- Implementation Plan: Turbo Quality v5 (`011-turbo-quality-v5`)
- 011-turbo-quality-v5/tasks.md
- text_mixin.py
- test_modules_hardening.py
- text.rs
- ingame_preview.rs
- StateManager
- forza-painter-engine
- SelectionController
- forza-painter-core
- generate.rs
- src/draw.rs
- ShapeType
- lib.rs
- ._log_line
- stroke_trace.py
- sys
- presets.rs
- ProcessMemory
- super
- text_mixin.py
- test_ensure_u2netp_model_url_validation_and_sha256
- ui/src/main.rs
- QueueRowAction
- test_region_painter_fixes.py
- StrokeRect
- ActiveTab
- region_mixin.py
- load_cv2
- main
- ensure_image_workspace_source
- tr
- TestTurboBinaryContracts
- get_preset
- test_new_primitives.py
- workspace.rs
- test_subject_mask.py
- _normalize_color
- src/text.rs
- mask_polish.py
- test_crop_tools.py
- test_generation_outputs.py
- build_generator_env
- load_font_registry
- drawable_shape_count
- PreviewWorker
- TestEngineScopedPresets
- ShapeType
- _zhang_suen_thin
- build_stroke_typecode_shapes
- test_generator_backend.py

## God Nodes (most connected - your core abstractions)
1. `LiquidGlassController` - 139 edges
2. `callApi()` - 61 edges
3. `tr()` - 57 edges
4. `ForzaPainterApp` - 52 edges
5. `DrawTab` - 41 edges
6. `StateManager` - 41 edges
7. `GenerateTab` - 39 edges
8. `load_ui_preferences()` - 38 edges
9. `draw()` - 37 edges
10. `InGamePreviewModal` - 35 edges

## Surprising Connections (you probably didn't know these)
- `v1.6.1 / 2026-05-24` --references--> `luma_band()`  [INFERRED]
  CHANGELOG.md → src/preprocess/luma.py
- `v1.6.6 / 2026-05-26` --references--> `luma_band()`  [INFERRED]
  CHANGELOG.md → src/preprocess/luma.py
- `v1.9.7 / 2026-11-16` --references--> `luma_band()`  [INFERRED]
  CHANGELOG.md → src/preprocess/luma.py
- `v1.9.2 / 2026-06-21` --references--> `prepare_first_pass()`  [INFERRED]
  CHANGELOG.md → src/region_painter/workflow.py
- `Overview` --references--> `InGamePreviewModal`  [INFERRED]
  specs/009-ui-studio-tools/spec.md → src/webui/js/ingame_preview.js

## Import Cycles
- 2-file cycle: `engine/src/batch_select.rs -> engine/src/gpu_engine.rs -> engine/src/batch_select.rs`

## Communities (197 total, 45 thin omitted)

### Community 1 - "prepare_generation_copies"
Cohesion: 0.17
Nodes (8): final_output_json(), generated_jsons(), prepare_generation_copies(), _preprocessed_image_path(), TestExactJsonOwnership, TestLegacyOutFolder, TestPrepareGenerationCopies, _write_image()

### Community 2 - "import_template.py"
Cohesion: 0.11
Nodes (19): get_square_type_code(), _fh6_type_code_for_shape_mode(), normalize_text_shape_mode(), _rect_to_typecode_shape(), _typecode_rotation_for_rect(), attach_text_generation_metadata(), dominant_template_shape_byte(), _parse_shape_type_code() (+11 more)

### Community 3 - "Point"
Cohesion: 0.15
Nodes (17): _column_has_pixel(), _component_bounds(), _edge_key(), _extract_skeleton_branches(), record_branch(), _fallback_strokes_from_rectangles(), _mask_image_from_pixels(), _merge_tittle_with_stem() (+9 more)

### Community 4 - "geometry_json.py"
Cohesion: 0.16
Nodes (11): _extract_shapes(), _infer_size(), load_geometry_payload(), load_normalized_geometry(), _looks_like_background(), _normalize_data(), normalize_geometry_payload(), _normalize_shape() (+3 more)

### Community 5 - "char_libraries.py"
Cohesion: 0.09
Nodes (25): _chars_in_ranges(), filter_library(), filtered_char_count(), hangul_library(), hanzi_library(), hiragana_library(), _is_kana_char(), _is_kanji_char() (+17 more)

### Community 6 - "build_typecode_payload_from_mask"
Cohesion: 0.10
Nodes (22): build_typecode_payload_from_mask(), count_drawable_trace_layers_from_mask(), count_trace_layers_from_mask(), estimate_typed_text_layers(), normalize_text_trace_method(), rectangles_to_typecode_shapes(), resolve_cell_size_for_layer_budget(), resolve_text_trace_pipeline() (+14 more)

### Community 7 - "pixel_art_geometry.py"
Cohesion: 0.10
Nodes (39): _analyze_payload_shapes(), analyze_pixel_art(), analyze_pixel_art_json(), build_typecode_json_from_grid(), build_typecode_json_from_path(), build_typecode_payload(), _clamp_byte(), _color_key() (+31 more)

### Community 8 - "fh6_probe.py"
Cohesion: 0.13
Nodes (52): auto_locate_count_table(), collect_count_addresses(), collect_memory_transition_matches(), compare_count_snapshot(), compare_memory_snapshot(), default_transition_candidates_path(), find_best_table_near_count(), find_best_table_near_count_fast() (+44 more)

### Community 10 - "bench_generators.py"
Cohesion: 0.11
Nodes (20): _make_shape_alpha_f32(), _build_bench_ini(), compute_quality_metrics(), generate_benchmark_images(), main(), make_logo_image(), make_scene_image(), make_sprite_image() (+12 more)

### Community 11 - "make_device"
Cohesion: 0.08
Nodes (14): device_env_overrides(), _device_number(), _enumerate_devices(), find_device_by_label(), GpuDevice, _info_text(), _load_opencl(), _vendor_kind() (+6 more)

### Community 12 - "run"
Cohesion: 0.10
Nodes (5): FakeController, run(), TestIncompleteResults, TestOutcomeAggregation, TestWorkerExceptions

### Community 13 - "tr"
Cohesion: 0.16
Nodes (11): _is_generation_stopped(), _handle_line(), _drain(), _reader(), _job_runner(), _drain(), _finalize_job(), _flush_pending() (+3 more)

### Community 15 - "load_ui_preferences"
Cohesion: 0.08
Nodes (20): _clamp_channel(), get_last_color(), load_saved_colors(), _normalize_entry(), save_palette(), _serialize_rgba(), launch_liquid_glass_ui(), _on_closing() (+12 more)

### Community 16 - "app.py"
Cohesion: 0.10
Nodes (27): _fallback_typecode_polygons(), game_processes(), is_text_vinyl_typecode_json(), is_typecode_json(), is_typecode_payload(), load_session_location(), main(), normalize_typecode_name() (+19 more)

### Community 17 - "generator_backend.py"
Cohesion: 0.13
Nodes (21): best_geometry_jsons(), build_generator_command(), generated_preview_files(), generator_output_base(), generator_output_dir(), generator_preview_path(), geometry_shape_count(), _get_preprocess_mode() (+13 more)

### Community 19 - "geometry.rs"
Cohesion: 0.15
Nodes (25): clamp_byte(), crop_geometry_json_file(), CROP_TMP_SEQ, CropJsonResult, crops_geometry_in_both_modes(), drawable_shape_count(), extract_shapes(), FH6_TEMPLATES (+17 more)

### Community 20 - "theme.rs"
Cohesion: 0.07
Nodes (22): ANIM_FAST, ANIM_MED, apply_to_ctx_keeps_selected_dropdown_text_visible_and_slider_fill(), base_fonts_include_cjk_fallbacks_when_available(), build_base_fonts(), CARD_PAD, CJK_LOADED, FONT_SEMIBOLD (+14 more)

### Community 21 - "fh6_typecode_import.py"
Cohesion: 0.16
Nodes (24): clamp_color(), close_handle(), decode(), decode_partial(), hx(), is_transparent_canvas_sentinel(), legacy_geometry_shape(), load_shapes() (+16 more)

### Community 22 - "GpuShape"
Cohesion: 0.23
Nodes (3): build_shape_precomp(), GpuSession<'a>, GpuShape

### Community 23 - "README.md"
Cohesion: 0.17
Nodes (11): Architecture & Native Rust Roadmap, Build Rust Workspace (`engine` + `ui`), Building from Source & Testing, Features, License, Prerequisites, Presets (`config/settings/`), Quick Start (+3 more)

### Community 24 - "crop_tools.py"
Cohesion: 0.23
Nodes (12): _build_live_fh6_boundary_masks(), _clamp_crop_rect(), crop_geometry_json_file(), crop_image_file(), _crop_typecode_payload(), _process_shape(), _intersects_crop(), _live_fh6_shape_preview_aabb() (+4 more)

### Community 27 - "Changelog"
Cohesion: 0.06
Nodes (39): Changelog, v1.3.0 / 2026-05-21, v1.4.0 / 2026-05-21, v1.4.1 / 2026-05-21, v1.5.0 / 2026-05-22, v1.5.1 / 2026-05-22, v1.5.2 / 2026-05-22, v1.5.3 / 2026-05-22 (+31 more)

### Community 28 - "fonts.py"
Cohesion: 0.06
Nodes (55): _all_font_entries(), _count_text_chars(), default_font_path_for_script(), default_fonts_for_script(), add(), discover_cjk_fonts(), discover_fonts_for_script(), discover_latin_fonts() (+47 more)

### Community 29 - "asset_workspace.py"
Cohesion: 0.18
Nodes (20): clear_all_filter_previews(), clear_all_tier1(), clear_all_tier2(), _clear_directory(), clear_legacy_ephemeral(), clear_legacy_session_cache(), _clear_tree(), clear_workspace_tier1() (+12 more)

### Community 30 - "workflow.py"
Cohesion: 0.13
Nodes (12): v2.0.3 / 2026-12-13, _copy_exe_preview(), _draw_shapes_to_canvas(), load_shapes_from_json(), render_preview(), render_preview_high_quality(), render_shapes_to_array(), _scale_shape_data() (+4 more)

### Community 31 - "test_text_stroke_trace.py"
Cohesion: 0.16
Nodes (19): _connected_components(), count_stroke_layers_from_mask(), fit_stroke_rectangles_from_mask(), _mask_pixels(), _prepare_mask(), resolve_stroke_params_for_layer_budget(), _text_stroke_components(), _nearest_cardinal_angle() (+11 more)

### Community 32 - "fh6_resources.rs"
Cohesion: 0.26
Nodes (6): classify_preview_style(), formats_type_codes_and_loads_catalog_csv(), load_vinyl_polygons_from_dir(), ShapeCatalog, ShapeCatalogEntry, type_code_to_resource()

### Community 33 - "Any"
Cohesion: 0.10
Nodes (4): generator_available(), _merged_translations(), _serialize_device(), _serialize_setting()

### Community 36 - "image_util.rs"
Cohesion: 0.12
Nodes (10): CacheKey, decode_data_url(), decode_to_color_image(), Ready, draw_checkerboard(), draw_checkerboard_circle(), ensure_checker_texture(), load_texture_from_bytes() (+2 more)

### Community 37 - "opencl_ffi.rs"
Cohesion: 0.07
Nodes (43): cl_bitfield, cl_bool, CL_COMPLETE, CL_CONTEXT_PLATFORM, CL_DEVICE_TYPE_ALL, CL_DEVICE_TYPE_GPU, CL_FALSE, cl_int (+35 more)

### Community 38 - "struct"
Cohesion: 0.23
Nodes (19): close_handle(), content_hash(), decode_layer(), finite(), hx(), layer_fingerprint_item(), log(), main() (+11 more)

### Community 40 - "steps"
Cohesion: 0.05
Nodes (37): args, inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt (+29 more)

### Community 41 - "struct"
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
Cohesion: 0.09
Nodes (37): Architecture Overview, Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`), fetch_text_url(), resolve_app_paths(), _app_helpers(), build_frozen_updater_ps1(), build_source_relaunch_ps1(), _can_auto_install() (+29 more)

### Community 47 - "utils.py"
Cohesion: 0.14
Nodes (12): _apply_preprocess(), luma_band(), drop_duplicate_image_names(), image_name_key(), is_duplicate_image_name(), PreprocessError, test_bmp_duplicates_are_rejected_like_other_supported_images(), test_different_extension_is_allowed() (+4 more)

### Community 48 - "src/subject.rs"
Cohesion: 0.11
Nodes (26): AUTO_BG_MAX, AUTO_BG_MIN, auto_subject_detail_matches_python_formula(), AUTO_SUBJECT_MAX, AUTO_SUBJECT_MIN, box_blur_f32(), clamp(), color_dist_sq() (+18 more)

### Community 49 - "subject_mask.py"
Cohesion: 0.18
Nodes (23): _apply_alpha_and_feather(), _build_mask_payload(), _build_overlay_data_url(), _compute_coverage(), detect_subject_mask(), _detect_subject_mask_cv(), _detect_subject_mask_onnx(), _encode_gray_png_data_url() (+15 more)

### Community 51 - "update.rs"
Cohesion: 0.14
Nodes (19): draw(), is_horizontal_rule(), MdSpan, Bold, Code, Italic, Link, Text (+11 more)

### Community 52 - "rpc.rs"
Cohesion: 0.05
Nodes (25): APP_DATA_DIR_NAME, AppPaths, find_dev_root(), is_dev_checkout(), PORTABLE_FLAG_NAME, resolves_data_dir_override(), resolves_dev_checkout(), resolves_portable_mode() (+17 more)

### Community 53 - "json_io.rs"
Cohesion: 0.12
Nodes (8): GeometryPayloadRef, load_resume_shapes(), roundtrips_geometry_json(), save_geometry_atomic(), ShapeRecord, checkpoint_worker_saves_fifo_and_surfaces_errors(), CheckpointQueue, CheckpointWorker

### Community 54 - "TextVinylMixin"
Cohesion: 0.14
Nodes (9): text_vinyl_workspace(), workspace_source_file(), write_manifest(), _serialize_color(), _serialize_font(), TextVinylMixin, _worker(), _worker() (+1 more)

### Community 55 - "image_util.rs"
Cohesion: 0.10
Nodes (22): PendingRpc, AsyncImageDecoder, DecodedImage, DecodeJob, DecodeOutcome, FallbackJsonRpc, DecodeSource, DataUrl (+14 more)

### Community 56 - "test_self_updater.py"
Cohesion: 0.08
Nodes (5): _FakeHttpResponse, test_cleanup_stale_updates_respects_min_age_and_writable_check(), test_detect_bootloader_pid_ignores_access_denied(), test_download_update_asset_verifies_sha256_and_rejects_untrusted(), test_spawn_detached_powershell_flags_and_path()

### Community 59 - "TestLiquidGlassController"
Cohesion: 0.09
Nodes (4): Tasks: Liquid Glass UI, LiquidGlassController, test_ingame_preview_data_includes_triangle_and_half_circle(), TestLiquidGlassController

### Community 63 - "engine/src/main.rs"
Cohesion: 0.12
Nodes (18): resolve_post_hc_overlaps(), prim_index(), save_preview_rgba_png(), bandit_caps_gradient_dominance(), bandit_relax_toward_prior_restores_diversity(), BatchJob, BatchManifest, default_output_prefix() (+10 more)

### Community 64 - "draw"
Cohesion: 0.09
Nodes (13): draw(), DrawAction, Call, Log, DrawState, DrawTool, Brush, Ellipse (+5 more)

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
Cohesion: 0.17
Nodes (17): CDF_WG_SIZE, compute_ellipse_bbox(), compute_sheared_box_bbox(), ellipse_and_sheared_bboxes_clamp_to_image_bounds(), EVAL_WG_SIZE, gpu_shape_to_record(), MAX_CANDIDATES_PER_STEP, MAX_HC_MUTANTS_PER_SEED (+9 more)

### Community 71 - "metrics.rs"
Cohesion: 0.33
Nodes (10): JobResult, compute_quality_metrics(), fully_transparent_target_returns_default_perfect(), identical_images_give_perfect_metrics(), lab_f(), QualityMetrics, reflect_101(), rgb_to_lab() (+2 more)

### Community 72 - "test_release_scripts.py"
Cohesion: 0.18
Nodes (5): _read(), TestEnvScripts, TestMakeExeReleaseScript, TestMakeReleaseScript, TestPytestConfig

### Community 73 - "cl_uint"
Cohesion: 0.08
Nodes (19): CL_DEVICE_BOARD_NAME_AMD, CL_DEVICE_GLOBAL_MEM_SIZE, CL_DEVICE_HOST_UNIFIED_MEMORY, CL_DEVICE_MAX_COMPUTE_UNITS, CL_DEVICE_MAX_WORK_GROUP_SIZE, CL_DEVICE_NAME, CL_DEVICE_TYPE, CL_DEVICE_VENDOR (+11 more)

### Community 74 - "compute_auto_subject_detail"
Cohesion: 0.23
Nodes (8): _clamp(), compute_auto_subject_detail(), _parse_float(), _parse_int(), resolve_subject_detail_values(), test_auto_detail_adapts_across_all_bundled_turbo_presets(), test_auto_detail_adapts_to_extreme_subject_coverage(), test_auto_mode_reacts_to_setting_changes_while_manual_stays_locked()

### Community 75 - "draw"
Cohesion: 0.27
Nodes (7): draw(), SavePresetModal, SavePresetResult, None, Save, validate_preset_name(), modal_frame()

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

### Community 84 - "fh6_shape_catalog.py"
Cohesion: 0.08
Nodes (31): _candidate_catalog_paths(), catalog_csv_path(), _classify_preview_style(), is_known_type_code(), known_type_codes(), load_catalog(), load_catalog_cached(), _load_catalog_from_path() (+23 more)

### Community 85 - "Tasks: Native GPU Engine (`forza-painter-turbo.exe`)"
Cohesion: 0.25
Nodes (7): Phase 0: Setup & Benchmark Baseline, Phase 1: Rust Scaffold, Dynamic OpenCL Loader & Gate 1, Phase 2: Single-Shape 100% GPU Engine (`K = 1`) & Gate 2, Phase 3: Error-Weighted Importance Sampling & Gate 3, Phase 4: Multi-Shape Spatial Non-Overlapping Batching (`Top-K`) & Gate 4, Phase 5: App Integration, Contract Tests & Graphify, Tasks: Native GPU Engine (`forza-painter-turbo.exe`)

### Community 87 - "controller.py"
Cohesion: 0.09
Nodes (7): Theme, ui_font_name(), _is_windows_admin(), app_title(), isolated_prefs(), isolated_prefs(), test_ui_theme_preference_defaults_and_persistence()

### Community 89 - "Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)"
Cohesion: 0.40
Nodes (4): Constitution & Compatibility Invariants, Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`), Scope, Summary

### Community 91 - "[CHECKLIST TYPE] Checklist: [FEATURE NAME]"
Cohesion: 0.40
Nodes (4): [Category 1], [Category 2], [CHECKLIST TYPE] Checklist: [FEATURE NAME], Notes

### Community 92 - "gpu.rs"
Cohesion: 0.19
Nodes (12): builds_multi_gpu_env_overrides(), device_env_overrides(), enumerate_devices(), find_device(), formats_label_and_classifies_vendor(), GPU_CACHE, GpuDevice, hide_env_value() (+4 more)

### Community 93 - "Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER)"
Cohesion: 0.50
Nodes (3): 500-Layer Comparison (Gates 2, 3, and 4), Benchmark Results: Legacy vs Turbo GPU (RTX 4080 SUPER), Full `balanced` Preset (1800 Layers) on Turbo

### Community 94 - "RegionPaintMixin"
Cohesion: 0.20
Nodes (3): resolve_generator_exe(), _encode_png_data_url(), RegionPaintMixin

### Community 96 - "layer_masks.py"
Cohesion: 0.20
Nodes (12): append_text_masks_to_payload(), boundary_mask_center_specs(), build_boundary_mask_shapes(), is_fh6_mask_shape(), partition_payload_shapes(), shape_mask_enabled(), shape_mask_role(), summarize_payload_layers() (+4 more)

### Community 97 - "Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades"
Cohesion: 0.25
Nodes (6): Implementation Plan: Turbo v0.2.0 Precision & Layer-Efficiency, Technical Design, Feature Specification: Turbo v0.2.0 Precision & Layer-Efficiency Upgrades, Functional Requirements, Goal, Success Criteria

### Community 98 - "test_draw_export.py"
Cohesion: 0.12
Nodes (8): decode_png_data_url(), DrawMixin, _sanitize_png_filename(), _unique_path(), _DummyController, _sample_png_data_url(), test_decode_png_data_url_validation(), test_save_drawing_png_and_queue_integration()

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
Cohesion: 0.25
Nodes (6): draw(), RegionAction, Call, RegionCheckpoint, RegionState, triangulate()

### Community 106 - "Measured Results"
Cohesion: 0.25
Nodes (7): Conclusions & Preset Calibration, `image/jpg/albero.jpg` (Detailed photo), `image/png/melo 4k.png` (High-detail illustration), Measured Results, Phase 1 A/B Benchmark — Perceptual Edge & Saliency Error Weighting, Synthetic `logo` (1400x1400 sharp geometric), Synthetic `scene` (1400x1400 multi-frequency)

### Community 107 - "main.py"
Cohesion: 0.16
Nodes (17): GameProfile, get_profile(), iter_profiles(), calculate_CLivery(), diagnose_livery(), draw_memory_shape(), find_livery_signature(), get_pid() (+9 more)

### Community 108 - "preprocess.rs"
Cohesion: 0.26
Nodes (11): crop_image_file(), lab_f(), lab_f_inv(), lab_to_rgb(), linear_to_srgb(), luma_band(), luma_band_and_crop_work_without_opencv(), rgb_to_lab() (+3 more)

### Community 109 - "subject.rs"
Cohesion: 0.12
Nodes (17): draw(), load_mask_and_error_transitions(), mask_to_overlay_color(), open_for_image_is_safe_before_mask_loads(), SubjectAction, None, Redetect, Reset (+9 more)

### Community 111 - "curved_trace.py"
Cohesion: 0.11
Nodes (20): get_primitive_type_code(), build_curved_typecode_shapes(), count_curved_shapes_from_mask(), _decompose_grid_rectangles(), extra_shape_type_codes(), find_convex_corners(), _grid_get(), _make_shape() (+12 more)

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
Cohesion: 0.15
Nodes (25): arc_segments(), build_vinyl_vector_mesh(), ellipse_uses_fh6_minus_90_angle_and_swapped_axes(), FH6_TYPE_CODE_BASE, is_typecode_payload(), map_uv_to_screen(), paint_vinyl_vector(), parse_color() (+17 more)

### Community 117 - "Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.33
Nodes (5): Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Overall Summary Totals (All 9 Workloads), Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final), Speed Optimizations Applied, Verification Gates

### Community 118 - "prefs.rs"
Cohesion: 0.18
Nodes (12): default_glass_mode(), default_subject_detail_mode(), default_ui_theme(), load_ui_preferences(), PREF_TMP_SEQ, roundtrips_preserving_unknown_fields(), sanitizes_invalid_values(), save_ui_preferences_atomic() (+4 more)

### Community 119 - "Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)"
Cohesion: 0.50
Nodes (3): Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`), Functional Requirements, Summary

### Community 120 - "Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)"
Cohesion: 0.50
Nodes (3): Compatibility & Hard Gates, Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), Summary

### Community 122 - "ctypes"
Cohesion: 0.12
Nodes (17): close_handle(), hx(), log(), main(), open_process(), parse_int(), read_memory(), write_memory() (+9 more)

### Community 124 - "dataclasses"
Cohesion: 0.05
Nodes (24): average_rgb(), ColorFormats, describe_color(), hex_to_rgb(), rgb_to_forza_hsb(), rgb_to_hex(), rgb_to_hsb(), rgb_to_hsl() (+16 more)

### Community 125 - "Path"
Cohesion: 0.19
Nodes (15): canonicalize_generator_json_outputs(), filter_preview_path(), folder_size_bytes(), generator_json_output_base(), generator_live_preview_path(), image_workspace(), image_workspace_id(), _image_workspace_paths() (+7 more)

### Community 127 - "cli.rs"
Cohesion: 0.39
Nodes (7): clamps_batch_k_and_rejects_non_finite_importance_ratio(), CliArgs, parse_args(), parses_and_clamps_subject_focus_flags(), parses_go_compatible_flags(), parses_metrics_and_batch_manifest_without_positional_image(), print_usage()

### Community 128 - ".create_best_gpu"
Cohesion: 0.32
Nodes (6): cl_device_id, cl_platform_id, device_u32(), device_u64(), device_usize(), DeviceDescriptor

### Community 129 - "markdown_sections.py"
Cohesion: 0.13
Nodes (12): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector() (+4 more)

### Community 130 - "Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)"
Cohesion: 0.33
Nodes (5): Edge Cases & Compatibility, Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`), Functional Requirements, Hard Gates, Summary

### Community 134 - "Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)"
Cohesion: 0.40
Nodes (4): Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`), Per-Workload A/B Results (v0.4 Baseline vs v0.5 Post-Fix), Post-Fix Hardening Applied (BUG-1 through BUG-6), Verification Gates

### Community 135 - "Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)"
Cohesion: 0.40
Nodes (4): Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`), Functional Requirements, Hard Gates, Summary

### Community 136 - "draw"
Cohesion: 0.04
Nodes (24): all_tabs_fit_without_horizontal_overflow_across_window_sizes(), raw_input(), read_json_canvas_dims(), ExportAction, AddToImport, Call, OpenInGamePreview, ExportState (+16 more)

### Community 137 - "c_void"
Cohesion: 0.52
Nodes (4): GetProcAddress(), load_opt_sym(), load_sym(), LoadLibraryA()

### Community 138 - "widgets.rs"
Cohesion: 0.14
Nodes (51): draw(), draw(), draw(), lerp_color(), semibold_font(), badge_pill(), bounded_right_card(), card_frame() (+43 more)

### Community 139 - "ClProgram"
Cohesion: 0.15
Nodes (6): GpuEngine, GpuSession, PendingPreview, StagingSlot, StagingSlot<'a, T>, ClProgram

### Community 142 - "text_mixin.py"
Cohesion: 0.15
Nodes (9): coverage_message_key(), discover_fonts_for_script_cached(), _fonts_for_recommendation(), coerce_text_shape_mode_for_ui(), gb2312_level1_chars(), is_cjk_char(), text_contains_hangul(), text_scripts() (+1 more)

### Community 143 - "test_modules_hardening.py"
Cohesion: 0.24
Nodes (6): finalize_region_pass(), test_curved_trace_half_circle_range(), test_finalize_region_pass_empty_output_preserves_state(), test_finalize_region_pass_handles_occlusion_compaction(), test_restore_checkpoint_missing_file_returns_false(), test_finalize_region_pass_preserves_v4_shapes_and_no_duplicate_bg()

### Community 144 - "text.rs"
Cohesion: 0.18
Nodes (10): draw(), FontEntry, humanize_id(), script_label(), TextAction, Call, SendToImport, TextPresetEntry (+2 more)

### Community 145 - "ingame_preview.rs"
Cohesion: 0.10
Nodes (19): draw(), draw_adaptive_fh6_grid(), draw_car_gloss_overlay(), draw_studio_background(), IgpAction, CropImage, CropJson, None (+11 more)

### Community 146 - "StateManager"
Cohesion: 0.11
Nodes (5): StateManager, get_status(), _p(), prepare_first_pass(), prepare_region_pass()

### Community 148 - "SelectionController"
Cohesion: 0.12
Nodes (8): FakeProc, _make_image(), _patch_out_dir(), run_generation(), SelectionController, StoppingProc, TestGenerationSuccessSelection, TestImportListSelection

### Community 150 - "generate.rs"
Cohesion: 0.09
Nodes (18): CustomParams, GenerateAction, AddLocalImages, Call, OpenCropImage, OpenCropJson, OpenInGamePreview, OpenSavePresetModal (+10 more)

### Community 151 - "src/draw.rs"
Cohesion: 0.22
Nodes (8): decode_png_data_url(), DRAW_TMP_SEQ, PNG_PREFIX, PNG_SIG, sanitize_png_filename(), sanitizes_filenames_and_saves_unique_png(), save_drawing_png(), unique_path()

### Community 152 - "ShapeType"
Cohesion: 0.17
Nodes (12): ShapeType, ConcaveCorner, HalfCircle, LinearGradient, QuarterArc, QuarterCircle, RadialGradient, Rectangle (+4 more)

### Community 153 - "lib.rs"
Cohesion: 0.13
Nodes (9): RegionCheckpoint, RegionWorkflowState, tracks_and_restores_region_checkpoints(), APP_DISPLAY_NAME, APP_VERSION, compares_semver_strings(), is_newer_version(), SemVer (+1 more)

### Community 154 - "._log_line"
Cohesion: 0.12
Nodes (8): Tasks: `007-self-updater`, find_device(), list_gpu_devices(), _worker(), _worker(), _on_status(), _worker(), test_controller_check_updates_force_and_busy_guard()

### Community 155 - "stroke_trace.py"
Cohesion: 0.19
Nodes (16): _angle_diff(), _bar_run_coverage(), _circular_mean_deg_180(), _clamp_bar_thickness(), _find_best_bar_at_angle(), _fit_stroke_to_polyline(), _merge_group(), _polyline_length() (+8 more)

### Community 156 - "sys"
Cohesion: 0.50
Nodes (6): _open_vinyl_zip(), _read_vinyl_payload(), resource_path_for_type_code(), type_code_to_resource(), vinyl_resource_roots(), vinyl_resource_zip_paths()

### Community 157 - "presets.rs"
Cohesion: 0.29
Nodes (9): INI_TMP_SEQ, label_from_stem(), load_all_settings(), load_dir(), load_settings(), parse_ini(), parses_and_roundtrips_ini(), SettingProfile (+1 more)

### Community 158 - "ProcessMemory"
Cohesion: 0.15
Nodes (10): all_profiles(), COMMON_SCAN_REGIONS, find_signature(), GameProfile, get_profile(), KNOWN_LIVERY_SIGNATURE, ProcessMemory, PROFILE_FH5 (+2 more)

### Community 159 - "super"
Cohesion: 0.38
Nodes (8): adaptive_pad(), adaptive_pad_scales_with_shape_span(), BatchPolicy, caps_batch_at_save_at_milestone(), effective_batch_limit(), mk_shape(), select_disjoint_batch(), selects_non_overlapping_within_threshold()

### Community 161 - "text_mixin.py"
Cohesion: 0.09
Nodes (44): main(), parse_color(), find_cjk_font(), find_font_for_text(), format_missing_chars(), validate_text_coverage(), build_geometry_from_mask(), build_geometry_from_text() (+36 more)

### Community 163 - "ui/src/main.rs"
Cohesion: 0.50
Nodes (3): APP_ICON_PNG, load_app_icon(), main()

### Community 164 - "QueueRowAction"
Cohesion: 0.33
Nodes (6): QueueRowAction, Crop, DoubleClick, None, Remove, Select

### Community 165 - "test_region_painter_fixes.py"
Cohesion: 0.12
Nodes (14): add_colorbar(), build_accumulator(), generate_standalone_heatmap(), main(), render_comparison(), render_heatmap_image(), render_overlay(), render_preview() (+6 more)

### Community 169 - "StrokeRect"
Cohesion: 0.17
Nodes (12): _bar_max_width(), _estimate_stroke_width(), _greedy_pass(), _greedy_strokes_for_component(), _ink_thickness_from_scans(), _merge_strokes(), _per_glyph_stroke_budget(), _pixels_covered_by() (+4 more)

### Community 171 - "ActiveTab"
Cohesion: 0.25
Nodes (8): ActiveTab, Draw, Export, Generate, Import, Region, Text, Tutorial

### Community 173 - "region_mixin.py"
Cohesion: 0.12
Nodes (7): apply_selection_mask(), create_blank_mask(), _draw_shape_on_mask(), mask_from_canvas_shapes(), finalize(), test_image_processor_normalizes_inverted_coords_and_multiplies_alpha(), test_mask_from_canvas_shapes_applies_rotated_exclude()

### Community 174 - "load_cv2"
Cohesion: 0.21
Nodes (14): draw_preview_ellipse_pillow(), image_to_photo(), pil_to_photo(), _polygon_points_for_shape(), preview_scale(), preview_size_tuple(), render_geometry_json(), render_geometry_json_pillow() (+6 more)

### Community 175 - "main"
Cohesion: 0.15
Nodes (5): _call(), main(), _worker(), _RpcWindowShim, _StdoutWriter

### Community 176 - "ensure_image_workspace_source"
Cohesion: 0.20
Nodes (12): _display_filename_for_stem(), ensure_image_workspace_source(), generated_run_folder_label(), _import_stem_from_manifest(), _path_points_into_workspace(), read_manifest(), safe_stem(), _stem_is_internal_copy_name() (+4 more)

### Community 177 - "tr"
Cohesion: 0.20
Nodes (3): tr(), _app_helpers(), _worker()

### Community 178 - "TestTurboBinaryContracts"
Cohesion: 0.14
Nodes (3): draw_preview_rotated_rect_pillow(), _make_shape_mask_f32(), TestTurboBinaryContracts

### Community 179 - "get_preset"
Cohesion: 0.22
Nodes (8): get_preset(), normalize_preset_id(), TextVinylPreset, test_cjk_presets_fit_layer_budget_and_cap_layers(), test_efficient_cjk_uses_rectangles(), test_normalize_preset_id_migrates_legacy_ids(), test_smooth_cjk_extra_enables_extra_shapes(), test_soft_cjk_uses_ellipses()

### Community 180 - "test_new_primitives.py"
Cohesion: 0.24
Nodes (6): _psnr(), _render_fh6_mesh(), test_gate1_pixel_parity_all_v4_primitives_and_skew(), test_gate1_pixel_parity_triangle_and_half_circle(), test_main_draw_memory_shape_writes_zero_skew_and_u16_shape_id(), test_turbo_generates_new_primitives_end_to_end()

### Community 181 - "workspace.rs"
Cohesion: 0.30
Nodes (10): build_image_manifest(), format_bytes(), generates_stable_workspace_ids_and_formats_bytes(), generator_json_output_base(), generator_live_preview_path(), hash8(), image_workspace_id(), read_manifest() (+2 more)

### Community 182 - "test_subject_mask.py"
Cohesion: 0.21
Nodes (4): TestShapeTypeEnum, test_transparent_rgba_zeroes_transparent_margin_in_mask(), test_turbo_exe_runs_end_to_end_with_subject_mask(), _write_synthetic_subject_image()

### Community 183 - "_normalize_color"
Cohesion: 0.24
Nodes (4): _normalize_color(), clamp_byte(), TestClampByte, TestNormalizeColor

### Community 184 - "src/text.rs"
Cohesion: 0.33
Nodes (10): boundary_mask_center_specs(), classifies_multilingual_scripts_and_masks(), detect_text_scripts(), estimate_text_layers(), is_cjk_char(), is_hangul_char(), is_rtl_char(), MASK_ROLE_BOUNDARY (+2 more)

### Community 185 - "mask_polish.py"
Cohesion: 0.33
Nodes (8): make_fh6_mask_shape(), build_overflow_bitmap(), build_polish_mask_rectangles(), build_polish_mask_shapes(), _load_pillow(), rasterize_trace_rectangles(), test_layer_masks_caps_total_shapes_to_max_geometry_shapes(), test_mask_overflow_bitmap_with_margin_matches_eroded_border()

### Community 186 - "test_crop_tools.py"
Cohesion: 0.29
Nodes (7): recommend_fh6_template(), test_crop_geometry_json_culling_translation_and_counts(), test_crop_image_file_non_destructive_and_clamped(), test_crop_large_image_matches_preview_original_dimensions(), test_crop_live_fh6_typecode_export_uses_yup_and_live_scale(), test_crop_typecode_json_regenerates_boundary_masks(), test_recommend_fh6_template_tiers()

### Community 187 - "test_generation_outputs.py"
Cohesion: 0.25
Nodes (4): dirs(), TestConcurrentCopyAllocation, run(), run()

### Community 188 - "build_generator_env"
Cohesion: 0.36
Nodes (3): build_generator_env(), _filtered_path(), TestGeneratorEnv

### Community 189 - "load_font_registry"
Cohesion: 0.52
Nodes (7): infer_font_block(), load_font_registry(), normalize_font_block(), normalize_font_glyph(), normalize_name(), resolve_font_from_name(), resolve_font_shape()

### Community 190 - "drawable_shape_count"
Cohesion: 0.38
Nodes (4): drawable_shape_count(), TestDrawableShapeCount, _drawable_count_payload(), test_geometry_json_and_fh6_import_support_triangle_and_half_circle()

### Community 193 - "ShapeType"
Cohesion: 0.40
Nodes (3): Architecture, Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`), ShapeType

## Knowledge Gaps
- **110 isolated node(s):** `forza-painter-core`, `Ready`, `Running`, `Stopped`, `Error` (+105 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1002 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **45 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `v2.0.6 / 2026-12-19` connect `Changelog` to `workflow.py`, `Any`, `self_updater.py`, `utils.py`, `main.py`, `load_font_registry`?**
  _High betweenness centrality (0.151) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `LiquidGlassController` (e.g. with `Technical Design` and `Tasks: Liquid Glass UI`) actually correct?**
  _`LiquidGlassController` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `forza-painter-core`, `Ready`, `Running` to the rest of the system?**
  _110 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `import_template.py` be split into smaller, more focused modules?**
  _Cohesion score 0.11182795698924732 - nodes in this community are weakly interconnected._
- **Why does `LiquidGlassController` connect `TestLiquidGlassController` to `run`, `tr`, `load_ui_preferences`, `._emit`, `Any`, `TextVinylMixin`, `ExportMixin`, `controller.py`, `RegionPaintMixin`, `test_draw_export.py`, `webview_host.py`, `TestPreviewPollingAndLocks`, `SelectionController`, `._log_line`, `.test_sequential_turbo_multi_image_uses_batch_manifest`, `.test_turbo_batch_generations_stop_mid_run`, `main`, `tr`?**
  _High betweenness centrality (0.078) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `tr()` (e.g. with `.test_failed_run_does_not_import_anything()` and `.test_stopped_run_does_not_import_anything()`) actually correct?**
  _`tr()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `Point` be split into smaller, more focused modules?**
  _Cohesion score 0.1471861471861472 - nodes in this community are weakly interconnected._