# Tabby Cat Desktop Pet - PowerShell Launcher (runs under Microsoft-signed powershell.exe)
# Usage: powershell -WindowStyle Hidden -ExecutionPolicy Bypass -File .\run_cat.ps1

$ErrorActionPreference = "Stop"
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$framesDir = Join-Path $scriptDir "assets\frames"

if (-not (Test-Path $framesDir)) {
    Write-Error "Missing frames directory: $framesDir"
    exit 1
}

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$csharp = @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;

public enum AnimKind { Idle, Walk, Run, Sit, Sleep, Jump, Play, Stretch }
public enum PetState { Idle, Walk, Run, Sit, Sleep, Jump, Play, Stretch, ChaseCursor, Dragged }

public class HeartParticle {
    public float X, Y, Vy, Life, MaxLife;
}

public class CatFrame {
    public byte[] BgraRight;
    public byte[] BgraLeft;
}

public class CatPetWindow : Form {
    const int SPRITE_W = 128, SPRITE_H = 128;
    const int CANVAS_W = 144, CANVAS_H = 144;

    const int WS_EX_LAYERED = 0x00080000;
    const int WS_EX_TOPMOST = 0x00000008;
    const int WS_EX_TOOLWINDOW = 0x00000080;
    const int WS_EX_NOACTIVATE = 0x08000000;
    const int WM_MOUSEACTIVATE = 0x0021;
    const int MA_NOACTIVATE = 3;
    const byte AC_SRC_OVER = 0x00;
    const byte AC_SRC_ALPHA = 0x01;
    const int ULW_ALPHA = 0x02;

    [StructLayout(LayoutKind.Sequential)]
    struct POINT { public int x, y; }
    [StructLayout(LayoutKind.Sequential)]
    struct SIZE { public int cx, cy; }
    [StructLayout(LayoutKind.Sequential, Pack = 1)]
    struct BLENDFUNCTION { public byte BlendOp, BlendFlags, SourceConstantAlpha, AlphaFormat; }

    [DllImport("user32.dll", SetLastError = true)]
    static extern bool UpdateLayeredWindow(IntPtr hwnd, IntPtr hdcDst, ref POINT pptDst, ref SIZE psize,
        IntPtr hdcSrc, ref POINT pptSrc, int crKey, ref BLENDFUNCTION pblend, int dwFlags);
    [DllImport("user32.dll")]
    static extern IntPtr GetDC(IntPtr hWnd);
    [DllImport("user32.dll")]
    static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);
    [DllImport("gdi32.dll")]
    static extern IntPtr CreateCompatibleDC(IntPtr hDC);
    [DllImport("gdi32.dll")]
    static extern bool DeleteDC(IntPtr hdc);
    [DllImport("gdi32.dll")]
    static extern IntPtr SelectObject(IntPtr hDC, IntPtr hObject);
    [DllImport("gdi32.dll")]
    static extern bool DeleteObject(IntPtr hObject);

    Dictionary<AnimKind, List<CatFrame>> sprites = new Dictionary<AnimKind, List<CatFrame>>();
    byte[] canvas = new byte[CANVAS_W * CANVAS_H * 4];
    Bitmap renderBmp = new Bitmap(CANVAS_W, CANVAS_H, PixelFormat.Format32bppPArgb);

    Timer timer;
    Stopwatch sw = Stopwatch.StartNew();
    double lastTime = 0;
    Random rng = new Random();

    float px, py, vx, vy;
    bool facingRight = true;
    PetState state = PetState.Sit;
    PetState postJumpState = PetState.Idle;
    float stateTimer = 0, stateDuration = 2.5f;
    int frameIdx = 0;
    float frameTimer = 0;
    float targetX, targetY, groundY;
    bool headingToSleep = false;
    bool paused = false;
    bool alwaysChase = false;

    float lastCursorX, lastCursorY, cursorActivity = 0, chaseCooldown = 2.0f;
    List<HeartParticle> hearts = new List<HeartParticle>();

    bool dragging = false, dragMoved = false;
    Point dragStartCursor;
    float dragOffsetX, dragOffsetY;

    NotifyIcon trayIcon;
    ContextMenuStrip menu;
    ToolStripMenuItem chaseItem, pauseItem;

    public CatPetWindow(string framesDir) {
        this.FormBorderStyle = FormBorderStyle.None;
        this.ShowInTaskbar = false;
        this.TopMost = true;
        this.Width = CANVAS_W;
        this.Height = CANVAS_H;

        LoadSprites(framesDir);

        Rectangle wa = Screen.PrimaryScreen.WorkingArea;
        groundY = TaskbarY(wa);
        px = (wa.Left + wa.Right) * 0.5f - CANVAS_W * 0.5f;
        py = groundY;
        targetX = px;
        targetY = py;
        lastCursorX = Cursor.Position.X;
        lastCursorY = Cursor.Position.Y;

        SetupMenuAndTray();

        this.MouseDown += OnMouseDownHandler;
        this.MouseMove += OnMouseMoveHandler;
        this.MouseUp += OnMouseUpHandler;

        timer = new Timer();
        timer.Interval = 16;
        timer.Tick += OnTick;
        timer.Start();
    }

    protected override CreateParams CreateParams {
        get {
            CreateParams cp = base.CreateParams;
            cp.ExStyle |= WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            return cp;
        }
    }

    protected override bool ShowWithoutActivation { get { return true; } }

    protected override void WndProc(ref Message m) {
        if (m.Msg == WM_MOUSEACTIVATE) {
            m.Result = (IntPtr)MA_NOACTIVATE;
            return;
        }
        base.WndProc(ref m);
    }

    void SetupMenuAndTray() {
        menu = new ContextMenuStrip();
        chaseItem = new ToolStripMenuItem("Chase Mouse Cursor");
        chaseItem.Click += (s, e) => {
            alwaysChase = !alwaysChase;
            chaseItem.Checked = alwaysChase;
            if (alwaysChase) { paused = false; headingToSleep = false; EnterState(PetState.ChaseCursor, Screen.PrimaryScreen.WorkingArea); }
        };
        var sleepItem = new ToolStripMenuItem("Nap on Taskbar");
        sleepItem.Click += (s, e) => CommandSleep(Screen.PrimaryScreen.WorkingArea);
        var playItem = new ToolStripMenuItem("Play");
        playItem.Click += (s, e) => { paused = false; headingToSleep = false; SpawnHearts(2); EnterState(PetState.Play, Screen.PrimaryScreen.WorkingArea); };
        var stretchItem = new ToolStripMenuItem("Stretch");
        stretchItem.Click += (s, e) => { paused = false; headingToSleep = false; EnterState(PetState.Stretch, Screen.PrimaryScreen.WorkingArea); };
        pauseItem = new ToolStripMenuItem("Pause Cat");
        pauseItem.Click += (s, e) => { paused = !paused; pauseItem.Text = paused ? "Resume Cat" : "Pause Cat"; };
        var quitItem = new ToolStripMenuItem("Quit");
        quitItem.Click += (s, e) => { Close(); };

        menu.Items.AddRange(new ToolStripItem[] {
            chaseItem, sleepItem, playItem, stretchItem, new ToolStripSeparator(), pauseItem, quitItem
        });

        trayIcon = new NotifyIcon();
        trayIcon.Icon = SystemIcons.Application;
        trayIcon.Text = "Tabby Desktop Pet (Right-click for menu)";
        trayIcon.ContextMenuStrip = menu;
        trayIcon.Visible = true;
    }

    protected override void OnFormClosed(FormClosedEventArgs e) {
        if (timer != null) timer.Stop();
        if (trayIcon != null) { trayIcon.Visible = false; trayIcon.Dispose(); }
        if (renderBmp != null) renderBmp.Dispose();
        base.OnFormClosed(e);
    }

    void LoadAnim(string dir, AnimKind kind, string name, int count) {
        var list = new List<CatFrame>();
        for (int i = 0; i < count; i++) {
            list.Add(LoadFrame(Path.Combine(dir, name + "_" + i + ".png")));
        }
        sprites[kind] = list;
    }

    void LoadSprites(string dir) {
        LoadAnim(dir, AnimKind.Idle, "idle", 5);
        LoadAnim(dir, AnimKind.Walk, "walk", 6);
        LoadAnim(dir, AnimKind.Run, "run", 6);
        LoadAnim(dir, AnimKind.Sit, "sit", 5);
        LoadAnim(dir, AnimKind.Sleep, "sleep", 5);
        LoadAnim(dir, AnimKind.Jump, "jump", 6);
        LoadAnim(dir, AnimKind.Play, "play", 5);
        LoadAnim(dir, AnimKind.Stretch, "stretch", 5);
    }

    CatFrame LoadFrame(string path) {
        using (var bmp = new Bitmap(path)) {
            var rect = new Rectangle(0, 0, SPRITE_W, SPRITE_H);
            var data = bmp.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            byte[] raw = new byte[SPRITE_W * SPRITE_H * 4];
            Marshal.Copy(data.Scan0, raw, 0, raw.Length);
            bmp.UnlockBits(data);

            byte[] right = new byte[raw.Length];
            byte[] left = new byte[raw.Length];
            for (int y = 0; y < SPRITE_H; y++) {
                for (int x = 0; x < SPRITE_W; x++) {
                    int s = (y * SPRITE_W + x) * 4;
                    int b = raw[s], g = raw[s + 1], r = raw[s + 2], a = raw[s + 3];
                    byte pb = (byte)((b * a + 127) / 255);
                    byte pg = (byte)((g * a + 127) / 255);
                    byte pr = (byte)((r * a + 127) / 255);
                    byte pa = (byte)a;

                    right[s] = pb; right[s + 1] = pg; right[s + 2] = pr; right[s + 3] = pa;
                    int dl = (y * SPRITE_W + (SPRITE_W - 1 - x)) * 4;
                    left[dl] = pb; left[dl + 1] = pg; left[dl + 2] = pr; left[dl + 3] = pa;
                }
            }
            return new CatFrame { BgraRight = right, BgraLeft = left };
        }
    }

    float TaskbarY(Rectangle wa) { return wa.Bottom - CANVAS_H + 6.0f; }
    float MinX(Rectangle wa) { return wa.Left - 12.0f; }
    float MaxX(Rectangle wa) { return wa.Right - CANVAS_W + 12.0f; }
    float MinY(Rectangle wa) { return wa.Top - 10.0f; }
    float RandRange(float a, float b) { return a + (float)rng.NextDouble() * (b - a); }

    void SpawnHearts(int count) {
        for (int i = 0; i < count; i++) {
            float ox = (i - (count - 1) * 0.5f) * 14.0f + RandRange(-5, 5);
            hearts.Add(new HeartParticle {
                X = CANVAS_W * 0.5f + ox,
                Y = 26.0f + RandRange(-4, 6),
                Vy = -RandRange(24, 38),
                Life = 0,
                MaxLife = RandRange(0.85f, 1.25f)
            });
        }
    }

    void OnMouseDownHandler(object sender, MouseEventArgs e) {
        if (e.Button == MouseButtons.Left) {
            dragging = true;
            dragMoved = false;
            dragStartCursor = Cursor.Position;
            dragOffsetX = dragStartCursor.X - px;
            dragOffsetY = dragStartCursor.Y - py;
            this.Capture = true;
        }
    }

    void OnMouseMoveHandler(object sender, MouseEventArgs e) {
        if (dragging) {
            Point cur = Cursor.Position;
            if (!dragMoved && (Math.Abs(cur.X - dragStartCursor.X) > 5 || Math.Abs(cur.Y - dragStartCursor.Y) > 5)) {
                dragMoved = true;
                headingToSleep = false;
                state = PetState.Dragged;
                vx = 0; vy = 0; frameIdx = 2; frameTimer = 0;
            }
            if (dragMoved) {
                px = cur.X - dragOffsetX;
                py = cur.Y - dragOffsetY;
                Render();
            }
        }
    }

    void OnMouseUpHandler(object sender, MouseEventArgs e) {
        if (e.Button == MouseButtons.Right) {
            menu.Show(Cursor.Position);
            return;
        }
        if (e.Button == MouseButtons.Left && dragging) {
            dragging = false;
            this.Capture = false;
            Rectangle wa = Screen.PrimaryScreen.WorkingArea;
            if (dragMoved) {
                float floorY = TaskbarY(wa);
                groundY = floorY;
                if (py < floorY - 4) {
                    state = PetState.Jump; vx = 0; vy = 40; frameIdx = 4; postJumpState = PetState.Sit;
                } else {
                    py = floorY;
                    EnterState(PetState.Sit, wa);
                }
            } else {
                OnClickCat(wa);
            }
            Render();
        }
    }

    void OnClickCat(Rectangle wa) {
        SpawnHearts(3);
        headingToSleep = false;
        if (state == PetState.Sleep) {
            EnterState(PetState.Stretch, wa);
        } else if (state == PetState.Sit || state == PetState.Idle) {
            if (rng.NextDouble() < 0.45) EnterJump(RandRange(-90, 90), -340, PetState.Play);
            else EnterState(PetState.Play, wa);
        } else if (state == PetState.Walk || state == PetState.Run || state == PetState.ChaseCursor) {
            EnterJump(vx * 0.5f, -300, PetState.Sit);
        } else {
            EnterState(PetState.Play, wa);
        }
    }

    void CommandSleep(Rectangle wa) {
        paused = false; alwaysChase = false; chaseItem.Checked = false;
        float floorY = TaskbarY(wa);
        if (Math.Abs(py - floorY) < 8) {
            py = floorY; groundY = floorY;
            EnterState(PetState.Sleep, wa);
        } else {
            headingToSleep = true; groundY = floorY;
            EnterJump(RandRange(-40, 40), -180, PetState.Sleep);
        }
    }

    void OnTick(object sender, EventArgs e) {
        double now = sw.Elapsed.TotalSeconds;
        float dt = Math.Min(0.05f, (float)(now - lastTime));
        lastTime = now;
        if (dt <= 0) return;

        UpdatePet(dt, Screen.PrimaryScreen.WorkingArea, Cursor.Position.X, Cursor.Position.Y);
        Render();
    }

    void UpdatePet(float dt, Rectangle wa, float cx, float cy) {
        for (int i = hearts.Count - 1; i >= 0; i--) {
            var h = hearts[i];
            h.Life += dt;
            h.Y += h.Vy * dt;
            h.X += (float)Math.Sin(h.Life * 6.0) * 12.0f * dt;
            if (h.Life >= h.MaxLife) hearts.RemoveAt(i);
        }

        if (paused || state == PetState.Dragged) {
            if (state == PetState.Dragged) {
                frameTimer += dt;
                if (frameTimer > 0.18f) { frameTimer = 0; frameIdx = (frameIdx == 2) ? 3 : 2; }
            }
            return;
        }

        float cdx = cx - lastCursorX, cdy = cy - lastCursorY;
        float cdist = (float)Math.Sqrt(cdx * cdx + cdy * cdy);
        lastCursorX = cx; lastCursorY = cy;
        if (cdist > 6.0f) cursorActivity = Math.Min(1.5f, cursorActivity + cdist * 0.012f);
        else cursorActivity = Math.Max(0, cursorActivity - dt * 0.45f);
        if (chaseCooldown > 0) chaseCooldown = Math.Max(0, chaseCooldown - dt);

        float catCx = px + CANVAS_W * 0.5f;
        float catCy = py + CANVAS_H * 0.65f;
        float distToCursor = (float)Math.Sqrt((cx - catCx) * (cx - catCx) + (cy - catCy) * (cy - catCy));

        if (alwaysChase && state != PetState.ChaseCursor && state != PetState.Jump && distToCursor > 52) {
            EnterState(PetState.ChaseCursor, wa);
        } else if (chaseCooldown <= 0 && cursorActivity > 0.95f && distToCursor > 60 && distToCursor < 420 &&
            state != PetState.Sleep && state != PetState.Jump && state != PetState.ChaseCursor && state != PetState.Stretch) {
            if (rng.NextDouble() < 0.35) { EnterState(PetState.ChaseCursor, wa); chaseCooldown = 10.0f; }
            else chaseCooldown = 4.0f;
        }

        stateTimer += dt;
        float floorY = TaskbarY(wa);

        switch (state) {
            case PetState.Idle:
            case PetState.Sit:
            case PetState.Sleep:
            case PetState.Play:
            case PetState.Stretch:
                vx *= Math.Max(0, 1.0f - dt * 10.0f);
                if (Math.Abs(vx) < 1) vx = 0;
                if ((state == PetState.Idle || state == PetState.Sit) && distToCursor < 260) facingRight = cx >= catCx;
                if (stateTimer >= stateDuration) PickNextState(wa);
                break;

            case PetState.Walk: {
                float dx = targetX - px, dy = targetY - py;
                float dist = (float)Math.Sqrt(dx * dx + dy * dy);
                if (dist < 12 || stateTimer >= stateDuration) PickNextState(wa);
                else {
                    vx += ((dx / dist) * 82.0f - vx) * Math.Min(1, dt * 6.0f);
                    vy += ((dy / dist) * 53.0f - vy) * Math.Min(1, dt * 6.0f);
                    if (Math.Abs(vx) > 4) facingRight = vx > 0;
                    px += vx * dt; py += vy * dt;
                }
                break;
            }
            case PetState.Run: {
                float dx = targetX - px, dy = targetY - py;
                float dist = (float)Math.Sqrt(dx * dx + dy * dy);
                if (dist < 18 || stateTimer >= stateDuration) {
                    EnterState(rng.NextDouble() < 0.6 ? PetState.Walk : PetState.Sit, wa);
                } else {
                    vx += ((dx / dist) * 235.0f - vx) * Math.Min(1, dt * 7.5f);
                    vy += ((dy / dist) * 140.0f - vy) * Math.Min(1, dt * 7.5f);
                    if (Math.Abs(vx) > 5) facingRight = vx > 0;
                    px += vx * dt; py += vy * dt;
                }
                break;
            }
            case PetState.ChaseCursor: {
                float side = catCx < cx ? -44.0f : 44.0f;
                float aimX = cx + side - CANVAS_W * 0.5f;
                float aimY = Math.Max(MinY(wa), Math.Min(floorY, cy - CANVAS_H * 0.72f));
                float dx = aimX - px, dy = aimY - py;
                float dist = (float)Math.Sqrt(dx * dx + dy * dy);
                if (dist < 24) {
                    vx = 0; vy = 0; facingRight = cx >= catCx;
                    if (!alwaysChase && stateTimer > 2.5f) EnterState(PetState.Play, wa);
                } else {
                    float spd = dist > 180 ? 245.0f : 115.0f;
                    vx += ((dx / dist) * spd - vx) * Math.Min(1, dt * 8.0f);
                    vy += ((dy / dist) * spd * 0.85f - vy) * Math.Min(1, dt * 8.0f);
                    if (Math.Abs(vx) > 4) facingRight = vx > 0;
                    px += vx * dt; py += vy * dt;
                    if (dist > 140 && dy < -60 && rng.NextDouble() < dt * 0.8) {
                        groundY = Math.Min(floorY, aimY);
                        EnterJump(Math.Max(-180, Math.Min(180, vx)), -380, PetState.ChaseCursor);
                    }
                }
                if (!alwaysChase && stateTimer >= stateDuration) PickNextState(wa);
                break;
            }
            case PetState.Jump: {
                vy += 980.0f * dt;
                px += vx * dt; py += vy * dt;
                if (Math.Abs(vx) > 4) facingRight = vx > 0;
                float minX = MinX(wa), maxX = MaxX(wa);
                if (px < minX) { px = minX; vx = Math.Abs(vx) * 0.6f; }
                else if (px > maxX) { px = maxX; vx = -Math.Abs(vx) * 0.6f; }

                frameIdx = vy < -220 ? 1 : vy < -60 ? 2 : vy < 80 ? 3 : vy < 240 ? 4 : 5;
                if (py >= groundY && vy > 0) {
                    py = groundY; vx *= 0.3f; vy = 0;
                    var next = headingToSleep ? PetState.Sleep : postJumpState;
                    headingToSleep = false;
                    EnterState(next, wa);
                }
                break;
            }
        }

        px = Math.Max(MinX(wa), Math.Min(MaxX(wa), px));
        py = Math.Max(MinY(wa), Math.Min(floorY, py));

        if (state != PetState.Jump) AdvanceAnim(dt);
    }

    AnimKind GetAnimKind() {
        switch (state) {
            case PetState.Idle: return AnimKind.Idle;
            case PetState.Walk: return AnimKind.Walk;
            case PetState.Run: return AnimKind.Run;
            case PetState.Sit: return AnimKind.Sit;
            case PetState.Sleep: return AnimKind.Sleep;
            case PetState.Jump: case PetState.Dragged: return AnimKind.Jump;
            case PetState.Play: return AnimKind.Play;
            case PetState.Stretch: return AnimKind.Stretch;
            case PetState.ChaseCursor:
                float s = Math.Abs(vx);
                return s > 150 ? AnimKind.Run : s > 15 ? AnimKind.Walk : AnimKind.Play;
            default: return AnimKind.Idle;
        }
    }

    void AdvanceAnim(float dt) {
        AnimKind kind = GetAnimKind();
        float dur = 0.14f;
        if (kind == AnimKind.Idle) dur = (frameIdx >= 3) ? 0.14f : 0.45f;
        else if (kind == AnimKind.Walk) dur = 0.12f;
        else if (kind == AnimKind.Run) dur = 0.085f;
        else if (kind == AnimKind.Sit) dur = (frameIdx >= 2) ? 0.22f : 0.55f;
        else if (kind == AnimKind.Sleep) dur = (frameIdx <= 2) ? 0.35f : 0.65f;
        else if (kind == AnimKind.Stretch) dur = (frameIdx <= 1) ? 0.22f : (frameIdx == 2 ? 0.35f : 0.55f);

        frameTimer += dt;
        if (frameTimer >= dur) {
            frameTimer -= dur;
            int count = sprites[kind].Count;
            if (kind == AnimKind.Sleep) {
                frameIdx = (frameIdx < 3) ? frameIdx + 1 : (frameIdx == 3 ? 4 : 3);
            } else if (kind == AnimKind.Stretch) {
                if (frameIdx < count - 1) frameIdx++;
            } else {
                frameIdx = (frameIdx + 1) % count;
            }
        }
    }

    void PickNextState(Rectangle wa) {
        bool onTaskbar = Math.Abs(py - TaskbarY(wa)) < 12;
        double r = rng.NextDouble();
        PetState next;
        if (state == PetState.Sleep) next = r < 0.7 ? PetState.Stretch : PetState.Sit;
        else if (state == PetState.Stretch) next = r < 0.6 ? PetState.Walk : PetState.Idle;
        else if (state == PetState.Play) next = r < 0.4 ? PetState.Sit : r < 0.75 ? PetState.Walk : PetState.Jump;
        else if (state == PetState.Sit || state == PetState.Idle) {
            if (r < 0.36) next = PetState.Walk;
            else if (r < 0.52) next = PetState.Run;
            else if (r < 0.66) next = PetState.Jump;
            else if (r < 0.78) next = PetState.Play;
            else if (r < 0.88) next = PetState.Stretch;
            else if (onTaskbar) next = PetState.Sleep;
            else { headingToSleep = true; next = PetState.Jump; }
        } else {
            if (r < 0.35) next = PetState.Sit;
            else if (r < 0.55) next = PetState.Idle;
            else if (r < 0.72) next = PetState.Walk;
            else if (r < 0.84) next = PetState.Jump;
            else if (r < 0.93) next = PetState.Play;
            else next = onTaskbar ? PetState.Sleep : PetState.Sit;
        }

        if (next == PetState.Jump) {
            float floorY = TaskbarY(wa);
            float jvx = rng.NextDouble() < 0.5 ? RandRange(70, 170) : -RandRange(70, 170);
            if (headingToSleep) {
                groundY = floorY;
                EnterJump(jvx * 0.5f, -200, PetState.Sleep);
            } else {
                groundY = rng.NextDouble() < 0.65 ? floorY : RandRange((wa.Top + floorY) * 0.45f, floorY);
                EnterJump(jvx, -RandRange(340, 470), PetState.Idle);
            }
        } else {
            EnterState(next, wa);
        }
    }

    void EnterJump(float jvx, float jvy, PetState post) {
        state = PetState.Jump; vx = jvx; vy = jvy;
        if (Math.Abs(vx) > 2) facingRight = vx > 0;
        frameIdx = 0; frameTimer = 0; stateTimer = 0; stateDuration = 3.0f;
        postJumpState = post;
    }

    void EnterState(PetState next, Rectangle wa) {
        state = next; stateTimer = 0; frameIdx = 0; frameTimer = 0;
        float minX = MinX(wa), maxX = MaxX(wa), minY = MinY(wa), floorY = TaskbarY(wa);
        if (next == PetState.Idle) stateDuration = RandRange(2.2f, 4.5f);
        else if (next == PetState.Sit) stateDuration = RandRange(2.5f, 5.5f);
        else if (next == PetState.Sleep) { py = floorY; stateDuration = RandRange(8, 16); }
        else if (next == PetState.Stretch) stateDuration = 2.1f;
        else if (next == PetState.Play) stateDuration = RandRange(2.0f, 3.8f);
        else if (next == PetState.ChaseCursor) stateDuration = RandRange(4.5f, 8.0f);
        else if (next == PetState.Walk) {
            targetX = RandRange(minX + 20, maxX - 20);
            targetY = rng.NextDouble() < 0.6 ? floorY : RandRange(minY + 80, floorY);
            stateDuration = RandRange(3.0f, 7.0f);
        } else if (next == PetState.Run) {
            bool goRight = px < (minX + maxX) * 0.5f;
            targetX = goRight ? RandRange((minX + maxX) * 0.55f, maxX - 20) : RandRange(minX + 20, (minX + maxX) * 0.45f);
            targetY = rng.NextDouble() < 0.55 ? floorY : RandRange(minY + 100, floorY);
            stateDuration = RandRange(2.0f, 4.2f);
        }
    }

    static readonly int[,] HEART = {
        {0,1,1,0,1,1,0},
        {1,2,2,1,2,2,1},
        {1,2,2,2,2,2,1},
        {0,1,2,2,2,1,0},
        {0,0,1,2,1,0,0},
        {0,0,0,1,0,0,0}
    };

    void DrawHeart(int cx, int cy, float alpha) {
        if (alpha <= 0.02f) return;
        float a = Math.Min(1.0f, Math.Max(0.0f, alpha));
        float inv = 1.0f - a;
        for (int hy = 0; hy < 6; hy++) {
            for (int hx = 0; hx < 7; hx++) {
                int cell = HEART[hy, hx];
                if (cell == 0) continue;
                float r = cell == 1 ? 215 : 255, g = cell == 1 ? 65 : 120, b = cell == 1 ? 95 : 150;
                for (int sy = 0; sy < 2; sy++) for (int sx = 0; sx < 2; sx++) {
                    int x = cx - 7 + hx * 2 + sx, y = cy - 6 + hy * 2 + sy;
                    if (x >= 0 && x < CANVAS_W && y >= 0 && y < CANVAS_H) {
                        int idx = (y * CANVAS_W + x) * 4;
                        canvas[idx] = (byte)Math.Min(255, b * a + canvas[idx] * inv);
                        canvas[idx + 1] = (byte)Math.Min(255, g * a + canvas[idx + 1] * inv);
                        canvas[idx + 2] = (byte)Math.Min(255, r * a + canvas[idx + 2] * inv);
                        canvas[idx + 3] = (byte)Math.Min(255, 255 * a + canvas[idx + 3] * inv);
                    }
                }
            }
        }
    }

    void Render() {
        if (!this.IsHandleCreated) return;
        Array.Clear(canvas, 0, canvas.Length);
        var list = sprites[GetAnimKind()];
        var frame = list[Math.Min(frameIdx, list.Count - 1)];
        byte[] src = facingRight ? frame.BgraRight : frame.BgraLeft;
        int offX = (CANVAS_W - SPRITE_W) / 2;
        int offY = CANVAS_H - SPRITE_H;
        for (int y = 0; y < SPRITE_H; y++) {
            Buffer.BlockCopy(src, y * SPRITE_W * 4, canvas, ((offY + y) * CANVAS_W + offX) * 4, SPRITE_W * 4);
        }
        foreach (var h in hearts) {
            float t = h.Life / h.MaxLife;
            float alpha = t < 0.2f ? t / 0.2f : 1.0f - (t - 0.2f) / 0.8f;
            DrawHeart((int)h.X, (int)h.Y, alpha);
        }

        var rect = new Rectangle(0, 0, CANVAS_W, CANVAS_H);
        var data = renderBmp.LockBits(rect, ImageLockMode.WriteOnly, PixelFormat.Format32bppPArgb);
        Marshal.Copy(canvas, 0, data.Scan0, canvas.Length);
        renderBmp.UnlockBits(data);

        IntPtr screenDc = GetDC(IntPtr.Zero);
        IntPtr memDc = CreateCompatibleDC(screenDc);
        IntPtr hBitmap = renderBmp.GetHbitmap(Color.FromArgb(0));
        IntPtr oldBitmap = SelectObject(memDc, hBitmap);
        try {
            POINT dstPt = new POINT { x = (int)Math.Round(px), y = (int)Math.Round(py) };
            SIZE size = new SIZE { cx = CANVAS_W, cy = CANVAS_H };
            POINT srcPt = new POINT { x = 0, y = 0 };
            BLENDFUNCTION blend = new BLENDFUNCTION {
                BlendOp = AC_SRC_OVER, BlendFlags = 0, SourceConstantAlpha = 255, AlphaFormat = AC_SRC_ALPHA
            };
            UpdateLayeredWindow(this.Handle, screenDc, ref dstPt, ref size, memDc, ref srcPt, 0, ref blend, ULW_ALPHA);
        } finally {
            SelectObject(memDc, oldBitmap);
            DeleteObject(hBitmap);
            DeleteDC(memDc);
            ReleaseDC(IntPtr.Zero, screenDc);
        }
    }
}
"@

Add-Type -TypeDefinition $csharp -ReferencedAssemblies System.Drawing, System.Windows.Forms
[System.Windows.Forms.Application]::Run([CatPetWindow]::new($framesDir))
