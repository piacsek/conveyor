use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};

use crate::app::K9sTarget;
use crate::text::{cells, truncate};

pub struct Splash<'a>(pub &'a K9sTarget);

impl Widget for Splash<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let target = self.0;
        let place = [target.context.as_str(), target.namespace.as_str()]
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join(" / ");
        let lines: Vec<Line> = [format!("Opening k9s on {}", target.env), place]
            .into_iter()
            .filter(|line| !line.is_empty())
            .map(|line| Line::from(truncate(&line, usize::from(area.width))))
            .collect();
        let height = cells(lines.len()).min(area.height);
        let top = area.y + (area.height - height) / 2;
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .render(Rect::new(area.x, top, area.width, height), buf);
    }
}
