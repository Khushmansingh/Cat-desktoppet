//! Data-driven animation definitions (`animations.toml`) and frame player.
//!
//! New animations can be added by editing `assets/animations.toml` alone.

use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Deserialize)]
pub struct AnimClip {
    pub frames: Vec<usize>,
    pub fps: f32,
    #[serde(default = "default_true")]
    pub loop_anim: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct AnimationsFile {
    animations: HashMap<String, AnimClip>,
}

pub struct AnimationSet {
    clips: HashMap<String, AnimClip>,
}

impl AnimationSet {
    /// Load `assets/animations.toml` from disk if present, otherwise fall back
    /// to a sensible built-in default table.
    pub fn load() -> Self {
        let candidates = [
            Path::new("assets/animations.toml").to_path_buf(),
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("assets/animations.toml")))
                .unwrap_or_default(),
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("animations.toml")))
                .unwrap_or_default(),
        ];

        for path in &candidates {
            if !path.as_os_str().is_empty() && path.exists() {
                if let Ok(text) = fs::read_to_string(path) {
                    if let Ok(parsed) = toml::from_str::<AnimationsFile>(&text) {
                        return Self {
                            clips: parsed.animations,
                        };
                    }
                }
            }
        }

        // Fallback if animations.toml is missing
        #[cfg(feature = "embed-atlas")]
        {
            const DEFAULT_TOML: &str = include_str!("../assets/animations.toml");
            if let Ok(parsed) = toml::from_str::<AnimationsFile>(DEFAULT_TOML) {
                return Self {
                    clips: parsed.animations,
                };
            }
        }

        let mut clips = HashMap::new();
        clips.insert(
            "idle_blink".to_string(),
            AnimClip {
                frames: vec![0],
                fps: 4.0,
                loop_anim: true,
            },
        );
        Self { clips }
    }

    pub fn get(&self, name: &str) -> &AnimClip {
        self.clips
            .get(name)
            .or_else(|| self.clips.get("idle_blink"))
            .or_else(|| self.clips.values().next())
            .expect("AnimationSet must have at least one clip")
    }
}

pub struct AnimationPlayer {
    pub current_name: String,
    pub frame_cursor: usize,
    accum_secs: f32,
    pub finished: bool,
}

impl AnimationPlayer {
    pub fn new(initial: &str) -> Self {
        Self {
            current_name: initial.to_string(),
            frame_cursor: 0,
            accum_secs: 0.0,
            finished: false,
        }
    }

    pub fn play(&mut self, name: &str) {
        if self.current_name != name {
            self.current_name = name.to_string();
            self.frame_cursor = 0;
            self.accum_secs = 0.0;
            self.finished = false;
        }
    }

    pub fn restart(&mut self, name: &str) {
        self.current_name = name.to_string();
        self.frame_cursor = 0;
        self.accum_secs = 0.0;
        self.finished = false;
    }

    /// Advance animation by `dt` seconds and return `(atlas_frame_index, clip_fps)`.
    pub fn update(&mut self, set: &AnimationSet, dt: f32, speed_mult: f32) -> (usize, f32) {
        let clip = set.get(&self.current_name);
        if clip.frames.is_empty() {
            return (0, 4.0);
        }
        let fps = (clip.fps * speed_mult).max(0.5);
        let frame_dur = 1.0 / fps;

        self.accum_secs += dt;
        while self.accum_secs >= frame_dur {
            self.accum_secs -= frame_dur;
            if self.frame_cursor + 1 < clip.frames.len() {
                self.frame_cursor += 1;
            } else if clip.loop_anim {
                self.frame_cursor = 0;
            } else {
                self.finished = true;
                break;
            }
        }

        let idx = clip.frames[self.frame_cursor.min(clip.frames.len() - 1)];
        (idx, fps)
    }
}
