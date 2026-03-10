# Ledge

[![Built with Ratatui](https://img.shields.io/badge/built%20with-ratatui-orange.svg)](https://ratatui.rs)
[![Crates.io v0.1.0](https://img.shields.io/crates/v/ledge-finance-tracker.svg)](https://crates.io/crates/ledge-finance-tracker)
[![Crates.io Downloads](https://img.shields.io/crates/d/ledge-finance-tracker.svg)](https://crates.io/crates/ledge-finance-tracker)

A fast, lightweight terminal-based personal finance tracker built in Rust. Record transactions, track budgets, export reports, and view spending insights directly from your terminal.

## Features
- Transaction management: add, edit, and delete credit/debit entries
- Search and filter by amount, date, description, or tag
- Statistics view: see totals, biggest expenses, and spending breakdowns by tag
- Budget goals: set and monitor monthly spending limits per category
- CSV Import and Export
- Configurable tags and display currency
- Local SQLite database storage
- Fully keyboard-driven interface with Vim-style bindings

## Screenshots

### Main Interface
<img width="1519" height="758" alt="image" src="https://github.com/user-attachments/assets/60c076ee-9411-4c57-97cf-94a61cd95c05" />


### Statistics & Overview
<img width="1519" height="758" alt="image" src="https://github.com/user-attachments/assets/6cf24ce7-80f6-4b2c-8ab4-32fdefb3d37d" />


### Budget Setup
<img width="1519" height="758" alt="image" src="https://github.com/user-attachments/assets/5c4d7c08-ffd4-4b46-bbe2-102317b317ca" />


## Installation

### Via Cargo
```bash
cargo install ledge-finance-tracker
```

### Build from Source
Requires Rust.

```bash
git clone https://github.com/yourusername/ledge-finance-tracker
cd ledge-finance-tracker
cargo build --release
```
Binary: `target/release/ledge-finance-tracker` (Windows: `ledge-finance-tracker.exe`)

#### Linux / macOS
```bash
mkdir -p ~/.local/bin
cp target/release/ledge-finance-tracker ~/.local/bin/
chmod +x ~/.local/bin/ledge-finance-tracker
ledge-finance-tracker
```
Ensure `~/.local/bin` is in your `$PATH`:
```bash
export PATH="$HOME/.local/bin:$PATH"
```

#### Windows
Copy `ledge-finance-tracker.exe` to a permanent location (e.g., `C:\Users\<you>\bin\`)
Add that folder to your PATH via System Properties.
Run `ledge-finance-tracker` from any terminal.

## Configuration
The config and database files are created automatically on the first run.

| OS | Database | Config |
| :--- | :--- | :--- |
| **Linux** | `~/.local/share/ledge/ledge.db` | `~/.config/ledge/config.yaml` |
| **macOS** | `~/Library/Application Support/ledge/ledge.db` | `~/Library/Preferences/ledge/config.yaml` |
| **Windows** | `AppData\Roaming\ledge\data\ledge.db` | `AppData\Roaming\ledge\config\config.yaml` |

### config.yaml
```yaml
currency: "$" 

tags:
  - food
  - travel
  - shopping
  - bills
  - salary
  - other
```

## Planned Features
- Multi-currency support
- Interactive reporting
- Data backup and sync

Feature request or bug? Open an issue.

## License
MIT
