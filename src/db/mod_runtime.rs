use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};
use anyhow::Result;

/// Represents a trade filed by a US Congress member
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct CongressTrade {
    pub id: Option<i64>,
    pub politician: String,
    pub ticker: String,
    pub trade_type: String, // "BUY" or "SELL"
    pub amount: String,     // e.g., "$1,001 - $15,000"
    pub filed_date: String,
    pub transaction_date: String,
    pub created_at: Option<String>,
}

/// Represents a trade we executed based on congress data
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct ExecutedTrade {
    pub id: Option<i64>,
    pub ticker: String,
    pub side: String, // "BUY" or "SELL"
    pub qty: f64,
    pub entry_price: f64,
    pub exit_price: Option<f64>,
    pub pnl: Option<f64>,
    pub entry_timestamp: String,
    pub exit_timestamp: Option<String>,
    pub status: String, // "OPEN" or "CLOSED"
    pub congress_trade_id: Option<i64>,
    pub created_at: Option<String>,
}

/// Tracks performance metrics for each politician
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct PoliticianPerformance {
    pub id: Option<i64>,
    pub politician_name: String,
    pub total_trades: i64,
    pub winning_trades: i64,
    pub losing_trades: i64,
    pub win_rate: f64,
    pub avg_return: f64,
    pub total_pnl: f64,
    pub last_updated: Option<String>,
}

/// Database operations for congress trades
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Create a new database connection pool
    pub async fn new(database_url: &str) -> Result<Self> {
        let pool = SqlitePool::connect(database_url).await?;
        Ok(Self { pool })
    }

    /// Run migrations
    pub async fn migrate(&self) -> Result<()> {
        sqlx::migrate!("./migrations").run(&self.pool).await?;
        Ok(())
    }

    /// Insert a new congress trade
    pub async fn insert_congress_trade(&self, trade: &CongressTrade) -> Result<i64> {
        let result = sqlx::query(
            r#"
            INSERT INTO congress_trades (politician, ticker, trade_type, amount, filed_date, transaction_date)
            VALUES (?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&trade.politician)
        .bind(&trade.ticker)
        .bind(&trade.trade_type)
        .bind(&trade.amount)
        .bind(&trade.filed_date)
        .bind(&trade.transaction_date)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_rowid())
    }

    /// Get congress trades by date range
    pub async fn get_congress_trades_by_date_range(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> Result<Vec<CongressTrade>> {
        let trades = sqlx::query_as::<_, CongressTrade>(
            r#"
            SELECT id, politician, ticker, trade_type, amount, filed_date, transaction_date, created_at
            FROM congress_trades
            WHERE filed_date >= ? AND filed_date <= ?
            ORDER BY filed_date DESC
            "#
        )
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await?;

        Ok(trades)
    }

    /// Get congress trades by politician
    pub async fn get_congress_trades_by_politician(
        &self,
        politician: &str,
    ) -> Result<Vec<CongressTrade>> {
        let trades = sqlx::query_as::<_, CongressTrade>(
            r#"
            SELECT id, politician, ticker, trade_type, amount, filed_date, transaction_date, created_at
            FROM congress_trades
            WHERE politician = ?
            ORDER BY filed_date DESC
            "#
        )
        .bind(politician)
        .fetch_all(&self.pool)
        .await?;

        Ok(trades)
    }

    /// Get congress trades by ticker
    pub async fn get_congress_trades_by_ticker(
        &self,
        ticker: &str,
    ) -> Result<Vec<CongressTrade>> {
        let trades = sqlx::query_as::<_, CongressTrade>(
            r#"
            SELECT id, politician, ticker, trade_type, amount, filed_date, transaction_date, created_at
            FROM congress_trades
            WHERE ticker = ?
            ORDER BY filed_date DESC
            "#
        )
        .bind(ticker)
        .fetch_all(&self.pool)
        .await?;

        Ok(trades)
    }

    /// Insert a new executed trade
    pub async fn insert_executed_trade(&self, trade: &ExecutedTrade) -> Result<i64> {
        let result = sqlx::query(
            r#"
            INSERT INTO executed_trades (ticker, side, qty, entry_price, entry_timestamp, status, congress_trade_id)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&trade.ticker)
        .bind(&trade.side)
        .bind(trade.qty)
        .bind(trade.entry_price)
        .bind(&trade.entry_timestamp)
        .bind(&trade.status)
        .bind(trade.congress_trade_id)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_rowid())
    }

    /// Update executed trade with exit information
    pub async fn close_executed_trade(
        &self,
        id: i64,
        exit_price: f64,
        exit_timestamp: &str,
        pnl: f64,
    ) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE executed_trades
            SET exit_price = ?, exit_timestamp = ?, pnl = ?, status = 'CLOSED'
            WHERE id = ?
            "#
        )
        .bind(exit_price)
        .bind(exit_timestamp)
        .bind(pnl)
        .bind(id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Get all open executed trades
    pub async fn get_open_trades(&self) -> Result<Vec<ExecutedTrade>> {
        let trades = sqlx::query_as::<_, ExecutedTrade>(
            r#"
            SELECT id, ticker, side, qty, entry_price, exit_price, pnl,
                   entry_timestamp, exit_timestamp, status, congress_trade_id, created_at
            FROM executed_trades
            WHERE status = 'OPEN'
            ORDER BY entry_timestamp DESC
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(trades)
    }

    /// Get executed trades by date range
    pub async fn get_executed_trades_by_date_range(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> Result<Vec<ExecutedTrade>> {
        let trades = sqlx::query_as::<_, ExecutedTrade>(
            r#"
            SELECT id, ticker, side, qty, entry_price, exit_price, pnl,
                   entry_timestamp, exit_timestamp, status, congress_trade_id, created_at
            FROM executed_trades
            WHERE entry_timestamp >= ? AND entry_timestamp <= ?
            ORDER BY entry_timestamp DESC
            "#
        )
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await?;

        Ok(trades)
    }

    /// Insert or update politician performance
    pub async fn upsert_politician_performance(
        &self,
        performance: &PoliticianPerformance,
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO politician_performance
                (politician_name, total_trades, winning_trades, losing_trades, win_rate, avg_return, total_pnl)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(politician_name) DO UPDATE SET
                total_trades = excluded.total_trades,
                winning_trades = excluded.winning_trades,
                losing_trades = excluded.losing_trades,
                win_rate = excluded.win_rate,
                avg_return = excluded.avg_return,
                total_pnl = excluded.total_pnl,
                last_updated = datetime('now')
            "#
        )
        .bind(&performance.politician_name)
        .bind(performance.total_trades)
        .bind(performance.winning_trades)
        .bind(performance.losing_trades)
        .bind(performance.win_rate)
        .bind(performance.avg_return)
        .bind(performance.total_pnl)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Get politician performance by name
    pub async fn get_politician_performance(
        &self,
        politician_name: &str,
    ) -> Result<Option<PoliticianPerformance>> {
        let performance = sqlx::query_as::<_, PoliticianPerformance>(
            r#"
            SELECT id, politician_name, total_trades, winning_trades, losing_trades,
                   win_rate, avg_return, total_pnl, last_updated
            FROM politician_performance
            WHERE politician_name = ?
            "#
        )
        .bind(politician_name)
        .fetch_optional(&self.pool)
        .await?;

        Ok(performance)
    }

    /// Get top performing politicians by win rate
    pub async fn get_top_politicians(&self, limit: i64) -> Result<Vec<PoliticianPerformance>> {
        let politicians = sqlx::query_as::<_, PoliticianPerformance>(
            r#"
            SELECT id, politician_name, total_trades, winning_trades, losing_trades,
                   win_rate, avg_return, total_pnl, last_updated
            FROM politician_performance
            WHERE total_trades >= 5
            ORDER BY win_rate DESC, avg_return DESC
            LIMIT ?
            "#
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(politicians)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup_test_db() -> Database {
        let db = Database::new("sqlite::memory:").await.unwrap();
        db.migrate().await.unwrap();
        db
    }

    #[tokio::test]
    async fn test_insert_and_retrieve_congress_trade() {
        let db = setup_test_db().await;

        let trade = CongressTrade {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            ticker: "NVDA".to_string(),
            trade_type: "BUY".to_string(),
            amount: "$1,001 - $15,000".to_string(),
            filed_date: "2026-01-15".to_string(),
            transaction_date: "2026-01-10".to_string(),
            created_at: None,
        };

        let id = db.insert_congress_trade(&trade).await.unwrap();
        assert!(id > 0);

        // Test retrieval by politician
        let trades = db
            .get_congress_trades_by_politician("Nancy Pelosi")
            .await
            .unwrap();
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].ticker, "NVDA");
        assert_eq!(trades[0].trade_type, "BUY");
    }

    #[tokio::test]
    async fn test_get_congress_trades_by_date_range() {
        let db = setup_test_db().await;

        // Insert multiple trades with different dates
        let trade1 = CongressTrade {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            trade_type: "BUY".to_string(),
            amount: "$15,001 - $50,000".to_string(),
            filed_date: "2026-01-10".to_string(),
            transaction_date: "2026-01-05".to_string(),
            created_at: None,
        };

        let trade2 = CongressTrade {
            id: None,
            politician: "Dan Crenshaw".to_string(),
            ticker: "MSFT".to_string(),
            trade_type: "BUY".to_string(),
            amount: "$1,001 - $15,000".to_string(),
            filed_date: "2026-01-20".to_string(),
            transaction_date: "2026-01-18".to_string(),
            created_at: None,
        };

        let trade3 = CongressTrade {
            id: None,
            politician: "Tommy Tuberville".to_string(),
            ticker: "TSLA".to_string(),
            trade_type: "SELL".to_string(),
            amount: "$50,001 - $100,000".to_string(),
            filed_date: "2026-02-01".to_string(),
            transaction_date: "2026-01-30".to_string(),
            created_at: None,
        };

        db.insert_congress_trade(&trade1).await.unwrap();
        db.insert_congress_trade(&trade2).await.unwrap();
        db.insert_congress_trade(&trade3).await.unwrap();

        // Query trades in January
        let trades = db
            .get_congress_trades_by_date_range("2026-01-01", "2026-01-31")
            .await
            .unwrap();

        assert_eq!(trades.len(), 2);
        assert_eq!(trades[0].ticker, "MSFT"); // Most recent first
        assert_eq!(trades[1].ticker, "AAPL");
    }

    #[tokio::test]
    async fn test_get_congress_trades_by_ticker() {
        let db = setup_test_db().await;

        let trade1 = CongressTrade {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            ticker: "NVDA".to_string(),
            trade_type: "BUY".to_string(),
            amount: "$15,001 - $50,000".to_string(),
            filed_date: "2026-01-10".to_string(),
            transaction_date: "2026-01-05".to_string(),
            created_at: None,
        };

        let trade2 = CongressTrade {
            id: None,
            politician: "Dan Crenshaw".to_string(),
            ticker: "NVDA".to_string(),
            trade_type: "BUY".to_string(),
            amount: "$1,001 - $15,000".to_string(),
            filed_date: "2026-01-20".to_string(),
            transaction_date: "2026-01-18".to_string(),
            created_at: None,
        };

        db.insert_congress_trade(&trade1).await.unwrap();
        db.insert_congress_trade(&trade2).await.unwrap();

        let trades = db.get_congress_trades_by_ticker("NVDA").await.unwrap();
        assert_eq!(trades.len(), 2);
    }

    #[tokio::test]
    async fn test_insert_and_close_executed_trade() {
        let db = setup_test_db().await;

        let trade = ExecutedTrade {
            id: None,
            ticker: "AAPL".to_string(),
            side: "BUY".to_string(),
            qty: 10.0,
            entry_price: 150.0,
            exit_price: None,
            pnl: None,
            entry_timestamp: "2026-01-15T10:30:00Z".to_string(),
            exit_timestamp: None,
            status: "OPEN".to_string(),
            congress_trade_id: None,
            created_at: None,
        };

        let id = db.insert_executed_trade(&trade).await.unwrap();
        assert!(id > 0);

        // Verify it appears in open trades
        let open_trades = db.get_open_trades().await.unwrap();
        assert_eq!(open_trades.len(), 1);
        assert_eq!(open_trades[0].ticker, "AAPL");
        assert_eq!(open_trades[0].status, "OPEN");

        // Close the trade
        let exit_price = 160.0;
        let pnl = (exit_price - trade.entry_price) * trade.qty;
        db.close_executed_trade(id, exit_price, "2026-01-20T15:00:00Z", pnl)
            .await
            .unwrap();

        // Verify it's no longer in open trades
        let open_trades = db.get_open_trades().await.unwrap();
        assert_eq!(open_trades.len(), 0);
    }

    #[tokio::test]
    async fn test_get_executed_trades_by_date_range() {
        let db = setup_test_db().await;

        let trade1 = ExecutedTrade {
            id: None,
            ticker: "AAPL".to_string(),
            side: "BUY".to_string(),
            qty: 10.0,
            entry_price: 150.0,
            exit_price: None,
            pnl: None,
            entry_timestamp: "2026-01-10T10:00:00Z".to_string(),
            exit_timestamp: None,
            status: "OPEN".to_string(),
            congress_trade_id: None,
            created_at: None,
        };

        let trade2 = ExecutedTrade {
            id: None,
            ticker: "MSFT".to_string(),
            side: "BUY".to_string(),
            qty: 5.0,
            entry_price: 300.0,
            exit_price: None,
            pnl: None,
            entry_timestamp: "2026-01-25T14:30:00Z".to_string(),
            exit_timestamp: None,
            status: "OPEN".to_string(),
            congress_trade_id: None,
            created_at: None,
        };

        db.insert_executed_trade(&trade1).await.unwrap();
        db.insert_executed_trade(&trade2).await.unwrap();

        let trades = db
            .get_executed_trades_by_date_range("2026-01-01T00:00:00Z", "2026-01-15T23:59:59Z")
            .await
            .unwrap();

        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].ticker, "AAPL");
    }

    #[tokio::test]
    async fn test_upsert_and_retrieve_politician_performance() {
        let db = setup_test_db().await;

        let performance = PoliticianPerformance {
            id: None,
            politician_name: "Nancy Pelosi".to_string(),
            total_trades: 10,
            winning_trades: 8,
            losing_trades: 2,
            win_rate: 0.8,
            avg_return: 0.15,
            total_pnl: 15000.0,
            last_updated: None,
        };

        db.upsert_politician_performance(&performance)
            .await
            .unwrap();

        let retrieved = db
            .get_politician_performance("Nancy Pelosi")
            .await
            .unwrap();
        assert!(retrieved.is_some());

        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.politician_name, "Nancy Pelosi");
        assert_eq!(retrieved.total_trades, 10);
        assert_eq!(retrieved.winning_trades, 8);
        assert_eq!(retrieved.win_rate, 0.8);

        // Test update
        let updated_performance = PoliticianPerformance {
            id: None,
            politician_name: "Nancy Pelosi".to_string(),
            total_trades: 11,
            winning_trades: 9,
            losing_trades: 2,
            win_rate: 0.8181818181818182,
            avg_return: 0.16,
            total_pnl: 17000.0,
            last_updated: None,
        };

        db.upsert_politician_performance(&updated_performance)
            .await
            .unwrap();

        let retrieved = db
            .get_politician_performance("Nancy Pelosi")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(retrieved.total_trades, 11);
        assert_eq!(retrieved.winning_trades, 9);
    }

    #[tokio::test]
    async fn test_get_top_politicians() {
        let db = setup_test_db().await;

        let perf1 = PoliticianPerformance {
            id: None,
            politician_name: "Nancy Pelosi".to_string(),
            total_trades: 10,
            winning_trades: 8,
            losing_trades: 2,
            win_rate: 0.8,
            avg_return: 0.15,
            total_pnl: 15000.0,
            last_updated: None,
        };

        let perf2 = PoliticianPerformance {
            id: None,
            politician_name: "Dan Crenshaw".to_string(),
            total_trades: 8,
            winning_trades: 5,
            losing_trades: 3,
            win_rate: 0.625,
            avg_return: 0.10,
            total_pnl: 8000.0,
            last_updated: None,
        };

        let perf3 = PoliticianPerformance {
            id: None,
            politician_name: "Tommy Tuberville".to_string(),
            total_trades: 15,
            winning_trades: 12,
            losing_trades: 3,
            win_rate: 0.85,
            avg_return: 0.20,
            total_pnl: 30000.0,
            last_updated: None,
        };

        // Low trade count - should be filtered out
        let perf4 = PoliticianPerformance {
            id: None,
            politician_name: "Low Volume Trader".to_string(),
            total_trades: 3,
            winning_trades: 3,
            losing_trades: 0,
            win_rate: 1.0,
            avg_return: 0.50,
            total_pnl: 5000.0,
            last_updated: None,
        };

        db.upsert_politician_performance(&perf1).await.unwrap();
        db.upsert_politician_performance(&perf2).await.unwrap();
        db.upsert_politician_performance(&perf3).await.unwrap();
        db.upsert_politician_performance(&perf4).await.unwrap();

        let top_politicians = db.get_top_politicians(2).await.unwrap();
        assert_eq!(top_politicians.len(), 2);
        assert_eq!(top_politicians[0].politician_name, "Tommy Tuberville"); // Highest win rate
        assert_eq!(top_politicians[1].politician_name, "Nancy Pelosi");
    }

    #[tokio::test]
    async fn test_duplicate_congress_trade_handling() {
        let db = setup_test_db().await;

        let trade = CongressTrade {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            ticker: "NVDA".to_string(),
            trade_type: "BUY".to_string(),
            amount: "$1,001 - $15,000".to_string(),
            filed_date: "2026-01-15".to_string(),
            transaction_date: "2026-01-10".to_string(),
            created_at: None,
        };

        // First insert should succeed
        let id1 = db.insert_congress_trade(&trade).await.unwrap();
        assert!(id1 > 0);

        // Duplicate insert should fail due to UNIQUE constraint
        let result = db.insert_congress_trade(&trade).await;
        assert!(result.is_err());
    }
}
