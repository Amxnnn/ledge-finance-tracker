use std::fmt;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionType {
    Credit,
    Debit,
}

impl fmt::Display for TransactionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransactionType::Credit => write!(f, "Credit"),
            TransactionType::Debit => write!(f, "Debit"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: i64,
    pub amount: f64,
    pub description: String,
    pub transaction_type: TransactionType,
    pub tag: String,
    pub date: String, // YYYY-MM-DD
    pub recurring: bool,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppMode {
    Normal,
    AddingTransaction,
    EditingTransaction,
    Stats,
    Search,
    ConfirmDelete,
    BudgetSetup,
    CsvExport,
    MonthlyReport,
    Help,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FormField {
    Amount,
    Description,
    Type,
    Tag,
    Date,
    Recurring,
    Notes,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SortField {
    Date,
    Amount,
    Tag,
}

impl fmt::Display for SortField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SortField::Date => write!(f, "Date"),
            SortField::Amount => write!(f, "Amount"),
            SortField::Tag => write!(f, "Tag"),
        }
    }
}

/// Per-tag color palette (cycles through these)
pub const TAG_COLORS: &[Color] = &[
    Color::Cyan,
    Color::Magenta,
    Color::Yellow,
    Color::Green,
    Color::Blue,
    Color::LightRed,
    Color::LightGreen,
    Color::LightCyan,
    Color::LightMagenta,
    Color::LightYellow,
];

// Re-export ratatui Color so models.rs can define the palette
pub use ratatui::style::Color;

pub fn tag_color(tag: &str, all_tags: &[String]) -> Color {
    let idx = all_tags.iter().position(|t| t == tag).unwrap_or(0);
    TAG_COLORS[idx % TAG_COLORS.len()]
}
