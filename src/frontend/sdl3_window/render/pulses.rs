//! Menu focus pulse clocks and world viewport centering helper.

#[cfg(test)]
use super::super::ffi::*;
#[cfg(test)]
use super::super::gl_textures::*;
#[cfg(test)]
use super::super::session::*;
#[cfg(test)]
use super::super::settings::*;
#[cfg(test)]
use super::super::*;

// Keep the clock with the logical widget as windows move and labels change.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Control {
    Main(usize), Pause(usize), Welcome, Quit(bool), Console, Close(usize),
    Mission(usize), Skill, Category(usize), Back, Setting(usize, usize),
    Binding(usize), ResolutionList, Scrollbar, Skin, DemoList,
    GraphicsLeft(usize), GraphicsRight(usize), Quality(usize), GameOption(usize),
}

#[derive(Default)]
pub(in crate::frontend::sdl3_window) struct MenuPulses {
    starts: std::cell::RefCell<std::collections::HashMap<Control, f64>>,
}

impl MenuPulses {
    // ShineEng 10039b50: sample only when drawn focused; refocusing within
    // the same cycle keeps its phase. A late frame starts a fresh cycle.
    pub(super) fn sample(&self, control: Control, focused: bool, now: f64) -> Option<f32> {
        if !focused { return None; }
        let mut starts = self.starts.borrow_mut();
        let start = starts.entry(control).or_insert(now);
        let elapsed = now - *start;
        if elapsed > 314.0 / 100.0 {
            *start = now;
            return Some(0.0);
        }
        Some(elapsed.sin() as f32)
    }
}

#[test]
fn menu_pulse_is_per_control_and_restarts_on_first_late_frame() {
    let pulses = MenuPulses::default();
    let a = Control::Main(0);
    let b = Control::Main(1);
    assert_eq!(pulses.sample(a, false, 0.), None);
    assert_eq!(pulses.sample(a, true, 10.), Some(0.));
    assert_eq!(pulses.sample(a, false, 11.), None);
    assert_eq!(pulses.sample(b, true, 11.), Some(0.));
    assert_eq!(pulses.sample(a, true, 10. + std::f64::consts::FRAC_PI_2), Some(1.));
    assert_eq!(pulses.sample(b, true, 12.), Some(1f32.sin()));
    assert!(pulses.sample(a, true, 13.139).unwrap() < 0.003);
    assert_eq!(pulses.sample(a, true, 14.5), Some(0.));
    assert_eq!(pulses.sample(a, true, 15.5), Some(1f32.sin()));
}

#[test]
#[ignore = "requires staged menu assets and an SDL display"]
fn staged_menu_shimmer() {
    let mut window = Sdl3Window::open("Menu shimmer", 800, 600, false, 24, 8).unwrap();
    window.welcome_open = false;
    window.selected_button = Some(2);
    let button = &window.layout.settings_buttons[0];
    window.mouse_vx = button.x + button.w * 0.5;
    window.mouse_vy = button.y + button.h * 0.5;
    assert!(window.font.is_some());
    unsafe { window.window_background.as_mut().unwrap().update(1.); }
    let capture = |window: &Sdl3Window, seconds| unsafe {
        glViewport(0, 0, 800, 600);
        glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        glMatrixMode(GL_PROJECTION);
        glLoadIdentity();
        glOrtho(0., 800., 600., 0., -1., 1.);
        glMatrixMode(GL_MODELVIEW);
        glLoadIdentity();
        glDisable(GL_TEXTURE_2D);
        glDisable(GL_DEPTH_TEST);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        window.draw_sub_window_ui(2, seconds);
        crate::frontend::gl_backend::flush_frame();
        let mut pixels = vec![0u8; 800 * 600 * 4];
        glReadPixels(0, 0, 800, 600, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_mut_ptr().cast());
        assert_eq!(crate::frontend::gl_backend::glGetError(), 0);
        pixels
    };
    let start = capture(&window, 0.);
    let peak = capture(&window, std::f64::consts::FRAC_PI_2);
    let reset = capture(&window, 3.2);
    assert_eq!(start.iter().zip(&reset).filter(|(a, b)| a != b).count(), 0);
    let button = &window.layout.settings_buttons[0];
    let mut changed = 0;
    for (i, (a, b)) in start.chunks_exact(4).zip(peak.chunks_exact(4)).enumerate() {
        if a[..3] == b[..3] { continue; }
        let (x, y) = ((i % 800) as f32 + 0.5, 599.5 - (i / 800) as f32);
        assert!((button.x..=button.x + button.w).contains(&x));
        assert!((button.y..=button.y + button.h).contains(&y));
        if y < button.y + button.h - 5. { changed += 1; }
    }
    assert!(changed > 0);

    // A stationary menu must still shimmer without any focused controls.
    window.mouse_vx = -1.;
    window.mouse_vy = -1.;
    let idle = capture(&window, 1.);
    unsafe { window.window_background.as_mut().unwrap().update(1.02); }
    assert!(idle == capture(&window, 1.02));
    unsafe { window.window_background.as_mut().unwrap().update(1.6); }
    let later = capture(&window, 1.6);
    let (x, y, w, h) = window.active_sub_window_rect(2);
    let mut shimmer = 0;
    for (i, (a, b)) in idle.chunks_exact(4).zip(later.chunks_exact(4)).enumerate() {
        if a[..3] == b[..3] { continue; }
        let (u, v) = ((i % 800) as f32 + 0.5, 599.5 - (i / 800) as f32);
        assert!((x + 2. ..=x + w - 2.).contains(&u));
        assert!((y + 21. ..=y + h - 2.).contains(&v));
        if a[0].abs_diff(b[0]) >= 3 { shimmer += 1; }
    }
    eprintln!("{shimmer} idle pixels changed by at least 3 shades");
    assert!(shimmer > 100);
}

pub(super) fn world_viewport((x, y, w, h): (i32, i32, i32, i32), percent: i32) -> (i32, i32, i32, i32) {
    if percent >= 100 { return (x, y, w, h); }
    let scale = |v: i32| (v * percent.clamp(30, 100) / 100 & !1).max(1);
    let (width, height) = (scale(w), scale(h));
    (x + (w - width) / 2, y + (h - height) / 2, width, height)
}

#[test]
fn view_size_centers_even_world_pixels() {
    assert_eq!(world_viewport((0, 0, 800, 600), 90), (40, 30, 720, 540));
    assert_eq!(world_viewport((0, 0, 801, 601), 10), (280, 210, 240, 180));
}
