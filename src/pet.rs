use crate::sprites::{AnimKind, CANVAS_H, CANVAS_W};

/// Fast deterministic-enough xorshift64 PRNG (zero extra dependencies).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Returns a float in [0.0, 1.0).
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + self.f32() * (max - min)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetState {
    Idle,
    Walk,
    Run,
    Sit,
    Sleep,
    Jump,
    Play,
    Stretch,
    ChaseCursor,
    Dragged,
}

pub struct HeartParticle {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ScreenBounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32, // Taskbar top (work_area.bottom)
}

pub struct CatPet {
    /// Top-left window position in screen coordinates.
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,

    pub state: PetState,
    pub state_timer: f32,
    pub state_duration: f32,

    pub frame_idx: usize,
    pub frame_timer: f32,

    /// Target position for autonomous roaming or walking to taskbar.
    pub target_x: f32,
    pub target_y: f32,
    pub ground_y: f32,
    pub heading_to_sleep: bool,
    pub paused: bool,
    pub always_chase: bool,

    /// Mouse tracking for curiosity & chasing.
    pub last_cursor_x: f32,
    pub last_cursor_y: f32,
    pub cursor_activity: f32,
    pub chase_cooldown: f32,

    /// Visual polish: floating hearts on click/petting.
    pub hearts: Vec<HeartParticle>,

    /// After landing from a jump, optional next state.
    pub post_jump_state: PetState,

    pub rng: Rng,
}

impl CatPet {
    pub fn new(bounds: ScreenBounds, seed: u64) -> Self {
        let floor_y = Self::taskbar_y(bounds);
        let start_x = (bounds.left + bounds.right) * 0.5 - (CANVAS_W as f32) * 0.5;
        Self {
            x: start_x,
            y: floor_y,
            vx: 0.0,
            vy: 0.0,
            facing_right: true,
            state: PetState::Sit,
            state_timer: 0.0,
            state_duration: 2.5,
            frame_idx: 0,
            frame_timer: 0.0,
            target_x: start_x,
            target_y: floor_y,
            ground_y: floor_y,
            heading_to_sleep: false,
            paused: false,
            always_chase: false,
            last_cursor_x: start_x,
            last_cursor_y: floor_y,
            cursor_activity: 0.0,
            chase_cooldown: 2.0,
            hearts: Vec::new(),
            post_jump_state: PetState::Idle,
            rng: Rng::new(seed),
        }
    }

    /// Y coordinate where the cat's paws rest right on top of the Windows taskbar.
    pub fn taskbar_y(bounds: ScreenBounds) -> f32 {
        // Extracted frames have 6px bottom margin inside 128x128, aligned to bottom of 144x144.
        bounds.bottom - (CANVAS_H as f32) + 6.0
    }

    pub fn min_x(bounds: ScreenBounds) -> f32 {
        bounds.left - 12.0
    }

    pub fn max_x(bounds: ScreenBounds) -> f32 {
        bounds.right - (CANVAS_W as f32) + 12.0
    }

    pub fn min_y(bounds: ScreenBounds) -> f32 {
        bounds.top - 10.0
    }

    pub fn anim_kind(&self) -> AnimKind {
        match self.state {
            PetState::Idle => AnimKind::Idle,
            PetState::Walk => AnimKind::Walk,
            PetState::Run => AnimKind::Run,
            PetState::Sit => AnimKind::Sit,
            PetState::Sleep => AnimKind::Sleep,
            PetState::Jump => AnimKind::Jump,
            PetState::Play => AnimKind::Play,
            PetState::Stretch => AnimKind::Stretch,
            PetState::ChaseCursor => {
                let speed = self.vx.abs();
                if speed > 150.0 {
                    AnimKind::Run
                } else if speed > 15.0 {
                    AnimKind::Walk
                } else {
                    AnimKind::Play
                }
            }
            PetState::Dragged => AnimKind::Jump,
        }
    }

    pub fn spawn_hearts(&mut self, count: usize) {
        for i in 0..count {
            let offset_x = (i as f32 - (count as f32 - 1.0) * 0.5) * 14.0 + self.rng.range(-5.0, 5.0);
            self.hearts.push(HeartParticle {
                x: (CANVAS_W as f32) * 0.5 + offset_x,
                y: 26.0 + self.rng.range(-4.0, 6.0),
                vy: -self.rng.range(24.0, 38.0),
                life: 0.0,
                max_life: self.rng.range(0.85, 1.25),
            });
        }
    }

    /// React to user clicking on the cat (without dragging).
    pub fn on_click(&mut self, bounds: ScreenBounds) {
        self.spawn_hearts(3);
        self.heading_to_sleep = false;

        match self.state {
            PetState::Sleep => {
                // Wake up with a cute stretch!
                self.enter_state(PetState::Stretch, bounds);
            }
            PetState::Sit | PetState::Idle => {
                if self.rng.f32() < 0.45 {
                    let jvx = self.rng.range(-90.0, 90.0);
                    self.enter_jump(bounds, jvx, -340.0, PetState::Play);
                } else {
                    self.enter_state(PetState::Play, bounds);
                }
            }
            PetState::Walk | PetState::Run | PetState::ChaseCursor => {
                // Happy little hop!
                self.enter_jump(bounds, self.vx * 0.5, -300.0, PetState::Sit);
            }
            _ => {
                self.enter_state(PetState::Play, bounds);
            }
        }
    }

    pub fn start_drag(&mut self) {
        self.heading_to_sleep = false;
        self.state = PetState::Dragged;
        self.vx = 0.0;
        self.vy = 0.0;
        self.frame_idx = 2;
        self.frame_timer = 0.0;
    }

    pub fn end_drag(&mut self, bounds: ScreenBounds) {
        let floor_y = Self::taskbar_y(bounds);
        self.ground_y = floor_y;
        if self.y < floor_y - 4.0 {
            // Fall smoothly onto the taskbar
            self.state = PetState::Jump;
            self.vx = 0.0;
            self.vy = 40.0;
            self.frame_idx = 4;
            self.post_jump_state = PetState::Sit;
        } else {
            self.y = floor_y;
            self.enter_state(PetState::Sit, bounds);
        }
    }

    pub fn command_sleep_on_taskbar(&mut self, bounds: ScreenBounds) {
        self.paused = false;
        self.always_chase = false;
        let floor_y = Self::taskbar_y(bounds);
        if (self.y - floor_y).abs() < 8.0 {
            self.y = floor_y;
            self.ground_y = floor_y;
            self.enter_state(PetState::Sleep, bounds);
        } else {
            // Hop down to taskbar first, then sleep
            self.heading_to_sleep = true;
            self.ground_y = floor_y;
            let jvx = self.rng.range(-40.0, 40.0);
            self.enter_jump(bounds, jvx, -180.0, PetState::Sleep);
        }
    }

    pub fn command_chase(&mut self, bounds: ScreenBounds) {
        self.paused = false;
        self.heading_to_sleep = false;
        self.enter_state(PetState::ChaseCursor, bounds);
    }

    pub fn command_play(&mut self, bounds: ScreenBounds) {
        self.paused = false;
        self.heading_to_sleep = false;
        self.spawn_hearts(2);
        self.enter_state(PetState::Play, bounds);
    }

    pub fn command_stretch(&mut self, bounds: ScreenBounds) {
        self.paused = false;
        self.heading_to_sleep = false;
        self.enter_state(PetState::Stretch, bounds);
    }

    pub fn update(&mut self, dt: f32, bounds: ScreenBounds, cursor_x: f32, cursor_y: f32) {
        let dt = dt.min(0.05);

        // Update floating heart particles
        for h in &mut self.hearts {
            h.life += dt;
            h.y += h.vy * dt;
            h.x += (h.life * 6.0).sin() * 12.0 * dt;
        }
        self.hearts.retain(|h| h.life < h.max_life);

        if self.paused || self.state == PetState::Dragged {
            if self.state == PetState::Dragged {
                // Dangle animation between frames 2 and 3
                self.frame_timer += dt;
                if self.frame_timer > 0.18 {
                    self.frame_timer = 0.0;
                    self.frame_idx = if self.frame_idx == 2 { 3 } else { 2 };
                }
            }
            return;
        }

        // Track mouse cursor movement
        let cursor_dx = cursor_x - self.last_cursor_x;
        let cursor_dy = cursor_y - self.last_cursor_y;
        let cursor_dist = (cursor_dx * cursor_dx + cursor_dy * cursor_dy).sqrt();
        self.last_cursor_x = cursor_x;
        self.last_cursor_y = cursor_y;

        if cursor_dist > 6.0 {
            self.cursor_activity = (self.cursor_activity + cursor_dist * 0.012).min(1.5);
        } else {
            self.cursor_activity = (self.cursor_activity - dt * 0.45).max(0.0);
        }
        if self.chase_cooldown > 0.0 {
            self.chase_cooldown = (self.chase_cooldown - dt).max(0.0);
        }

        // Curious cat notices fast-moving cursor nearby
        let cat_cx = self.x + (CANVAS_W as f32) * 0.5;
        let cat_cy = self.y + (CANVAS_H as f32) * 0.65;
        let dist_to_cursor = ((cursor_x - cat_cx).powi(2) + (cursor_y - cat_cy).powi(2)).sqrt();

        if self.always_chase
            && self.state != PetState::ChaseCursor
            && self.state != PetState::Jump
            && dist_to_cursor > 52.0
        {
            self.enter_state(PetState::ChaseCursor, bounds);
        } else if self.chase_cooldown <= 0.0
            && self.cursor_activity > 0.95
            && dist_to_cursor > 60.0
            && dist_to_cursor < 420.0
            && !matches!(
                self.state,
                PetState::Sleep | PetState::Jump | PetState::ChaseCursor | PetState::Stretch
            )
        {
            if self.rng.f32() < 0.35 {
                self.enter_state(PetState::ChaseCursor, bounds);
                self.chase_cooldown = 10.0;
            } else {
                self.chase_cooldown = 4.0;
            }
        }

        self.state_timer += dt;

        match self.state {
            PetState::Idle | PetState::Sit | PetState::Sleep | PetState::Play | PetState::Stretch => {
                // Smoothly decelerate to zero
                self.vx *= (1.0 - dt * 10.0).max(0.0);
                if self.vx.abs() < 1.0 {
                    self.vx = 0.0;
                }
                // Look toward cursor occasionally while sitting/idle
                if matches!(self.state, PetState::Idle | PetState::Sit) && dist_to_cursor < 260.0 {
                    self.facing_right = cursor_x >= cat_cx;
                }

                if self.state_timer >= self.state_duration {
                    self.pick_next_state(bounds);
                }
            }
            PetState::Walk => {
                let speed = 82.0;
                let dx = self.target_x - self.x;
                let dy = self.target_y - self.y;
                let dist = (dx * dx + dy * dy).sqrt();

                if dist < 12.0 || self.state_timer >= self.state_duration {
                    self.pick_next_state(bounds);
                } else {
                    let desired_vx = (dx / dist) * speed;
                    let desired_vy = (dy / dist) * speed * 0.65;
                    self.vx += (desired_vx - self.vx) * (dt * 6.0).min(1.0);
                    self.vy += (desired_vy - self.vy) * (dt * 6.0).min(1.0);
                    if self.vx.abs() > 4.0 {
                        self.facing_right = self.vx > 0.0;
                    }
                    self.x += self.vx * dt;
                    self.y += self.vy * dt;
                }
            }
            PetState::Run => {
                let speed = 235.0;
                let dx = self.target_x - self.x;
                let dy = self.target_y - self.y;
                let dist = (dx * dx + dy * dy).sqrt();

                if dist < 18.0 || self.state_timer >= self.state_duration {
                    // Slow down naturally to walk or sit
                    if self.rng.f32() < 0.6 {
                        self.enter_state(PetState::Walk, bounds);
                    } else {
                        self.enter_state(PetState::Sit, bounds);
                    }
                } else {
                    let desired_vx = (dx / dist) * speed;
                    let desired_vy = (dy / dist) * speed * 0.6;
                    self.vx += (desired_vx - self.vx) * (dt * 7.5).min(1.0);
                    self.vy += (desired_vy - self.vy) * (dt * 7.5).min(1.0);
                    if self.vx.abs() > 5.0 {
                        self.facing_right = self.vx > 0.0;
                    }
                    self.x += self.vx * dt;
                    self.y += self.vy * dt;
                }
            }
            PetState::ChaseCursor => {
                // Aim ~44px to the side of the cursor so we don't block what the user is clicking
                let side = if cat_cx < cursor_x { -44.0 } else { 44.0 };
                let aim_x = cursor_x + side - (CANVAS_W as f32) * 0.5;
                let aim_y = (cursor_y - (CANVAS_H as f32) * 0.72)
                    .clamp(Self::min_y(bounds), Self::taskbar_y(bounds));

                let dx = aim_x - self.x;
                let dy = aim_y - self.y;
                let dist = (dx * dx + dy * dy).sqrt();

                if dist < 24.0 {
                    // Reached the cursor! Bat playfully at it
                    self.vx = 0.0;
                    self.vy = 0.0;
                    self.facing_right = cursor_x >= cat_cx;
                    if !self.always_chase && self.state_timer > 2.5 {
                        self.enter_state(PetState::Play, bounds);
                    }
                } else {
                    let speed = if dist > 180.0 { 245.0 } else { 115.0 };
                    let desired_vx = (dx / dist) * speed;
                    let desired_vy = (dy / dist) * speed * 0.85;
                    self.vx += (desired_vx - self.vx) * (dt * 8.0).min(1.0);
                    self.vy += (desired_vy - self.vy) * (dt * 8.0).min(1.0);
                    if self.vx.abs() > 4.0 {
                        self.facing_right = self.vx > 0.0;
                    }
                    self.x += self.vx * dt;
                    self.y += self.vy * dt;

                    // Occasional pounce jump when chasing!
                    if dist > 140.0 && dy < -60.0 && self.rng.f32() < dt * 0.8 {
                        let jump_vx = self.vx.clamp(-180.0, 180.0);
                        self.ground_y = aim_y.min(Self::taskbar_y(bounds));
                        self.enter_jump(bounds, jump_vx, -380.0, PetState::ChaseCursor);
                    }
                }

                if !self.always_chase && self.state_timer >= self.state_duration {
                    self.pick_next_state(bounds);
                }
            }
            PetState::Jump => {
                let gravity = 980.0;
                self.vy += gravity * dt;
                self.x += self.vx * dt;
                self.y += self.vy * dt;

                if self.vx.abs() > 4.0 {
                    self.facing_right = self.vx > 0.0;
                }

                // Bounce off screen horizontal edges
                let min_x = Self::min_x(bounds);
                let max_x = Self::max_x(bounds);
                if self.x < min_x {
                    self.x = min_x;
                    self.vx = self.vx.abs() * 0.6;
                } else if self.x > max_x {
                    self.x = max_x;
                    self.vx = -self.vx.abs() * 0.6;
                }

                // Map jump frame to vertical velocity for ultra-natural arc
                self.frame_idx = if self.vy < -220.0 {
                    1
                } else if self.vy < -60.0 {
                    2
                } else if self.vy < 80.0 {
                    3
                } else if self.vy < 240.0 {
                    4
                } else {
                    5
                };

                // Landed on ground_y
                if self.y >= self.ground_y && self.vy > 0.0 {
                    self.y = self.ground_y;
                    self.vx *= 0.3;
                    self.vy = 0.0;
                    let next = if self.heading_to_sleep {
                        self.heading_to_sleep = false;
                        PetState::Sleep
                    } else {
                        self.post_jump_state
                    };
                    self.enter_state(next, bounds);
                }
            }
            PetState::Dragged => {}
        }

        // Clamp position inside screen bounds
        self.x = self.x.clamp(Self::min_x(bounds), Self::max_x(bounds));
        self.y = self.y.clamp(Self::min_y(bounds), Self::taskbar_y(bounds));

        // Advance sprite animation frame
        if self.state != PetState::Jump {
            self.advance_animation(dt);
        }
    }

    fn advance_animation(&mut self, dt: f32) {
        let kind = self.anim_kind();
        let dur = self.frame_duration(kind, self.frame_idx);
        self.frame_timer += dt;
        if self.frame_timer >= dur {
            self.frame_timer -= dur;
            match kind {
                AnimKind::Idle => {
                    // 0..2 open eyes, 3..4 blink
                    self.frame_idx = (self.frame_idx + 1) % 5;
                }
                AnimKind::Walk => {
                    self.frame_idx = (self.frame_idx + 1) % 6;
                }
                AnimKind::Run => {
                    self.frame_idx = (self.frame_idx + 1) % 6;
                }
                AnimKind::Sit => {
                    // 0..1 alert, 2..4 happy blink
                    self.frame_idx = (self.frame_idx + 1) % 5;
                }
                AnimKind::Sleep => {
                    // 0..2 settling in, then alternate 3 <-> 4 (gentle Zzz breathing)
                    if self.frame_idx < 3 {
                        self.frame_idx += 1;
                    } else if self.frame_idx == 3 {
                        self.frame_idx = 4;
                    } else {
                        self.frame_idx = 3;
                    }
                }
                AnimKind::Play => {
                    // 0 -> 1 -> 2 -> 3 -> 4 -> 3 -> 2 -> 1 ...
                    self.frame_idx = (self.frame_idx + 1) % 5;
                }
                AnimKind::Stretch => {
                    // Play 0..4 once, hold at 4
                    if self.frame_idx < 4 {
                        self.frame_idx += 1;
                    }
                }
                AnimKind::Jump => {}
            }
        }
    }

    fn frame_duration(&self, kind: AnimKind, idx: usize) -> f32 {
        match kind {
            AnimKind::Idle => match idx {
                0 | 1 | 2 => 0.45,
                3 | 4 => 0.14, // quick natural blink
                _ => 0.2,
            },
            AnimKind::Walk => 0.12,
            AnimKind::Run => 0.085,
            AnimKind::Sit => match idx {
                0 | 1 => 0.55,
                2 | 3 | 4 => 0.22,
                _ => 0.3,
            },
            AnimKind::Sleep => match idx {
                0 | 1 | 2 => 0.35,
                _ => 0.65,
            },
            AnimKind::Play => 0.14,
            AnimKind::Stretch => match idx {
                0 | 1 => 0.22,
                2 => 0.35,
                3 | 4 => 0.55, // hold big stretch & yawn
                _ => 0.25,
            },
            AnimKind::Jump => 0.1,
        }
    }

    fn pick_next_state(&mut self, bounds: ScreenBounds) {
        let on_taskbar = (self.y - Self::taskbar_y(bounds)).abs() < 12.0;
        let r = self.rng.f32();

        let next = match self.state {
            PetState::Sleep => {
                // Always wake up into stretch or sit
                if r < 0.7 {
                    PetState::Stretch
                } else {
                    PetState::Sit
                }
            }
            PetState::Stretch => {
                if r < 0.6 {
                    PetState::Walk
                } else {
                    PetState::Idle
                }
            }
            PetState::Play => {
                if r < 0.4 {
                    PetState::Sit
                } else if r < 0.75 {
                    PetState::Walk
                } else {
                    PetState::Jump
                }
            }
            PetState::Sit | PetState::Idle => {
                if r < 0.36 {
                    PetState::Walk
                } else if r < 0.52 {
                    PetState::Run
                } else if r < 0.66 {
                    PetState::Jump
                } else if r < 0.78 {
                    PetState::Play
                } else if r < 0.88 {
                    PetState::Stretch
                } else if on_taskbar {
                    PetState::Sleep
                } else {
                    // Hop down toward taskbar to sleep!
                    self.heading_to_sleep = true;
                    PetState::Jump
                }
            }
            PetState::Walk | PetState::Run | PetState::ChaseCursor => {
                if r < 0.35 {
                    PetState::Sit
                } else if r < 0.55 {
                    PetState::Idle
                } else if r < 0.72 {
                    PetState::Walk
                } else if r < 0.84 {
                    PetState::Jump
                } else if r < 0.93 {
                    PetState::Play
                } else if on_taskbar {
                    PetState::Sleep
                } else {
                    PetState::Sit
                }
            }
            PetState::Jump | PetState::Dragged => PetState::Idle,
        };

        if next == PetState::Jump {
            let floor_y = Self::taskbar_y(bounds);
            let jump_vx = if self.rng.f32() < 0.5 {
                self.rng.range(70.0, 170.0)
            } else {
                -self.rng.range(70.0, 170.0)
            };
            if self.heading_to_sleep {
                self.ground_y = floor_y;
                self.enter_jump(bounds, jump_vx * 0.5, -200.0, PetState::Sleep);
            } else {
                // Can jump onto taskbar or a higher spot on the screen
                self.ground_y = if self.rng.f32() < 0.65 {
                    floor_y
                } else {
                    self.rng.range((bounds.top + floor_y) * 0.45, floor_y)
                };
                let jvy = -self.rng.range(340.0, 470.0);
                self.enter_jump(bounds, jump_vx, jvy, PetState::Idle);
            }
        } else {
            self.enter_state(next, bounds);
        }
    }

    fn enter_jump(&mut self, _bounds: ScreenBounds, vx: f32, vy: f32, post: PetState) {
        self.state = PetState::Jump;
        self.vx = vx;
        self.vy = vy;
        if vx.abs() > 2.0 {
            self.facing_right = vx > 0.0;
        }
        self.frame_idx = 0;
        self.frame_timer = 0.0;
        self.state_timer = 0.0;
        self.state_duration = 3.0;
        self.post_jump_state = post;
    }

    fn enter_state(&mut self, next: PetState, bounds: ScreenBounds) {
        self.state = next;
        self.state_timer = 0.0;
        self.frame_idx = 0;
        self.frame_timer = 0.0;

        let min_x = Self::min_x(bounds);
        let max_x = Self::max_x(bounds);
        let min_y = Self::min_y(bounds);
        let floor_y = Self::taskbar_y(bounds);

        match next {
            PetState::Idle => {
                self.state_duration = self.rng.range(2.2, 4.5);
            }
            PetState::Sit => {
                self.state_duration = self.rng.range(2.5, 5.5);
            }
            PetState::Sleep => {
                self.y = floor_y;
                self.state_duration = self.rng.range(8.0, 16.0);
            }
            PetState::Stretch => {
                self.state_duration = 2.1;
            }
            PetState::Play => {
                self.state_duration = self.rng.range(2.0, 3.8);
            }
            PetState::Walk => {
                self.target_x = self.rng.range(min_x + 20.0, max_x - 20.0);
                // 60% chance to walk along the taskbar, 40% chance to roam across the screen
                self.target_y = if self.rng.f32() < 0.6 {
                    floor_y
                } else {
                    self.rng.range(min_y + 80.0, floor_y)
                };
                self.state_duration = self.rng.range(3.0, 7.0);
            }
            PetState::Run => {
                // Pick a distant target for zoomies!
                let go_right = if self.x < (min_x + max_x) * 0.5 {
                    true
                } else {
                    false
                };
                self.target_x = if go_right {
                    self.rng.range((min_x + max_x) * 0.55, max_x - 20.0)
                } else {
                    self.rng.range(min_x + 20.0, (min_x + max_x) * 0.45)
                };
                self.target_y = if self.rng.f32() < 0.55 {
                    floor_y
                } else {
                    self.rng.range(min_y + 100.0, floor_y)
                };
                self.state_duration = self.rng.range(2.0, 4.2);
            }
            PetState::ChaseCursor => {
                self.state_duration = self.rng.range(4.5, 8.0);
            }
            PetState::Jump | PetState::Dragged => {}
        }
    }
}
