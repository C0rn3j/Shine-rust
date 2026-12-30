//! Staged, release-mode comparison driver. Uses the real demo and swap paths.
use super::*;
use std::cell::Cell;

thread_local! {
    // Keep timedemo HUD counters and notification lifetimes reproducible
    // without replacing the real benchmark clock in interactive builds.
    pub(super) static HUD_TIME: Cell<Option<f32>> = const { Cell::new(None) };
    pub(super) static TIME: Cell<Option<f64>> = const { Cell::new(None) };
    static REQUEST: Cell<Option<(Option<u32>, Option<(crate::renderer::projection::ViewFov, f32)>)>> = const { Cell::new(None) };
    static LAST_PROJECTION: Cell<Option<(crate::renderer::projection::ViewFov, f32)>> = const { Cell::new(None) };
}

pub(super) fn projection(
    fov: crate::renderer::projection::ViewFov,
    roll: f32,
) -> (crate::renderer::projection::ViewFov, f32) {
    let result = REQUEST
        .get()
        .and_then(|(_, override_proj)| override_proj)
        .unwrap_or((fov, roll));
    LAST_PROJECTION.set(Some(result));
    result
}

pub(super) fn readback(width: i32, height: i32) {
    let Some((Some(frame), _)) = REQUEST.take() else {
        return;
    };
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    unsafe {
        glReadPixels(
            0,
            0,
            width,
            height,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            pixels.as_mut_ptr().cast(),
        );
        assert_eq!(crate::frontend::gl_backend::glGetError(), 0);
    }
    std::fs::write(format!("native-{frame}.rgba"), pixels).unwrap();
}

#[test]
#[ignore = "requires staged game data, isolated XDG directories and a display"]
fn staged_player_spawn() {
    let _legacy = crate::ScopedLegacyMode::enter(true);
    let mut engine = tests::staged_engine();
    let mut window = Sdl3Window::open("Player spawn", 1280, 720, false, 24, 8).unwrap();
    let mission = window.sub_menu.missions.iter()
        .position(|m| m.map.eq_ignore_ascii_case(b"enter") && !m.description.is_empty()).unwrap();
    window.advanced_graphics.particles = false;
    for (index, selection) in [Some(mission), None].into_iter().enumerate() {
        window.load_map("enter", selection, &mut engine);
        assert!(window.demo_player.is_none());
        if selection.is_some() {
            window.clear_and_swap();
            assert_eq!(window.active_map.as_ref().unwrap().player_burst_count(), 0);
            window.mouse_left_held = true;
            window.update_player_movement(0.016);
            assert!(window.game_session.as_ref().unwrap().match_state.briefing_text.is_none());
        }
        assert_eq!(window.active_map.as_ref().unwrap().player_burst_count(), 1);
        for n in 0..3 {
            REQUEST.set(Some((Some(index as u32 * 10 + n), None)));
            window.clear_and_swap();
        }
        assert_eq!(unsafe { crate::frontend::gl_backend::glGetError() }, 0);
    }
}

#[test]
#[ignore = "scripts/compare-demo.py provides an isolated installation and capture list"]
fn capture_timedemo() {
    let _legacy = crate::ScopedLegacyMode::enter(true);
    let mut engine = tests::staged_engine();
    let size = |key| std::env::var(key).unwrap().parse::<i32>().unwrap();
    let mut window = Sdl3Window::open(
        "SDM comparison",
        size("SHINE_CAPTURE_WIDTH"),
        size("SHINE_CAPTURE_HEIGHT"),
        false,
        24,
        8,
    )
    .unwrap();
    assert!(window.game_options.smoke_trails, "timedemo capture expects smoke trails enabled");
    assert!(window.brass_trail, "timedemo capture expects brass trail enabled");
    window.display_settings.brightness = 100;
    window.advanced_graphics.coronas = size("SHINE_CAPTURE_CORONAS") != 0;
    window.corona_fade = 8.0;
    HUD_TIME.set(Some(0.0));
    window.start_demo(Path::new("Data/Demos/compare.sdm"));
    window.demo_timedemo = Some((Instant::now(), 0));
    for (n, line) in std::fs::read_to_string("capture.txt")
        .unwrap()
        .lines()
        .enumerate()
    {
        let n = n as u32;
        HUD_TIME.set(Some((n + 1) as f32 * 0.05));
        let mut fields = line.split_whitespace();
        let save = fields.next() == Some("1");
        TIME.set(fields.next().unwrap().parse::<f32>().ok().map(f64::from));
        let camera: Vec<f32> = fields.map(|v| v.parse().unwrap()).collect();
        assert!(camera.is_empty() || camera.len() == 7);
        window.update_demo(0.0, &mut engine);
        let player = window
            .demo_player
            .as_ref()
            .expect("demo ended before requested frame");
        let snap = window
            .demo_last_snapshot
            .as_ref()
            .expect("missing recorded pose");
        let override_projection = if camera.is_empty() {
            None
        } else {
            window.cam_pos.copy_from_slice(&camera[..3]);
            window.cam_yaw = camera[3];
            window.cam_pitch = camera[4];
            let view_fov = crate::renderer::projection::ViewFov::from_vertical_dimensions(
                camera[6], window.width, window.height,
            );
            Some((view_fov, camera[5]))
        };
        let meta = (player.presentation_time(snap), snap.sequence, snap.server_time);
        LAST_PROJECTION.set(None);
        REQUEST.set(Some((save.then_some(n), override_projection)));
        window.clear_and_swap();
        assert!(REQUEST.get().is_none(), "missing game framebuffer");
        if save {
            let (fov, roll) = LAST_PROJECTION.get().expect("missing rendered projection");
            let [x, y, z] = window.cam_pos;
            std::fs::write(
                format!("native-{n}.txt"),
                format!(
                    "{} {} {} {x} {y} {z} {} {} {roll} {}",
                    meta.0,
                    meta.1,
                    meta.2,
                    window.cam_yaw,
                    window.cam_pitch.clamp(-89.0, 89.0),
                    fov.y
                ),
            )
            .unwrap();
        }
    }
}
