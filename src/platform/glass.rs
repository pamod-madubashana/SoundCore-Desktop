//! HyperGlass backdrop for the rounded Windows popup.
//!
//! Uses `rf-glass` to frost the live desktop behind the window and cuts its
//! own corners at `shell::CORNER_RADIUS`, so the rounded silhouette survives
//! without a rectangular system backdrop. On unsupported hardware or non-
//! Windows platforms `shown()` stays false and the baked frosted PNG is used.

#[cfg(windows)]
mod platform {
    use std::time::{Duration, Instant};

    use gpui::{Context, Window, WindowBackgroundAppearance};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use rf_glass::{GlassEffects, GlassOptions, GlassState, LookParams};

    use super::super::shell::CORNER_RADIUS;

    pub fn init() {
        rf_glass::set_look(LookParams {
            frost: 90.0,
            tint: 88.0,
            refraction: 0.0,
            ..LookParams::DEFAULT
        });
    }

    fn hwnd_of(window: &Window) -> isize {
        match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        }
    }

    fn poll_every(shown: bool, elapsed: Duration) -> Duration {
        Duration::from_millis(if shown {
            500
        } else if elapsed < Duration::from_millis(500) {
            8
        } else {
            50
        })
    }

    #[derive(Default)]
    pub struct WindowGlass {
        hwnd: isize,
        generation: u32,
        attached: bool,
        shown: bool,
        failed: bool,
        base: WindowBackgroundAppearance,
    }

    impl WindowGlass {
        pub fn shown(&self) -> bool {
            self.shown
        }

        pub fn sync<T: 'static>(
            &mut self,
            window: &mut Window,
            cx: &mut Context<T>,
            field: fn(&mut T) -> &mut WindowGlass,
        ) {
            self.base = WindowBackgroundAppearance::Transparent;
            if self.failed || self.attached {
                return;
            }
            let hwnd = hwnd_of(window);
            self.generation = self.generation.wrapping_add(1);
            if hwnd == 0 {
                return;
            }
            let radius = CORNER_RADIUS * window.scale_factor();
            let opts = GlassOptions {
                dark: true,
                radius_px: Some(radius),
                cut_corners: true,
                ..GlassOptions::window(true)
            };
            if !rf_glass::attach_with(hwnd, opts) {
                rf_glass::detach(hwnd);
                self.failed = true;
                return;
            }
            self.hwnd = hwnd;
            self.attached = true;
            rf_glass::set_freezable(hwnd, true);
            rf_glass::set_effects(
                hwnd,
                GlassEffects {
                    rim_edges: [0.0; 4],
                    ..GlassEffects::default()
                },
            );
            let generation = self.generation;
            let started = Instant::now();
            cx.spawn_in(window, async move |this, cx| {
                loop {
                    let Ok(shown) = this.update_in(cx, |t, _, _| field(t).shown) else {
                        break;
                    };
                    cx.background_executor()
                        .timer(poll_every(shown, started.elapsed()))
                        .await;
                    let Ok(go_on) =
                        this.update_in(cx, |t, window, cx| field(t).check(generation, window, cx))
                    else {
                        break;
                    };
                    if !go_on {
                        break;
                    }
                }
            })
            .detach();
        }

        fn check<T: 'static>(
            &mut self,
            generation: u32,
            window: &mut Window,
            cx: &mut Context<T>,
        ) -> bool {
            if generation != self.generation || !self.attached {
                return false;
            }
            match rf_glass::state(self.hwnd) {
                GlassState::Failed(_) | GlassState::Off => {
                    self.stop(window);
                    self.failed = true;
                    cx.notify();
                    false
                }
                GlassState::Running => {
                    if !self.shown {
                        self.shown = true;
                        window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                        cx.notify();
                    }
                    true
                }
                GlassState::Starting => true,
            }
        }

        fn stop(&mut self, window: &mut Window) {
            self.generation = self.generation.wrapping_add(1);
            let was_shown = self.shown;
            self.release();
            if was_shown {
                window.set_background_appearance(WindowBackgroundAppearance::Opaque);
                window.set_background_appearance(self.base);
            }
        }

        fn release(&mut self) {
            if self.attached {
                rf_glass::detach(self.hwnd);
            }
            self.attached = false;
            self.shown = false;
        }
    }

    impl Drop for WindowGlass {
        fn drop(&mut self) {
            self.release();
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use gpui::{Context, Window};

    pub fn init() {}

    #[derive(Default)]
    pub struct WindowGlass;

    impl WindowGlass {
        pub fn shown(&self) -> bool {
            false
        }

        pub fn sync<T: 'static>(
            &mut self,
            _window: &mut Window,
            _cx: &mut Context<T>,
            _field: fn(&mut T) -> &mut WindowGlass,
        ) {
        }
    }
}

pub use platform::{WindowGlass, init};
