use rusqlite::{Connection, Result, params};
use std::path::PathBuf;
use directories::ProjectDirs;
use crate::models::{Transaction, TransactionType};

pub struct DatabaseManager {
    conn: Connection,
}

fn db_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        // AppData\Roaming\ayan\ledge\data\budget.db
        if let Some(proj_dirs) = ProjectDirs::from("", "ayan", "ledge") {
            let data_dir = proj_dirs.data_dir().to_path_buf();
            return Some(data_dir.join("budget.db"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        // ~/Library/Application Support/com.ayan.ledge/budget.db
        if let Some(proj_dirs) = ProjectDirs::from("com", "ayan", "ledge") {
            return Some(proj_dirs.data_dir().join("budget.db"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        // ~/.local/share/ledge/budget.db
        if let Some(proj_dirs) = ProjectDirs::from("", "", "ledge") {
            return Some(proj_dirs.data_dir().join("budget.db"));
        }
    }
    #[allow(unreachable_code)]
    None
}

#[allow(dead_code)]
pub fn db_dir() -> Option<PathBuf> {
    db_path().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

fn map_row(row: &rusqlite::Row) -> rusqlite::Result<Transaction> {
    let type_str: String = row.get(3)?;
    let transaction_type = if type_str == "Credit" {
        TransactionType::Credit
    } else {
        TransactionType::Debit
    };
    let notes: String = row.get(7).unwrap_or_default();
    Ok(Transaction {
        id: row.get(0)?,
        amount: row.get(1)?,
        description: row.get(2)?,
        transaction_type,
        tag: row.get(4)?,
        date: row.get(5)?,
        recurring: row.get::<_, i64>(6)? != 0,
        notes,
    })
}

impl DatabaseManager {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let path = db_path().ok_or("Could not determine data directory")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        Ok(DatabaseManager { conn })
    }

    pub fn initialize(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS transactions (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                amount           REAL    NOT NULL,
                description      TEXT    NOT NULL,
                transaction_type TEXT    NOT NULL,
                tag              TEXT    NOT NULL,
                date             TEXT    NOT NULL,
                recurring        INTEGER NOT NULL DEFAULT 0,
                notes            TEXT    NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS budget_goals (
                tag    TEXT    PRIMARY KEY,
                amount REAL    NOT NULL
            );",
        )?;
        // Migrate: add notes column to existing DBs that predate this version
        let _ = self.conn.execute_batch(
            "ALTER TABLE transactions ADD COLUMN notes TEXT NOT NULL DEFAULT '';",
        );
        Ok(())
    }

    pub fn add_transaction(&self, tx: &Transaction) -> Result<()> {
        self.conn.execute(
            "INSERT INTO transactions
             (amount, description, transaction_type, tag, date, recurring, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                tx.amount,
                tx.description,
                tx.transaction_type.to_string(),
                tx.tag,
                tx.date,
                tx.recurring as i64,
                tx.notes,
            ],
        )?;
        Ok(())
    }

    pub fn update_transaction(&self, tx: &Transaction) -> Result<()> {
        self.conn.execute(
            "UPDATE transactions
             SET amount=?1, description=?2, transaction_type=?3,
                 tag=?4, date=?5, recurring=?6, notes=?7
             WHERE id=?8",
            params![
                tx.amount,
                tx.description,
                tx.transaction_type.to_string(),
                tx.tag,
                tx.date,
                tx.recurring as i64,
                tx.notes,
                tx.id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_transaction(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM transactions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_all_transactions(&self) -> Result<Vec<Transaction>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, amount, description, transaction_type, tag, date, recurring, notes
             FROM transactions ORDER BY date DESC, id DESC",
        )?;
        let rows = stmt.query_map([], map_row)?;
        rows.collect()
    }

    pub fn get_recurring_transactions(&self) -> Result<Vec<Transaction>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, amount, description, transaction_type, tag, date, recurring, notes
             FROM transactions WHERE recurring = 1",
        )?;
        let rows = stmt.query_map([], map_row)?;
        rows.collect()
    }

    pub fn transaction_exists_for_month(
        &self,
        description: &str,
        amount: f64,
        year: i32,
        month: u32,
    ) -> Result<bool> {
        let month_prefix = format!("{:04}-{:02}", year, month);
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM transactions
             WHERE description = ?1 AND amount = ?2 AND date LIKE ?3",
            params![description, amount, format!("{}%", month_prefix)],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    // â”€â”€ Budget goals â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    pub fn set_budget_goal(&self, tag: &str, amount: f64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO budget_goals (tag, amount) VALUES (?1, ?2)
             ON CONFLICT(tag) DO UPDATE SET amount=excluded.amount",
            params![tag, amount],
        )?;
        Ok(())
    }

    pub fn get_budget_goals(&self) -> Result<std::collections::HashMap<String, f64>> {
        let mut stmt = self.conn.prepare("SELECT tag, amount FROM budget_goals")?;
        let mut map = std::collections::HashMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?;
        for r in rows {
            let (tag, amount) = r?;
            map.insert(tag, amount);
        }
        Ok(map)
    }

    // â”€â”€ CSV export â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    pub fn export_csv(&self, path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
        let txs = self.get_all_transactions()?;
        let mut out = String::from("id,date,description,type,tag,amount,recurring,notes\n");
        for tx in &txs {
            out.push_str(&format!(
                "{},{},{},{},{},{:.2},{},{}\n",
                tx.id,
                tx.date,
                tx.description.replace(',', ";"),
                tx.transaction_type,
                tx.tag,
                tx.amount,
                if tx.recurring { 1 } else { 0 },
                tx.notes.replace(',', ";"),
            ));
        }
        std::fs::write(path, out)?;
        Ok(())
    }

    // â”€â”€ CSV import â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    pub fn import_csv(&self, path: &std::path::Path) -> Result<usize, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let mut lines = content.lines();
        let _header = lines.next();
        let mut count = 0usize;
        for line in lines {
            let cols: Vec<&str> = line.splitn(8, ',').collect();
            if cols.len() < 5 {
                continue;
            }
            let (date, desc, typ, tag, amount_str, recurring_str, notes) = if cols.len() >= 8 {
                (cols[1], cols[2], cols[3], cols[4], cols[5], cols[6], cols[7])
            } else {
                let notes = if cols.len() >= 7 { cols[6] } else { "" };
                let rec   = if cols.len() >= 6 { cols[5] } else { "0" };
                (cols[0], cols[1], cols[2], cols[3], cols[4], rec, notes)
            };
            let amount: f64 = match amount_str.trim().parse() { Ok(v) => v, Err(_) => continue };
            let transaction_type = if typ.trim().to_lowercase() == "credit" {
                TransactionType::Credit
            } else {
                TransactionType::Debit
            };
            let tx = Transaction {
                id: 0,
                amount,
                description: desc.replace(';', ","),
                transaction_type,
                tag: tag.trim().to_string(),
                date: date.trim().to_string(),
                recurring: recurring_str.trim() == "1",
                notes: notes.replace(';', ","),
            };
            self.add_transaction(&tx)?;
            count += 1;
        }
        Ok(count)
    }
}

