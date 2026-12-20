use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};
use peripherals_core::{LightingEffect, RgbColor, render_effect_frame};

use crate::hardware::RgbEffectKind;

/// GPU-accelerated soft radial ambient RGB glow rendered behind device previews.
pub struct AmbientGlow {
    primary: Color,
    secondary: Color,
    intensity: f32,
}

impl AmbientGlow {
    pub fn from_effect(
        kind: RgbEffectKind,
        r: u8,
        g: u8,
        b: u8,
        speed: u8,
        t_secs: f32,
    ) -> Self {
        let base = RgbColor { r, g, b };
        let effect = match kind {
            RgbEffectKind::Off => LightingEffect::Off,
            RgbEffectKind::Static => LightingEffect::Static(base),
            RgbEffectKind::Breathing => LightingEffect::Breathing { color: base, speed },
            RgbEffectKind::ColorCycle => LightingEffect::ColorCycle { speed },
            RgbEffectKind::RainbowWave => LightingEffect::RainbowWave { speed },
            RgbEffectKind::DualPulse => LightingEffect::DualPulse { color: base, speed },
        };

        let mut leds = [
            RgbColor { r: 0, g: 0, b: 0 },
            RgbColor { r: 0, g: 0, b: 0 },
            RgbColor { r: 0, g: 0, b: 0 },
            RgbColor { r: 0, g: 0, b: 0 },
        ];
        render_effect_frame(&effect, t_secs, &mut leds);

        let to_color = |c: &RgbColor| {
            Color::from_rgb(
                c.r as f32 / 255.0,
                c.g as f32 / 255.0,
                c.b as f32 / 255.0,
            )
        };

        let intensity = if matches!(kind, RgbEffectKind::Off) {
            0.0
        } else {
            1.0
        };

        Self {
            primary: to_color(&leds[0]),
            secondary: to_color(&leds[2]),
            intensity,
        }
    }

    pub fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

impl<Message> canvas::Program<Message> for AmbientGlow {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        if self.intensity <= 0.001 {
            return vec![frame.into_geometry()];
        }

        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let max_r = bounds.width.min(bounds.height) * 0.48;

        // Soft layered radial bloom (primary left-center + secondary right-center)
        let layers = 14usize;
        for i in (0..layers).rev() {
            let frac = (i + 1) as f32 / layers as f32;
            let radius = max_r * frac;
            let falloff = (1.0 - frac).powf(2.1);
            let alpha = (0.045 * falloff * self.intensity).clamp(0.0, 0.28);

            let p1 = Point::new(cx - max_r * 0.12, cy);
            let p2 = Point::new(cx + max_r * 0.12, cy);

            frame.fill(
                &Path::circle(p1, radius),
                Color::from_rgba(self.primary.r, self.primary.g, self.primary.b, alpha),
            );
            frame.fill(
                &Path::circle(p2, radius * 0.92),
                Color::from_rgba(
                    self.secondary.r,
                    self.secondary.g,
                    self.secondary.b,
                    alpha * 0.85,
                ),
            );
        }

        vec![frame.into_geometry()]
    }
}
