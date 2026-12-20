//! Both mouse panels use the same Windows settings, limits and persistence.
pub use g600ctl::gui::pointer::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acceleration_params_roundtrip() {
        assert!(acceleration_from_params(mouse_params(true)));
        assert!(!acceleration_from_params(mouse_params(false)));
        assert_eq!(mouse_params(true), [6, 10, 1]);
    }
    #[test]
    fn wheel_lines_encoding() {
        assert_eq!(decode_wheel_lines(3), (3, false));
        assert_eq!(decode_wheel_lines(WHEEL_PAGESCROLL), (LINES_DEFAULT, true));
        assert_eq!(decode_wheel_lines(0), (1, false));
        assert_eq!(decode_wheel_lines(500), (100, false));
        assert_eq!(encode_wheel_lines(5, false), 5);
        assert_eq!(encode_wheel_lines(5, true), WHEEL_PAGESCROLL);
        assert_eq!(encode_wheel_lines(0, false), 1);
    }
    #[test]
    fn validation_clamps_once() {
        let s = validated(PointerSettings {
            speed: 0,
            acceleration: true,
            wheel_lines: 0,
            wheel_page: false,
            wheel_chars: 999,
        });
        assert_eq!((s.speed, s.wheel_lines, s.wheel_chars), (1, 1, 100));
        let s = validated(PointerSettings {
            speed: 25,
            acceleration: false,
            wheel_lines: 3,
            wheel_page: true,
            wheel_chars: 3,
        });
        assert_eq!(s.speed, 20);
        assert!(s.wheel_page);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn reads_current_settings() {
        // 読むだけ（設定は変更しない）
        let s = read().unwrap();
        assert!((SPEED_MIN..=SPEED_MAX).contains(&s.speed));
        assert!((LINES_MIN..=LINES_MAX).contains(&s.wheel_lines));
    }
}
