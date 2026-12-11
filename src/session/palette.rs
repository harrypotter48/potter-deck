//! Color lookup shared by VT color queries and the AppKit renderer.
use alacritty_terminal::vte::ansi::Rgb;

pub fn palette_color(index: usize) -> Rgb {
    match index {
        0..=15 => crate::config::current().ansi[index],
        16..=231 => {
            let index = index - 16;
            let channel = |x: usize| if x == 0 { 0 } else { (55 + 40 * x) as u8 };
            Rgb {
                r: channel(index / 36),
                g: channel(index / 6 % 6),
                b: channel(index % 6),
            }
        }
        232..=255 => {
            let gray = (8 + 10 * (index - 232)) as u8;
            Rgb {
                r: gray,
                g: gray,
                b: gray,
            }
        }
        257 => crate::config::current().background,
        258 => crate::config::current().cursor,
        _ => crate::config::current().foreground,
    }
}
