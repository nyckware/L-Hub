use iced::futures::{SinkExt, Stream, StreamExt, channel::mpsc};
use ksni::blocking::TrayMethods;

#[derive(Debug, Clone, Copy)]
pub enum TrayEvent {
    Show,
    Quit,
}

struct LHubTray {
    tx: mpsc::UnboundedSender<TrayEvent>,
}

impl ksni::Tray for LHubTray {
    fn id(&self) -> String {
        "l-hub".to_string()
    }

    fn title(&self) -> String {
        "L-Hub".to_string()
    }

    fn icon_name(&self) -> String {
        "l-hub".to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![build_tray_icon_32()]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.unbounded_send(TrayEvent::Show);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: "Open L-Hub".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.unbounded_send(TrayEvent::Show);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.unbounded_send(TrayEvent::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Renders a crisp 32x32 ARGB32 (big-endian) L-Hub icon for StatusNotifierItem trays.
fn build_tray_icon_32() -> ksni::Icon {
    const SIZE: usize = 32;
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    let c = 16.0f32;
    let half = 15.0f32;
    let r = 6.5f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = ((x as f32 + 0.5 - c).abs() - (half - r)).max(0.0);
            let dy = ((y as f32 + 0.5 - c).abs() - (half - r)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - r;
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            let in_l_vert = (10..14).contains(&x) && (8..24).contains(&y);
            let in_l_horiz = (10..22).contains(&x) && (20..24).contains(&y);
            let in_dot = (16..20).contains(&x) && (15..19).contains(&y);

            let (cr, cg, cb) = if in_l_vert || in_l_horiz {
                (243u8, 245u8, 249u8)
            } else if in_dot {
                (34u8, 211u8, 238u8)
            } else {
                (16u8, 20u8, 29u8)
            };

            data.extend_from_slice(&[(alpha * 255.0).round() as u8, cr, cg, cb]);
        }
    }

    ksni::Icon {
        width: SIZE as i32,
        height: SIZE as i32,
        data,
    }
}

pub fn subscription() -> iced::Subscription<TrayEvent> {
    iced::Subscription::run(tray_stream)
}

fn tray_stream() -> impl Stream<Item = TrayEvent> {
    iced::stream::channel(16, |mut output| async move {
        let (tx, mut rx) = mpsc::unbounded::<TrayEvent>();
        let _handle = LHubTray { tx }.spawn();

        while let Some(ev) = rx.next().await {
            if output.send(ev).await.is_err() {
                break;
            }
        }
    })
}
