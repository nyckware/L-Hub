use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use crate::hardware::{RgbEffectKind, RgbZone, UiDeviceKind};

/// Dibujo vectorial 100% original en GPU/CPU (iced::canvas) para ratón, auriculares y micrófono.
pub struct DeviceArt {
    pub kind: UiDeviceKind,
    pub rgb_color: Color,
    pub rgb_mode: RgbEffectKind,
    pub rgb_zone: RgbZone,
    pub muted: bool,
}

impl<Message> canvas::Program<Message> for DeviceArt {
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
        let cx = bounds.width / 2.0;
        let cy = bounds.height / 2.0;
        let scale = (bounds.width.min(bounds.height) / 260.0).min(1.25);

        match self.kind {
            UiDeviceKind::Mouse => self.draw_mouse(&mut frame, cx, cy, scale),
            UiDeviceKind::Headset => self.draw_headset(&mut frame, cx, cy, scale),
            UiDeviceKind::Microphone => self.draw_mic(&mut frame, cx, cy, scale),
            UiDeviceKind::Keyboard
            | UiDeviceKind::Motherboard
            | UiDeviceKind::CaseController
            | UiDeviceKind::Memory => self.draw_mouse(&mut frame, cx, cy, scale),
        }

        vec![frame.into_geometry()]
    }
}

impl DeviceArt {
    fn draw_mouse(&self, frame: &mut Frame, cx: f32, cy: f32, s: f32) {
        let is_off = self.rgb_mode == RgbEffectKind::Off;
        let active_color = if is_off {
            Color::from_rgb(0.22, 0.27, 0.36)
        } else if matches!(
            self.rgb_mode,
            RgbEffectKind::ColorCycle | RgbEffectKind::RainbowWave
        ) {
            Color::from_rgb(0.66, 0.33, 0.97)
        } else {
            self.rgb_color
        };

        let wheel_on = !is_off && matches!(self.rgb_zone, RgbZone::All | RgbZone::Wheel);
        let logo_on = !is_off && matches!(self.rgb_zone, RgbZone::All | RgbZone::Logo);
        let side_on = !is_off && matches!(self.rgb_zone, RgbZone::All | RgbZone::Side);

        let dim_led = Color::from_rgb(0.20, 0.25, 0.34);

        // Halo suave detrás del ratón
        if !is_off {
            let halo = Path::circle(Point::new(cx, cy), 102.0 * s);
            frame.fill(
                &halo,
                Color {
                    a: 0.10,
                    ..active_color
                },
            );
        }

        // Cuerpo principal redondeado del ratón
        let body = Path::rounded_rectangle(
            Point::new(cx - 56.0 * s, cy - 102.0 * s),
            Size::new(112.0 * s, 204.0 * s),
            (52.0 * s).into(),
        );
        frame.fill(&body, Color::from_rgb(0.095, 0.118, 0.165));
        frame.stroke(
            &body,
            Stroke::default()
                .with_color(Color::from_rgb(0.22, 0.27, 0.37))
                .with_width(2.2 * s),
        );

        // División superior de botones izquierdo/derecho
        let split_v = Path::line(
            Point::new(cx, cy - 100.0 * s),
            Point::new(cx, cy - 18.0 * s),
        );
        frame.stroke(
            &split_v,
            Stroke::default()
                .with_color(Color::from_rgb(0.18, 0.22, 0.31))
                .with_width(1.8 * s),
        );

        let split_h = Path::line(
            Point::new(cx - 53.0 * s, cy - 18.0 * s),
            Point::new(cx + 53.0 * s, cy - 18.0 * s),
        );
        frame.stroke(
            &split_h,
            Stroke::default()
                .with_color(Color::from_rgb(0.18, 0.22, 0.31))
                .with_width(1.5 * s),
        );

        // Botones laterales izquierdos
        for dy in [-6.0, 22.0] {
            let side_btn = Path::rounded_rectangle(
                Point::new(cx - 60.0 * s, cy + dy * s),
                Size::new(5.0 * s, 20.0 * s),
                (2.5 * s).into(),
            );
            frame.fill(&side_btn, Color::from_rgb(0.24, 0.30, 0.40));
        }

        // Tiras LED laterales (zona Side)
        let side_col = if side_on { active_color } else { dim_led };
        for sign in [-1.0_f32, 1.0_f32] {
            let strip = Path::line(
                Point::new(cx + sign * 48.0 * s, cy + 38.0 * s),
                Point::new(cx + sign * 36.0 * s, cy + 84.0 * s),
            );
            frame.stroke(
                &strip,
                Stroke::default()
                    .with_color(side_col)
                    .with_width(3.5 * s),
            );
        }

        // Rueda de desplazamiento (zona Wheel)
        let wheel_col = if wheel_on { active_color } else { dim_led };
        let wheel = Path::rounded_rectangle(
            Point::new(cx - 8.5 * s, cy - 76.0 * s),
            Size::new(17.0 * s, 36.0 * s),
            (8.0 * s).into(),
        );
        frame.fill(&wheel, Color::from_rgb(0.05, 0.07, 0.10));
        frame.stroke(
            &wheel,
            Stroke::default()
                .with_color(wheel_col)
                .with_width(2.5 * s),
        );

        // Botón DPI
        let dpi_btn = Path::rounded_rectangle(
            Point::new(cx - 4.5 * s, cy - 32.0 * s),
            Size::new(9.0 * s, 12.0 * s),
            (3.0 * s).into(),
        );
        frame.fill(&dpi_btn, Color::from_rgb(0.19, 0.24, 0.33));

        // Emblema geométrico original (zona Logo)
        let logo_col = if logo_on { active_color } else { dim_led };
        let diamond = Path::new(|b| {
            b.move_to(Point::new(cx, cy + 28.0 * s));
            b.line_to(Point::new(cx + 16.0 * s, cy + 46.0 * s));
            b.line_to(Point::new(cx, cy + 64.0 * s));
            b.line_to(Point::new(cx - 16.0 * s, cy + 46.0 * s));
            b.close();
        });
        frame.stroke(
            &diamond,
            Stroke::default()
                .with_color(logo_col)
                .with_width(2.8 * s),
        );
        frame.fill(&Path::circle(Point::new(cx, cy + 46.0 * s), 4.5 * s), logo_col);
    }

    fn draw_headset(&self, frame: &mut Frame, cx: f32, cy: f32, s: f32) {
        let glow = if self.muted {
            Color::from_rgb(0.957, 0.247, 0.369)
        } else {
            Color::from_rgb(0.22, 0.74, 0.97)
        };

        frame.fill(
            &Path::circle(Point::new(cx, cy), 92.0 * s),
            Color { a: 0.09, ..glow },
        );

        // Diadema (arco superior)
        let band = Path::new(|b| {
            b.arc(canvas::path::Arc {
                center: Point::new(cx, cy + 6.0 * s),
                radius: 70.0 * s,
                start_angle: iced::Radians(std::f32::consts::PI),
                end_angle: iced::Radians(std::f32::consts::TAU),
            });
        });
        frame.stroke(
            &band,
            Stroke::default()
                .with_color(Color::from_rgb(0.21, 0.26, 0.35))
                .with_width(12.0 * s),
        );

        // Copas izquierda y derecha
        for sign in [-1.0_f32, 1.0_f32] {
            let x = cx + sign * 68.0 * s - 16.0 * s;
            let cup = Path::rounded_rectangle(
                Point::new(x, cy - 2.0 * s),
                Size::new(32.0 * s, 66.0 * s),
                (14.0 * s).into(),
            );
            frame.fill(&cup, Color::from_rgb(0.10, 0.13, 0.18));
            frame.stroke(
                &cup,
                Stroke::default()
                    .with_color(Color::from_rgb(0.24, 0.30, 0.40))
                    .with_width(2.2 * s),
            );
            frame.stroke(
                &Path::circle(Point::new(cx + sign * 68.0 * s, cy + 31.0 * s), 8.0 * s),
                Stroke::default().with_color(glow).with_width(2.5 * s),
            );
        }

        // Brazo de micrófono
        let boom = Path::line(
            Point::new(cx - 62.0 * s, cy + 60.0 * s),
            Point::new(cx - 12.0 * s, cy + 84.0 * s),
        );
        frame.stroke(
            &boom,
            Stroke::default()
                .with_color(Color::from_rgb(0.26, 0.32, 0.42))
                .with_width(4.0 * s),
        );
        let tip = Path::rounded_rectangle(
            Point::new(cx - 16.0 * s, cy + 78.0 * s),
            Size::new(20.0 * s, 11.0 * s),
            (5.0 * s).into(),
        );
        frame.fill(&tip, Color::from_rgb(0.12, 0.15, 0.22));
        frame.stroke(&tip, Stroke::default().with_color(glow).with_width(2.0 * s));
    }

    fn draw_mic(&self, frame: &mut Frame, cx: f32, cy: f32, s: f32) {
        let glow = if self.muted {
            Color::from_rgb(0.957, 0.247, 0.369)
        } else {
            Color::from_rgb(0.22, 0.74, 0.97)
        };

        frame.fill(
            &Path::circle(Point::new(cx, cy - 12.0 * s), 84.0 * s),
            Color { a: 0.09, ..glow },
        );

        // Cápsula
        let capsule = Path::rounded_rectangle(
            Point::new(cx - 28.0 * s, cy - 82.0 * s),
            Size::new(56.0 * s, 104.0 * s),
            (28.0 * s).into(),
        );
        frame.fill(&capsule, Color::from_rgb(0.10, 0.13, 0.18));
        frame.stroke(
            &capsule,
            Stroke::default()
                .with_color(Color::from_rgb(0.24, 0.30, 0.40))
                .with_width(2.2 * s),
        );

        // LED de estado
        frame.fill(&Path::circle(Point::new(cx, cy - 4.0 * s), 5.0 * s), glow);

        // Soporte + base
        let stem = Path::line(
            Point::new(cx, cy + 24.0 * s),
            Point::new(cx, cy + 78.0 * s),
        );
        frame.stroke(
            &stem,
            Stroke::default()
                .with_color(Color::from_rgb(0.24, 0.30, 0.40))
                .with_width(6.0 * s),
        );

        let base = Path::rounded_rectangle(
            Point::new(cx - 44.0 * s, cy + 74.0 * s),
            Size::new(88.0 * s, 16.0 * s),
            (8.0 * s).into(),
        );
        frame.fill(&base, Color::from_rgb(0.10, 0.13, 0.18));
        frame.stroke(
            &base,
            Stroke::default()
                .with_color(Color::from_rgb(0.24, 0.30, 0.40))
                .with_width(2.2 * s),
        );
    }
}
