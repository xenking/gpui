use gpui::{
    Modifiers, PinchEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, ScrollSource,
    TouchPhase,
};

/// Dispatch the pinch before the optional scroll so consumers zoom before panning.
pub(crate) fn pinch_update(
    previous_scale: &mut f32,
    scale: f32,
    position: Point<Pixels>,
    translation: Point<Pixels>,
    modifiers: Modifiers,
) -> (PlatformInput, Option<PlatformInput>) {
    let mut delta = 0.0;
    if scale.is_finite() && scale > 0.0 {
        if previous_scale.is_finite() && *previous_scale > 0.0 {
            let ratio = scale / *previous_scale;
            if ratio.is_finite() && ratio > 0.0 {
                delta = ratio - 1.0;
                *previous_scale = scale;
            }
        } else {
            // Recover the baseline without applying an arbitrary zoom jump.
            *previous_scale = scale;
        }
    }

    let pinch = PlatformInput::Pinch(PinchEvent {
        position,
        delta,
        modifiers,
        phase: TouchPhase::Moved,
    });
    let x = f32::from(translation.x);
    let y = f32::from(translation.y);
    let scroll = (x.is_finite() && y.is_finite() && (x != 0.0 || y != 0.0)).then(|| {
        PlatformInput::Scroll(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(translation),
            modifiers,
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        })
    });
    (pinch, scroll)
}

pub(crate) fn end_phase(cancelled: bool) -> TouchPhase {
    if cancelled {
        TouchPhase::Cancelled
    } else {
        TouchPhase::Ended
    }
}

/// Convert signed XI2 FP16.16 device coordinates to logical pixels.
#[cfg(feature = "x11")]
pub(crate) fn xinput_translation(delta_x: i32, delta_y: i32, scale_factor: f32) -> Point<Pixels> {
    gpui::point(
        gpui::px(delta_x as f32 / 65536.0 / scale_factor),
        gpui::px(delta_y as f32 / 65536.0 / scale_factor),
    )
}

#[cfg(test)]
mod tests {
    use super::{end_phase, pinch_update};
    use gpui::{
        Modifiers, PinchEvent, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase,
        point, px,
    };

    fn update(previous: &mut f32, scale: f32, x: f32, y: f32) -> (PinchEvent, Option<ScrollEvent>) {
        let (pinch, scroll) = pinch_update(
            previous,
            scale,
            point(px(100.0), px(80.0)),
            point(px(x), px(y)),
            Modifiers {
                control: true,
                shift: true,
                ..Modifiers::default()
            },
        );
        let PlatformInput::Pinch(pinch) = pinch else {
            panic!("pinch must be first")
        };
        let scroll = scroll.map(|input| {
            let PlatformInput::Scroll(scroll) = input else {
                panic!("translation must be scroll")
            };
            scroll
        });
        (pinch, scroll)
    }

    #[test]
    fn cumulative_scales_compose_and_return_to_start() {
        let mut previous = 1.0;
        let mut zoom = 1.0;
        for scale in [1.2, 1.5, 2.0, 1.0, 0.5, 1.0] {
            let (pinch, scroll) = update(&mut previous, scale, 0.0, 0.0);
            zoom *= 1.0 + pinch.delta;
            assert!((zoom - scale).abs() < 0.00001);
            assert!(scroll.is_none());
        }
    }

    #[test]
    fn simultaneous_pan_keeps_position_modifiers_sign_and_pixel_units() {
        let mut previous = 1.0;
        let (pinch, scroll) = update(&mut previous, 1.5, -0.25, 4.5);
        assert_eq!(pinch.delta, 0.5);
        assert_eq!(pinch.phase, TouchPhase::Moved);
        assert_eq!(pinch.position, point(px(100.0), px(80.0)));
        let scroll = scroll.unwrap();
        assert_eq!(scroll.position, pinch.position);
        assert_eq!(scroll.modifiers, pinch.modifiers);
        assert!(scroll.modifiers.control && scroll.modifiers.shift);
        assert_eq!(scroll.touch_phase, TouchPhase::Moved);
        assert_eq!(scroll.source, ScrollSource::Pointer);
        let ScrollDelta::Pixels(delta) = scroll.delta else {
            panic!("must not emit lines")
        };
        assert_eq!(delta, point(px(-0.25), px(4.5)));
    }

    #[test]
    fn unchanged_scale_still_pans_and_zero_translation_does_not_scroll() {
        let mut previous = 2.0;
        let (pinch, scroll) = update(&mut previous, 2.0, 3.0, 0.0);
        assert_eq!(pinch.delta, 0.0);
        assert!(scroll.is_some());
        assert!(update(&mut previous, 2.0, 0.0, -0.0).1.is_none());
    }

    #[test]
    fn invalid_scales_do_not_poison_baseline_or_discard_pan() {
        let mut previous = 1.0;
        for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let (pinch, scroll) = update(&mut previous, invalid, 1.0, 2.0);
            assert_eq!(pinch.delta, 0.0);
            assert!(scroll.is_some());
        }
        assert_eq!(update(&mut previous, 1.5, 0.0, 0.0).0.delta, 0.5);
        previous = f32::NAN;
        assert_eq!(update(&mut previous, 2.0, 0.0, 0.0).0.delta, 0.0);
        assert_eq!(update(&mut previous, 3.0, 0.0, 0.0).0.delta, 0.5);
    }

    #[test]
    fn invalid_translation_does_not_discard_zoom() {
        let mut previous = 1.0;
        let (pinch, scroll) = update(&mut previous, 2.0, f32::NAN, 1.0);
        assert_eq!(pinch.delta, 1.0);
        assert!(scroll.is_none());
        assert!(update(&mut previous, 2.0, 1.0, f32::INFINITY).1.is_none());
    }

    #[test]
    fn cancelled_pinch_has_a_distinct_end_phase() {
        assert_eq!(end_phase(true), TouchPhase::Cancelled);
        assert_eq!(end_phase(false), TouchPhase::Ended);
    }

    #[cfg(feature = "x11")]
    #[test]
    fn xinput_translation_preserves_sign_and_uses_logical_pixels() {
        let translation = super::xinput_translation(-32768, 98304, 2.0);
        assert_eq!(translation, point(px(-0.25), px(0.75)));
    }
}
