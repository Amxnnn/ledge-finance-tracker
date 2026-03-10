use std::collections::HashMap;

use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Cell, Clear, Gauge, Paragraph, Row, Table, TableState},
};

use crate::app::App;
use crate::config::Config;
use crate::models::{tag_color, AppMode, FormField, TransactionType};

// --- helpers ----------------------------------------------------------------

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(r);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vertical[1])[1]
}

fn help_bar<'a>(items: &[(&'a str, &'a str)]) -> Paragraph<'a> {
    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::raw(" "));
    for (i, (key, desc)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(*key, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)));
        spans.push(Span::raw(format!(": {}", desc)));
    }
    Paragraph::new(Line::from(spans)).style(Style::default().bg(Color::Rgb(30, 30, 40)))
}

// --- render_main ------------------------------------------------------------

pub fn render_main(f: &mut Frame, app: &App, currency: &str) {
    let has_error  = app.error_message.is_some();
    let has_status = app.status_message.is_some();
    let msg_h: u16 = if has_error || has_status { 1 } else { 0 };

    // Header(4) | search bar(1) | table(fill) | msg(0/1) | help(1)
    let chunks = Layout::vertical([
        Constraint::Length(4),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(msg_h),
        Constraint::Length(1),
    ])
    .split(f.area());

    // -- Summary numbers ------------------------------------------------------
    let earned: f64 = app.transactions.iter()
        .filter(|t| t.transaction_type == TransactionType::Credit)
        .map(|t| t.amount).sum();
    let spent: f64 = app.transactions.iter()
        .filter(|t| t.transaction_type == TransactionType::Debit)
        .map(|t| t.amount).sum();
    let balance = earned - spent;
    let bal_color = if balance >= 0.0 { Color::Green } else { Color::Red };

    let tx_count = app.filtered.len();
    let total    = app.transactions.len();
    let count_str = if tx_count == total {
        format!("{} transaction{}", total, if total == 1 { "" } else { "s" })
    } else {
        format!("{}/{} transactions", tx_count, total)
    };

    let header_text = Text::from(vec![
        Line::from(Span::styled(
            "  Ledge  -  Personal Finance Tracker",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::raw("  Balance: "),
            Span::styled(
                format!("{}{:.2}", currency, balance),
                Style::default().fg(bal_color).add_modifier(Modifier::BOLD),
            ),
            Span::raw("   Earned: "),
            Span::styled(
                format!("{}{:.2}", currency, earned),
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            ),
            Span::raw("   Spent: "),
            Span::styled(
                format!("{}{:.2}", currency, spent),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::raw("  Sort: "),
            Span::styled(
                format!("{} {}", app.sort_field, if app.sort_asc { "^" } else { "v" }),
                Style::default().fg(Color::Cyan),
            ),
            Span::raw("   "),
            Span::styled(count_str, Style::default().fg(Color::DarkGray)),
        ]),
    ]);
    let header = Paragraph::new(header_text).block(
        Block::default().borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    f.render_widget(header, chunks[0]);

    // -- Search bar ------------------------------------------------------------
    let search_style = if app.mode == AppMode::Search {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let tag_hint = app.search_tag_filter.as_deref()
        .map(|t| format!(" [tag:{}]", t))
        .unwrap_or_default();
    let search_para = Paragraph::new(Line::from(vec![
        Span::styled(" / Search: ", Style::default().fg(Color::Yellow)),
        Span::styled(app.search_query.clone(), search_style),
        Span::styled(tag_hint, Style::default().fg(Color::Cyan)),
        Span::styled(
            if app.mode == AppMode::Search { "█" } else { "" },
            Style::default().fg(Color::Yellow),
        ),
    ]));
    f.render_widget(search_para, chunks[1]);

    // -- Transaction table ----------------------------------------------------
    if app.filtered.is_empty() {
        let msg = if app.search_query.is_empty() && app.search_tag_filter.is_none() {
            "No transactions yet.  Press 'a' to add one."
        } else {
            "No transactions match the search."
        };
        let empty_msg = Paragraph::new(Span::styled(msg, Style::default().fg(Color::DarkGray)))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title(" Transactions "));
        f.render_widget(empty_msg, chunks[2]);
    } else {
        let rows: Vec<Row> = app.filtered.iter().enumerate().map(|(disp_i, &tx_i)| {
            let tx = &app.transactions[tx_i];
            let amount_style = if tx.transaction_type == TransactionType::Credit {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Red)
            };
            let desc = if tx.recurring {
                format!("{} [R]", tx.description)
            } else {
                tx.description.clone()
            };
            let tag_col_style = Style::default().fg(tag_color(&tx.tag, &app.config.tags))
                .add_modifier(Modifier::BOLD);
            let note_indicator = if tx.notes.is_empty() { "" } else { " *" };
            let row_bg = if disp_i % 2 == 1 {
                Style::default().bg(Color::Rgb(22, 22, 30))
            } else {
                Style::default()
            };
            Row::new(vec![
                Cell::from(tx.date.clone()),
                Cell::from(format!("{}{}", desc, note_indicator)),
                Cell::from(format!("{}{:.2}", currency, tx.amount)).style(amount_style),
                Cell::from(tx.transaction_type.to_string()),
                Cell::from(tx.tag.clone()).style(tag_col_style),
            ])
            .style(row_bg)
        }).collect();

        let header_row = Row::new(["Date", "Description", "Amount", "Type", "Tag"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            .height(1);

        let widths = [
            Constraint::Length(12),
            Constraint::Fill(1),
            Constraint::Length(14),
            Constraint::Length(8),
            Constraint::Length(12),
        ];

        let sort_title = format!(" Transactions [sort:{}] ", app.sort_field);
        let table = Table::new(rows, widths)
            .header(header_row)
            .block(Block::default().borders(Borders::ALL).title(sort_title)
                .title_style(Style::default().fg(Color::White)))
            .row_highlight_style(
                Style::default().bg(Color::Rgb(55, 60, 90)).add_modifier(Modifier::BOLD),
            )
            .highlight_symbol(">> ");

        let mut state = TableState::default();
        state.select(Some(app.selected_index));
        f.render_stateful_widget(table, chunks[2], &mut state);
    }

    // -- Message line ---------------------------------------------------------
    if msg_h > 0 {
        if let Some(err) = &app.error_message {
            let p = Paragraph::new(Span::styled(
                format!(" !  {}", err),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ));
            f.render_widget(p, chunks[3]);
        } else if let Some(msg) = &app.status_message {
            let p = Paragraph::new(Span::styled(
                format!(" +  {}", msg),
                Style::default().fg(Color::Green),
            ));
            f.render_widget(p, chunks[3]);
        }
    }

    let h = help_bar(&[
        ("a", "Add"), ("e", "Edit"), ("d", "Delete"), ("u", "Undo"),
        ("/", "Search"), ("S", "Sort"), ("s", "Stats"), ("?", "Help"), ("q", "Quit"),
    ]);
    f.render_widget(h, chunks[4]);
}

// --- render_add_form / render_edit_form (shared) ----------------------------

pub fn render_transaction_form(f: &mut Frame, app: &App, config: &Config, is_edit: bool) {
    let area = centered_rect(65, 72, f.area());
    f.render_widget(Clear, area);

    let title = if is_edit { " Edit Transaction " } else { " Add Transaction " };
    let popup_block = Block::default()
        .title(title)
        .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let inner = popup_block.inner(area);
    f.render_widget(popup_block, area);

    let err_h: u16 = if app.error_message.is_some() { 1 } else { 0 };
    let inner_chunks = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(err_h),
        Constraint::Length(1),
    ]).split(inner);

    let current_tag = config.tags.get(app.form_tag_index)
        .map(String::as_str).unwrap_or("other");
    let recurring_str = if app.form_recurring { "Yes" } else { "No" };

    let tag_color_val = tag_color(current_tag, &config.tags);

    let field_defs: &[(&str, String, FormField)] = &[
        ("Amount     ", app.form_amount.clone(),      FormField::Amount),
        ("Description", app.form_description.clone(), FormField::Description),
        ("Type       ", app.form_type.to_string(),    FormField::Type),
        ("Tag        ", current_tag.to_string(),      FormField::Tag),
        ("Date       ", app.form_date.clone(),        FormField::Date),
        ("Recurring  ", recurring_str.to_string(),    FormField::Recurring),
        ("Notes      ", app.form_notes.clone(),       FormField::Notes),
    ];

    let mut lines: Vec<Line> = vec![Line::from("")];

    for (label, value, field) in field_defs {
        let is_active = *field == app.active_field;
        let label_style = if is_active {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };

        let value_style = match field {
            FormField::Tag if is_active => Style::default().fg(tag_color_val).add_modifier(Modifier::BOLD),
            FormField::Tag => Style::default().fg(tag_color_val),
            _ if is_active => Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            _ => Style::default().fg(Color::White),
        };

        let hint = match field {
            FormField::Type | FormField::Tag | FormField::Recurring if is_active => {
                Span::styled("  <->", Style::default().fg(Color::DarkGray))
            }
            _ if is_active => Span::styled("█", Style::default().fg(Color::Yellow)),
            _ => Span::raw(""),
        };

        lines.push(Line::from(vec![
            Span::styled(format!("  {}: ", label), label_style),
            Span::styled(value.clone(), value_style),
            hint,
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner_chunks[0]);

    if let Some(err) = &app.error_message {
        f.render_widget(
            Paragraph::new(Span::styled(
                format!(" !  {}", err),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            )),
            inner_chunks[1],
        );
    }

    let h = help_bar(&[
        ("^v/Tab", "Navigate"), ("<->", "Toggle"), ("Enter", "Save"), ("Esc", "Cancel"),
    ]);
    f.render_widget(h, inner_chunks[2]);
}

// --- render_confirm_delete ---------------------------------------------------

pub fn render_confirm_delete(f: &mut Frame, app: &App) {
    let area = centered_rect(50, 25, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" Confirm Delete ")
        .title_style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Red));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let desc = app.selected_transaction()
        .map(|t| format!("{}  -  {}", t.date, t.description))
        .unwrap_or_default();

    let text = vec![
        Line::from(""),
        Line::from(Span::styled("  Delete this transaction?", Style::default().fg(Color::White))),
        Line::from(Span::styled(format!("  {}", desc), Style::default().fg(Color::Gray))),
        Line::from(""),
        Line::from(vec![
            Span::styled("  y / Enter", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw(": Yes, delete     "),
            Span::styled("n / Esc", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw(": Cancel"),
        ]),
    ];
    f.render_widget(Paragraph::new(text), inner);
}

// --- render_search -----------------------------------------------------------

pub fn render_search_overlay(f: &mut Frame, app: &App) {
    let area = centered_rect(60, 20, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" Search / Filter ")
        .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let tag_hint = app.search_tag_filter.as_deref()
        .map(|t| format!("  tag filter: {}", t))
        .unwrap_or_else(|| "  (no tag filter)".to_string());

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Query: ", Style::default().fg(Color::Yellow)),
            Span::styled(app.search_query.clone(), Style::default().fg(Color::White)),
            Span::styled("█", Style::default().fg(Color::Yellow)),
        ]),
        Line::from(Span::styled(tag_hint, Style::default().fg(Color::Cyan))),
        Line::from(""),
        Line::from(Span::styled(
            "  Enter: Apply   Esc: Clear & close",
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

// --- render_budget_setup ----------------------------------------------------

pub fn render_budget_setup(f: &mut Frame, app: &App, currency: &str) {
    let area = centered_rect(65, 80, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" Budget Goals ")
        .title_style(Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Magenta));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let inner_chunks = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ]).split(inner);

    let monthly_spend = app.current_month_spend_by_tag();

    // Budget table with progress gauges (rendered as text bars)
    let bar_w = 12usize;
    let mut rows: Vec<Row> = Vec::new();
    for (i, tag) in app.config.tags.iter().enumerate() {
        let goal   = app.budget_goals.get(tag).copied().unwrap_or(0.0);
        let spent  = monthly_spend.get(tag).copied().unwrap_or(0.0);
        let is_sel = i == app.budget_tag_index;

        let (bar_str, bar_style) = if goal > 0.0 {
            let ratio = (spent / goal).min(1.0);
            let filled = (ratio * bar_w as f64).round() as usize;
            let over = spent > goal;
            let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_w - filled));
            let style = if over {
                Style::default().fg(Color::Red)
            } else if ratio > 0.75 {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default().fg(Color::Green)
            };
            (bar, style)
        } else {
            ("------------".to_string(), Style::default().fg(Color::DarkGray))
        };

        let goal_str = if goal > 0.0 {
            format!("{}{:.0}", currency, goal)
        } else {
            "not set".to_string()
        };
        let spent_str = format!("{}{:.2}", currency, spent);

        let tag_style = if is_sel {
            Style::default().fg(tag_color(tag, &app.config.tags)).add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(tag_color(tag, &app.config.tags))
        };

        rows.push(Row::new(vec![
            Cell::from(tag.clone()).style(tag_style),
            Cell::from(goal_str),
            Cell::from(spent_str),
            Cell::from(bar_str).style(bar_style),
        ]));
    }

    let header_row = Row::new(["Tag", "Goal/mo", "This Month", "Progress"])
        .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
    let widths = [
        Constraint::Percentage(20),
        Constraint::Percentage(18),
        Constraint::Percentage(22),
        Constraint::Percentage(40),
    ];
    let table = Table::new(rows, widths).header(header_row)
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(table, inner_chunks[0]);

    // Input for setting goal
    let tag = app.config.tags.get(app.budget_tag_index)
        .map(String::as_str).unwrap_or("");
    let tag_c = tag_color(tag, &app.config.tags);
    let input_block = Block::default()
        .title(format!(" Set monthly goal for '{}' ", tag))
        .title_style(Style::default().fg(tag_c))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(tag_c));
    let input_inner = input_block.inner(inner_chunks[1]);
    f.render_widget(input_block, inner_chunks[1]);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("  "),
            Span::styled(app.budget_input.clone(), Style::default().fg(Color::White)),
            Span::styled("█", Style::default().fg(Color::Yellow)),
        ])),
        input_inner,
    );

    let h = help_bar(&[
        ("^v", "Select tag"), ("Enter", "Set goal"), ("Del", "Remove goal"), ("Esc", "Back"),
    ]);
    f.render_widget(h, inner_chunks[2]);
}

// --- render_csv_export ------------------------------------------------------

pub fn render_csv_export(f: &mut Frame, app: &App) {
    let area = centered_rect(65, 35, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" CSV Export / Import ")
        .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let err_h: u16 = if app.error_message.is_some() || app.status_message.is_some() { 1 } else { 0 };
    let ic = Layout::vertical([Constraint::Min(0), Constraint::Length(err_h), Constraint::Length(1)]).split(inner);

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled("  Enter file path:", Style::default().fg(Color::Yellow))),
        Line::from(vec![
            Span::raw("  "),
            Span::styled(app.csv_path_input.clone(), Style::default().fg(Color::White)),
            Span::styled("█", Style::default().fg(Color::Yellow)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  e.g.  C:\\Users\\you\\Desktop\\transactions.csv",
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(lines), ic[0]);

    if let Some(err) = &app.error_message {
        f.render_widget(
            Paragraph::new(Span::styled(
                format!(" !  {}", err),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            )),
            ic[1],
        );
    } else if let Some(msg) = &app.status_message {
        f.render_widget(
            Paragraph::new(Span::styled(
                format!(" +  {}", msg),
                Style::default().fg(Color::Green),
            )),
            ic[1],
        );
    }

    let h = help_bar(&[("Enter", "Export"), ("Ctrl+I", "Import"), ("Esc", "Back")]);
    f.render_widget(h, ic[2]);
}

// --- render_stats ------------------------------------------------------------

pub fn render_stats(f: &mut Frame, app: &App, currency: &str) {
    let chunks = Layout::vertical([
        Constraint::Length(3),   // title
        Constraint::Length(5),   // summary
        Constraint::Min(4),      // tag+monthly side by side
        Constraint::Length(1),   // help
    ])
    .split(f.area());

    // -- Title ---------------------------------------------------------------
    let title = Paragraph::new(Line::from(Span::styled(
        "  Ledge  -  Statistics",
        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    )))
    .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Cyan)));
    f.render_widget(title, chunks[0]);

    // -- Summary -------------------------------------------------------------
    let earned: f64 = app.transactions.iter()
        .filter(|t| t.transaction_type == TransactionType::Credit)
        .map(|t| t.amount).sum();
    let spent: f64 = app.transactions.iter()
        .filter(|t| t.transaction_type == TransactionType::Debit)
        .map(|t| t.amount).sum();
    let balance = earned - spent;
    let bal_color = if balance >= 0.0 { Color::Green } else { Color::Red };

    // Biggest expense
    let biggest = app.transactions.iter()
        .filter(|t| t.transaction_type == TransactionType::Debit)
        .max_by(|a, b| a.amount.partial_cmp(&b.amount).unwrap_or(std::cmp::Ordering::Equal));

    let avg_daily: f64 = if !app.transactions.is_empty() {
        let dates: std::collections::HashSet<&str> = app.transactions.iter()
            .filter(|t| t.transaction_type == TransactionType::Debit)
            .map(|t| t.date.as_str()).collect();
        if dates.is_empty() { 0.0 } else { spent / dates.len() as f64 }
    } else { 0.0 };

    let mut summary_lines = vec![
        Line::from(vec![
            Span::raw("  Total Earned: "),
            Span::styled(format!("{}{:.2}", currency, earned),
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw("   Total Spent: "),
            Span::styled(format!("{}{:.2}", currency, spent),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw("   Balance: "),
            Span::styled(format!("{}{:.2}", currency, balance),
                Style::default().fg(bal_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::raw("  Avg daily spend: "),
            Span::styled(format!("{}{:.2}", currency, avg_daily),
                Style::default().fg(Color::Cyan)),
        ]),
    ];
    if let Some(b) = biggest {
        summary_lines.push(Line::from(vec![
            Span::raw("  Biggest expense: "),
            Span::styled(
                format!("{}  -  {}{:.2}", b.description, currency, b.amount),
                Style::default().fg(Color::Yellow),
            ),
        ]));
    }

    let summary = Paragraph::new(summary_lines)
        .block(Block::default().borders(Borders::ALL).title(" Overview "));
    f.render_widget(summary, chunks[1]);

    // -- Split remaining into left (tag) + right (monthly) --------------------
    let side_chunks = Layout::horizontal([
        Constraint::Percentage(50),
        Constraint::Percentage(50),
    ]).split(chunks[2]);

    // -- Tag breakdown --------------------------------------------------------
    let mut tag_totals: HashMap<String, f64> = HashMap::new();
    for tx in &app.transactions {
        if tx.transaction_type == TransactionType::Debit {
            *tag_totals.entry(tx.tag.clone()).or_insert(0.0) += tx.amount;
        }
    }
    let total_spend: f64 = tag_totals.values().sum();
    let mut tag_data: Vec<(String, f64)> = tag_totals.into_iter().collect();
    tag_data.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let bar_w = 10usize;
    let monthly_spend = app.current_month_spend_by_tag();

    let tag_rows: Vec<Row> = tag_data.iter().map(|(tag, amount)| {
        let pct    = if total_spend > 0.0 { amount / total_spend * 100.0 } else { 0.0 };
        let filled = if total_spend > 0.0 {
            ((amount / total_spend) * bar_w as f64).round() as usize
        } else { 0 }.min(bar_w);
        let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_w - filled));

        let goal   = app.budget_goals.get(tag).copied().unwrap_or(0.0);
        let mo_sp  = monthly_spend.get(tag).copied().unwrap_or(0.0);
        let budget_cell = if goal > 0.0 {
            let ratio = mo_sp / goal;
            let style = if ratio > 1.0 { Style::default().fg(Color::Red) }
                else if ratio > 0.75 { Style::default().fg(Color::Yellow) }
                else { Style::default().fg(Color::Green) };
            Cell::from(format!("{:.0}%", ratio * 100.0)).style(style)
        } else {
            Cell::from(" - ").style(Style::default().fg(Color::DarkGray))
        };

        let tc = tag_color(tag, &app.config.tags);
        Row::new(vec![
            Cell::from(tag.clone()).style(Style::default().fg(tc).add_modifier(Modifier::BOLD)),
            Cell::from(format!("{}{:.2}", currency, amount)).style(Style::default().fg(Color::Red)),
            Cell::from(bar).style(Style::default().fg(tc)),
            Cell::from(format!("{:.0}%", pct)),
            budget_cell,
        ])
    }).collect();

    let tag_header = Row::new(["Tag", "Spent", "Share", "%", "Budget"])
        .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
    let tag_widths = [
        Constraint::Percentage(18),
        Constraint::Percentage(20),
        Constraint::Percentage(30),
        Constraint::Percentage(12),
        Constraint::Percentage(20),
    ];
    let tag_table = Table::new(tag_rows, tag_widths).header(tag_header)
        .block(Block::default().borders(Borders::ALL).title(" Spending by Tag "));
    f.render_widget(tag_table, side_chunks[0]);

    // -- Month-by-month ASCII bar chart ----------------------------------------
    let months = app.monthly_summary();
    let max_amount = months.iter().map(|(_, c, d)| c.max(*d))
        .fold(0.0f64, f64::max);
    let chart_w = (side_chunks[1].width.saturating_sub(4)) as usize;
    let bar_chart_w = (chart_w / 2).max(1);

    let month_lines: Vec<Line> = months.iter().rev().take(8).rev().map(|(month, credit, debit)| {
        let c_fill = if max_amount > 0.0 {
            ((credit / max_amount) * bar_chart_w as f64).round() as usize
        } else { 0 }.min(bar_chart_w);
        let d_fill = if max_amount > 0.0 {
            ((debit / max_amount) * bar_chart_w as f64).round() as usize
        } else { 0 }.min(bar_chart_w);
        Line::from(vec![
            Span::raw(format!(" {} ", month.get(5..).unwrap_or("?"))), // "MM"
            Span::styled("█".repeat(c_fill), Style::default().fg(Color::Green)),
            Span::styled("█".repeat(d_fill), Style::default().fg(Color::Red)),
            Span::raw(format!(" {}{:.0}/{}{:.0}", currency, credit, currency, debit)),
        ])
    }).collect();

    let chart_para = Paragraph::new(month_lines)
        .block(Block::default().borders(Borders::ALL).title(" Monthly (green=in, red=out) "));
    f.render_widget(chart_para, side_chunks[1]);

    // -- Help bar -------------------------------------------------------------
    f.render_widget(help_bar(&[("Esc", "Back")]), chunks[3]);
}

// --- render_monthly_report --------------------------------------------------

pub fn render_monthly_report(f: &mut Frame, app: &App, currency: &str) {
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ]).split(f.area());

    let title = Paragraph::new(Line::from(Span::styled(
        "  Ledge  -  Monthly Report",
        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    )))
    .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Cyan)));
    f.render_widget(title, chunks[0]);

    let months = app.monthly_summary();
    let rows: Vec<Row> = months.iter().rev().map(|(month, credit, debit)| {
        let net = credit - debit;
        let net_style = if net >= 0.0 { Style::default().fg(Color::Green) }
            else { Style::default().fg(Color::Red) };
        Row::new(vec![
            Cell::from(month.clone()),
            Cell::from(format!("{}{:.2}", currency, credit))
                .style(Style::default().fg(Color::Green)),
            Cell::from(format!("{}{:.2}", currency, debit))
                .style(Style::default().fg(Color::Red)),
            Cell::from(format!("{}{:.2}", currency, net)).style(net_style),
        ])
    }).collect();

    let header_row = Row::new(["Month", "Earned", "Spent", "Net"])
        .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
    let widths = [
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
    ];
    let table = Table::new(rows, widths).header(header_row)
        .block(Block::default().borders(Borders::ALL).title(" Monthly Summary "));
    f.render_widget(table, chunks[1]);

    f.render_widget(help_bar(&[("Esc", "Back")]), chunks[2]);
}

// --- render_help -------------------------------------------------------------

pub fn render_help(f: &mut Frame) {
    let area = centered_rect(68, 85, f.area());
    f.render_widget(Clear, area);

    let popup_block = Block::default()
        .title(" Help / Keyboard Shortcuts ")
        .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let inner = popup_block.inner(area);
    f.render_widget(popup_block, area);

    let lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled("  Global:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))]),
        Line::from("    q          - Quit application / Close view"),
        Line::from("    ? / h      - Show this help screen"),
        Line::from("    Esc        - Cancel / Back to normal mode"),
        Line::from(""),
        Line::from(vec![Span::styled("  Normal Mode:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))]),
        Line::from("    Up/Down    - Navigate transactions (k/j also work)"),
        Line::from("    a          - Add new transaction"),
        Line::from("    e          - Edit selected transaction"),
        Line::from("    d          - Delete selected transaction"),
        Line::from("    u          - Undo last deletion"),
        Line::from("    /          - Search keyword or tag"),
        Line::from("    T          - Cycle through tag filters"),
        Line::from("    S          - Cycle through sort fields (Date, Amount, Tag)"),
        Line::from("    r          - Reverse sort order"),
        Line::from("    s          - Show statistics/overview"),
        Line::from("    m          - Show monthly report"),
        Line::from("    b          - Set up budget goals"),
        Line::from("    x          - Export/Import CSV"),
        Line::from(""),
        Line::from(vec![Span::styled("  Forms (Add/Edit):", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))]),
        Line::from("    Tab/Shift+Tab  - Next/Prev field (Up/Down also work)"),
        Line::from("    Left/Right - Toggle options (Type, Tag, Recurring)"),
        Line::from("    Enter      - Save / Apply"),
        Line::from(""),
        Line::from(vec![Span::styled("  Other Modes:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))]),
        Line::from(vec![Span::styled("    Search : ", Style::default().fg(Color::Yellow)), Span::raw("Enter - Apply | Esc - Clear/Close")]),
        Line::from(vec![Span::styled("    Delete : ", Style::default().fg(Color::Yellow)), Span::raw("y - Confirm   | n / Esc - Cancel")]),
        Line::from(vec![Span::styled("    Budget : ", Style::default().fg(Color::Yellow)), Span::raw("Up/Down - Tag | Enter - Set   | Del - Remove")]),
        Line::from(vec![Span::styled("    CSV    : ", Style::default().fg(Color::Yellow)), Span::raw("Enter - Export| Ctrl+i - Import")]),
    ];

    f.render_widget(Paragraph::new(lines), inner);
}

// --- budget gauge helper (used in main for over-budget warning) --------------
#[allow(dead_code)]
pub fn render_budget_gauge(f: &mut Frame, area: Rect, label: &str, used: f64, limit: f64, currency: &str) {
    let ratio = (used / limit).min(1.0);
    let color  = if used > limit { Color::Red } else if ratio > 0.75 { Color::Yellow } else { Color::Green };
    let gauge = Gauge::default()
        .block(Block::default().title(format!(" {} ", label)).borders(Borders::ALL))
        .gauge_style(Style::default().fg(color))
        .ratio(ratio)
        .label(format!("{}{:.2} / {}{:.2}", currency, used, currency, limit));
    f.render_widget(gauge, area);
}

