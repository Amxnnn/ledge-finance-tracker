use chrono::Local;
use std::collections::HashMap;
use crate::config::{Config, load_or_create};
use crate::db::DatabaseManager;
use crate::models::{AppMode, FormField, SortField, Transaction, TransactionType};

pub struct App {
    pub transactions: Vec<Transaction>,
    pub filtered: Vec<usize>,       // indices into `transactions` after filter/sort
    pub selected_index: usize,      // index into `filtered`
    pub mode: AppMode,
    pub db: DatabaseManager,
    pub config: Config,

    // Form fields (shared by add + edit)
    pub form_amount: String,
    pub form_description: String,
    pub form_type: TransactionType,
    pub form_tag_index: usize,
    pub form_date: String,
    pub form_recurring: bool,
    pub form_notes: String,
    pub active_field: FormField,
    pub editing_id: Option<i64>,    // Some(id) when editing existing

    // Search
    pub search_query: String,
    pub search_tag_filter: Option<String>, // None = all tags

    // Sort
    pub sort_field: SortField,
    pub sort_asc: bool,

    // Budget goals: tag -> monthly limit
    pub budget_goals: HashMap<String, f64>,
    // Budget setup form
    pub budget_tag_index: usize,
    pub budget_input: String,

    // Undo buffer (last deleted transaction)
    pub undo_buffer: Option<Transaction>,

    // CSV export path input
    pub csv_path_input: String,

    pub error_message: Option<String>,
    pub status_message: Option<String>,
}

impl App {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let config = load_or_create()?;
        let db = DatabaseManager::new()?;
        db.initialize()?;
        let budget_goals = db.get_budget_goals()?;

        let today = Local::now().format("%Y-%m-%d").to_string();

        let mut app = App {
            transactions: Vec::new(),
            filtered: Vec::new(),
            selected_index: 0,
            mode: AppMode::Normal,
            db,
            config,
            form_amount: String::new(),
            form_description: String::new(),
            form_type: TransactionType::Debit,
            form_tag_index: 0,
            form_date: today,
            form_recurring: false,
            form_notes: String::new(),
            active_field: FormField::Amount,
            editing_id: None,
            search_query: String::new(),
            search_tag_filter: None,
            sort_field: SortField::Date,
            sort_asc: false,
            budget_goals,
            budget_tag_index: 0,
            budget_input: String::new(),
            undo_buffer: None,
            csv_path_input: String::new(),
            error_message: None,
            status_message: None,
        };

        app.process_recurring()?;
        app.refresh_transactions()?;

        Ok(app)
    }

    pub fn process_recurring(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let recurring = self.db.get_recurring_transactions()?;
        let now = Local::now();
        let current_year  = now.format("%Y").to_string().parse::<i32>()?;
        let current_month = now.format("%m").to_string().parse::<u32>()?;

        for tx in &recurring {
            let exists = self.db.transaction_exists_for_month(
                &tx.description, tx.amount, current_year, current_month,
            )?;
            if !exists {
                let new_date = format!("{:04}-{:02}-01", current_year, current_month);
                let new_tx = Transaction {
                    id: 0,
                    amount: tx.amount,
                    description: tx.description.clone(),
                    transaction_type: tx.transaction_type.clone(),
                    tag: tx.tag.clone(),
                    date: new_date,
                    recurring: true,
                    notes: tx.notes.clone(),
                };
                self.db.add_transaction(&new_tx)?;
            }
        }
        Ok(())
    }

    pub fn refresh_transactions(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.transactions = self.db.get_all_transactions()?;
        self.apply_filter_and_sort();
        Ok(())
    }

    pub fn apply_filter_and_sort(&mut self) {
        let q = self.search_query.to_lowercase();
        let mut indices: Vec<usize> = self.transactions
            .iter()
            .enumerate()
            .filter(|(_, tx)| {
                let tag_ok = self.search_tag_filter.as_deref()
                    .map(|t| t == tx.tag)
                    .unwrap_or(true);
                let text_ok = if q.is_empty() {
                    true
                } else {
                    tx.description.to_lowercase().contains(&q)
                        || tx.tag.to_lowercase().contains(&q)
                        || tx.date.contains(&q)
                        || tx.notes.to_lowercase().contains(&q)
                };
                tag_ok && text_ok
            })
            .map(|(i, _)| i)
            .collect();

        indices.sort_by(|&a, &b| {
            let ta = &self.transactions[a];
            let tb = &self.transactions[b];
            let ord = match self.sort_field {
                SortField::Date   => ta.date.cmp(&tb.date),
                SortField::Amount => ta.amount.partial_cmp(&tb.amount)
                    .unwrap_or(std::cmp::Ordering::Equal),
                SortField::Tag    => ta.tag.cmp(&tb.tag),
            };
            if self.sort_asc { ord } else { ord.reverse() }
        });

        self.filtered = indices;
        if self.selected_index >= self.filtered.len() && !self.filtered.is_empty() {
            self.selected_index = self.filtered.len() - 1;
        }
        if self.filtered.is_empty() {
            self.selected_index = 0;
        }
    }

    /// Returns the currently selected transaction (from filtered view)
    pub fn selected_transaction(&self) -> Option<&Transaction> {
        self.filtered.get(self.selected_index)
            .and_then(|&i| self.transactions.get(i))
    }

    pub fn add_transaction_from_form(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let amount: f64 = self.form_amount.trim().parse()
            .map_err(|_| "Invalid amount")?;
        let tag = self.config.tags.get(self.form_tag_index)
            .cloned()
            .unwrap_or_else(|| "other".to_string());

        let tx = Transaction {
            id: 0,
            amount,
            description: self.form_description.trim().to_string(),
            transaction_type: self.form_type.clone(),
            tag,
            date: self.form_date.clone(),
            recurring: self.form_recurring,
            notes: self.form_notes.trim().to_string(),
        };
        self.db.add_transaction(&tx)?;
        self.refresh_transactions()?;
        self.reset_form();
        Ok(())
    }

    pub fn save_edited_transaction(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let id = self.editing_id.ok_or("No transaction being edited")?;
        let amount: f64 = self.form_amount.trim().parse()
            .map_err(|_| "Invalid amount")?;
        let tag = self.config.tags.get(self.form_tag_index)
            .cloned()
            .unwrap_or_else(|| "other".to_string());
        let tx = Transaction {
            id,
            amount,
            description: self.form_description.trim().to_string(),
            transaction_type: self.form_type.clone(),
            tag,
            date: self.form_date.clone(),
            recurring: self.form_recurring,
            notes: self.form_notes.trim().to_string(),
        };
        self.db.update_transaction(&tx)?;
        self.refresh_transactions()?;
        self.reset_form();
        Ok(())
    }

    pub fn delete_selected(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(tx) = self.selected_transaction().cloned() {
            self.undo_buffer = Some(tx.clone());
            self.db.delete_transaction(tx.id)?;
            self.refresh_transactions()?;
        }
        Ok(())
    }

    pub fn undo_delete(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(tx) = self.undo_buffer.take() {
            self.db.add_transaction(&tx)?;
            self.refresh_transactions()?;
            self.status_message = Some("Undo: transaction restored.".to_string());
        }
        Ok(())
    }

    pub fn begin_edit_selected(&mut self) {
        if let Some(tx) = self.selected_transaction().cloned() {
            self.form_amount      = format!("{:.2}", tx.amount);
            self.form_description = tx.description.clone();
            self.form_type        = tx.transaction_type.clone();
            self.form_tag_index   = self.config.tags.iter()
                .position(|t| t == &tx.tag).unwrap_or(0);
            self.form_date        = tx.date.clone();
            self.form_recurring   = tx.recurring;
            self.form_notes       = tx.notes.clone();
            self.active_field     = FormField::Amount;
            self.editing_id       = Some(tx.id);
            self.error_message    = None;
            self.mode             = AppMode::EditingTransaction;
        }
    }

    pub fn reset_form(&mut self) {
        self.form_amount      = String::new();
        self.form_description = String::new();
        self.form_type        = TransactionType::Debit;
        self.form_tag_index   = 0;
        self.form_date        = Local::now().format("%Y-%m-%d").to_string();
        self.form_recurring   = false;
        self.form_notes       = String::new();
        self.active_field     = FormField::Amount;
        self.editing_id       = None;
    }

    // -- Budget goals ----------------------------------------------------------

    pub fn save_budget_goal(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let tag = self.config.tags.get(self.budget_tag_index)
            .cloned()
            .unwrap_or_default();
        let amount: f64 = self.budget_input.trim().parse()
            .map_err(|_| "Invalid budget amount")?;
        self.db.set_budget_goal(&tag, amount)?;
        self.budget_goals.insert(tag, amount);
        self.budget_input.clear();
        Ok(())
    }

    /// Returns monthly spend per tag for the current month
    pub fn current_month_spend_by_tag(&self) -> HashMap<String, f64> {
        let now = Local::now();
        let prefix = now.format("%Y-%m").to_string();
        let mut map: HashMap<String, f64> = HashMap::new();
        for tx in &self.transactions {
            if tx.transaction_type == TransactionType::Debit && tx.date.starts_with(&prefix) {
                *map.entry(tx.tag.clone()).or_insert(0.0) += tx.amount;
            }
        }
        map
    }

    /// Returns monthly net (credit - debit) keyed by "YYYY-MM"
    pub fn monthly_summary(&self) -> Vec<(String, f64, f64)> {
        let mut map: HashMap<String, (f64, f64)> = HashMap::new();
        for tx in &self.transactions {
            let key: String = tx.date.chars().take(7).collect();
            let entry = map.entry(key).or_insert((0.0, 0.0));
            if tx.transaction_type == TransactionType::Credit {
                entry.0 += tx.amount;
            } else {
                entry.1 += tx.amount;
            }
        }
        let mut months: Vec<(String, f64, f64)> = map
            .into_iter()
            .map(|(k, (c, d))| (k, c, d))
            .collect();
        months.sort_by(|a, b| a.0.cmp(&b.0));
        months
    }

    // -- Navigation helpers ----------------------------------------------------

    pub fn next_field(&mut self) {
        self.active_field = match self.active_field {
            FormField::Amount      => FormField::Description,
            FormField::Description => FormField::Type,
            FormField::Type        => FormField::Tag,
            FormField::Tag         => FormField::Date,
            FormField::Date        => FormField::Recurring,
            FormField::Recurring   => FormField::Notes,
            FormField::Notes       => FormField::Amount,
        };
    }

    pub fn prev_field(&mut self) {
        self.active_field = match self.active_field {
            FormField::Amount      => FormField::Notes,
            FormField::Description => FormField::Amount,
            FormField::Type        => FormField::Description,
            FormField::Tag         => FormField::Type,
            FormField::Date        => FormField::Tag,
            FormField::Recurring   => FormField::Date,
            FormField::Notes       => FormField::Recurring,
        };
    }
}

