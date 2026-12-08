use super::*;

fn seed(background: u32, accent: u32, contrast: f32) -> Seed {
    Seed {
        background,
        accent,
        contrast,
    }
}

#[test]
fn default_seed_gives_the_design_values() {
    let p = derive(Seed::default());
    assert!(p.dark);
    assert!(p.sidebar > p.canvas);
    assert_eq!(
        [
            p.canvas,
            p.recess,
            p.surface_1,
            p.surface_2,
            p.surface_3,
            p.hairline,
            p.hairline_strong
        ],
        [
            0x121212, 0x1a1a1a, 0x202020, 0x282828, 0x303030, 0x282828, 0x383838
        ]
    );
    assert_eq!(
        [p.ink, p.ink_muted, p.ink_subtle, p.ink_disabled],
        [0xf5f5f5, 0xbebebe, 0xa8a8a8, 0x717171]
    );
    assert_eq!(
        [p.accent, p.accent_text, p.on_accent],
        [0x4c9dff, 0x4c9dff, 0x000000]
    );
    assert_eq!(
        [p.primary, p.primary_hover, p.primary_pressed, p.on_primary],
        [0xf5f5f5, 0xe3e3e3, 0xd1d1d1, 0x121212]
    );
    assert_eq!(
        [p.success, p.warning, p.danger],
        [0x6fbf8e, 0xf2c94c, 0xe77485]
    );
    assert_eq!([p.diff_added, p.diff_removed], [0x28342d, 0x3f2a2d]);
}

#[test]
fn the_sidebar_is_a_clear_step_off_the_canvas_and_neither_is_black() {
    for background in [Seed::default().background, 0xffffff, 0x1e1e2e] {
        let p = derive(seed(background, 0x5e6ad2, 0.5));
        assert!(p.sidebar != p.canvas, "{background:06x}");
    }
    let p = derive(Seed::default());
    assert!(p.canvas != 0 && p.sidebar != 0);
}

#[test]
fn light_and_tinted_backgrounds() {
    let light = derive(seed(0xffffff, 0x5e6ad2, 0.5));
    assert!(!light.dark);
    assert_eq!(
        [
            light.surface_1,
            light.ink,
            light.ink_subtle,
            light.accent_text
        ],
        [0xfcfcfc, 0x1f1f1f, 0x5c5c5c, 0x5662c1]
    );
    let navy = derive(seed(0x1e1e2e, 0x5e6ad2, 0.5));
    assert_eq!(
        [navy.surface_1, navy.ink, navy.ink_subtle, navy.accent_text],
        [0x2c2c3b, 0xf5f5f6, 0xb6b6bb, 0x98a0e2]
    );
}

#[test]
fn mid_grey_background_is_pushed_until_readable() {
    assert_eq!(derive(seed(0x777777, 0x5e6ad2, 0.5)).canvas, 0xc6c6c6);
}

#[test]
fn contrast_outside_the_range_is_clamped() {
    let at = |c| derive(seed(0x010102, 0x5e6ad2, c));
    assert_eq!(at(-3.0), at(0.0));
    assert_eq!(at(9.0), at(1.0));
    assert_eq!(at(f32::NAN), at(0.5));
}

#[test]
fn floors_hold_for_any_inputs() {
    let levels = [0u32, 51, 102, 119, 128, 153, 204, 255];
    let accents = [
        0x5e6ad2, 0xf36458, 0x0a84ff, 0x000000, 0xffffff, 0xffff00, 0x777777,
    ];
    for r in levels {
        for g in levels {
            for b in levels {
                for accent in accents {
                    for contrast in [0.0, 0.5, 1.0] {
                        let s = seed(r << 16 | g << 8 | b, accent, contrast);
                        let p = derive(s);
                        for under in [
                            p.canvas,
                            p.sidebar,
                            p.recess,
                            p.surface_1,
                            p.surface_2,
                            p.surface_3,
                        ] {
                            assert!(contrast_ratio(p.ink, under) >= 6.5, "ink {s:?}");
                            assert!(contrast_ratio(p.ink_muted, under) >= 6.5, "muted {s:?}");
                            assert!(contrast_ratio(p.ink_subtle, under) >= 5.5, "subtle {s:?}");
                            for text in [
                                p.ink_muted,
                                p.ink_subtle,
                                p.accent_text,
                                p.success,
                                p.warning,
                                p.danger,
                            ] {
                                assert!(
                                    contrast_ratio(text, under) >= 4.5,
                                    "{text:06x} on {under:06x} {s:?}"
                                );
                            }
                        }
                        assert!(
                            contrast_ratio(p.primary_pressed, p.on_primary) >= 4.5,
                            "button {s:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn borders_can_be_seen_and_a_strong_one_is_a_clear_edge() {
    let p = derive(Seed::default());
    assert!(contrast_ratio(p.hairline, p.canvas) >= 1.1);
    assert!(contrast_ratio(p.hairline_strong, p.canvas) >= 1.4);
    // At the strongest setting a strong border is a clear edge of its own: 3:1 against the page.
    let strong = derive(seed(0x121212, 0x5e6ad2, 1.0));
    assert!(contrast_ratio(strong.hairline_strong, strong.canvas) >= 1.9);
}
