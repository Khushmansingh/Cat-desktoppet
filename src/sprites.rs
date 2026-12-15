pub const SPRITE_W: usize = 128;
pub const SPRITE_H: usize = 128;
pub const CANVAS_W: usize = 144;
pub const CANVAS_H: usize = 144;

const FRAMES_BIN: &[u8] = include_bytes!("../assets/frames.bin");
const FRAME_BYTES: usize = SPRITE_W * SPRITE_H * 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimKind {
    Idle,
    Walk,
    Run,
    Sit,
    Sleep,
    Jump,
    Play,
    Stretch,
}

pub struct Frame {
    /// Premultiplied BGRA pixels (SPRITE_W * SPRITE_H * 4), facing right.
    pub bgra_right: Vec<u8>,
    /// Premultiplied BGRA pixels (SPRITE_W * SPRITE_H * 4), facing left.
    pub bgra_left: Vec<u8>,
}

pub struct SpriteBank {
    pub idle: Vec<Frame>,
    pub walk: Vec<Frame>,
    pub run: Vec<Frame>,
    pub sit: Vec<Frame>,
    pub sleep: Vec<Frame>,
    pub jump: Vec<Frame>,
    pub play: Vec<Frame>,
    pub stretch: Vec<Frame>,
}

impl SpriteBank {
    pub fn load() -> Self {
        assert_eq!(FRAMES_BIN.len(), 43 * FRAME_BYTES);
        let mut offset = 0usize;
        let mut take = |count: usize| -> Vec<Frame> {
            let mut out = Vec::with_capacity(count);
            for _ in 0..count {
                let slice = &FRAMES_BIN[offset..offset + FRAME_BYTES];
                offset += FRAME_BYTES;
                out.push(make_frame(slice));
            }
            out
        };

        Self {
            idle: take(5),
            walk: take(6),
            run: take(6),
            sit: take(5),
            sleep: take(5),
            jump: take(6),
            play: take(5),
            stretch: take(5),
        }
    }

    pub fn frames(&self, kind: AnimKind) -> &[Frame] {
        match kind {
            AnimKind::Idle => &self.idle,
            AnimKind::Walk => &self.walk,
            AnimKind::Run => &self.run,
            AnimKind::Sit => &self.sit,
            AnimKind::Sleep => &self.sleep,
            AnimKind::Jump => &self.jump,
            AnimKind::Play => &self.play,
            AnimKind::Stretch => &self.stretch,
        }
    }
}

fn make_frame(bgra_right_slice: &[u8]) -> Frame {
    let bgra_right = bgra_right_slice.to_vec();
    let mut bgra_left = vec![0u8; FRAME_BYTES];

    for y in 0..SPRITE_H {
        for x in 0..SPRITE_W {
            let src = (y * SPRITE_W + x) * 4;
            let fx = SPRITE_W - 1 - x;
            let dst = (y * SPRITE_W + fx) * 4;
            bgra_left[dst..dst + 4].copy_from_slice(&bgra_right[src..src + 4]);
        }
    }

    Frame {
        bgra_right,
        bgra_left,
    }
}

/// Blit a 128x128 sprite frame onto the 144x144 canvas (bottom-center aligned).
pub fn blit_frame(canvas: &mut [u8], frame: &Frame, facing_right: bool) {
    canvas.fill(0);
    let src = if facing_right {
        &frame.bgra_right
    } else {
        &frame.bgra_left
    };

    let off_x = (CANVAS_W - SPRITE_W) / 2;
    let off_y = CANVAS_H - SPRITE_H;

    for y in 0..SPRITE_H {
        let dst_row = ((off_y + y) * CANVAS_W + off_x) * 4;
        let src_row = (y * SPRITE_W) * 4;
        canvas[dst_row..dst_row + SPRITE_W * 4]
            .copy_from_slice(&src[src_row..src_row + SPRITE_W * 4]);
    }
}

/// Draw a cute 7x6 pixel heart (scaled 2x -> 14x12) with alpha blending onto the canvas.
pub fn draw_heart(canvas: &mut [u8], cx: i32, cy: i32, alpha: f32) {
    #[rustfmt::skip]
    const HEART: [[u8; 7]; 6] = [
        [0, 1, 1, 0, 1, 1, 0],
        [1, 2, 2, 1, 2, 2, 1],
        [1, 2, 2, 2, 2, 2, 1],
        [0, 1, 2, 2, 2, 1, 0],
        [0, 0, 1, 2, 1, 0, 0],
        [0, 0, 0, 1, 0, 0, 0],
    ];

    let a_clamped = alpha.clamp(0.0, 1.0);
    if a_clamped <= 0.02 {
        return;
    }

    for (hy, row) in HEART.iter().enumerate() {
        for (hx, &cell) in row.iter().enumerate() {
            if cell == 0 {
                continue;
            }
            let (r, g, b) = if cell == 1 {
                (215.0_f32, 65.0_f32, 95.0_f32)
            } else {
                (255.0_f32, 120.0_f32, 150.0_f32)
            };

            for sy in 0..2 {
                for sx in 0..2 {
                    let px = cx - 7 + (hx as i32) * 2 + sx;
                    let py = cy - 6 + (hy as i32) * 2 + sy;
                    if px >= 0 && px < CANVAS_W as i32 && py >= 0 && py < CANVAS_H as i32 {
                        let idx = (py as usize * CANVAS_W + px as usize) * 4;
                        let inv = 1.0 - a_clamped;
                        canvas[idx] = ((b * a_clamped) + canvas[idx] as f32 * inv).min(255.0) as u8;
                        canvas[idx + 1] =
                            ((g * a_clamped) + canvas[idx + 1] as f32 * inv).min(255.0) as u8;
                        canvas[idx + 2] =
                            ((r * a_clamped) + canvas[idx + 2] as f32 * inv).min(255.0) as u8;
                        canvas[idx + 3] =
                            ((255.0 * a_clamped) + canvas[idx + 3] as f32 * inv).min(255.0) as u8;
                    }
                }
            }
        }
    }
}
