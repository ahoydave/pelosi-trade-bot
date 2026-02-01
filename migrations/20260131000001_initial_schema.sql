-- Congress trades table: tracks politician trades from Quiver API
CREATE TABLE IF NOT EXISTS congress_trades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    politician TEXT NOT NULL,
    ticker TEXT NOT NULL,
    trade_type TEXT NOT NULL CHECK(trade_type IN ('BUY', 'SELL')),
    amount TEXT NOT NULL, -- Store as text since Quiver provides ranges like "$1,001 - $15,000"
    filed_date TEXT NOT NULL, -- ISO 8601 format
    transaction_date TEXT NOT NULL, -- ISO 8601 format
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(politician, ticker, transaction_date, trade_type, amount)
);

CREATE INDEX IF NOT EXISTS idx_congress_trades_politician ON congress_trades(politician);
CREATE INDEX IF NOT EXISTS idx_congress_trades_ticker ON congress_trades(ticker);
CREATE INDEX IF NOT EXISTS idx_congress_trades_filed_date ON congress_trades(filed_date);
CREATE INDEX IF NOT EXISTS idx_congress_trades_transaction_date ON congress_trades(transaction_date);

-- Our executed trades table: tracks actual trades we execute
CREATE TABLE IF NOT EXISTS executed_trades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ticker TEXT NOT NULL,
    side TEXT NOT NULL CHECK(side IN ('BUY', 'SELL')),
    qty REAL NOT NULL,
    entry_price REAL NOT NULL,
    exit_price REAL,
    pnl REAL,
    entry_timestamp TEXT NOT NULL, -- ISO 8601 format
    exit_timestamp TEXT,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK(status IN ('OPEN', 'CLOSED')),
    congress_trade_id INTEGER,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (congress_trade_id) REFERENCES congress_trades(id)
);

CREATE INDEX IF NOT EXISTS idx_executed_trades_ticker ON executed_trades(ticker);
CREATE INDEX IF NOT EXISTS idx_executed_trades_status ON executed_trades(status);
CREATE INDEX IF NOT EXISTS idx_executed_trades_entry_timestamp ON executed_trades(entry_timestamp);

-- Politician performance tracking table
CREATE TABLE IF NOT EXISTS politician_performance (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    politician_name TEXT NOT NULL UNIQUE,
    total_trades INTEGER NOT NULL DEFAULT 0,
    winning_trades INTEGER NOT NULL DEFAULT 0,
    losing_trades INTEGER NOT NULL DEFAULT 0,
    win_rate REAL NOT NULL DEFAULT 0.0,
    avg_return REAL NOT NULL DEFAULT 0.0,
    total_pnl REAL NOT NULL DEFAULT 0.0,
    last_updated TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_politician_performance_win_rate ON politician_performance(win_rate);
CREATE INDEX IF NOT EXISTS idx_politician_performance_avg_return ON politician_performance(avg_return);
