use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct GeneratorSettings {
    pub max_preview_size: u32,
    pub max_resolution: u32,
    pub max_threads: u32,
    pub mutated_samples: u32,
    pub enable_progressive_sampling: bool,
    pub progressive_sampling_start: u32,
    pub progressive_sampling_end: u32,
    pub progressive_sampling_transition: u32,
    pub progressive_sampling_curve: String,
    pub error_grid_size: u32,
    pub force_opaque_shapes: bool,
    pub posterize_levels: u32,
    pub preview_every: u32,
    pub random_samples: u32,
    pub preprocess_mode: String,
    pub shape_mode: String,
    pub batch_k: usize,
    pub perceptual_weight: f32,
    pub enable_gradients: bool,
    pub enable_skew: bool,
    pub prune_passes: u32,
    pub post_polish: bool,
    pub subject_focus_enabled: bool,
    pub subject_detail_mode: String,
    pub subject_detail: f32,
    pub bg_detail: f32,
    pub save_at: BTreeSet<u32>,
    pub save_every: u32,
    pub stop_at: u32,
}

impl Default for GeneratorSettings {
    fn default() -> Self {
        let mut save_at = BTreeSet::new();
        for v in [300, 600, 900, 1200, 1500, 1800] {
            save_at.insert(v);
        }
        Self {
            max_preview_size: 1920,
            max_resolution: 1400,
            max_threads: 0,
            mutated_samples: 5000,
            enable_progressive_sampling: false,
            progressive_sampling_start: 60000,
            progressive_sampling_end: 180000,
            progressive_sampling_transition: 500,
            progressive_sampling_curve: "linear".to_string(),
            error_grid_size: 64,
            force_opaque_shapes: false,
            posterize_levels: 20,
            preview_every: 50,
            random_samples: 120000,
            preprocess_mode: "none".to_string(),
            shape_mode: "dynamic".to_string(),
            batch_k: 0,
            perceptual_weight: 0.0,
            enable_gradients: true,
            enable_skew: true,
            prune_passes: 3,
            post_polish: true,
            subject_focus_enabled: false,
            subject_detail_mode: "auto".to_string(),
            subject_detail: 1.0,
            bg_detail: 1.0,
            save_at,
            save_every: 50,
            stop_at: 1800,
        }
    }
}

impl GeneratorSettings {
    pub fn from_ini_file(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("failed to read settings {}: {e}", path.display()))?;
        Ok(Self::from_ini_str(&content))
    }

    pub fn from_ini_str(content: &str) -> Self {
        let mut cfg = Self::default();
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "maxPreviewSize" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.max_preview_size = n.max(32);
                    }
                }
                "maxResolution" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.max_resolution = n.max(32);
                    }
                }
                "maxThreads" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.max_threads = n;
                    }
                }
                "mutatedSamples" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.mutated_samples = n;
                    }
                }
                "enableProgressiveSampling" => {
                    cfg.enable_progressive_sampling = parse_bool(val);
                }
                "progressiveSamplingStart" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.progressive_sampling_start = n.max(64);
                    }
                }
                "progressiveSamplingEnd" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.progressive_sampling_end = n.max(64);
                    }
                }
                "progressiveSamplingTransition" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.progressive_sampling_transition = n.max(1);
                    }
                }
                "progressiveSamplingCurve" => {
                    if !val.is_empty() {
                        cfg.progressive_sampling_curve = val.to_ascii_lowercase();
                    }
                }
                "errorGridSize" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.error_grid_size = n.clamp(16, 128);
                    }
                }
                "forceOpaqueShapes" => {
                    cfg.force_opaque_shapes = parse_bool(val);
                }
                "posterizeLevels" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.posterize_levels = n;
                    }
                }
                "previewEvery" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.preview_every = n;
                    }
                }
                "randomSamples" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.random_samples = n.max(64);
                    }
                }
                "preprocessMode" => {
                    if !val.is_empty() {
                        cfg.preprocess_mode = val.to_ascii_lowercase();
                    }
                }
                "shapeMode" => {
                    let norm = val.trim().to_ascii_lowercase();
                    cfg.shape_mode = match norm.as_str() {
                        "ellipses" | "ellipse" => "ellipses".to_string(),
                        "rectangles" | "rectangle" | "rects" => "rectangles".to_string(),
                        "triangles" | "triangle" => "triangles".to_string(),
                        "semicircles" | "semicircle" | "half_circles" | "halfcircles" | "half_circle" => "semicircles".to_string(),
                        "right_triangles" | "right_triangle" | "righttriangles" => "right_triangles".to_string(),
                        "quarter_circles" | "quarter_circle" | "quartercircles" => "quarter_circles".to_string(),
                        "concave_corners" | "concave_corner" | "concavecorners" | "spandrels" => "concave_corners".to_string(),
                        "quarter_arcs" | "quarter_arc" | "quarterarcs" | "arcs" => "quarter_arcs".to_string(),
                        "gradients" | "gradient" => "gradients".to_string(),
                        "solid_dynamic" | "solids" | "solid" => "solid_dynamic".to_string(),
                        "dynamic" | "mixed" | "auto" => "dynamic".to_string(),
                        _ => cfg.shape_mode,
                    };
                }
                "batchK" => {
                    if let Ok(n) = val.parse::<usize>() {
                        cfg.batch_k = n.min(16);
                    }
                }
                "perceptualWeight" => {
                    if let Ok(w) = val.parse::<f32>() {
                        if w.is_finite() {
                            cfg.perceptual_weight = w.clamp(0.0, 2.0);
                        }
                    }
                }
                "enableGradients" => {
                    cfg.enable_gradients = parse_bool(val);
                }
                "enableSkew" => {
                    cfg.enable_skew = parse_bool(val);
                }
                "prunePasses" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.prune_passes = n.min(6);
                    }
                }
                "postPolish" => {
                    cfg.post_polish = parse_bool(val);
                }
                "subjectFocusEnabled" => {
                    cfg.subject_focus_enabled = parse_bool(val);
                }
                "subjectDetailMode" => {
                    let norm = val.trim().to_ascii_lowercase();
                    if matches!(norm.as_str(), "auto" | "manual") {
                        cfg.subject_detail_mode = norm;
                    }
                }
                "subjectDetail" => {
                    if let Ok(w) = val.parse::<f32>() {
                        if w.is_finite() {
                            cfg.subject_detail = w.clamp(0.5, 4.0);
                        }
                    }
                }
                "bgDetail" => {
                    if let Ok(w) = val.parse::<f32>() {
                        if w.is_finite() {
                            cfg.bg_detail = w.clamp(0.20, 1.50);
                        }
                    }
                }
                "saveAt" => {
                    let mut set = BTreeSet::new();
                    for part in val.split(',') {
                        if let Ok(n) = part.trim().parse::<u32>() {
                            if n > 0 {
                                set.insert(n);
                            }
                        }
                    }
                    cfg.save_at = set;
                }
                "saveEvery" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.save_every = n;
                    }
                }
                "stopAt" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.stop_at = n;
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn effective_random_samples(&self, layer_index: u32) -> u32 {
        if !self.enable_progressive_sampling {
            return self.random_samples;
        }
        let t_max = self.progressive_sampling_transition.max(1) as f64;
        let t = ((layer_index as f64) / t_max).clamp(0.0, 1.0);
        let factor = match self.progressive_sampling_curve.as_str() {
            "quadratic" | "easein" => t * t,
            "smoothstep" => t * t * (3.0 - 2.0 * t),
            "sqrt" | "easeout" => t.sqrt(),
            _ => t,
        };
        let start = self.progressive_sampling_start as f64;
        let end = self.progressive_sampling_end as f64;
        (start + (end - start) * factor).round().max(64.0) as u32
    }
}

fn parse_bool(val: &str) -> bool {
    matches!(val.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_ini_keys() {
        let ini = "
# comment
maxPreviewSize = 500
maxResolution = 2000
maxThreads = 8
mutatedSamples = 8000
enableProgressiveSampling = true
progressiveSamplingStart = 40000
progressiveSamplingEnd = 160000
progressiveSamplingTransition = 400
progressiveSamplingCurve = smoothstep
errorGridSize = 96
forceOpaqueShapes = true
posterizeLevels = 24
previewEvery = 75
randomSamples = 220000
preprocessMode = none
shapeMode = ellipses
batchK = 2
perceptualWeight = 0.65
saveAt = 500, 1000, 1500
saveEvery = 75
stopAt = 1500
";
        let cfg = GeneratorSettings::from_ini_str(ini);
        assert_eq!(cfg.max_preview_size, 500);
        assert_eq!(cfg.max_resolution, 2000);
        assert_eq!(cfg.mutated_samples, 8000);
        assert!(cfg.enable_progressive_sampling);
        assert_eq!(cfg.error_grid_size, 96);
        assert!(cfg.force_opaque_shapes);
        assert_eq!(cfg.posterize_levels, 24);
        assert_eq!(cfg.preview_every, 75);
        assert_eq!(cfg.random_samples, 220000);
        assert_eq!(cfg.shape_mode, "ellipses");
        assert_eq!(cfg.batch_k, 2);
        assert!((cfg.perceptual_weight - 0.65).abs() < 1e-6);
        assert_eq!(cfg.stop_at, 1500);
        assert!(cfg.save_at.contains(&1000));
        assert_eq!(cfg.effective_random_samples(0), 40000);
        assert_eq!(cfg.effective_random_samples(400), 160000);
    }

    #[test]
    fn parses_subject_focus_ini_keys_and_clamps() {
        let ini = "
subjectFocusEnabled = true
subjectDetailMode = MANUAL
subjectDetail = 2.40
bgDetail = 0.35
";
        let cfg = GeneratorSettings::from_ini_str(ini);
        assert!(cfg.subject_focus_enabled);
        assert_eq!(cfg.subject_detail_mode, "manual");
        assert!((cfg.subject_detail - 2.40).abs() < 1e-6);
        assert!((cfg.bg_detail - 0.35).abs() < 1e-6);

        let clamped = GeneratorSettings::from_ini_str(
            "subjectDetail = 99.0\nbgDetail = 0.01\nsubjectDetailMode = unknown\n",
        );
        assert_eq!(clamped.subject_detail, 4.0);
        assert_eq!(clamped.bg_detail, 0.20);
        assert_eq!(clamped.subject_detail_mode, "auto");
    }
}
