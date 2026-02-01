use anyhow::Result;
use dotenv::dotenv;
use politician_trading_bot::Database;
use tracing::info;
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    // Load environment variables
    dotenv().ok();

    info!("Starting Politician Trading Bot");

    // Get database URL from environment
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://politician_trades.db".to_string());

    info!("Connecting to database: {}", database_url);

    // Initialize database connection
    let db = Database::new(&database_url).await?;

    // Run migrations
    info!("Running database migrations");
    db.migrate().await?;

    info!("Database initialized successfully");

    // TODO: Add main trading loop here
    // - Poll Quiver API for new trades
    // - Filter by politician performance
    // - Execute trades via Alpaca
    // - Update performance metrics

    Ok(())
}
