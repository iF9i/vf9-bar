//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty: it could be chosen, and is not.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
pub fn end_question(st: &State, exe: &str) -> String {
    tr("End {}? Unsaved work is lost.").replace("{}", &st.app_name(exe))
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    // A second click under the pointer lands on the question, not the action.
    let confirm = |question: String, glyph, label: &str, act| vec![i(QUESTION, &question, Act::None), None, bad(glyph, label, act), i(g::CLOSE, tr("Cancel"), Act::None)];
    let update = || if st.update.newer().is_some() { i(g::DOWNLOAD, tr("Update VF9 Bar"), Act::Open(What::Update)) } else { i(g::REFRESH, tr("Check for updates"), Act::CheckForUpdates) };
    match m {
        Menu::PlaylistOrder => super::playlists::choices(st).into_iter().map(|(label, on, change)| i(if on { g::CHECK } else { NONE }, label, Act::Set(change))).collect(),
        Menu::SongOrder => {
            let newest = st.music.newest_first();
            [(tr("Newest first"), true), (tr("Oldest first"), false)].map(|(label, to)| i(if to == newest { g::CHECK } else { NONE }, label, Act::OrderSongs(to))).into()
        }
        Menu::MovePlaylist(uri) => {
            let rows = super::playlists::list(st);
            let Some(at) = rows.iter().position(|r| r.uri == *uri) else { return vec![] };
            let action = |to| Act::MovePlaylist(uri.clone(), to);
            vec![i(g::UP, tr("Move up"), action(at.saturating_sub(1))), i(g::DOWN, tr("Move down"), action((at + 1).min(rows.len() - 1))), i(g::UP, tr("Move to the top"), action(0))]
        }
        Menu::App(id) => {
            let task = st.tasks_on(monitor).into_iter().find(|t| t.id == *id);
            let windows = task.as_ref().map_or(0, |t| t.windows.len());
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if task.as_ref().is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if let Some(task) = task.filter(|_| open) {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone(), task.windows)));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => confirm(question(st, id), g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())),
        Menu::EndProgram(exe) => confirm(end_question(st, exe), g::STOP, tr("End task"), Act::EndProgram(exe.clone())),
        Menu::Clear => confirm(tr("Clear everything? What is pinned stays.").into(), g::DELETE, tr("Clear everything"), Act::StashClear),
        Menu::ConfirmSession(s) => {
            let (question, glyph, label) = match s {
                Session::SignOut => (tr("Sign out?"), g::SIGN_OUT, tr("Sign out")),
                Session::Restart => (tr("Restart the PC?"), g::RESTART, tr("Restart")),
                Session::ShutDown => (tr("Shut down the PC?"), g::POWER, tr("Shut down")),
                _ => return vec![],
            };
            confirm(question.into(), glyph, label, Act::Session(*s))
        }
        Menu::ReplaceTimer => confirm(tr("Replace the timer with Focus?").into(), g::FOCUS, tr("Focus"), Act::Focus),
        Menu::UseReset => {
            let first = Item { glyph: QUESTION, label: tr("Use a saved reset now?").into(), act: Act::None, bad: false };
            vec![Some(first), None, i(g::RESTART, tr("Use it"), Act::UseReset), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Join(a) => {
            let a = *a;
            let bar = &st.cfg.bar;
            let mut v = vec![];
            for b in bar.glasses().into_iter().filter(|&b| b != a && b.joinable()) {
                let label = tr("Join with {}").replace("{}", &super::settings::names(bar.parts(&b)));
                v.push(i(g::ADD, &label, Act::Set(Change::new(move |c| c.bar.join(a, b)))));
            }
            if let Some(parts) = bar.group(a) {
                for &part in parts {
                    let label = tr("Take out {}").replace("{}", super::settings::island_name(part));
                    v.push(i(g::REMOVE, &label, Act::Set(Change::new(move |c| c.bar.take_out(part)))));
                }
                v.push(i(g::CUT, tr("Split"), super::settings::split(a)));
            }
            if !v.is_empty() {
                v.push(None);
            }
            v.extend(items(st, monitor, &Menu::Bar));
            v
        }
        Menu::Icon => vec![i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))), update(), None, i(g::CLOSE, tr("Quit"), Act::Quit)],
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update VF9 Bar"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                update(),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Keyboard => st.keyboards.iter().map(|k| i(if k.id == st.keyboard { g::CHECK } else { g::KEYBOARD }, &k.name, Act::Keyboard(k.id))).collect(),
        Menu::Power => {
            let mut v = vec![
                i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
                i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
                i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
                None,
                i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
                i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
            ];
            if st.can_hibernate {
                v.insert(2, i(g::HIBERNATE, tr("Hibernate"), Act::Session(Session::Hibernate)));
            }
            v
        }
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Pin") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(if matches!(m, Menu::Join(_)) { ctx.w - 84.0 } else { 320.0 });
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), ty::BODY, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, ty::BODY, 400, col);
    }
}
