use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct CliArgs {
    pub image_path: PathBuf,
    pub settings_path: Option<PathBuf>,
    pub output_prefix: Option<PathBuf>,
    pub preview_path: Option<PathBuf>,
    pub resume_path: Option<PathBuf>,
    #[allow(dead_code)]
    pub profile: Option<String>,
    pub seed: Option<u64>,
    pub backend: String,
    /// 0 = auto dynamic (1..8), 1 = strictly sequential, N = max batch K; None = use INI batchK
    pub batch_k: Option<usize>,
    /// Fraction of candidates drawn from error-weighted CDF (0.0..=1.0)
    pub importance_ratio: f32,
    /// Shape primitive mode override: dynamic | ellipses | rectangles
    pub shape_mode: Option<String>,
    /// Perceptual edge/saliency weighting factor (0.0..=2.0); None = use INI perceptualWeight
    pub perceptual_weight: Option<f32>,
    pub enable_gradients: Option<bool>,
    pub enable_skew: Option<bool>,
    pub prune_passes: Option<u32>,
    pub post_polish: Option<bool>,
    /// Optional grayscale subject mask PNG (0..255 -> 0.0..=1.0)
    pub subject_mask: Option<PathBuf>,
    /// Subject detail weight (0.50..=4.00); None = use INI subjectDetail
    pub subject_detail: Option<f32>,
    /// Background detail weight (0.20..=1.50); None = use INI bgDetail
    pub bg_detail: Option<f32>,
    /// Gate 1 diagnostic mode: render -resume JSON directly to -preview and exit
    pub render_only: bool,
    /// Compute RMSE/PSNR/DeltaE quality metrics directly in Rust and emit METRICS_JSON
    pub metrics: bool,
    /// Optional JSON manifest path to run multiple jobs sharing one OpenCL init
    pub batch_manifest: Option<PathBuf>,
}

pub fn print_usage() {
    println!("Version: decal-lab-engine v0.4.0");
    println!("Usage: decal-lab-engine.exe <image> [OPTIONS]");
    println!("  -backend string          GPU backend: auto | opencl | cuda (default \"opencl\")");
    println!("  -output string           Output path prefix (default: input image path)");
    println!("  -preview string          Optional preview PNG output path");
    println!("  -profile string          Profile name fragment under ./settings");
    println!("  -resume string           Resume from a saved geometry checkpoint JSON");
    println!("  -seed int                Optional RNG seed for reproducible output");
    println!("  -settings string         Path to settings ini file");
    println!("  -batch-k int             Max disjoint shapes per step (0=auto, 1=seq)");
    println!("  -importance-ratio float  Error-weighted sample fraction (default 0.80)");
    println!("  -perceptual-weight float Edge/saliency error weight 0.0..=2.0 (default INI)");
    println!("  -shape-mode string       Primitive mode: dynamic | solid_dynamic | ellipses | rectangles | triangles | semicircles | right_triangles | quarter_circles | concave_corners | quarter_arcs | gradients");
    println!("  -enable-gradients bool   Enable soft gradient primitives (default INI)");
    println!("  -enable-skew bool        Enable native FH6 shape skew (default INI)");
    println!("  -prune-passes int        Contribution pruning passes 0..=6 (default INI)");
    println!("  -post-polish bool        Post-pass color polish (default INI)");
    println!("  -subject-mask path       Optional grayscale subject mask PNG (0..255)");
    println!("  -subject-detail float    Subject detail weight 0.50..=4.00 (default INI or 1.0)");
    println!("  -bg-detail float         Background detail weight 0.20..=1.50 (default INI or 1.0)");
    println!("  -render-only             Render -resume shapes to -preview and exit");
    println!("  -metrics                 Compute and emit METRICS_JSON on completion");
    println!("  -batch-manifest path     Run multiple jobs from JSON manifest using one OpenCL init");
}

pub fn parse_args(args: &[String]) -> Result<Option<CliArgs>, String> {
    if args.len() <= 1 {
        print_usage();
        return Ok(None);
    }

    let mut image_path: Option<PathBuf> = None;
    let mut settings_path: Option<PathBuf> = None;
    let mut output_prefix: Option<PathBuf> = None;
    let mut preview_path: Option<PathBuf> = None;
    let mut resume_path: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut seed: Option<u64> = None;
    let mut backend = String::from("opencl");
    let mut batch_k: Option<usize> = None;
    let mut importance_ratio: f32 = 0.80;
    let mut shape_mode: Option<String> = None;
    let mut perceptual_weight: Option<f32> = None;
    let mut enable_gradients: Option<bool> = None;
    let mut enable_skew: Option<bool> = None;
    let mut prune_passes: Option<u32> = None;
    let mut post_polish: Option<bool> = None;
    let mut subject_mask: Option<PathBuf> = None;
    let mut subject_detail: Option<f32> = None;
    let mut bg_detail: Option<f32> = None;
    let mut render_only = false;
    let mut metrics = false;
    let mut batch_manifest: Option<PathBuf> = None;

    let mut i = 1usize;
    while i < args.len() {
        let arg = &args[i];
        let normalized = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-'));
        if let Some(flag_raw) = normalized {
            let (flag, inline_val) = match flag_raw.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (flag_raw, None),
            };
            let take_val = |idx: &mut usize| -> Result<String, String> {
                if let Some(v) = inline_val {
                    return Ok(v.to_string());
                }
                *idx += 1;
                if *idx >= args.len() {
                    return Err(format!("missing value for -{flag}"));
                }
                Ok(args[*idx].clone())
            };

            match flag {
                "h" | "help" => {
                    print_usage();
                    return Ok(None);
                }
                "version" => {
                    println!("Version: decal-lab-engine v0.4.0");
                    return Ok(None);
                }
                "render-only" => {
                    render_only = true;
                }
                "metrics" => {
                    metrics = true;
                }
                "batch-manifest" => {
                    batch_manifest = Some(PathBuf::from(take_val(&mut i)?));
                }
                "settings" => {
                    settings_path = Some(PathBuf::from(take_val(&mut i)?));
                }
                "output" => {
                    output_prefix = Some(PathBuf::from(take_val(&mut i)?));
                }
                "preview" => {
                    preview_path = Some(PathBuf::from(take_val(&mut i)?));
                }
                "resume" => {
                    resume_path = Some(PathBuf::from(take_val(&mut i)?));
                }
                "profile" => {
                    profile = Some(take_val(&mut i)?);
                }
                "backend" => {
                    let norm = take_val(&mut i)?.trim().to_ascii_lowercase();
                    if !matches!(norm.as_str(), "auto" | "cuda" | "opencl") {
                        return Err(format!("invalid -backend value: {norm}"));
                    }
                    backend = norm;
                }
                "seed" => {
                    let raw = take_val(&mut i)?;
                    let parsed: i64 = raw
                        .trim()
                        .parse()
                        .map_err(|_| format!("invalid -seed value: {raw}"))?;
                    if parsed < 0 {
                        return Err(format!("invalid negative -seed value: {raw}"));
                    }
                    seed = Some(parsed as u64);
                }
                "batch-k" => {
                    let raw = take_val(&mut i)?;
                    let parsed: usize = raw
                        .trim()
                        .parse()
                        .map_err(|_| format!("invalid -batch-k value: {raw}"))?;
                    batch_k = Some(parsed.min(16));
                }
                "importance-ratio" => {
                    let raw = take_val(&mut i)?;
                    let parsed = raw
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| format!("invalid -importance-ratio value: {raw}"))?;
                    if !parsed.is_finite() {
                        return Err(format!("invalid -importance-ratio value: {raw}"));
                    }
                    importance_ratio = parsed.clamp(0.0, 1.0);
                }
                "perceptual-weight" => {
                    let raw = take_val(&mut i)?;
                    let parsed = raw
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| format!("invalid -perceptual-weight value: {raw}"))?;
                    if !parsed.is_finite() {
                        return Err(format!("invalid -perceptual-weight value: {raw}"));
                    }
                    perceptual_weight = Some(parsed.clamp(0.0, 2.0));
                }
                "shape-mode" => {
                    let raw = take_val(&mut i)?;
                    let norm = raw.trim().to_ascii_lowercase();
                    let mapped = match norm.as_str() {
                        "dynamic" | "mixed" | "auto" => "dynamic",
                        "solid_dynamic" | "solids" | "solid" => "solid_dynamic",
                        "ellipses" | "ellipse" => "ellipses",
                        "rectangles" | "rectangle" | "rects" => "rectangles",
                        "triangles" | "triangle" => "triangles",
                        "semicircles" | "semicircle" | "half_circles" | "halfcircles" | "half_circle" => "semicircles",
                        "right_triangles" | "right_triangle" | "righttriangles" => "right_triangles",
                        "quarter_circles" | "quarter_circle" | "quartercircles" => "quarter_circles",
                        "concave_corners" | "concave_corner" | "concavecorners" | "spandrels" => "concave_corners",
                        "quarter_arcs" | "quarter_arc" | "quarterarcs" | "arcs" => "quarter_arcs",
                        "gradients" | "gradient" => "gradients",
                        _ => return Err(format!("invalid -shape-mode value: {raw}")),
                    };
                    shape_mode = Some(mapped.to_string());
                }
                "enable-gradients" => {
                    let raw = take_val(&mut i)?;
                    let parsed = match raw.trim().to_ascii_lowercase().as_str() {
                        "1" | "true" | "yes" | "on" => true,
                        "0" | "false" | "no" | "off" => false,
                        _ => return Err(format!("invalid -enable-gradients value: {raw}")),
                    };
                    enable_gradients = Some(parsed);
                }
                "enable-skew" => {
                    let raw = take_val(&mut i)?;
                    let parsed = match raw.trim().to_ascii_lowercase().as_str() {
                        "1" | "true" | "yes" | "on" => true,
                        "0" | "false" | "no" | "off" => false,
                        _ => return Err(format!("invalid -enable-skew value: {raw}")),
                    };
                    enable_skew = Some(parsed);
                }
                "prune-passes" => {
                    let raw = take_val(&mut i)?;
                    let parsed = raw.trim().parse::<u32>().map_err(|_| format!("invalid -prune-passes value: {raw}"))?;
                    prune_passes = Some(parsed.min(6));
                }
                "post-polish" => {
                    let raw = take_val(&mut i)?;
                    let parsed = match raw.trim().to_ascii_lowercase().as_str() {
                        "1" | "true" | "yes" | "on" => true,
                        "0" | "false" | "no" | "off" => false,
                        _ => return Err(format!("invalid -post-polish value: {raw}")),
                    };
                    post_polish = Some(parsed);
                }
                "subject-mask" => {
                    subject_mask = Some(PathBuf::from(take_val(&mut i)?));
                }
                "subject-detail" => {
                    let raw = take_val(&mut i)?;
                    let parsed = raw
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| format!("invalid -subject-detail value: {raw}"))?;
                    if !parsed.is_finite() {
                        return Err(format!("invalid -subject-detail value: {raw}"));
                    }
                    subject_detail = Some(parsed.clamp(0.5, 4.0));
                }
                "bg-detail" => {
                    let raw = take_val(&mut i)?;
                    let parsed = raw
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| format!("invalid -bg-detail value: {raw}"))?;
                    if !parsed.is_finite() {
                        return Err(format!("invalid -bg-detail value: {raw}"));
                    }
                    bg_detail = Some(parsed.clamp(0.20, 1.50));
                }
                other => {
                    return Err(format!("unknown flag: -{other}"));
                }
            }
        } else if image_path.is_none() {
            image_path = Some(PathBuf::from(arg));
        } else {
            return Err(format!("unexpected extra positional argument: {arg}"));
        }
        i += 1;
    }

    let image_path = match image_path {
        Some(p) => p,
        None if batch_manifest.is_some() => PathBuf::new(),
        None => return Err("missing input image path".to_string()),
    };
    Ok(Some(CliArgs {
        image_path,
        settings_path,
        output_prefix,
        preview_path,
        resume_path,
        profile,
        seed,
        backend,
        batch_k,
        importance_ratio,
        shape_mode,
        perceptual_weight,
        enable_gradients,
        enable_skew,
        prune_passes,
        post_polish,
        subject_mask,
        subject_detail,
        bg_detail,
        render_only,
        metrics,
        batch_manifest,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_go_compatible_flags() {
        let args = vec![
            "exe".into(),
            "img.png".into(),
            "-settings".into(),
            "s.ini".into(),
            "-output".into(),
            "out/img".into(),
            "-preview".into(),
            "prev.png".into(),
            "-resume".into(),
            "ckpt.json".into(),
            "-seed".into(),
            "42".into(),
            "-backend".into(),
            "opencl".into(),
            "-batch-k".into(),
            "8".into(),
            "-shape-mode".into(),
            "ellipses".into(),
            "-perceptual-weight".into(),
            "0.75".into(),
        ];
        let parsed = parse_args(&args).unwrap().unwrap();
        assert_eq!(parsed.image_path, PathBuf::from("img.png"));
        assert_eq!(parsed.settings_path, Some(PathBuf::from("s.ini")));
        assert_eq!(parsed.output_prefix, Some(PathBuf::from("out/img")));
        assert_eq!(parsed.preview_path, Some(PathBuf::from("prev.png")));
        assert_eq!(parsed.resume_path, Some(PathBuf::from("ckpt.json")));
        assert_eq!(parsed.seed, Some(42));
        assert_eq!(parsed.backend, "opencl");
        assert_eq!(parsed.batch_k, Some(8));
        assert_eq!(parsed.shape_mode.as_deref(), Some("ellipses"));
        assert_eq!(parsed.perceptual_weight, Some(0.75));
    }

    #[test]
    fn clamps_batch_k_and_rejects_non_finite_importance_ratio() {
        let args_clamped = vec![
            "exe".into(),
            "img.png".into(),
            "-batch-k".into(),
            "99".into(),
        ];
        let parsed = parse_args(&args_clamped).unwrap().unwrap();
        assert_eq!(parsed.batch_k, Some(16));

        let args_nan = vec![
            "exe".into(),
            "img.png".into(),
            "-importance-ratio".into(),
            "NaN".into(),
        ];
        assert!(parse_args(&args_nan).is_err());
    }

    #[test]
    fn parses_metrics_and_batch_manifest_without_positional_image() {
        let args = vec![
            "exe".into(),
            "-batch-manifest".into(),
            "manifest.json".into(),
            "-metrics".into(),
        ];
        let parsed = parse_args(&args).unwrap().unwrap();
        assert!(parsed.metrics);
        assert_eq!(parsed.batch_manifest, Some(PathBuf::from("manifest.json")));
        assert_eq!(parsed.image_path, PathBuf::new());
    }

    #[test]
    fn parses_and_clamps_subject_focus_flags() {
        let args = vec![
            "exe".into(),
            "img.png".into(),
            "-subject-mask".into(),
            "mask.png".into(),
            "-subject-detail".into(),
            "10.0".into(),
            "-bg-detail".into(),
            "0.01".into(),
        ];
        let parsed = parse_args(&args).unwrap().unwrap();
        assert_eq!(parsed.subject_mask, Some(PathBuf::from("mask.png")));
        assert_eq!(parsed.subject_detail, Some(4.0));
        assert_eq!(parsed.bg_detail, Some(0.20));

        let low_fg = vec![
            "exe".into(),
            "img.png".into(),
            "-subject-detail".into(),
            "0.1".into(),
            "-bg-detail".into(),
            "9.0".into(),
        ];
        let parsed_low = parse_args(&low_fg).unwrap().unwrap();
        assert_eq!(parsed_low.subject_detail, Some(0.5));
        assert_eq!(parsed_low.bg_detail, Some(1.50));

        let nan_fg = vec![
            "exe".into(),
            "img.png".into(),
            "-subject-detail".into(),
            "NaN".into(),
        ];
        assert!(parse_args(&nan_fg).is_err());

        let nan_bg = vec![
            "exe".into(),
            "img.png".into(),
            "-bg-detail".into(),
            "inf".into(),
        ];
        assert!(parse_args(&nan_bg).is_err());
    }

    #[test]
    fn parses_cuda_and_auto_backends() {
        let cuda_args = vec!["exe".into(), "img.png".into(), "-backend".into(), "CUDA".into()];
        assert_eq!(parse_args(&cuda_args).unwrap().unwrap().backend, "cuda");

        let auto_args = vec!["exe".into(), "img.png".into(), "-backend=auto".into()];
        assert_eq!(parse_args(&auto_args).unwrap().unwrap().backend, "auto");

        let default_args = vec!["exe".into(), "img.png".into()];
        assert_eq!(parse_args(&default_args).unwrap().unwrap().backend, "opencl");
    }
}
