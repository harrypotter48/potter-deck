//! Paint a VT screen using native AppKit text and colors.
use super::{INSET, TerminalView, rect};
use alacritty_terminal::index::Point;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::point_to_viewport;
use alacritty_terminal::vte::ansi::{Color, CursorShape, Rgb};
use objc2::{DefinedClass, MainThreadOnly, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSCompositingOperation, NSFontAttributeName, NSFontManager, NSFontTraitMask, NSForegroundColorAttributeName,
    NSRectFillUsingOperation, NSStringDrawing,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSString};
use potterdeck::config::{self, Config};
use potterdeck::session::{Links, Session, palette_color};
use std::collections::HashMap;

impl TerminalView {
    pub(super) fn draw_contents(&self) {
        let state = self.ivars();
        let config = config::current();
        let (bg, cursor_rgb, border) = (config.background, config.cursor, config.border_width);
        let (cell_width, cell_height) = (state.cell_width.get(), state.cell_height.get());
        let bounds = self.bounds();
        let focused = self.has_keyboard_focus();
        let mut painter = Painter {
            view: self,
            attributes: HashMap::new(),
            colors: HashMap::new(),
        };
        painter.clear(bounds, bg, config.window_opacity);

        match &state.session {
            Err(error) => painter.text(error, NSPoint::new(INSET, INSET), cursor_rgb, false),
            Ok(session) => {
                let links = if state.editor { Links::default() } else { session.viewport_links() };
                let hot = self.hot_link(&links);
                let (cells, cursor) = screen(session, &config, &links);
                for cell in cells {
                    let origin = self.cell_origin(cell.point);
                    if cell.background != bg {
                        painter.fill(
                            rect(
                                origin.x,
                                origin.y,
                                cell_width * cell.width,
                                cell_height,
                            ),
                            cell.background,
                        );
                    }
                    if !cell.text.is_empty() {
                        painter.text(&cell.text, origin, cell.foreground, cell.link.is_some());
                    }
                    if cell.underline || (cell.link.is_some() && cell.link == hot) {
                        painter.fill(
                            rect(
                                origin.x,
                                origin.y + cell_height - 2.0,
                                cell_width * cell.width,
                                1.0,
                            ),
                            cell.foreground,
                        );
                    }
                }
                if let Some((point, shape)) = cursor.filter(|_| focused && session.alive()) {
                    let origin = self.cell_origin(point);
                    let w = cell_width;
                    let h = cell_height;
                    let cursor = match shape {
                        CursorShape::Beam => rect(origin.x, origin.y, 1.0, h),
                        _ => rect(origin.x, origin.y + h - 2.0, w, 2.0),
                    };
                    painter.fill(cursor, cursor_rgb);
                }
                if !session.alive() {
                    let y = (bounds.size.height - cell_height - border).max(INSET);
                    painter.fill(rect(INSET, y, 165.0, cell_height), bg);
                    painter.text("Sesión finalizada", NSPoint::new(INSET, y), cursor_rgb, false);
                }
            }
        }

        if focused {
            for edge in [
                rect(0.0, 0.0, bounds.size.width, border),
                rect(0.0, bounds.size.height - border, bounds.size.width, border),
                rect(0.0, 0.0, border, bounds.size.height),
                rect(bounds.size.width - border, 0.0, border, bounds.size.height),
            ] {
                painter.fill(edge, config.border_color);
            }
        }
    }

    fn cell_origin(&self, point: Point<usize>) -> NSPoint {
        NSPoint::new(
            INSET + point.column.0 as f64 * self.ivars().cell_width.get(),
            INSET + point.line as f64 * self.ivars().cell_height.get(),
        )
    }
}

struct DrawCell {
    point: Point<usize>,
    text: String,
    foreground: Rgb,
    background: Rgb,
    width: f64,
    underline: bool,
    link: Option<usize>,
}

type Attributes = NSDictionary<NSString, AnyObject>;
type ScreenCursor = Option<(Point<usize>, CursorShape)>;

fn screen(session: &Session, config: &Config, links: &Links) -> (Vec<DrawCell>, ScreenCursor) {
    let terminal = session.terminal.lock();
    let content = terminal.renderable_content();
    let cursor = point_to_viewport(content.display_offset, content.cursor.point)
        .filter(|_| content.cursor.shape != CursorShape::Hidden)
        .map(|point| (point, content.cursor.shape));
    let resolve = |color: Color| match color {
        Color::Spec(rgb) => rgb,
        Color::Named(name) => content.colors[name].unwrap_or_else(|| palette_color(name as usize)),
        Color::Indexed(index) => {
            content.colors[index as usize].unwrap_or_else(|| palette_color(index as usize))
        }
    };
    let cells = content
        .display_iter
        .filter_map(|entry| {
            let cell = entry.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                return None;
            }
            let mut foreground = resolve(cell.fg);
            let mut background = resolve(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut foreground, &mut background);
            }
            if content
                .selection
                .as_ref()
                .is_some_and(|range| range.contains(entry.point))
            {
                background = config.selection;
            }
            let underline = cell.flags.contains(Flags::UNDERLINE);
            let mut text = String::new();
            if cell.c != ' ' && !cell.flags.contains(Flags::HIDDEN) {
                text.push(cell.c);
                if let Some(extra) = cell.zerowidth() {
                    text.extend(extra);
                }
            }
            if text.is_empty() && background == config.background && !underline {
                return None;
            }
            let point = point_to_viewport(content.display_offset, entry.point)?;
            Some(DrawCell {
                link: links.id_at(point),
                point,
                text,
                foreground,
                background,
                underline,
                width: if cell.flags.contains(Flags::WIDE_CHAR) {
                    2.0
                } else {
                    1.0
                },
            })
        })
        .collect();
    (cells, cursor)
}

struct Painter<'a> {
    view: &'a TerminalView,
    attributes: HashMap<([u8; 3], bool), Retained<Attributes>>,
    colors: HashMap<[u8; 3], Retained<NSColor>>,
}

impl Painter<'_> {
    fn color(&mut self, rgb: Rgb) -> Retained<NSColor> {
        self.colors
            .entry([rgb.r, rgb.g, rgb.b])
            .or_insert_with(|| {
                NSColor::colorWithSRGBRed_green_blue_alpha(
                    f64::from(rgb.r) / 255.0,
                    f64::from(rgb.g) / 255.0,
                    f64::from(rgb.b) / 255.0,
                    1.0,
                )
            })
            .clone()
    }

    /// Paints the default background with the window opacity, replacing what was there.
    fn clear(&mut self, area: NSRect, rgb: Rgb, opacity: f64) {
        if opacity >= 1.0 {
            return self.fill(area, rgb);
        }
        let color = NSColor::colorWithSRGBRed_green_blue_alpha(
            f64::from(rgb.r) / 255.0,
            f64::from(rgb.g) / 255.0,
            f64::from(rgb.b) / 255.0,
            opacity,
        );
        color.setFill();
        NSRectFillUsingOperation(area, NSCompositingOperation::Copy);
    }

    fn fill(&mut self, area: NSRect, rgb: Rgb) {
        self.color(rgb).setFill();
        NSBezierPath::fillRect(area);
    }

    fn text(&mut self, text: &str, origin: NSPoint, rgb: Rgb, italic: bool) {
        let color = self.color(rgb);
        let attributes = self
            .attributes
            .entry(([rgb.r, rgb.g, rgb.b], italic))
            .or_insert_with(|| {
                let font = self.view.ivars().font.borrow();
                let font = if italic {
                    NSFontManager::sharedFontManager(self.view.mtm()).convertFont_toHaveTrait(&font, NSFontTraitMask::ItalicFontMask)
                } else {
                    font.clone()
                };
                let font: &AnyObject = &font;
                let color: &AnyObject = &color;
                unsafe {
                    NSDictionary::from_slices(
                        &[NSFontAttributeName, NSForegroundColorAttributeName],
                        &[font, color],
                    )
                }
            });
        unsafe { NSString::from_str(text).drawAtPoint_withAttributes(origin, Some(attributes)) };
    }
}
