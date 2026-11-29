//! Color palettes. `Theme` is a flat struct of ratatui `Color`s; the app holds
//! one and cycles through `ALL` with `t`.

use ratatui::style::Color;

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub fg: Color,
    pub dim: Color,
    pub border: Color,
    pub accent: Color,
    pub sel_bg: Color,
    pub sel_fg: Color,
    pub ok: Color,
    pub err: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const MOCHA: Theme = Theme {
    name: "Mocha",
    bg: rgb(0x1e1e2e),
    fg: rgb(0xcdd6f4),
    dim: rgb(0x6c7086),
    border: rgb(0x45475a),
    accent: rgb(0x89b4fa),
    sel_bg: rgb(0x313244),
    sel_fg: rgb(0xf5e0dc),
    ok: rgb(0xa6e3a1),
    err: rgb(0xf38ba8),
};

pub const GRUVBOX: Theme = Theme {
    name: "Gruvbox",
    bg: rgb(0x282828),
    fg: rgb(0xebdbb2),
    dim: rgb(0x928374),
    border: rgb(0x504945),
    accent: rgb(0xfabd2f),
    sel_bg: rgb(0x3c3836),
    sel_fg: rgb(0xfbf1c7),
    ok: rgb(0xb8bb26),
    err: rgb(0xfb4934),
};

pub const NORD: Theme = Theme {
    name: "Nord",
    bg: rgb(0x2e3440),
    fg: rgb(0xd8dee9),
    dim: rgb(0x4c566a),
    border: rgb(0x434c5e),
    accent: rgb(0x88c0d0),
    sel_bg: rgb(0x3b4252),
    sel_fg: rgb(0xeceff4),
    ok: rgb(0xa3be8c),
    err: rgb(0xbf616a),
};

pub const DRACULA: Theme = Theme {
    name: "Dracula",
    bg: rgb(0x282a36),
    fg: rgb(0xf8f8f2),
    dim: rgb(0x6272a4),
    border: rgb(0x44475a),
    accent: rgb(0xbd93f9),
    sel_bg: rgb(0x44475a),
    sel_fg: rgb(0xf8f8f2),
    ok: rgb(0x50fa7b),
    err: rgb(0xff5555),
};

pub const PAPER: Theme = Theme {
    name: "Paper",
    bg: rgb(0xf8f5ed),
    fg: rgb(0x202124),
    dim: rgb(0x6f6a60),
    border: rgb(0xc9c1b3),
    accent: rgb(0x176f8f),
    sel_bg: rgb(0xdfeeea),
    sel_fg: rgb(0x102a2d),
    ok: rgb(0x2f7d32),
    err: rgb(0xb3261e),
};

pub const ALL: [Theme; 5] = [PAPER, MOCHA, GRUVBOX, NORD, DRACULA];
