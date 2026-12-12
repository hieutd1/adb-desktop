use adb_core::Adb;
use alacritty_terminal::{
    Term,
    event::VoidListener,
    grid::Dimensions,
    index::{Column, Line},
    vte::ansi::{Color, Processor},
};
use gpui::*;
use portable_pty::{CommandBuilder, MasterPty, PtySize};
use std::{
    io::{Read, Write},
    sync::mpsc,
};

#[derive(Clone, Copy, PartialEq)]
struct Size(usize, usize);
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}
impl Size {
    fn pty(self) -> PtySize {
        PtySize {
            cols: self.0 as u16,
            rows: self.1 as u16,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}
pub struct Session {
    pub serial: String,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    master: Box<dyn MasterPty + Send>,
    input: mpsc::SyncSender<Vec<u8>>,
    out: mpsc::Receiver<Vec<u8>>,
    term: Term<VoidListener>,
    parser: Processor,
    size: Size,
    pub closed: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Session {
    pub fn open(adb: Adb) -> anyhow::Result<Self> {
        let size = Size(90, 28);
        let pair = portable_pty::native_pty_system().openpty(size.pty())?;
        let mut c = CommandBuilder::new(adb.bin);
        c.args(["-s", &adb.serial, "shell", "-tt"]);
        c.env("TERM", "xterm-256color");
        let mut read = pair.master.try_clone_reader()?;
        let mut write = pair.master.take_writer()?;
        let child = pair.slave.spawn_command(c)?;
        let (tx, out) = mpsc::sync_channel(64);
        let (input, rx) = mpsc::sync_channel::<Vec<u8>>(128);
        std::thread::spawn(move || {
            let mut buf = [0; 8192];
            while let Ok(n) = read.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            for data in rx {
                if write.write_all(&data).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            serial: adb.serial,
            child,
            master: pair.master,
            input,
            out,
            term: Term::new(Default::default(), &size, VoidListener),
            parser: Processor::new(),
            size,
            closed: false,
        })
    }
    pub fn poll(&mut self) -> bool {
        let mut dirty = false;
        for _ in 0..16 {
            match self.out.try_recv() {
                Ok(data) => {
                    self.parser.advance(&mut self.term, &data);
                    dirty = true
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    if !self.closed {
                        self.closed = true;
                        dirty = true
                    }
                    break;
                }
                _ => break,
            }
        }
        dirty
    }
    pub fn resize(&mut self, w: f32, h: f32, font: f32) {
        let size = Size(
            (w / (font * 0.61)).max(10.) as usize,
            (h / (font + 5.)).max(4.) as usize,
        );
        if self.size != size {
            self.size = size;
            self.term.resize(size);
            let _ = self.master.resize(size.pty());
        }
    }
    pub fn key(&self, k: &Keystroke, cx: &App) {
        let s = match k.key.as_str() {
            "v" if k.modifiers.platform || k.modifiers.control && k.modifiers.shift => cx
                .read_from_clipboard()
                .and_then(|c| c.text())
                .unwrap_or_default(),
            _ if k.modifiers.platform => return,
            k1 if k.modifiers.control && k1.len() == 1 => {
                ((k1.as_bytes()[0] & 31) as char).to_string()
            }
            "enter" => "\r".into(),
            "backspace" => "\x7f".into(),
            "tab" => "\t".into(),
            "escape" => "\x1b".into(),
            "space" => " ".into(),
            "up" => "\x1b[A".into(),
            "down" => "\x1b[B".into(),
            "right" => "\x1b[C".into(),
            "left" => "\x1b[D".into(),
            _ => k.key_char.clone().unwrap_or_default(),
        };
        let _ = self.input.try_send(s.into_bytes());
    }
    pub fn lines(&self) -> usize {
        self.term.grid().total_lines()
    }
    pub fn row(&self, i: usize) -> (String, Vec<(std::ops::Range<usize>, HighlightStyle)>) {
        let g = self.term.grid();
        let l = Line(i as i32 - g.history_size() as i32);
        let mut text = String::new();
        let mut styles = vec![];
        for j in 0..self.size.0 {
            let c = &g[l][Column(j)];
            let start = text.len();
            text.push(c.c);
            let color = match c.fg {
                Color::Spec(c) => Some((c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32),
                Color::Named(n) => palette(n as usize),
                Color::Indexed(i) => palette(i as usize),
            };
            let cursor = g.cursor.point.line == l && g.cursor.point.column == Column(j);
            if color.is_some() || cursor {
                styles.push((
                    start..text.len(),
                    HighlightStyle {
                        color: color.map(|v| rgb(v).into()),
                        background_color: cursor.then(|| rgb(0x348575).into()),
                        ..Default::default()
                    },
                ))
            }
        }
        (text, styles)
    }
}
fn palette(i: usize) -> Option<u32> {
    if i >= 16 {
        return None;
    }
    Some(
        [
            0x777777, 0xff7788, 0x6fd9aa, 0xfac66a, 0x80afff, 0xd897ef, 0x74d9ee, 0xffffff,
        ][i % 8],
    )
}
