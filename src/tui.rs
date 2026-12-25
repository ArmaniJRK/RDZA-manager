use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, Write},
    time::Duration,
};

use crate::TuiPackage;

struct TerminalGuard;
impl TerminalGuard {
    fn enter() -> Result<Self, String> {
        terminal::enable_raw_mode().map_err(|e| format!("enable terminal raw mode: {e}"))?;
        if let Err(e) = execute!(io::stdout(), EnterAlternateScreen, Clear(ClearType::All)) {
            let _ = terminal::disable_raw_mode();
            return Err(format!("enter alternate screen: {e}"));
        }
        Ok(Self)
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), ResetColor, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

fn filtered<'a>(items: &'a [TuiPackage], query: &str, installed_only: bool) -> Vec<&'a TuiPackage> {
    items
        .iter()
        .filter(|item| {
            (!installed_only || item.installed)
                && (query.is_empty()
                    || item.name.to_lowercase().contains(&query.to_lowercase())
                    || item
                        .description
                        .to_lowercase()
                        .contains(&query.to_lowercase()))
        })
        .collect()
}

fn draw(
    items: &[TuiPackage],
    selected: usize,
    query: &str,
    searching: bool,
    installed_only: bool,
    status: &str,
) -> io::Result<()> {
    let (width, height) = terminal::size()?;
    let visible = filtered(items, query, installed_only);
    let mut out = io::stdout();
    queue!(
        out,
        MoveTo(0, 0),
        SetBackgroundColor(Color::DarkGreen),
        SetForegroundColor(Color::White),
        Clear(ClearType::All),
        SetForegroundColor(Color::White),
        Print(" COLA  |  INTERACTIVE PACKAGE MANAGER"),
        SetForegroundColor(Color::White),
        SetBackgroundColor(Color::DarkGreen),
        Print(format!("    {} packages\r\n", visible.len()))
    )?;
    queue!(
        out,
        SetForegroundColor(Color::White),
        Print(
            " [Tab] all/installed  [/] search  [R] refresh  [I] install  [D] remove  [Q] quit\r\n"
        ),
        Print(" ".repeat(width as usize)),
        SetForegroundColor(Color::White),
        SetBackgroundColor(Color::DarkGreen)
    )?;
    queue!(out, Print("\r\n"))?;

    let list_height = height.saturating_sub(9) as usize;
    let start = selected.saturating_sub(list_height.saturating_sub(1));
    for (offset, item) in visible.iter().skip(start).take(list_height).enumerate() {
        let index = start + offset;
        let marker = if index == selected { ">" } else { " " };
        let state = if item.installed {
            "[installed]"
        } else {
            "           "
        };
        let line = format!(" {marker} {:<28} {:<14} {}", item.name, item.version, state);
        if index == selected {
            queue!(out, SetForegroundColor(Color::Black))?;
            queue!(out, crossterm::style::SetBackgroundColor(Color::Cyan))?;
            queue!(
                out,
                Print(format!("{:<width$}\r\n", line, width = width as usize))
            )?;
            queue!(
                out,
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::DarkGreen)
            )?;
        } else {
            if item.installed {
                queue!(out, SetForegroundColor(Color::Green))?;
            }
            queue!(
                out,
                Print(format!("{:<width$}\r\n", line, width = width as usize))
            )?;
            queue!(
                out,
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::DarkGreen)
            )?;
        }
    }

    queue!(
        out,
        MoveTo(0, height.saturating_sub(4)),
        SetForegroundColor(Color::Yellow),
        Print(" PACKAGE DETAILS"),
        SetForegroundColor(Color::White),
        SetBackgroundColor(Color::DarkGreen),
        Print("\r\n")
    )?;
    if let Some(item) = visible.get(selected) {
        queue!(
            out,
            Print(format!(
                " {} {}  {}\r\n",
                item.name,
                item.version,
                if item.installed {
                    "installed"
                } else {
                    "available"
                }
            ))
        )?;
        queue!(out, Print(format!(" {}\r\n", item.description)))?;
    } else {
        queue!(out, Print(" No packages match the current filter.\r\n"))?;
    }
    let prompt = if searching {
        format!(" Search: {query}_")
    } else {
        format!(" {status}")
    };
    queue!(
        out,
        SetForegroundColor(Color::DarkGrey),
        Print(prompt),
        SetForegroundColor(Color::White),
        SetBackgroundColor(Color::DarkGreen)
    )?;
    out.flush()
}

pub fn run() -> Result<(), String> {
    let _guard = TerminalGuard::enter()?;
    let mut items = crate::tui_packages()?;
    let mut selected = 0usize;
    let mut query = String::new();
    let mut searching = false;
    let mut installed_only = false;
    let mut status = String::from("Ready — select a package");

    loop {
        let visible = filtered(&items, &query, installed_only);
        if visible.is_empty() {
            selected = 0;
        } else {
            selected = selected.min(visible.len() - 1);
        }
        draw(&items, selected, &query, searching, installed_only, &status)
            .map_err(|e| e.to_string())?;

        if !event::poll(Duration::from_millis(250)).map_err(|e| e.to_string())? {
            continue;
        }
        let Event::Key(key) = event::read().map_err(|e| e.to_string())? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        if searching {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => searching = false,
                KeyCode::Backspace => {
                    query.pop();
                    selected = 0;
                }
                KeyCode::Char(c) => {
                    query.push(c);
                    selected = 0;
                }
                _ => {}
            }
            continue;
        }

        let visible = filtered(&items, &query, installed_only);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => break,
            KeyCode::Up | KeyCode::Char('k') => selected = selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                if !visible.is_empty() {
                    selected = (selected + 1).min(visible.len() - 1);
                }
            }
            KeyCode::PageUp => selected = selected.saturating_sub(10),
            KeyCode::PageDown => {
                if !visible.is_empty() {
                    selected = (selected + 10).min(visible.len() - 1);
                }
            }
            KeyCode::Tab => {
                installed_only = !installed_only;
                selected = 0;
            }
            KeyCode::Char('/') => {
                searching = true;
                query.clear();
                selected = 0;
            }
            KeyCode::Char('R') => match crate::tui_packages() {
                Ok(next) => {
                    items = next;
                    status = "Registry refreshed".into();
                }
                Err(e) => status = format!("Refresh failed: {e}"),
            },
            KeyCode::Char('i') | KeyCode::Char('+') => {
                if let Some(item) = visible.get(selected) {
                    if item.installed {
                        status = format!("{} {} is already installed", item.name, item.version);
                    } else {
                        let name = item.name.clone();
                        let version = item.version.clone();
                        match crate::tui_plan(&name, &format!("={version}")) {
                            Ok(plan) => {
                                status = if plan.is_empty() {
                                    format!("{name} {version} is already installed")
                                } else {
                                    format!("Install plan: {}\\nDependencies first: {}\\nPress y to confirm, any other key cancels", plan.len(), plan.join(", "))
                                };
                                draw(&items, selected, &query, searching, installed_only, &status)
                                    .map_err(|e| e.to_string())?;
                                if !plan.is_empty()
                                    && event::poll(Duration::from_secs(30))
                                        .map_err(|e| e.to_string())?
                                {
                                    if let Event::Key(confirm) =
                                        event::read().map_err(|e| e.to_string())?
                                    {
                                        if confirm.code == KeyCode::Char('y') {
                                            status = format!("Installing {name} {version}...");
                                            draw(
                                                &items,
                                                selected,
                                                &query,
                                                searching,
                                                installed_only,
                                                &status,
                                            )
                                            .map_err(|e| e.to_string())?;
                                            match crate::tui_install(&name, &format!("={version}"))
                                            {
                                                Ok(()) => {
                                                    status = format!("Installed {name} {version}");
                                                    items = crate::tui_packages()?;
                                                }
                                                Err(e) => status = format!("Install failed: {e}"),
                                            }
                                        } else {
                                            status = "Installation cancelled".into();
                                        }
                                    }
                                } else if !plan.is_empty() {
                                    status =
                                        "Installation cancelled (confirmation timed out)".into();
                                }
                            }
                            Err(e) => status = format!("Pre-install checks failed: {e}"),
                        }
                    }
                }
            }
            KeyCode::Char('d') | KeyCode::Char('-') => {
                if let Some(item) = visible.get(selected) {
                    if !item.installed {
                        status = "Selected package is not installed".into();
                    } else {
                        let name = item.name.clone();
                        status =
                            format!("Remove {name}? press y to confirm, any other key cancels");
                        draw(&items, selected, &query, searching, installed_only, &status)
                            .map_err(|e| e.to_string())?;
                        if event::poll(Duration::from_secs(10)).map_err(|e| e.to_string())? {
                            if let Event::Key(confirm) = event::read().map_err(|e| e.to_string())? {
                                if confirm.code == KeyCode::Char('y') {
                                    match crate::tui_remove(&name) {
                                        Ok(()) => {
                                            status = format!("Removed {name}");
                                            items = crate::tui_packages()?;
                                        }
                                        Err(e) => status = format!("Remove failed: {e}"),
                                    }
                                } else {
                                    status = "Removal cancelled".into();
                                }
                            }
                        } else {
                            status = "Removal cancelled (confirmation timed out)".into();
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, installed: bool) -> TuiPackage {
        TuiPackage {
            name: name.into(),
            version: "1.0.0".into(),
            description: format!("{name} package"),
            installed,
        }
    }

    #[test]
    fn filters_by_name_and_installed_state() {
        let items = vec![item("alpha", true), item("beta", false)];
        assert_eq!(filtered(&items, "alp", false).len(), 1);
        assert_eq!(filtered(&items, "", true).len(), 1);
        assert_eq!(filtered(&items, "beta", true).len(), 0);
    }
}
