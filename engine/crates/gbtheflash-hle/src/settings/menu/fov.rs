//! The Picture page's per-view FOV sliders. Preview changes through the
//! camera's live value, saving only on confirmation or mouse release.

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::{
    BACK, Band, CONFIRM, DOWN, LABEL_AT, LEFT, RIGHT, Row, State, Tone, UP, VALUE_AT, WHEN_AT,
};
use super::{change, mnk, overlay, pick, span};
use crate::settings::{Opt, RUN_OUTPUT, ours};

const START: u16 = VALUE_AT;
const END: u16 = WHEN_AT - 3;
const RESET: &str = "[Repor]";

pub(super) fn row(opt: &Opt, selected: bool, edit: Option<usize>) -> Row {
    let value = edit.map_or(opt.wanted, pick);
    // Os pontos do controle correspondem apenas aos graus do catálogo.
    let choice = value
        .or_else(|| crate::settings::display_preferred(opt.def))
        .unwrap_or(0);
    let last = opt.def.choices.len().saturating_sub(1).max(1);
    let mark = (choice * usize::from(u16::MAX) / last) as u16;
    Row {
        band: Band::Slider {
            selected,
            start: START,
            end: END,
            mark,
        },
        spans: vec![
            span(
                LABEL_AT,
                opt.def.label,
                if selected { Tone::Heading } else { Tone::Text },
            ),
            span(27, opt.text(value), Tone::Value),
            span(
                WHEN_AT,
                RESET,
                if value.is_some() {
                    Tone::Text
                } else {
                    Tone::Dim
                },
            ),
            if crate::camera_fov::available() {
                span(WHEN_AT + 9, "agora", Tone::Now)
            } else {
                span(WHEN_AT + 9, "inativo", Tone::Fixed)
            },
        ],
    }
}

pub(super) struct Slider {
    row: usize,
    option: usize,
    held: bool,
    dragging: bool,
    /// Panel row, option-list row and setting index, respectively.
    visible: Vec<(usize, usize, usize)>,
}

impl Slider {
    pub(super) fn new(row: usize, option: usize) -> Self {
        // A press that predates the row becoming visible cannot start a drag.
        Self {
            row,
            option,
            held: true,
            dragging: false,
            visible: Vec::new(),
        }
    }

    pub(super) fn visible(
        previous: Option<Self>,
        rows: &[(usize, usize, usize)],
        cursor: usize,
        editing: bool,
    ) -> Option<Self> {
        let &(_, row, option) = rows
            .iter()
            .find(|&&(_, _, o)| {
                previous
                    .as_ref()
                    .is_some_and(|p| (p.dragging || editing) && p.option == o)
            })
            .or_else(|| rows.iter().find(|&&(_, r, _)| r == cursor))
            .or_else(|| rows.first())?;
        let mut slider = match previous {
            Some(p) if p.option == option => p,
            _ => Self::new(row, option),
        };
        slider.row = row;
        slider.visible = rows.to_vec();
        Some(slider)
    }
}

fn preview(s: &mut State, o: usize, index: usize) {
    let def = s.opts[o].def;
    s.menu.edit = Some(index);
    let selected = pick(index).or_else(|| crate::settings::display_preferred(def));
    ours(def.target, selected.map(|i| def.choices[i].value));
}

pub(super) fn cancel(s: &mut State) {
    if let Some(slider) = &mut s.menu.slider
        && s.menu.cursor[s.menu.page] == slider.row
        && s.menu.edit.take().is_some()
    {
        slider.dragging = false;
        let opt = &s.opts[slider.option];
        ours(opt.def.target, opt.written());
    }
}

pub(super) fn adjust(s: &mut State, o: usize, index: usize, act: u32) {
    if act & BACK != 0 {
        cancel(s);
    } else if act & CONFIRM != 0 {
        s.menu.edit = None;
        if let Some(slider) = &mut s.menu.slider {
            slider.dragging = false;
        }
        change(s, o, pick(index));
    } else if act & DOWN != 0 {
        preview(s, o, 0);
    } else if act & LEFT != 0 {
        preview(s, o, index.saturating_sub(1).max(1));
    } else if act & (RIGHT | UP) != 0 {
        preview(s, o, (index + 1).min(s.opts[o].def.choices.len()));
    }
}

fn cursor() -> Option<[f32; 2]> {
    let mut pid = 0;
    let mut point = POINT::default();
    let mut rect = RECT::default();
    // SAFETY: query only the foreground client of this process. All output
    // pointers refer to stack storage valid for the duration of each call.
    unsafe {
        let hwnd = wm::GetForegroundWindow();
        if hwnd.is_null()
            || wm::GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid != std::process::id()
            || wm::GetClientRect(hwnd, &mut rect) == 0
            || rect.right <= 0
            || rect.bottom <= 0
            || wm::GetCursorPos(&mut point) == 0
            || ScreenToClient(hwnd, &mut point) == 0
        {
            return None;
        }
    }
    Some([
        point.x as f32 / rect.right as f32,
        point.y as f32 / rect.bottom as f32,
    ])
}

/// No wheel, capture or cursor changes. Only poll the button while the
/// slider is visible and no other setting is being edited.
pub(super) fn mouse(s: &mut State) -> bool {
    let Some(slider) = &mut s.menu.slider else {
        return false;
    };
    if !mnk::enabled() {
        return false;
    }
    if s.menu.edit.is_some() && s.menu.cursor[s.menu.page] != slider.row {
        return false;
    }
    // SAFETY: read the held bit of the left button, never the press latch.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) } < 0;
    let held = std::mem::replace(&mut slider.held, down);
    if !slider.dragging && (!down || held) {
        return false;
    }
    let output = RUN_OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).size;
    let Some((row, column)) =
        cursor().and_then(|p| overlay::menu_slider_at(output, p, slider.dragging))
    else {
        let cancel_drag = slider.dragging;
        if cancel_drag {
            cancel(s);
        }
        return cancel_drag;
    };
    if !slider.dragging {
        let Some(&(_, option_row, option)) = slider.visible.iter().find(|&&(r, _, _)| r == row)
        else {
            return false;
        };
        if s.menu.edit.is_some() && slider.option != option {
            cancel(s);
        }
        let slider = s.menu.slider.as_mut().unwrap();
        slider.row = option_row;
        slider.option = option;
    }
    drag(s, column, down)
}

fn drag(s: &mut State, column: f32, down: bool) -> bool {
    let Some(slider) = &mut s.menu.slider else {
        return false;
    };
    let o = slider.option;
    let (start, end) = (f32::from(START), f32::from(END));
    let reset =
        (f32::from(WHEN_AT)..f32::from(WHEN_AT) + RESET.chars().count() as f32).contains(&column);
    if !slider.dragging && !reset && !(start..=end).contains(&column) {
        return false;
    }
    s.menu.cursor[s.menu.page] = slider.row;
    s.menu.note = None;
    if !slider.dragging && reset {
        preview(s, o, 0);
        adjust(s, o, 0, CONFIRM);
        return true;
    }
    let last = s.opts[o].def.choices.len().saturating_sub(1);
    let fraction = ((column - start) / (end - start)).clamp(0.0, 1.0);
    let index = 1 + (fraction * last as f32).round() as usize;
    let changed = s.menu.edit != Some(index) || !slider.dragging;
    slider.dragging = down;
    if changed {
        preview(s, o, index);
    }
    if !down {
        adjust(s, o, index, CONFIRM);
    }
    changed || !down
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::menu::{Menu, act_on, close, show};
    use crate::settings::{file, fov, parse};
    use gbtheflash_game::settings::{FovView, SETTINGS, Target};

    #[test]
    fn fov_previews_cancel_save_and_reset_without_changing_camera_mode() {
        let def = SETTINGS
            .iter()
            .find(|d| d.target == Target::Fov(FovView::FirstOnFoot))
            .unwrap();
        let path =
            std::env::temp_dir().join(format!("gbtheflash-fov-menu-{}.ini", std::process::id()));
        let text = "[picture]\nfirst_person = off\n; preserve this\nfov_first_on_foot = 91\n";
        let saved = parse(def, "91").unwrap();
        let default_pick = crate::settings::preferred(def);
        let default_value = default_pick.map(|i| def.choices[i].value as f32);
        let default_text = default_pick.map_or("default", |i| def.choices[i].text);
        let mut s = State {
            path: path.clone(),
            file: file::File::parse(text),
            opts: vec![Opt {
                def,
                wanted: saved,
                running: saved,
                profile: None,
                queued: None,
                title: None,
                env: None,
            }],
            menu: Menu {
                open: true,
                page: super::super::CAMERA_PAGE,
                ..Menu::default()
            },
            manager: None,
            live: false,
            applied: false,
        };
        let rendered = row(&s.opts[0], true, None);
        assert!(
            usize::from(rendered.spans[0].column) + rendered.spans[0].text.chars().count()
                < usize::from(rendered.spans[1].column)
        );
        assert!(
            usize::from(rendered.spans[1].column) + rendered.spans[1].text.chars().count()
                < usize::from(START)
        );
        ours(def.target, s.opts[0].written());
        assert_eq!(fov(FovView::FirstOnFoot), Some(91.0));
        show(&mut s);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::write(&path, text).unwrap();
            let lock = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            act_on(&mut s, CONFIRM);
            act_on(&mut s, RIGHT);
            assert_eq!(fov(FovView::FirstOnFoot), Some(92.0));
            act_on(&mut s, CONFIRM);
            assert!(
                !s.menu
                    .note
                    .as_deref()
                    .unwrap_or_default()
                    .contains("Não foi possível salvar")
            );
            let expected = text.replace("91", "92");
            assert_eq!(s.opts[0].wanted, parse(def, "92").unwrap());
            assert_eq!(s.opts[0].running, parse(def, "92").unwrap());
            assert_eq!(fov(FovView::FirstOnFoot), Some(92.0));
            assert_eq!(s.file.text(), expected);
            assert!(crate::settings::settings_pending_path(&path).is_file());
            drop(lock);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            assert_eq!(
                crate::settings::recover_pending_settings(&path).as_deref(),
                Some(expected.as_str())
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
            assert!(!crate::settings::settings_pending_path(&path).exists());
            std::fs::write(&path, text).unwrap();
            s.file = file::File::parse(text);
            s.opts[0].wanted = saved;
            s.opts[0].running = saved;
            ours(def.target, Some(91.0));
            assert_eq!(fov(FovView::FirstOnFoot), Some(91.0));
        }
        act_on(&mut s, CONFIRM);
        act_on(&mut s, RIGHT);
        assert_eq!(fov(FovView::FirstOnFoot), Some(92.0));
        assert_eq!(s.file.text(), text);
        act_on(&mut s, BACK);
        assert_eq!(fov(FovView::FirstOnFoot), Some(91.0));
        act_on(&mut s, CONFIRM);
        act_on(&mut s, DOWN);
        assert_eq!(fov(FovView::FirstOnFoot), default_value);
        close(&mut s);
        assert_eq!(fov(FovView::FirstOnFoot), Some(91.0));
        assert!(!mouse(&mut s));
        assert!(!drag(&mut s, 50.0, true));
        assert_eq!(s.file.text(), text);

        s.menu.open = true;
        show(&mut s);
        assert!(!drag(&mut s, 3.0, true));
        assert!(drag(&mut s, f32::from(START), true));
        assert_eq!(fov(FovView::FirstOnFoot), Some(def.choices[0].value as f32));
        for (i, choice) in def.choices.iter().enumerate() {
            let fraction = i as f32 / (def.choices.len() - 1) as f32;
            let column = f32::from(START) + f32::from(END - START) * fraction;
            assert_eq!(drag(&mut s, column, true), i != 0);
            assert_eq!(fov(FovView::FirstOnFoot), Some(choice.value as f32));
        }
        assert_eq!(s.file.text(), text);
        assert!(drag(&mut s, 80.0, false));
        assert_eq!(fov(FovView::FirstOnFoot), Some(120.0));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            text.replace("91", "120")
        );

        act_on(&mut s, CONFIRM);
        act_on(&mut s, RIGHT);
        assert_eq!(fov(FovView::FirstOnFoot), Some(120.0));
        act_on(&mut s, DOWN);
        act_on(&mut s, CONFIRM);
        assert_eq!(fov(FovView::FirstOnFoot), default_value);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            text.replace("91", default_text)
        );
        act_on(&mut s, CONFIRM);
        act_on(&mut s, RIGHT);
        act_on(&mut s, CONFIRM);
        assert_eq!(fov(FovView::FirstOnFoot), default_value.map(|v| v + 1.0));
        assert!(drag(&mut s, f32::from(WHEN_AT) + 1.0, true));
        assert_eq!(fov(FovView::FirstOnFoot), default_value);
        assert_eq!(s.opts[0].running, default_pick);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            text.replace("91", default_text)
        );
        close(&mut s);
        std::fs::remove_file(path).unwrap();
    }
}
