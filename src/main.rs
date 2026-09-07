//! JaduPC 3-in-1 — Welcome App
//!
//! A fullscreen, six-slide onboarding flow built with GPUI (https://gpui.rs/),
//! the UI framework from the creators of Zed.
//!
//! 1. Welcome        — product intro, mode chips, Get started / Skip tour
//! 2. Desktop Mode    — background-only "mood" slide
//! 3. Gaming Mode     — background-only "mood" slide
//! 4. Smart TV Mode   — background-only "mood" slide
//! 5. Hotkeys         — controller diagram + keyboard/gamepad hotkey chips
//! 6. Finish          — confirmation + "Go to 3-in-1 home screen"
//!
//! Run with: cargo run --release

use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;

use anyhow::{anyhow, Result};
use gpui::{
    div, img, prelude::*, px, rgb, rgba, size, App, AssetSource, Bounds, Context, FontWeight,
    ObjectFit, SharedString, Window, WindowBounds, WindowOptions,
};

// ---------------------------------------------------------------------
// Palette Definition
// ---------------------------------------------------------------------
mod colors {
    pub const PANEL: u32 = 0x14141c;
    pub const PANEL_BORDER: u32 = 0x2a2a35;
    pub const TEXT_PRIMARY: u32 = 0xf5f5f7;
    pub const TEXT_SECONDARY: u32 = 0x9a9aa5;
    pub const TEXT_MUTED: u32 = 0x6b6b76;
    pub const ACCENT: u32 = 0x8b5cf6;
    pub const ACCENT_SOFT: u32 = 0x6d3fd6;
    pub const SUCCESS: u32 = 0x38d97a;
    pub const SUCCESS_BG: u32 = 0x0f2018;
}

// ---------------------------------------------------------------------
// Assets — loaded from an `assets/` directory on disk next to the
// executable (or the crate root in dev), rather than embedded in the
// binary. Drop replacement art in `assets/backgrounds/` and
// `assets/icons/` and it's picked up on next launch, no rebuild needed.
// ---------------------------------------------------------------------
struct FsAssets {
    root: PathBuf,
}

impl FsAssets {
    fn new() -> Self {
        // Prefer an `assets/` folder next to the running binary (this is
        // where you'd ship it alongside a release build); fall back to
        // the crate root so `cargo run` works straight from a checkout.
        let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()));

        let candidates = [
            exe_dir.map(|d| d.join("assets")),
            Some(PathBuf::from("/usr/share/jadupc-welcome/assets")),
            Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")),
            Some(PathBuf::from("assets")),
        ];

        let root = candidates
        .into_iter()
        .flatten()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("assets"));

        Self { root }
    }
}

impl AssetSource for FsAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        let full_path = self.root.join(path);
        match fs::read(&full_path) {
            Ok(bytes) => Ok(Some(Cow::Owned(bytes))),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(anyhow!(
                "failed to read asset \"{path}\" at {}: {err}",
                full_path.display()
            )),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let dir = self.root.join(path);
        let Ok(entries) = fs::read_dir(&dir) else {
            return Ok(Vec::new());
        };
        Ok(entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .map(|name| format!("{path}/{name}").into())
        .collect())
    }
}

// ---------------------------------------------------------------------
// Slides
// ---------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slide {
    Welcome,
    Desktop,
    Gaming,
    Tv,
    Hotkeys,
    Finish,
}

const SLIDES: [Slide; 6] = [
    Slide::Welcome,
Slide::Desktop,
Slide::Gaming,
Slide::Tv,
Slide::Hotkeys,
Slide::Finish,
];

impl Slide {
    fn index(self) -> usize {
        SLIDES.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn next(self) -> Slide {
        let i = self.index();
        SLIDES[(i + 1).min(SLIDES.len() - 1)]
    }

    fn prev(self) -> Slide {
        let i = self.index();
        SLIDES[i.saturating_sub(1)]
    }

    /// Background image, relative to the `assets/` root.
    fn background_path(self) -> &'static str {
        match self {
            Slide::Welcome => "backgrounds/welcome.png",
            Slide::Desktop => "backgrounds/desktop.png",
            Slide::Gaming => "backgrounds/gaming.png",
            Slide::Tv => "backgrounds/tv.png",
            Slide::Hotkeys => "backgrounds/hotkeys.png",
            Slide::Finish => "backgrounds/finish.png",
        }
    }
}

// ---------------------------------------------------------------------
// Resolution-aware scale
//
// GPUI already renders crisply on HiDPI displays (it multiplies logical
// `px` by the platform's device scale factor under the hood). What it
// doesn't do for you is keep the *composition* consistent across very
// different fullscreen resolutions — a 320px-wide button is tiny on a
// 4K panel and looming on a 1080p one. To fix that we pick a rem size
// proportional to the window's logical width, using 1080p as the design
// baseline, and build the whole UI out of `rems()` instead of raw `px`.
// ---------------------------------------------------------------------
const BASE_REM_PX: f32 = 16.0;
const BASE_DESIGN_WIDTH: f32 = 1920.0;

fn apply_responsive_scale(window: &mut Window) {
    let size = window.viewport_size();
    let width: f32 = size.width.into();
    let scale = (width / BASE_DESIGN_WIDTH).clamp(0.65, 2.2);
    window.set_rem_size(px(BASE_REM_PX * scale));
}

/// Shorthand so slide code reads `r(1.5)` instead of `gpui::rems(1.5)`.
fn r(rems: f32) -> gpui::Rems {
    gpui::rems(rems)
}

// ---------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------
struct WelcomeApp {
    slide: Slide,
    /// Whether the user has opted to have this welcome app run again on
    /// the next boot. Always starts `false`: by the time this process is
    /// running, the mode-selector wrapper script has already consumed
    /// (deleted) the flag file that triggered this run — see
    /// `welcome_autostart_flag_path()`. Checking this box writes the flag
    /// back for one more future boot; leaving it unchecked is what gives
    /// the "auto-clear" behavior.
    autostart_checked: bool,
}

impl WelcomeApp {
    fn new() -> Self {
        Self {
            slide: Slide::Welcome,
            autostart_checked: false,
        }
    }

    /// `~/.config/jadupc/welcome-autostart` — its mere existence tells the
    /// mode-selector wrapper script to launch this app once on the next
    /// boot, before handing off to the Python mode selector. The wrapper
    /// deletes it the moment it's consumed, so this is a one-shot trigger,
    /// not a standing preference.
    fn welcome_autostart_flag_path() -> Option<PathBuf> {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/jadupc/welcome-autostart"))
    }

    /// Persist (or clear) the autostart-next-boot flag to disk and update
    /// local UI state. Filesystem errors are logged, not surfaced to the
    /// user — worst case the toggle's on-disk effect silently no-ops and
    /// next boot behaves as if it were left unchecked.
    fn set_autostart(&mut self, checked: bool) {
        self.autostart_checked = checked;

        let Some(path) = Self::welcome_autostart_flag_path() else {
            eprintln!("welcome-app: HOME not set, cannot persist autostart flag");
            return;
        };

        if checked {
            if let Some(parent) = path.parent() {
                if let Err(err) = fs::create_dir_all(parent) {
                    eprintln!("welcome-app: failed to create {}: {err}", parent.display());
                    return;
                }
            }
            if let Err(err) = fs::write(&path, b"") {
                eprintln!("welcome-app: failed to write {}: {err}", path.display());
            }
        } else if let Err(err) = fs::remove_file(&path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("welcome-app: failed to remove {}: {err}", path.display());
            }
        }
    }

    fn go_to(&mut self, slide: Slide, cx: &mut Context<Self>) {
        self.slide = slide;
        cx.notify();
    }

    fn advance(&mut self, cx: &mut Context<Self>) {
        self.go_to(self.slide.next(), cx);
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        self.go_to(self.slide.prev(), cx);
    }

    // -- shared chrome ----------------------------------------------------

    /// Full-bleed background image for the current slide, with a dark
    /// scrim so foreground text stays readable regardless of art.
    fn background(&self) -> impl IntoElement {
        div()
        .absolute()
        .inset_0()
        .child(
            img(self.slide.background_path())
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Cover),
        )
        .child(div().absolute().inset_0().bg(rgba(0x00000020)))
    }

    fn progress_dots(&self) -> impl IntoElement {
        let current = self.slide.index();
        div()
        .flex()
        .flex_row()
        .gap(r(0.375))
        .children(SLIDES.iter().enumerate().map(|(i, _)| {
            let active = i == current;
            div()
            .rounded_full()
            .when(active, |d| d.w(r(1.25)).h(r(0.375)).bg(rgb(colors::ACCENT)))
            .when(!active, |d| d.w(r(0.375)).h(r(0.375)).bg(rgba(0xffffff55)))
        }))
    }

    fn primary_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(r(3.25))
        .rounded(r(0.75))
        .bg(rgb(colors::ACCENT))
        .text_color(rgb(0xffffff))
        .text_size(r(1.0))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(colors::ACCENT_SOFT)))
        .child(label.into())
        .on_click(cx.listener(move |this, _event, window, cx| {
            on_click(this, window, cx);
        }))
    }

    fn ghost_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(r(2.75))
        .rounded(r(0.75))
        .text_color(rgb(colors::TEXT_SECONDARY))
        .text_size(r(0.95))
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(colors::TEXT_PRIMARY)))
        .child(label.into())
        .on_click(cx.listener(move |this, _event, _window, cx| {
            on_click(this, cx);
        }))
    }

    /// Small pill-shaped toggle switch, built the same way as the rest of
    /// this file's controls (plain divs + `.when()`), rather than pulling
    /// in a component library for one control.
    fn autostart_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let checked = self.autostart_checked;

        div()
        .id("autostart-toggle")
        .flex()
        .flex_row()
        .items_center()
        .gap(r(0.5))
        .cursor_pointer()
        .child(
            div()
            .flex()
            .items_center()
            .w(r(1.875))
            .h(r(1.0625))
            .p(r(0.125))
            .rounded_full()
            .when(checked, |d| d.justify_end().bg(rgb(colors::ACCENT)))
            .when(!checked, |d| d.justify_start().bg(rgba(0xffffff26)))
            .child(div().size(r(0.8125)).rounded_full().bg(rgb(0xffffff))),
        )
        .child(
            div()
            .text_size(r(0.7))
            .text_color(rgb(colors::TEXT_MUTED))
            .child("Show this again next boot"),
        )
        .on_click(cx.listener(|this, _event, _window, cx| {
            let new_val = !this.autostart_checked;
            this.set_autostart(new_val);
            cx.notify();
        }))
    }

    fn mode_chip(&self, label: &'static str) -> impl IntoElement {
        div()
        .flex()
        .flex_col()
        .items_center()
        .gap(r(0.25))
        .child(div().size(r(0.6)).rounded_full().bg(rgb(colors::ACCENT)))
        .child(
            div()
            .text_size(r(0.7))
            .text_color(rgb(colors::TEXT_MUTED))
            .child(label),
        )
    }

    /// A single "Key + Key" hotkey chip pair, e.g. `Super + Esc`.
    fn hotkey_pair(&self, left: &'static str, right: &'static str) -> impl IntoElement {
        fn key(label: &'static str) -> impl IntoElement {
            div()
            .flex()
            .items_center()
            .justify_center()
            .px(r(0.9))
            .h(r(2.25))
            .min_w(r(3.0))
            .rounded(r(0.5))
            .bg(rgba(0xffffff0d))
            .border_1()
            .border_color(rgb(colors::PANEL_BORDER))
            .text_size(r(0.95))
            .text_color(rgb(colors::TEXT_PRIMARY))
            .child(label)
        }

        div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(r(0.6))
        .p(r(0.9))
        .rounded(r(0.75))
        .bg(rgba(0x0000004d))
        .border_1()
        .border_color(rgb(colors::PANEL_BORDER))
        .child(key(left))
        .child(
            div()
            .text_size(r(0.85))
            .text_color(rgb(colors::TEXT_MUTED))
            .child("+"),
        )
        .child(key(right))
    }

    fn section_label(&self, label: &'static str) -> impl IntoElement {
        div()
        .text_size(r(0.7))
        .text_color(rgb(colors::TEXT_MUTED))
        .child(label)
    }

    // -- slides ------------------------------------------------------------

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .size_full()
        .gap(r(1.5))
        .child(
            div()
            .flex()
            .flex_col()
            .items_center()
            .gap(r(0.5))
            .child(
                img("images/hero.png")
                .w(r(30.0))
                .h(r(21.0))
                .object_fit(ObjectFit::Contain),
            )
            .child(
                div()
                .text_size(r(1.75))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::TEXT_PRIMARY))
                .child("Welcome to JaduPc 3-in-1"),
            )
            .child(
                div()
                .text_size(r(0.875))
                .text_color(rgb(colors::TEXT_SECONDARY))
                .child("Pro Edition"),
            )
            // .child(
            //     div()
            //     .flex()
            //     .flex_row()
            //     .gap(r(1.25))
            //     .mt(r(0.25))
            //     .child(self.mode_chip("Computing"))
            //     .child(self.mode_chip("Gaming"))
            //     .child(self.mode_chip("Smart TV")),
            // )
            // .child(
            //     div()
            //     .mt(r(0.5))
            //     .text_size(r(0.75))
            //     .text_color(rgb(colors::TEXT_MUTED))
            //     .child("2.7 GHz (4-core) CPU · 8GB DDR4 RAM · 128GB SSD"),
            // ),
        )
        .child(
            div()
            .flex()
            .flex_col()
            .gap(r(0.5))
            .w(r(20.0))
            .mt(r(1.0))
            .child(self.primary_button("get-started", "Get started", cx, |this, _window, cx| {
                this.advance(cx);
            }))
            .child(self.ghost_button("skip-tour", "Skip tour", cx, |this, cx| {
                this.go_to(Slide::Finish, cx);
            }))
            .child(
                div()
                .flex()
                .justify_center()
                .mt(r(0.375))
                .child(self.autostart_toggle(cx)),
            ),
        )
    }

    /// Desktop / Gaming / Smart TV mode slides — deliberately minimal.
    /// Look and feel comes entirely from the background art; the only
    /// chrome is a small mode label so the user knows what they're
    /// looking at.
    fn render_mode_slide(&self, title: &'static str, tagline: &'static str) -> impl IntoElement {
        div()
        .flex()
        .flex_col()
        .justify_end()
        .size_full()
        .p(r(3.0))
        .child(
            div()
            .flex()
            .flex_col()
            .gap(r(0.375))
            .child(
                div()
                .text_size(r(2.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::TEXT_PRIMARY))
                .child(title),
            )
            .child(
                div()
                .text_size(r(0.95))
                .text_color(rgb(colors::TEXT_SECONDARY))
                .child(tagline),
            ),
        )
    }

    fn render_hotkeys(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
        .flex()
        .flex_row()
        .items_center()
        .justify_around()
        .size_full()
        .gap(r(3.0))
        .p(r(3.0))
        .child(
            // Controller Button Layout panel
            div()
            .flex()
            .flex_col()
            .items_center()
            .w(r(50.0))
            .h(r(50.0))
            .rounded(r(0.75))
            .bg(rgba(0x0000004d))
            .border_1()
            .border_color(rgb(colors::SUCCESS))
            .p(r(1.0))
            .child(
                div()
                .text_size(r(0.85))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors::TEXT_PRIMARY))
                .child("Controller Button Layout"),
            )
            .child(
                div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .w_full()
                .child(
                    img("icons/controller.png")
                    .w(r(48.0))
                    .h(r(48.0))
                    .object_fit(ObjectFit::Contain),
                ),
            ),
        )
        .child(
            // Copy + hotkey chips
            div()
            .flex()
            .flex_col()
            .items_center()
            .gap(r(1.0))
            .w(r(22.0))
            .child(
                div()
                .flex()
                .flex_col()
                .items_center()
                .gap(r(0.5))
                .child(
                    div()
                    .text_size(r(1.375))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(colors::TEXT_PRIMARY))
                    .child("Switching modes is instant"),
                )
                .child(
                    div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_size(r(0.8))
                    .text_color(rgb(colors::TEXT_SECONDARY))
                    .child("Press the hotkey from any mode to bring up")
                    .child("the selector.")
                    .child("No reboot needed."),
                ),
            )
            .child(
                div()
                .flex()
                .flex_col()
                .items_center()
                .gap(r(0.4))
                .child(self.section_label("KEYBOARD"))
                .child(self.hotkey_pair("Super", "Esc")),
            )
            .child(
                div()
                .flex()
                .flex_col()
                .items_center()
                .gap(r(0.4))
                .child(self.section_label("GAMEPAD"))
                .child(self.hotkey_pair("LT", "Home")),
            )
            .child(
                div()
                .text_size(r(0.7))
                .text_color(rgb(colors::TEXT_MUTED))
                .child("Works with keyboard, gamepad, or air mouse"),
            ),
        )
    }

    fn render_finish(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .size_full()
        .gap(r(1.25))
        .child(
            div()
            .flex()
            .items_center()
            .justify_center()
            .size(r(4.0))
            .rounded(r(0.75))
            .bg(rgb(colors::SUCCESS_BG))
            .border_1()
            .border_color(rgb(colors::SUCCESS))
            .text_color(rgb(colors::SUCCESS))
            .text_size(r(1.6))
            .child("✓"),
        )
        .child(
            div()
            .flex()
            .flex_col()
            .items_center()
            .gap(r(0.5))
            .child(
                div()
                .text_size(r(1.375))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::TEXT_PRIMARY))
                .child("You're all set"),
            )
            .child(
                div()
                .flex()
                .flex_col()
                .items_center()
                .text_size(r(0.8))
                .text_color(rgb(colors::TEXT_SECONDARY))
                .child("Choose your mode from the home screen.")
                .child("You can always switch with the hotkey."),
            ),
        )
        .child(
            div().w(r(20.0)).mt(r(0.5)).child(self.primary_button(
                "go-home",
                "Go to 3-in-1 home screen",
                cx,
                |_this, window, _cx| {
                    println!("Launching JaduPC 3-in-1 home screen…");
                    window.remove_window();
                },
            )),
        )
    }

    fn render_footer_nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_first = self.slide == Slide::Welcome;
        let is_last = self.slide == Slide::Finish;

        div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .child(
            div().w(r(7.5)).child(if is_first {
                div()
                .id("back-disabled")
                .flex()
                .items_center()
                .justify_center()
                .h(r(3.25))
                .rounded(r(0.5))
                .text_size(r(0.8))
                .text_color(rgb(colors::TEXT_MUTED))
                .child("Back")
            } else {
                div()
                .id("back")
                .flex()
                .items_center()
                .justify_center()
                .h(r(3.25))
                .rounded(r(0.5))
                .bg(rgba(0x0000004d))
                .border_1()
                .border_color(rgb(colors::PANEL_BORDER))
                .text_size(r(0.8))
                .text_color(rgb(colors::TEXT_SECONDARY))
                .cursor_pointer()
                .hover(|s| s.text_color(rgb(colors::TEXT_PRIMARY)))
                .child("Back")
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.back(cx);
                }))
            }),
        )
        .child(self.progress_dots())
        .child(
            div().w(r(7.5)).flex().justify_end().child(if is_last {
                div()
                .id("done")
                .flex()
                .items_center()
                .justify_center()
                .h(r(3.25))
                .w(r(7.5))
                .rounded(r(0.5))
                .bg(rgb(colors::ACCENT))
                .text_size(r(0.8))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xffffff))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(colors::ACCENT_SOFT)))
                .child("Done ✓")
                .on_click(cx.listener(|_this, _event, window, _cx| {
                    window.remove_window();
                }))
            } else {
                div()
                .id("next")
                .flex()
                .items_center()
                .justify_center()
                .h(r(3.25))
                .w(r(7.5))
                .rounded(r(0.5))
                .bg(rgb(colors::ACCENT))
                .border_1()
                .border_color(rgb(colors::PANEL_BORDER))
                .text_size(r(0.8))
                .text_color(rgb(colors::TEXT_PRIMARY))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(colors::ACCENT_SOFT)))
                .child("Next")
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.advance(cx);
                }))
            }),
        )
    }
}

impl Render for WelcomeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        apply_responsive_scale(window);

        let slide_content = match self.slide {
            Slide::Welcome => self.render_welcome(cx).into_any_element(),
            Slide::Desktop => self
            .render_mode_slide("Desktop Mode", "A full desktop, ready when you are.")
            .into_any_element(),
            Slide::Gaming => self
            .render_mode_slide("Gaming Mode", "Controller-first, low-latency, plug and play.")
            .into_any_element(),
            Slide::Tv => self
            .render_mode_slide("Smart TV Mode", "Stream, browse, and cast from the couch.")
            .into_any_element(),
            Slide::Hotkeys => self.render_hotkeys(cx).into_any_element(),
            Slide::Finish => self.render_finish(cx).into_any_element(),
        };

        div()
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .bg(rgb(colors::PANEL))
        .child(self.background())
        .child(
            div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .p(r(2.0))
            .child(div().flex().flex_1().child(slide_content))
            .child(self.render_footer_nav(cx)),
        )
    }
}

fn main() {
    gpui_platform::application()
    .with_assets(FsAssets::new())
    .run(|cx: &mut App| {
        let bounds = Bounds::centered(
            None,
            size(px(1280.0), px(720.0)),
                                      cx,
        );

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                       titlebar: None,
                       is_resizable: false,
                       is_movable: false,
                       app_id: Some("jadupc-welcome".to_string()),
                       ..Default::default()
            },
            |window, cx| {
                // Force fullscreen after the GPUI window exists.
                window.toggle_fullscreen();

                cx.new(|_| WelcomeApp::new())
            },
        )
        .unwrap();

        cx.activate(true);
    });
}
