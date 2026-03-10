mod app;
mod config;
mod db;
mod models;
mod ui;

use app::App;
use chrono::Local;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use models::{AppMode, FormField, SortField, TransactionType};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{error::Error, io};

fn main() -> Result<(), Box<dyn Error>> {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        original_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = match App::new() {
        Ok(a) => a,
        Err(e) => {
            disable_raw_mode()?;
            execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
            terminal.show_cursor()?;
            eprintln!("Error: Failed to initialise Ledge: {}", e);
            return Ok(());
        }
    };
    let result = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

// Toggle type / tag / recurring left
fn field_left(app: &mut App) {
    match app.active_field {
        FormField::Type => {
            app.form_type = match app.form_type {
                TransactionType::Credit => TransactionType::Debit,
                TransactionType::Debit  => TransactionType::Credit,
            };
        }
        FormField::Tag => {
            let len = app.config.tags.len();
            if len > 0 {
                app.form_tag_index =
                    if app.form_tag_index == 0 { len - 1 } else { app.form_tag_index - 1 };
            }
        }
        FormField::Recurring => app.form_recurring = !app.form_recurring,
        _ => {}
    }
}

// Toggle type / tag / recurring right
fn field_right(app: &mut App) {
    match app.active_field {
        FormField::Type => {
            app.form_type = match app.form_type {
                TransactionType::Credit => TransactionType::Debit,
                TransactionType::Debit  => TransactionType::Credit,
            };
        }
        FormField::Tag => {
            let len = app.config.tags.len();
            if len > 0 {
                app.form_tag_index = (app.form_tag_index + 1) % len;
            }
        }
        FormField::Recurring => app.form_recurring = !app.form_recurring,
        _ => {}
    }
}

fn field_char(app: &mut App, c: char) {
    match app.active_field {
        FormField::Amount => {
            let ok = c.is_ascii_digit()
                || (c == '.' && !app.form_amount.contains('.'))
                || (c == '-' && app.form_amount.is_empty());
            if ok { app.form_amount.push(c); }
        }
        FormField::Description => app.form_description.push(c),
        FormField::Date => {
            if (c.is_ascii_digit() || c == '-') && app.form_date.len() < 10 {
                app.form_date.push(c);
            }
        }
        FormField::Notes => app.form_notes.push(c),
        _ => {}
    }
}

fn field_backspace(app: &mut App) {
    match app.active_field {
        FormField::Amount      => { app.form_amount.pop(); }
        FormField::Description => { app.form_description.pop(); }
        FormField::Date        => { app.form_date.pop(); }
        FormField::Notes       => { app.form_notes.pop(); }
        _ => {}
    }
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<(), Box<dyn Error>> {
    loop {
        // -- Draw -------------------------------------------------------------
        terminal.draw(|f| {
            let currency = app.config.currency.clone();
            match app.mode {
                AppMode::Normal => ui::render_main(f, app, &currency),

                AppMode::Search => {
                    ui::render_main(f, app, &currency);
                    ui::render_search_overlay(f, app);
                }

                AppMode::AddingTransaction => {
                    let config = app.config.clone();
                    ui::render_main(f, app, &currency);
                    ui::render_transaction_form(f, app, &config, false);
                }

                AppMode::EditingTransaction => {
                    let config = app.config.clone();
                    ui::render_main(f, app, &currency);
                    ui::render_transaction_form(f, app, &config, true);
                }

                AppMode::ConfirmDelete => {
                    ui::render_main(f, app, &currency);
                    ui::render_confirm_delete(f, app);
                }

                AppMode::BudgetSetup => {
                    ui::render_budget_setup(f, app, &currency);
                }

                AppMode::CsvExport => {
                    ui::render_main(f, app, &currency);
                    ui::render_csv_export(f, app);
                }

                AppMode::Stats => ui::render_stats(f, app, &currency),

                AppMode::MonthlyReport => ui::render_monthly_report(f, app, &currency),

                AppMode::Help => {
                    ui::render_main(f, app, &currency);
                    ui::render_help(f);
                }
            }
        })?;

        // -- Event -------------------------------------------------------------
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Release {
                    continue;
                }
                // Clear status message on any key press
                app.status_message = None;

                match app.mode {
                    // -- Normal ------------------------------------------------
                    AppMode::Normal => match key.code {
                        KeyCode::Up | KeyCode::Char('k') => {
                            if !app.filtered.is_empty() && app.selected_index > 0 {
                                app.selected_index -= 1;
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            let max = app.filtered.len().saturating_sub(1);
                            if app.selected_index < max {
                                app.selected_index += 1;
                            }
                        }
                        KeyCode::Char('a') => {
                            app.reset_form();
                            app.form_date = Local::now().format("%Y-%m-%d").to_string();
                            app.editing_id = None;
                            app.mode = AppMode::AddingTransaction;
                        }
                        KeyCode::Char('e') => {
                            if app.selected_transaction().is_some() {
                                app.begin_edit_selected();
                                app.mode = AppMode::EditingTransaction;
                            } else {
                                app.error_message = Some("Nothing selected to edit.".to_string());
                            }
                        }
                        KeyCode::Char('d') => {
                            if app.filtered.is_empty() {
                                app.error_message = Some("No transactions to delete.".to_string());
                            } else {
                                app.mode = AppMode::ConfirmDelete;
                            }
                        }
                        KeyCode::Char('u') => {
                            match app.undo_delete() {
                                Ok(_)  => app.status_message = Some("Last deleted transaction restored.".to_string()),
                                Err(e) => app.error_message  = Some(e.to_string()),
                            }
                        }
                        KeyCode::Char('/') => {
                            app.mode = AppMode::Search;
                        }
                        KeyCode::Char('T') => {
                            // Cycle tag filter
                            let tags = app.config.tags.clone();
                            if tags.is_empty() { continue; }
                            app.search_tag_filter = match &app.search_tag_filter {
                                None => Some(tags[0].clone()),
                                Some(t) => {
                                    let idx = tags.iter().position(|x| x == t).unwrap_or(0);
                                    if idx + 1 >= tags.len() { None }
                                    else { Some(tags[idx + 1].clone()) }
                                }
                            };
                            app.apply_filter_and_sort();
                        }
                        KeyCode::Char('S') => {
                            // Cycle sort field
                            app.sort_field = match app.sort_field {
                                SortField::Date   => SortField::Amount,
                                SortField::Amount => SortField::Tag,
                                SortField::Tag    => SortField::Date,
                            };
                            app.apply_filter_and_sort();
                        }
                        KeyCode::Char('r') => {
                            app.sort_asc = !app.sort_asc;
                            app.apply_filter_and_sort();
                        }
                        KeyCode::Char('s') => app.mode = AppMode::Stats,
                        KeyCode::Char('m') => app.mode = AppMode::MonthlyReport,
                        KeyCode::Char('b') => {
                            app.budget_input.clear();
                            app.budget_tag_index = 0;
                            app.mode = AppMode::BudgetSetup;
                        }
                        KeyCode::Char('x') => {
                            app.csv_path_input.clear();
                            app.error_message  = None;
                            app.status_message = None;
                            app.mode = AppMode::CsvExport;
                        }
                        KeyCode::Char('?') | KeyCode::Char('h') => app.mode = AppMode::Help,
                        KeyCode::Char('q') => break,
                        _ => {}
                    },

                    // -- Search ------------------------------------------------
                    AppMode::Search => match key.code {
                        KeyCode::Esc => {
                            app.search_query.clear();
                            app.apply_filter_and_sort();
                            app.mode = AppMode::Normal;
                        }
                        KeyCode::Enter => {
                            app.apply_filter_and_sort();
                            app.mode = AppMode::Normal;
                        }
                        KeyCode::Backspace => {
                            app.search_query.pop();
                            app.apply_filter_and_sort();
                        }
                        KeyCode::Char(c) => {
                            app.search_query.push(c);
                            app.apply_filter_and_sort();
                        }
                        _ => {}
                    },

                    // -- Add transaction ---------------------------------------
                    AppMode::AddingTransaction => match key.code {
                        KeyCode::Esc => {
                            app.mode = AppMode::Normal;
                            app.error_message = None;
                        }
                        KeyCode::Tab | KeyCode::Down  => app.next_field(),
                        KeyCode::BackTab | KeyCode::Up => app.prev_field(),
                        KeyCode::Left  => field_left(app),
                        KeyCode::Right => field_right(app),
                        KeyCode::Char(c) => field_char(app, c),
                        KeyCode::Backspace => field_backspace(app),
                        KeyCode::Enter => match app.add_transaction_from_form() {
                            Ok(_) => {
                                app.mode = AppMode::Normal;
                                app.error_message  = None;
                                app.status_message = Some("Transaction added.".to_string());
                            }
                            Err(e) => app.error_message = Some(e.to_string()),
                        },
                        _ => {}
                    },

                    // -- Edit transaction --------------------------------------
                    AppMode::EditingTransaction => match key.code {
                        KeyCode::Esc => {
                            app.mode = AppMode::Normal;
                            app.error_message = None;
                        }
                        KeyCode::Tab | KeyCode::Down  => app.next_field(),
                        KeyCode::BackTab | KeyCode::Up => app.prev_field(),
                        KeyCode::Left  => field_left(app),
                        KeyCode::Right => field_right(app),
                        KeyCode::Char(c) => field_char(app, c),
                        KeyCode::Backspace => field_backspace(app),
                        KeyCode::Enter => match app.save_edited_transaction() {
                            Ok(_) => {
                                app.mode = AppMode::Normal;
                                app.error_message  = None;
                                app.status_message = Some("Transaction updated.".to_string());
                            }
                            Err(e) => app.error_message = Some(e.to_string()),
                        },
                        _ => {}
                    },

                    // -- Confirm delete ----------------------------------------
                    AppMode::ConfirmDelete => match key.code {
                        KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                            match app.delete_selected() {
                                Ok(_) => {
                                    app.status_message = Some("Transaction deleted.".to_string());
                                }
                                Err(e) => app.error_message = Some(e.to_string()),
                            }
                            app.mode = AppMode::Normal;
                        }
                        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                            app.mode = AppMode::Normal;
                        }
                        _ => {}
                    },

                    // -- Budget setup ------------------------------------------
                    AppMode::BudgetSetup => match key.code {
                        KeyCode::Esc => {
                            app.mode = AppMode::Normal;
                            app.error_message = None;
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            if app.budget_tag_index > 0 {
                                app.budget_tag_index -= 1;
                                app.budget_input.clear();
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            let max = app.config.tags.len().saturating_sub(1);
                            if app.budget_tag_index < max {
                                app.budget_tag_index += 1;
                                app.budget_input.clear();
                            }
                        }
                        KeyCode::Delete => {
                            // Remove goal for selected tag
                            if let Some(tag) = app.config.tags.get(app.budget_tag_index).cloned() {
                                match app.db.set_budget_goal(&tag, 0.0) {
                                    Ok(_) => {
                                        app.budget_goals.remove(&tag);
                                        app.status_message = Some(format!("Budget goal for '{}' removed.", tag));
                                    }
                                    Err(e) => app.error_message = Some(e.to_string()),
                                }
                            }
                        }
                        KeyCode::Enter => match app.save_budget_goal() {
                            Ok(_) => {
                                app.budget_input.clear();
                                app.status_message = Some("Budget goal saved.".to_string());
                                app.error_message  = None;
                            }
                            Err(e) => app.error_message = Some(e.to_string()),
                        },
                        KeyCode::Backspace => { app.budget_input.pop(); }
                        KeyCode::Char(c) => {
                            let ok = c.is_ascii_digit() || (c == '.' && !app.budget_input.contains('.'));
                            if ok { app.budget_input.push(c); }
                        }
                        _ => {}
                    },

                    // -- CSV export/import -------------------------------------
                    AppMode::CsvExport => match key.code {
                        KeyCode::Esc => {
                            app.mode = AppMode::Normal;
                            app.error_message  = None;
                            app.status_message = None;
                        }
                        KeyCode::Enter => {
                            let path = std::path::Path::new(&app.csv_path_input);
                            match app.db.export_csv(path) {
                                Ok(_) => {
                                    app.status_message = Some(format!(
                                        "Exported to {}",
                                        app.csv_path_input
                                    ));
                                    app.error_message = None;
                                }
                                Err(e) => app.error_message = Some(e.to_string()),
                            }
                        }
                        KeyCode::Char('i') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                            let path = std::path::Path::new(&app.csv_path_input).to_path_buf();
                            match app.db.import_csv(&path) {
                                Ok(n) => {
                                    app.status_message = Some(format!("Imported {} transactions.", n));
                                    app.error_message  = None;
                                    if let Err(e) = app.refresh_transactions() {
                                        app.error_message = Some(e.to_string());
                                    }
                                }
                                Err(e) => app.error_message = Some(e.to_string()),
                            }
                        }
                        KeyCode::Backspace => { app.csv_path_input.pop(); }
                        KeyCode::Char(c) => { app.csv_path_input.push(c); }
                        _ => {}
                    },

                    // -- Stats and Monthly Report ------------------------------
                    AppMode::Stats | AppMode::MonthlyReport => {
                        if key.code == KeyCode::Esc || key.code == KeyCode::Char('q') {
                            app.mode = AppMode::Normal;
                        }
                    }

                    // -- Help --------------------------------------------------
                    AppMode::Help => {
                        if key.code == KeyCode::Esc || key.code == KeyCode::Char('q') || key.code == KeyCode::Char('h') || key.code == KeyCode::Char('?') {
                            app.mode = AppMode::Normal;
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
