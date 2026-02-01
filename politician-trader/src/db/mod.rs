use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct CongressTrade {
    pub id: Option<i64>,
    pub politician: String,
    pub ticker: String,
    pub trade_type: String, // "buy" or "sell"
    pub amount_min: Option<f64>,
    pub amount_max: Option<f64>,
    pub filed_date: String,
    pub transaction_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ExecutedTrade {
    pub id: Option<i64>,
    pub ticker: String,
    pub side: String, // "buy" or "sell"
    pub qty: f64,
    pub entry_price: f64,
    pub exit_price: Option<f64>,
    pub pnl: Option<f64>,
    pub entry_time: String,
    pub exit_time: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PoliticianStats {
    pub id: Option<i64>,
    pub politician: String,
    pub total_trades: i32,
    pub win_rate: f64,
    pub avg_return: f64,
    pub updated_at: String,
}

pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn new(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = SqlitePool::connect(database_url).await?;
        Ok(Self { pool })
    }

    pub async fn init_schema(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS congress_trades (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                politician TEXT NOT NULL,
                ticker TEXT NOT NULL,
                trade_type TEXT NOT NULL,
                amount_min REAL,
                amount_max REAL,
                filed_date TEXT NOT NULL,
                transaction_date TEXT NOT NULL,
                created_at TEXT DEFAULT CURRENT_TIMESTAMP
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS executed_trades (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ticker TEXT NOT NULL,
                side TEXT NOT NULL,
                qty REAL NOT NULL,
                entry_price REAL NOT NULL,
                exit_price REAL,
                pnl REAL,
                entry_time TEXT NOT NULL,
                exit_time TEXT,
                reason TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS politician_stats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                politician TEXT NOT NULL UNIQUE,
                total_trades INTEGER DEFAULT 0,
                win_rate REAL DEFAULT 0.0,
                avg_return REAL DEFAULT 0.0,
                updated_at TEXT DEFAULT CURRENT_TIMESTAMP
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn insert_congress_trade(&self, trade: &CongressTrade) -> Result<i64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            INSERT INTO congress_trades (politician, ticker, trade_type, amount_min, amount_max, filed_date, transaction_date)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&trade.politician)
        .bind(&trade.ticker)
        .bind(&trade.trade_type)
        .bind(trade.amount_min)
        .bind(trade.amount_max)
        .bind(&trade.filed_date)
        .bind(&trade.transaction_date)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_rowid())
    }

    pub async fn get_recent_congress_trades(
        &self,
        since: &str,
    ) -> Result<Vec<CongressTrade>, sqlx::Error> {
        sqlx::query_as::<_, CongressTrade>(
            r#"
            SELECT id, politician, ticker, trade_type, amount_min, amount_max, filed_date, transaction_date
            FROM congress_trades
            WHERE filed_date >= ?
            ORDER BY filed_date DESC
            "#,
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await
    }

    pub async fn insert_executed_trade(
        &self,
        trade: &ExecutedTrade,
    ) -> Result<i64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            INSERT INTO executed_trades (ticker, side, qty, entry_price, exit_price, pnl, entry_time, exit_time, reason)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&trade.ticker)
        .bind(&trade.side)
        .bind(trade.qty)
        .bind(trade.entry_price)
        .bind(trade.exit_price)
        .bind(trade.pnl)
        .bind(&trade.entry_time)
        .bind(&trade.exit_time)
        .bind(&trade.reason)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_rowid())
    }

    pub async fn get_all_executed_trades(&self) -> Result<Vec<ExecutedTrade>, sqlx::Error> {
        sqlx::query_as::<_, ExecutedTrade>(
            r#"
            SELECT id, ticker, side, qty, entry_price, exit_price, pnl, entry_time, exit_time, reason
            FROM executed_trades
            ORDER BY entry_time DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    pub async fn upsert_politician_stats(
        &self,
        stats: &PoliticianStats,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO politician_stats (politician, total_trades, win_rate, avg_return, updated_at)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(politician) DO UPDATE SET
                total_trades = excluded.total_trades,
                win_rate = excluded.win_rate,
                avg_return = excluded.avg_return,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&stats.politician)
        .bind(stats.total_trades)
        .bind(stats.win_rate)
        .bind(stats.avg_return)
        .bind(&stats.updated_at)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_politician_stats(
        &self,
        politician: &str,
    ) -> Result<Option<PoliticianStats>, sqlx::Error> {
        sqlx::query_as::<_, PoliticianStats>(
            r#"
            SELECT id, politician, total_trades, win_rate, avg_return, updated_at
            FROM politician_stats
            WHERE politician = ?
            "#,
        )
        .bind(politician)
        .fetch_optional(&self.pool)
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup_test_db() -> Database {
        let db = Database::new(":memory:").await.unwrap();
        db.init_schema().await.unwrap();
        db
    }

    #[tokio::test]
    async fn test_insert_and_retrieve_congress_trade() {
        let db = setup_test_db().await;

        let trade = CongressTrade {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            trade_type: "buy".to_string(),
            amount_min: Some(1000.0),
            amount_max: Some(15000.0),
            filed_date: "2024-01-15".to_string(),
            transaction_date: "2024-01-10".to_string(),
        };

        let id = db.insert_congress_trade(&trade).await.unwrap();
        assert!(id > 0);

        let trades = db.get_recent_congress_trades("2024-01-01").await.unwrap();
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].politician, "Nancy Pelosi");
        assert_eq!(trades[0].ticker, "AAPL");
    }

    #[tokio::test]
    async fn test_insert_executed_trade() {
        let db = setup_test_db().await;

        let trade = ExecutedTrade {
            id: None,
            ticker: "TSLA".to_string(),
            side: "buy".to_string(),
            qty: 10.0,
            entry_price: 250.0,
            exit_price: None,
            pnl: None,
            entry_time: "2024-01-15T10:00:00Z".to_string(),
            exit_time: None,
            reason: "Pelosi bought $50k".to_string(),
        };

        let id = db.insert_executed_trade(&trade).await.unwrap();
        assert!(id > 0);

        let trades = db.get_all_executed_trades().await.unwrap();
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].ticker, "TSLA");
        assert_eq!(trades[0].qty, 10.0);
    }

    #[tokio::test]
    async fn test_upsert_politician_stats() {
        let db = setup_test_db().await;

        let stats = PoliticianStats {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            total_trades: 5,
            win_rate: 0.8,
            avg_return: 0.15,
            updated_at: "2024-01-15T10:00:00Z".to_string(),
        };

        db.upsert_politician_stats(&stats).await.unwrap();

        let retrieved = db
            .get_politician_stats("Nancy Pelosi")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(retrieved.total_trades, 5);
        assert_eq!(retrieved.win_rate, 0.8);

        // Update
        let updated_stats = PoliticianStats {
            id: None,
            politician: "Nancy Pelosi".to_string(),
            total_trades: 10,
            win_rate: 0.9,
            avg_return: 0.20,
            updated_at: "2024-01-20T10:00:00Z".to_string(),
        };

        db.upsert_politician_stats(&updated_stats).await.unwrap();

        let retrieved = db
            .get_politician_stats("Nancy Pelosi")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(retrieved.total_trades, 10);
        assert_eq!(retrieved.win_rate, 0.9);
    }

    #[tokio::test]
    async fn test_query_by_date_range() {
        let db = setup_test_db().await;

        // Insert trades with different dates
        let trade1 = CongressTrade {
            id: None,
            politician: "Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            trade_type: "buy".to_string(),
            amount_min: Some(1000.0),
            amount_max: Some(15000.0),
            filed_date: "2024-01-10".to_string(),
            transaction_date: "2024-01-05".to_string(),
        };

        let trade2 = CongressTrade {
            id: None,
            politician: "Crenshaw".to_string(),
            ticker: "MSFT".to_string(),
            trade_type: "sell".to_string(),
            amount_min: Some(5000.0),
            amount_max: Some(50000.0),
            filed_date: "2024-02-15".to_string(),
            transaction_date: "2024-02-10".to_string(),
        };

        db.insert_congress_trade(&trade1).await.unwrap();
        db.insert_congress_trade(&trade2).await.unwrap();

        // Query only February trades
        let trades = db.get_recent_congress_trades("2024-02-01").await.unwrap();
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].politician, "Crenshaw");

        // Query all trades
        let trades = db.get_recent_congress_trades("2024-01-01").await.unwrap();
        assert_eq!(trades.len(), 2);
    }
}
