//! The F8 cheats menu, drawn in the F1 menu's box (`menu.rs`): a search of the title's memory for a value,
//! the values kept from it (set, frozen), and the lines mods added (`crate::cheats`).
//!
//! How a value is found: type what the game shows (the money, the health) and press Enter; spend or lose
//! some, type the new value, Enter again; a few searches leave one place. Enter on it keeps it; on a kept
//! value Enter sets the number typed, Left/Right freezes it (infinite health), Delete forgets it.
//! When nothing is typed, the lines CHANGED, UNCHANGED, WENT UP and WENT DOWN narrow by how it moved.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_F1, VK_F8, VK_LEFT, VK_OEM_MINUS,
    VK_OEM_PERIOD, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::{Line, ROWS, Tone, title_line};
use crate::cheats::{self, CHEATS_OPEN, Kind, Narrow};

/// The places listed one by one once a search has this many or fewer.
const LISTED: usize = 8;

/// Keys pressed, gathered every 10 ms (as the F1 menu's): F8, the arrows, Enter, Esc, Backspace,
/// Delete, the digits of the top row, '.' and '-'. (The keypad's digits mark problems.)
fn keys() -> &'static Mutex<Vec<u16>> {
    static KEYS: OnceLock<Mutex<Vec<u16>>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let _ = std::thread::Builder::new().name("cheats menu keys".into()).spawn(|| {
            let mut watched: Vec<u16> = vec![VK_F8, VK_F1, VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN, VK_ESCAPE, VK_BACK, VK_DELETE, VK_OEM_PERIOD, VK_OEM_MINUS];
            watched.extend(0x30..=0x39);
            let mut was = vec![false; watched.len()];
            loop {
                std::thread::sleep(Duration::from_millis(10));
                let mut process = 0;
                // SAFETY: plain queries; room for the answer.
                unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
                let ours = process == std::process::id();
                for (i, &vk) in watched.iter().enumerate() {
                    // SAFETY: a plain query. The low bit: pressed since the last query, for presses shorter than
                    // 10 ms (keys sent by a program) that the poll would miss.
                    let state = unsafe { GetAsyncKeyState(i32::from(vk)) };
                    let down = ours && state < 0;
                    if ours && (down && !was[i] || !down && state & 1 != 0) {
                        // Only F8 while closed: the other keys are the game's then.
                        if vk == VK_F8 || CHEATS_OPEN.load(Ordering::Relaxed) {
                            keys().lock().unwrap_or_else(|e| e.into_inner()).push(vk);
                        }
                    }
                    was[i] = down;
                }
            }
        });
        Mutex::new(Vec::new())
    })
}

/// A line that can be picked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Kind,
    Value,
    New,
    Narrow(u8),
    Place(usize),
    Kept(usize),
    Mod(usize),
}

const NARROWS: [(&str, Narrow); 4] = [
    ("SEARCH AGAIN: CHANGED", Narrow::Changed),
    ("SEARCH AGAIN: UNCHANGED", Narrow::Unchanged),
    ("SEARCH AGAIN: WENT UP", Narrow::Up),
    ("SEARCH AGAIN: WENT DOWN", Narrow::Down),
];

pub(super) struct Page {
    at: Row,
    typed: String,
    kind: Kind,
    note: String,
    /// What was last drawn of the search (running, its share done, its places): drawn again when it moves.
    seen: (bool, u64, usize),
}

impl Page {
    pub(super) fn new() -> Page {
        let _ = keys();
        Page { at: Row::Value, typed: String::new(), kind: Kind::Whole, note: String::new(), seen: (false, 0, 0) }
    }

    pub(super) fn open() -> bool {
        CHEATS_OPEN.load(Ordering::Relaxed)
    }

    fn value(&self) -> Option<f64> {
        self.typed.parse::<f64>().ok().filter(|v| v.is_finite())
    }

    fn rows_picked(&self) -> Vec<Row> {
        let mut out = vec![Row::Kind, Row::Value, Row::New];
        let found = cheats::search().found.lock().unwrap_or_else(|e| e.into_inner());
        if found.kind.is_some() {
            out.extend((0..NARROWS.len() as u8).map(Row::Narrow));
            if (1..=LISTED).contains(&found.at.len()) {
                out.extend((0..found.at.len()).map(Row::Place));
            }
        }
        drop(found);
        out.extend((0..cheats::kept().len()).map(Row::Kept));
        out.extend((0..cheats::mod_lines().len()).map(Row::Mod));
        out
    }

    fn step(&mut self, by: isize) {
        let rows = self.rows_picked();
        let i = rows.iter().position(|r| *r == self.at).unwrap_or(1) as isize;
        let n = rows.len() as isize;
        self.at = rows[((i + by) % n + n) as usize % rows.len()];
    }

    /// Runs the keys pressed since the last frame; true when the box must be drawn again.
    pub(super) fn frame(&mut self) -> bool {
        let s = cheats::search();
        let now = (
            s.running.load(Ordering::Relaxed),
            s.done_bytes.load(Ordering::Relaxed) * 20 / s.all_bytes.load(Ordering::Relaxed).max(1),
            s.found.lock().unwrap_or_else(|e| e.into_inner()).at.len(),
        );
        let mut changed = std::mem::replace(&mut self.seen, now) != now;
        // Kept values are read again for the box twice a second while it is shown.
        if Self::open() && !cheats::kept().is_empty() {
            static TICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            changed |= TICK.fetch_add(1, Ordering::Relaxed) % 15 == 0;
        }
        let pressed = std::mem::take(&mut *keys().lock().unwrap_or_else(|e| e.into_inner()));
        for vk in pressed {
            changed = true;
            let open = Self::open();
            if vk == VK_F8 || (open && vk == VK_ESCAPE) {
                CHEATS_OPEN.store(!open && vk == VK_F8, Ordering::Relaxed);
                if !open {
                    crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed);
                }
                self.note.clear();
                continue;
            }
            if vk == VK_F1 {
                // The settings take the box.
                CHEATS_OPEN.store(false, Ordering::Relaxed);
                continue;
            }
            if !open {
                continue;
            }
            self.key(vk);
        }
        changed
    }

    fn key(&mut self, vk: u16) {
        match vk {
            VK_UP => self.step(-1),
            VK_DOWN => self.step(1),
            0x30..=0x39 => self.typed.push(char::from(vk as u8)),
            VK_OEM_PERIOD if !self.typed.contains('.') => self.typed.push('.'),
            VK_OEM_MINUS if self.typed.is_empty() => self.typed.push('-'),
            VK_BACK => {
                self.typed.pop();
            }
            VK_LEFT | VK_RIGHT => match self.at {
                Row::Kind => {
                    self.kind = if self.kind == Kind::Whole { Kind::Decimal } else { Kind::Whole };
                    cheats::forget();
                }
                Row::Kept(i) => self.freeze(i),
                _ => {}
            },
            VK_DELETE => {
                if let Row::Kept(i) = self.at {
                    let mut kept = cheats::kept();
                    if i < kept.len() {
                        kept.remove(i);
                    }
                    drop(kept);
                    self.at = Row::Value;
                }
            }
            VK_RETURN => self.enter(),
            _ => {}
        }
    }

    fn enter(&mut self) {
        let s = cheats::search();
        if s.running.load(Ordering::Relaxed) {
            self.note = "STILL SEARCHING: WAIT FOR IT".to_owned();
            return;
        }
        match self.at {
            Row::Kind => {}
            Row::Value | Row::New => {
                let Some(v) = self.value() else {
                    self.note = "TYPE THE VALUE THE GAME SHOWS FIRST (0-9, . AND -)".to_owned();
                    return;
                };
                let has = s.found.lock().unwrap_or_else(|e| e.into_inner()).kind == Some(self.kind);
                if self.at == Row::New || !has {
                    cheats::first(self.kind, v);
                    self.note = format!("SEARCHING FOR {}", self.typed);
                } else {
                    cheats::narrow(Narrow::Equal(v));
                    self.note = format!("SEARCHING AGAIN FOR {}", self.typed);
                }
                self.typed.clear();
            }
            Row::Narrow(i) => {
                let (name, how) = NARROWS[usize::from(i)];
                cheats::narrow(how);
                self.note = name.to_owned();
            }
            Row::Place(i) => {
                let found = s.found.lock().unwrap_or_else(|e| e.into_inner());
                if let (Some(&at), Some(kind)) = (found.at.get(i), found.kind) {
                    drop(found);
                    let mut kept = cheats::kept();
                    if !kept.iter().any(|k| k.at == at) {
                        kept.push(cheats::Kept { at, kind, frozen: None });
                    }
                    self.note = "KEPT: ENTER ON IT SETS THE VALUE TYPED, LEFT/RIGHT FREEZES".to_owned();
                }
            }
            Row::Kept(i) => {
                let Some(v) = self.value() else {
                    self.note = "TYPE A VALUE, THEN ENTER SETS IT".to_owned();
                    return;
                };
                let mut kept = cheats::kept();
                if let Some(k) = kept.get_mut(i) {
                    let raw = k.kind.raw(v);
                    cheats::write(k.at, &raw.to_le_bytes());
                    if k.frozen.is_some() {
                        k.frozen = Some(raw);
                    }
                    self.note = format!("SET TO {}", self.typed);
                }
                self.typed.clear();
            }
            Row::Mod(i) => {
                if let Some(line) = cheats::mod_lines().get_mut(i) {
                    line.run();
                }
            }
        }
    }

    fn freeze(&mut self, i: usize) {
        let mut kept = cheats::kept();
        let Some(k) = kept.get_mut(i) else { return };
        k.frozen = match k.frozen {
            Some(_) => None,
            None => match self.typed.parse::<f64>() {
                Ok(v) => Some(k.kind.raw(v)),
                Err(_) => cheats::now(k.at),
            },
        };
        self.note = if k.frozen.is_some() { "FROZEN: WRITTEN AGAIN EVERY FRAME".to_owned() } else { "NO LONGER FROZEN".to_owned() };
    }

    fn line(&self, row: Row, text: &str, value: &str) -> Line {
        let picked = row == self.at;
        let mut line = Line::new(if picked { Tone::Bar } else { Tone::Back });
        line.push(if picked { "> " } else { "  " }, Tone::Cursor);
        line.push(&format!("{text:<30}"), if picked { Tone::Picked } else { Tone::Label });
        line.push(value, Tone::Value);
        line
    }

    /// The box's lines (as many as the F1 menu's).
    pub(super) fn rows(&self) -> Vec<Line> {
        let mut out = vec![
            title_line("CHEATS", "F8 OR ESC CLOSES"),
            Line::plain(" TYPE THE VALUE THE GAME SHOWS, ENTER SEARCHES MEMORY FOR IT", Tone::Muted, Tone::Back),
            Line::new(Tone::Back),
        ];
        let s = cheats::search();
        let running = s.running.load(Ordering::Relaxed);
        let found = s.found.lock().unwrap_or_else(|e| e.into_inner());
        out.push(self.line(Row::Kind, "KIND OF VALUE", &format!("< {} >", self.kind.name())));
        out.push(self.line(Row::Value, "VALUE (TYPE IT)", &format!("{}_", self.typed)));
        out.push(self.line(Row::New, "NEW SEARCH", ""));
        let status = if running {
            let share = s.done_bytes.load(Ordering::Relaxed) * 100 / s.all_bytes.load(Ordering::Relaxed).max(1);
            format!("  SEARCHING... {share}%")
        } else if found.too_many {
            "  TOO MANY PLACES: SEARCH FOR A RARER VALUE".to_owned()
        } else if found.kind.is_some() {
            format!("  {} PLACES HOLD IT", found.at.len())
        } else {
            "  NO SEARCH YET".to_owned()
        };
        out.push(Line::plain(&status, if running { Tone::Note } else { Tone::Muted }, Tone::Back));
        if let Some(kind) = found.kind {
            for (i, (name, _)) in NARROWS.iter().enumerate() {
                out.push(self.line(Row::Narrow(i as u8), name, ""));
            }
            if (1..=LISTED).contains(&found.at.len()) {
                for (i, &at) in found.at.iter().enumerate() {
                    let v = cheats::now(at).map_or("?".to_owned(), |r| kind.shown(r));
                    out.push(self.line(Row::Place(i), &format!("PLACE {at:X}"), &format!("{v}  ENTER KEEPS")));
                }
            }
        }
        drop(found);
        let kept = cheats::kept().clone();
        if !kept.is_empty() {
            out.push(Line::plain(" KEPT VALUES   ENTER SETS  LEFT/RIGHT FREEZES  DEL FORGETS", Tone::Muted, Tone::Back));
            for (i, k) in kept.iter().enumerate() {
                let v = cheats::now(k.at).map_or("?".to_owned(), |r| k.kind.shown(r));
                let frozen = if k.frozen.is_some() { "  FROZEN" } else { "" };
                out.push(self.line(Row::Kept(i), &format!("KEPT {} {:X}", i + 1, k.at), &format!("{v}{frozen}")));
            }
        }
        let mods: Vec<(String, Option<bool>)> = cheats::mod_lines().iter().map(|l| (l.name.clone(), l.on)).collect();
        if !mods.is_empty() {
            out.push(Line::plain(" MODS", Tone::Muted, Tone::Back));
            for (i, (name, on)) in mods.iter().enumerate() {
                let v = match on {
                    Some(true) => "< ON >",
                    Some(false) => "< OFF >",
                    None => "ENTER",
                };
                let name: String = name.chars().filter(|c| c.is_ascii()).take(28).collect();
                out.push(self.line(Row::Mod(i), &name, v));
            }
        }
        // As many lines as the F1 menu's box: what does not fit is left out, the note stays last.
        let total = ROWS + 9;
        out.truncate(total - 2);
        while out.len() < total - 2 {
            out.push(Line::new(Tone::Back));
        }
        out.push(Line::plain(if self.note.is_empty() { " MODS: DLLS IN THE MODS FOLDER BESIDE VICTORY.EXE" } else { &self.note }, Tone::Note, Tone::Back));
        out.push(Line::plain(" NUMBERS ON THE TOP ROW. THE KEYPAD MARKS PROBLEMS.", Tone::Muted, Tone::Back));
        out
    }
}
