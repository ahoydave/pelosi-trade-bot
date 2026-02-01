use anyhow::Result;
use dotenv::dotenv;
use politician_trader::{backtest::Backtester, quiver::QuiverClient, strategy::Config};
use std::env;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    // Load .env file
    dotenv().ok();

    info!("🚀 Politician Trading Bot");

    // Get configuration from environment
    let quiver_api_key = env::var("QUIVER_API_KEY").expect("QUIVER_API_KEY must be set");

    let max_position_pct = env::var("MAX_POSITION_PCT")
        .unwrap_or_else(|_| "0.10".to_string())
        .parse::<f64>()
        .unwrap_or(0.10);

    let min_trade_value = env::var("MIN_TRADE_VALUE")
        .unwrap_or_else(|_| "1000".to_string())
        .parse::<f64>()
        .unwrap_or(1000.0);

    let tracked_politicians: Vec<String> = env::var("TRACKED_POLITICIANS")
        .unwrap_or_else(|_| "pelosi,crenshaw,tuberville".to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();

    info!("📊 Configuration:");
    info!("  Max Position: {:.1}%", max_position_pct * 100.0);
    info!("  Min Trade Value: ${:.0}", min_trade_value);
    info!("  Tracked Politicians: {:?}", tracked_politicians);

    // Create Quiver client
    let quiver_client = QuiverClient::new(quiver_api_key);

    info!("\n📡 Fetching congress trading data from Quiver...");

    // Fetch congress trades
    let congress_trades = match quiver_client.get_congress_trades().await {
        Ok(trades) => {
            info!("✅ Fetched {} total congress trades", trades.len());
            trades
        }
        Err(e) => {
            warn!("⚠️  Failed to fetch trades: {}", e);
            info!("💡 Make sure your QUIVER_API_KEY is valid in .env file");
            return Err(e);
        }
    };

    // Filter by date (last 90 days for backtest)
    let since_date = "2024-01-01"; // Adjust as needed
    let filtered_trades = quiver_client.filter_by_date(congress_trades.clone(), since_date);
    info!(
        "📅 Filtered to {} trades since {}",
        filtered_trades.len(),
        since_date
    );

    // Filter by tracked politicians
    let politician_trades = quiver_client.filter_by_politicians(filtered_trades, &tracked_politicians);
    info!(
        "👥 Found {} trades from tracked politicians",
        politician_trades.len()
    );

    // Show sample trades
    if !politician_trades.is_empty() {
        info!("\n📝 Sample Trades:");
        for (i, trade) in politician_trades.iter().take(5).enumerate() {
            let (min, max) = trade.parse_amount_range();
            info!(
                "  {}. {} - {} {} | ${:.0}-${:.0} | Filed: {}",
                i + 1,
                trade.representative,
                trade.ticker,
                trade.transaction,
                min.unwrap_or(0.0),
                max.unwrap_or(0.0),
                trade.filed
            );
        }
    }

    // Run backtest
    info!("\n🔬 Running Backtest...");

    let config = Config {
        max_position_pct,
        min_trade_value: 100.0, // Lower threshold for backtesting
        tracked_politicians: tracked_politicians.clone(),
        min_politician_win_rate: 0.0, // No filtering initially
    };

    let initial_capital = 50000.0; // Higher capital for realistic backtesting
    let mut backtester = Backtester::new(initial_capital, config);
    backtester.set_holding_period(30); // Hold for 30 days

    let result = backtester.run_backtest(politician_trades);

    // Print results
    backtester.print_results(&result);

    // Analysis summary
    info!("💭 Analysis:");
    if result.alpha > 0.0 {
        info!("  ✅ Strategy beats S&P 500 by {:.2}%", result.alpha);
    } else {
        info!("  ❌ Strategy underperforms S&P 500 by {:.2}%", -result.alpha);
    }

    if result.sharpe_ratio > 1.0 {
        info!("  ✅ Good risk-adjusted returns (Sharpe: {:.2})", result.sharpe_ratio);
    } else {
        info!("  ⚠️  Poor risk-adjusted returns (Sharpe: {:.2})", result.sharpe_ratio);
    }

    if result.win_rate > 0.5 {
        info!("  ✅ Winning more than losing ({:.0}% win rate)", result.win_rate * 100.0);
    } else {
        info!("  ⚠️  Losing more than winning ({:.0}% win rate)", result.win_rate * 100.0);
    }

    // Save results to file
    let results_json = serde_json::to_string_pretty(&result)?;
    std::fs::write("backtest_results.json", results_json)?;
    info!("\n💾 Results saved to backtest_results.json");

    Ok(())
}
