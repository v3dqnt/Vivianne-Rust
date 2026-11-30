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
            0x010102, 0x0b0b0c, 0x0f0f10, 0x171718, 0x212122, 0x252525, 0x353536
        ]
    );
    assert_eq!(
        [p.ink, p.ink_muted, p.ink_subtle, p.ink_disabled],
        [0xf7f7f7, 0xd9d9d9, 0x8f8f90, 0x676767]
    );
    assert_eq!(
        [p.accent, p.accent_text, p.on_accent],
        [0x5e6ad2, 0x7882d9, 0xffffff]
    );
    assert_eq!(
        [p.primary, p.primary_hover, p.primary_pressed, p.on_primary],
        [0xf7f7f7, 0xe3e3e3, 0xd0d0d0, 0x010102]
    );
    assert_eq!(
        [p.success, p.warning, p.danger],
        [0x30d158, 0xff9f0a, 0xff453a]
    );
    assert_eq!([p.diff_added, p.diff_removed], [0x112b18, 0x371514]);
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
        [0xf1f1f1, 0x080808, 0x636363, 0x4f59b0]
    );
    let navy = derive(seed(0x1e1e2e, 0x5e6ad2, 0.5));
    assert_eq!(
        [navy.surface_1, navy.ink, navy.ink_subtle, navy.accent_text],
        [0x2a2a39, 0xf8f8f9, 0xa4a4aa, 0x98a0e2]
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
                        for under in [p.canvas, p.recess, p.surface_1, p.surface_2, p.surface_3] {
                            assert!(contrast_ratio(p.ink, under) >= 6.5, "ink {s:?}");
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
