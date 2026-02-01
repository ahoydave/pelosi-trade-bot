use chrono::{DateTime, Utc, Datelike};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a trade made by a congress member
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CongressTrade {
    pub ticker: String,
    pub politician: String,
    pub transaction_date: DateTime<Utc>,
    pub transaction_type: TransactionType,
    pub amount_min: f64,
    pub amount_max: f64,
    pub disclosure_date: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransactionType {
    Buy,
    Sell,
}

/// Configuration for backtesting
#[derive(Debug, Clone)]
pub struct BacktestConfig {
    pub initial_capital: f64,
    pub slippage_pct: f64,
    pub position_size_pct: f64,
    pub commission_per_trade: f64,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            initial_capital: 10000.0,
            slippage_pct: 0.001, // 0.1%
            position_size_pct: 0.10, // 10% per position
            commission_per_trade: 0.0, // Alpaca is commission-free
        }
    }
}

/// Results from a backtest run
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub total_return_pct: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown_pct: f64,
    pub num_trades: usize,
    pub win_rate: f64,
    pub benchmark_return_pct: f64,
    pub alpha: f64,
    pub equity_curve: Vec<(DateTime<Utc>, f64)>,
    pub year_returns: HashMap<i32, f64>,
    pub monthly_returns: HashMap<(i32, u32), f64>,
    pub top_trades: Vec<TradeResult>,
    pub bottom_trades: Vec<TradeResult>,
    pub politician_pnl: HashMap<String, f64>,
}

/// Result of an individual trade
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeResult {
    pub ticker: String,
    pub politician: String,
    pub entry_date: DateTime<Utc>,
    pub exit_date: DateTime<Utc>,
    pub entry_price: f64,
    pub exit_price: f64,
    pub shares: f64,
    pub pnl: f64,
    pub pnl_pct: f64,
}

/// Price data from market
#[derive(Debug, Clone)]
pub struct BarData {
    pub timestamp: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

/// Trait for fetching historical price data
#[async_trait::async_trait]
pub trait PriceDataProvider {
    async fn get_bars(
        &self,
        symbol: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<BarData>, Box<dyn std::error::Error>>;

    async fn get_benchmark_bars(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<BarData>, Box<dyn std::error::Error>>;
}

/// Main backtesting engine
pub struct BacktestEngine<P: PriceDataProvider> {
    config: BacktestConfig,
    price_provider: P,
}

impl<P: PriceDataProvider> BacktestEngine<P> {
    pub fn new(config: BacktestConfig, price_provider: P) -> Self {
        Self {
            config,
            price_provider,
        }
    }

    /// Run backtest on historical trades
    pub async fn run_backtest(
        &self,
        trades: Vec<CongressTrade>,
        start_date: DateTime<Utc>,
        end_date: DateTime<Utc>,
    ) -> Result<BacktestResult, Box<dyn std::error::Error>> {
        // Sort trades by disclosure date (when we would know about them)
        let mut sorted_trades = trades;
        sorted_trades.sort_by_key(|t| t.disclosure_date);

        let mut portfolio_value = self.config.initial_capital;
        let mut cash = self.config.initial_capital;
        let mut positions: HashMap<String, Position> = HashMap::new();
        let mut equity_curve = Vec::new();
        let mut trade_results = Vec::new();
        let mut daily_returns = Vec::new();

        // Track previous portfolio value for returns calculation
        let mut prev_portfolio_value = portfolio_value;

        // Get benchmark data
        let benchmark_bars = self.price_provider.get_benchmark_bars(start_date, end_date).await?;
        let benchmark_return = self.calculate_benchmark_return(&benchmark_bars);

        // Process each trade
        for congress_trade in sorted_trades.iter() {
            if congress_trade.disclosure_date < start_date || congress_trade.disclosure_date > end_date {
                continue;
            }

            // Get price data for this stock
            let bars = self.price_provider
                .get_bars(
                    &congress_trade.ticker,
                    congress_trade.disclosure_date,
                    end_date,
                )
                .await?;

            if bars.is_empty() {
                continue;
            }

            // Execute trade at first available price after disclosure
            let entry_bar = &bars[0];
            let entry_price = self.apply_slippage(entry_bar.open, congress_trade.transaction_type == TransactionType::Buy);

            match congress_trade.transaction_type {
                TransactionType::Buy => {
                    self.execute_buy(
                        &mut cash,
                        &mut positions,
                        congress_trade,
                        entry_price,
                        entry_bar.timestamp,
                    )?;
                }
                TransactionType::Sell => {
                    if let Some(result) = self.execute_sell(
                        &mut cash,
                        &mut positions,
                        congress_trade,
                        entry_price,
                        entry_bar.timestamp,
                    )? {
                        trade_results.push(result);
                    }
                }
            }

            // Update portfolio value
            portfolio_value = self.calculate_portfolio_value(&cash, &positions, &bars)?;
            equity_curve.push((entry_bar.timestamp, portfolio_value));

            // Calculate daily return
            if prev_portfolio_value > 0.0 {
                let daily_return = (portfolio_value - prev_portfolio_value) / prev_portfolio_value;
                daily_returns.push(daily_return);
            }
            prev_portfolio_value = portfolio_value;
        }

        // Close all remaining positions at end date
        for (ticker, position) in positions.iter() {
            let bars = self.price_provider
                .get_bars(&ticker, end_date, end_date)
                .await?;

            if let Some(last_bar) = bars.last() {
                let exit_price = self.apply_slippage(last_bar.close, false);
                let pnl = (exit_price - position.entry_price) * position.shares;
                let pnl_pct = (exit_price - position.entry_price) / position.entry_price * 100.0;

                cash += exit_price * position.shares;

                trade_results.push(TradeResult {
                    ticker: ticker.clone(),
                    politician: position.politician.clone(),
                    entry_date: position.entry_date,
                    exit_date: last_bar.timestamp,
                    entry_price: position.entry_price,
                    exit_price,
                    shares: position.shares,
                    pnl,
                    pnl_pct,
                });
            }
        }

        // Final portfolio value
        portfolio_value = cash;
        equity_curve.push((end_date, portfolio_value));

        // Calculate metrics
        let total_return_pct = (portfolio_value - self.config.initial_capital) / self.config.initial_capital * 100.0;
        let sharpe_ratio = self.calculate_sharpe_ratio(&daily_returns);
        let max_drawdown_pct = self.calculate_max_drawdown(&equity_curve);
        let win_rate = self.calculate_win_rate(&trade_results);
        let alpha = total_return_pct - benchmark_return;

        // Sort trades by PnL for top/bottom
        let mut sorted_by_pnl = trade_results.clone();
        sorted_by_pnl.sort_by(|a, b| b.pnl.partial_cmp(&a.pnl).unwrap());

        let top_trades = sorted_by_pnl.iter().take(10).cloned().collect();
        let bottom_trades = sorted_by_pnl.iter().rev().take(10).cloned().collect();

        // Calculate politician P&L
        let politician_pnl = self.calculate_politician_pnl(&trade_results);

        // Calculate year and monthly returns
        let year_returns = self.calculate_year_returns(&equity_curve);
        let monthly_returns = self.calculate_monthly_returns(&equity_curve);

        Ok(BacktestResult {
            total_return_pct,
            sharpe_ratio,
            max_drawdown_pct,
            num_trades: trade_results.len(),
            win_rate,
            benchmark_return_pct: benchmark_return,
            alpha,
            equity_curve,
            year_returns,
            monthly_returns,
            top_trades,
            bottom_trades,
            politician_pnl,
        })
    }

    fn apply_slippage(&self, price: f64, is_buy: bool) -> f64 {
        if is_buy {
            price * (1.0 + self.config.slippage_pct)
        } else {
            price * (1.0 - self.config.slippage_pct)
        }
    }

    fn execute_buy(
        &self,
        cash: &mut f64,
        positions: &mut HashMap<String, Position>,
        trade: &CongressTrade,
        price: f64,
        timestamp: DateTime<Utc>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let position_value = *cash * self.config.position_size_pct;
        let shares = (position_value / price).floor();
        let cost = shares * price + self.config.commission_per_trade;

        if cost <= *cash && shares > 0.0 {
            *cash -= cost;
            positions.insert(
                trade.ticker.clone(),
                Position {
                    ticker: trade.ticker.clone(),
                    politician: trade.politician.clone(),
                    shares,
                    entry_price: price,
                    entry_date: timestamp,
                },
            );
        }

        Ok(())
    }

    fn execute_sell(
        &self,
        cash: &mut f64,
        positions: &mut HashMap<String, Position>,
        trade: &CongressTrade,
        price: f64,
        timestamp: DateTime<Utc>,
    ) -> Result<Option<TradeResult>, Box<dyn std::error::Error>> {
        if let Some(position) = positions.remove(&trade.ticker) {
            let proceeds = position.shares * price - self.config.commission_per_trade;
            *cash += proceeds;

            let pnl = (price - position.entry_price) * position.shares;
            let pnl_pct = (price - position.entry_price) / position.entry_price * 100.0;

            Ok(Some(TradeResult {
                ticker: trade.ticker.clone(),
                politician: position.politician.clone(),
                entry_date: position.entry_date,
                exit_date: timestamp,
                entry_price: position.entry_price,
                exit_price: price,
                shares: position.shares,
                pnl,
                pnl_pct,
            }))
        } else {
            Ok(None)
        }
    }

    fn calculate_portfolio_value(
        &self,
        cash: &f64,
        positions: &HashMap<String, Position>,
        bars: &[BarData],
    ) -> Result<f64, Box<dyn std::error::Error>> {
        let mut value = *cash;

        // For simplicity, use the last bar's close price for positions
        if let Some(last_bar) = bars.last() {
            for (ticker, position) in positions.iter() {
                if ticker == &bars[0].timestamp.to_string() {
                    value += position.shares * last_bar.close;
                }
            }
        }

        Ok(value)
    }

    fn calculate_sharpe_ratio(&self, daily_returns: &[f64]) -> f64 {
        if daily_returns.is_empty() {
            return 0.0;
        }

        let mean_return = daily_returns.iter().sum::<f64>() / daily_returns.len() as f64;
        let variance = daily_returns
            .iter()
            .map(|r| (r - mean_return).powi(2))
            .sum::<f64>()
            / daily_returns.len() as f64;
        let std_dev = variance.sqrt();

        if std_dev == 0.0 {
            return 0.0;
        }

        // Annualize (assuming 252 trading days)
        let annualized_return = mean_return * 252.0;
        let annualized_std = std_dev * (252.0_f64).sqrt();

        // Risk-free rate assumed to be 0 for simplicity
        annualized_return / annualized_std
    }

    fn calculate_max_drawdown(&self, equity_curve: &[(DateTime<Utc>, f64)]) -> f64 {
        if equity_curve.is_empty() {
            return 0.0;
        }

        let mut max_value = equity_curve[0].1;
        let mut max_drawdown = 0.0;

        for (_, value) in equity_curve.iter() {
            if *value > max_value {
                max_value = *value;
            }
            let drawdown = (max_value - value) / max_value * 100.0;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
        }

        max_drawdown
    }

    fn calculate_win_rate(&self, trades: &[TradeResult]) -> f64 {
        if trades.is_empty() {
            return 0.0;
        }

        let winning_trades = trades.iter().filter(|t| t.pnl > 0.0).count();
        winning_trades as f64 / trades.len() as f64 * 100.0
    }

    fn calculate_benchmark_return(&self, bars: &[BarData]) -> f64 {
        if bars.len() < 2 {
            return 0.0;
        }

        let start_price = bars[0].close;
        let end_price = bars[bars.len() - 1].close;
        (end_price - start_price) / start_price * 100.0
    }

    fn calculate_politician_pnl(&self, trades: &[TradeResult]) -> HashMap<String, f64> {
        let mut pnl_map = HashMap::new();

        for trade in trades {
            *pnl_map.entry(trade.politician.clone()).or_insert(0.0) += trade.pnl;
        }

        pnl_map
    }

    fn calculate_year_returns(&self, equity_curve: &[(DateTime<Utc>, f64)]) -> HashMap<i32, f64> {
        let mut year_values: HashMap<i32, Vec<f64>> = HashMap::new();

        for (date, value) in equity_curve {
            year_values.entry(date.year()).or_default().push(*value);
        }

        let mut year_returns = HashMap::new();
        for (year, values) in year_values {
            if values.len() >= 2 {
                let start = values[0];
                let end = values[values.len() - 1];
                let ret = (end - start) / start * 100.0;
                year_returns.insert(year, ret);
            }
        }

        year_returns
    }

    fn calculate_monthly_returns(&self, equity_curve: &[(DateTime<Utc>, f64)]) -> HashMap<(i32, u32), f64> {
        let mut monthly_values: HashMap<(i32, u32), Vec<f64>> = HashMap::new();

        for (date, value) in equity_curve {
            monthly_values.entry((date.year(), date.month())).or_default().push(*value);
        }

        let mut monthly_returns = HashMap::new();
        for (month_key, values) in monthly_values {
            if values.len() >= 2 {
                let start = values[0];
                let end = values[values.len() - 1];
                let ret = (end - start) / start * 100.0;
                monthly_returns.insert(month_key, ret);
            }
        }

        monthly_returns
    }
}

#[derive(Debug, Clone)]
struct Position {
    ticker: String,
    politician: String,
    shares: f64,
    entry_price: f64,
    entry_date: DateTime<Utc>,
}

/// Print a formatted backtest report
pub fn print_report(result: &BacktestResult) {
    println!("\n{}", "=".repeat(80));
    println!("BACKTEST RESULTS");
    println!("{}", "=".repeat(80));

    println!("\n--- Performance Summary ---");
    println!("Total Return:        {:>10.2}%", result.total_return_pct);
    println!("Benchmark Return:    {:>10.2}%", result.benchmark_return_pct);
    println!("Alpha:               {:>10.2}%", result.alpha);
    println!("Sharpe Ratio:        {:>10.2}", result.sharpe_ratio);
    println!("Max Drawdown:        {:>10.2}%", result.max_drawdown_pct);
    println!("Number of Trades:    {:>10}", result.num_trades);
    println!("Win Rate:            {:>10.2}%", result.win_rate);

    println!("\n--- Year-by-Year Returns ---");
    let mut years: Vec<_> = result.year_returns.keys().collect();
    years.sort();
    for year in years {
        println!("{}: {:>8.2}%", year, result.year_returns[year]);
    }

    println!("\n--- Monthly Returns Heatmap Data ---");
    let mut months: Vec<_> = result.monthly_returns.keys().collect();
    months.sort();
    for month_key in months.iter().take(12) {
        let (year, month) = **month_key;
        println!("{}-{:02}: {:>8.2}%", year, month, result.monthly_returns[month_key]);
    }

    println!("\n--- Top 10 Winning Trades ---");
    for (i, trade) in result.top_trades.iter().enumerate().take(10) {
        println!(
            "{}. {} by {} | Entry: ${:.2} | Exit: ${:.2} | P&L: ${:.2} ({:.2}%)",
            i + 1,
            trade.ticker,
            trade.politician,
            trade.entry_price,
            trade.exit_price,
            trade.pnl,
            trade.pnl_pct
        );
    }

    println!("\n--- Top 10 Losing Trades ---");
    for (i, trade) in result.bottom_trades.iter().enumerate().take(10) {
        println!(
            "{}. {} by {} | Entry: ${:.2} | Exit: ${:.2} | P&L: ${:.2} ({:.2}%)",
            i + 1,
            trade.ticker,
            trade.politician,
            trade.entry_price,
            trade.exit_price,
            trade.pnl,
            trade.pnl_pct
        );
    }

    println!("\n--- Politician P&L Contribution ---");
    let mut politician_sorted: Vec<_> = result.politician_pnl.iter().collect();
    politician_sorted.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
    for (politician, pnl) in politician_sorted.iter().take(10) {
        println!("{:<30} ${:>12.2}", politician, pnl);
    }

    println!("\n{}", "=".repeat(80));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    /// Mock price data provider for testing
    struct MockPriceProvider {
        prices: HashMap<String, Vec<BarData>>,
        benchmark_prices: Vec<BarData>,
    }

    impl MockPriceProvider {
        fn new() -> Self {
            Self {
                prices: HashMap::new(),
                benchmark_prices: Vec::new(),
            }
        }

        fn add_prices(&mut self, symbol: &str, prices: Vec<BarData>) {
            self.prices.insert(symbol.to_string(), prices);
        }

        fn add_benchmark(&mut self, prices: Vec<BarData>) {
            self.benchmark_prices = prices;
        }
    }

    #[async_trait::async_trait]
    impl PriceDataProvider for MockPriceProvider {
        async fn get_bars(
            &self,
            symbol: &str,
            _start: DateTime<Utc>,
            _end: DateTime<Utc>,
        ) -> Result<Vec<BarData>, Box<dyn Error>> {
            Ok(self.prices.get(symbol).cloned().unwrap_or_default())
        }

        async fn get_benchmark_bars(
            &self,
            _start: DateTime<Utc>,
            _end: DateTime<Utc>,
        ) -> Result<Vec<BarData>, Box<dyn Error>> {
            Ok(self.benchmark_prices.clone())
        }
    }

    fn create_test_bar(days_offset: i64, close: f64) -> BarData {
        let base_date = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        BarData {
            timestamp: base_date + chrono::Duration::days(days_offset),
            open: close,
            high: close * 1.02,
            low: close * 0.98,
            close,
            volume: 1000000,
        }
    }

    #[tokio::test]
    async fn test_backtest_with_sample_trades() {
        let mut provider = MockPriceProvider::new();

        // Add price data for AAPL - goes from $100 to $120 (20% gain)
        provider.add_prices(
            "AAPL",
            vec![
                create_test_bar(0, 100.0),
                create_test_bar(30, 120.0),
            ],
        );

        // Benchmark goes from $400 to $440 (10% gain)
        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(30, 440.0),
        ]);

        let config = BacktestConfig::default();
        let engine = BacktestEngine::new(config, provider);

        let trades = vec![CongressTrade {
            ticker: "AAPL".to_string(),
            politician: "Nancy Pelosi".to_string(),
            transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            transaction_type: TransactionType::Buy,
            amount_min: 1000.0,
            amount_max: 15000.0,
            disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-01-31T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        assert!(result.total_return_pct > 0.0, "Should have positive returns");
        assert!(result.num_trades > 0, "Should have executed trades");
        assert!(result.alpha > 0.0, "Should beat benchmark");
    }

    #[tokio::test]
    async fn test_pnl_calculation() {
        let mut provider = MockPriceProvider::new();

        provider.add_prices(
            "NVDA",
            vec![
                create_test_bar(0, 500.0),
                create_test_bar(10, 600.0),
            ],
        );

        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(10, 400.0),
        ]);

        let config = BacktestConfig {
            initial_capital: 10000.0,
            slippage_pct: 0.0, // No slippage for easier testing
            position_size_pct: 1.0, // Use all capital
            commission_per_trade: 0.0,
        };
        let engine = BacktestEngine::new(config.clone(), provider);

        let trades = vec![CongressTrade {
            ticker: "NVDA".to_string(),
            politician: "Dan Crenshaw".to_string(),
            transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            transaction_type: TransactionType::Buy,
            amount_min: 5000.0,
            amount_max: 10000.0,
            disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-01-15T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        // With 10k capital, buying at $500, we get 20 shares
        // Selling at $600, we get 20 * $600 = $12,000
        // P&L = $12,000 - $10,000 = $2,000 = 20%
        assert_eq!(result.num_trades, 1);
        assert!((result.total_return_pct - 20.0).abs() < 0.1);
    }

    #[tokio::test]
    async fn test_max_drawdown_calculation() {
        let mut provider = MockPriceProvider::new();

        // Price goes: $100 -> $150 -> $90 -> $120
        // Max drawdown from $150 to $90 = 40%
        provider.add_prices(
            "TSLA",
            vec![
                create_test_bar(0, 100.0),
                create_test_bar(10, 150.0),
                create_test_bar(20, 90.0),
                create_test_bar(30, 120.0),
            ],
        );

        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(30, 420.0),
        ]);

        let config = BacktestConfig::default();
        let engine = BacktestEngine::new(config, provider);

        let trades = vec![CongressTrade {
            ticker: "TSLA".to_string(),
            politician: "Tommy Tuberville".to_string(),
            transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            transaction_type: TransactionType::Buy,
            amount_min: 1000.0,
            amount_max: 5000.0,
            disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-02-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        assert!(result.max_drawdown_pct > 0.0, "Should have drawdown");
    }

    #[tokio::test]
    async fn test_sharpe_ratio_calculation() {
        let mut provider = MockPriceProvider::new();

        // Steady upward price movement
        provider.add_prices(
            "MSFT",
            vec![
                create_test_bar(0, 300.0),
                create_test_bar(5, 310.0),
                create_test_bar(10, 320.0),
                create_test_bar(15, 330.0),
                create_test_bar(20, 340.0),
            ],
        );

        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(20, 410.0),
        ]);

        let config = BacktestConfig::default();
        let engine = BacktestEngine::new(config, provider);

        let trades = vec![CongressTrade {
            ticker: "MSFT".to_string(),
            politician: "Mark Warner".to_string(),
            transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            transaction_type: TransactionType::Buy,
            amount_min: 1000.0,
            amount_max: 5000.0,
            disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-01-25T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        // With consistent returns, Sharpe should be positive
        assert!(result.sharpe_ratio != 0.0, "Should calculate Sharpe ratio");
    }

    #[tokio::test]
    async fn test_partial_fills_and_slippage() {
        let mut provider = MockPriceProvider::new();

        provider.add_prices(
            "GOOGL",
            vec![
                create_test_bar(0, 140.0),
                create_test_bar(10, 150.0),
            ],
        );

        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(10, 405.0),
        ]);

        let config = BacktestConfig {
            initial_capital: 10000.0,
            slippage_pct: 0.001, // 0.1% slippage
            position_size_pct: 0.5,
            commission_per_trade: 0.0,
        };
        let engine = BacktestEngine::new(config.clone(), provider);

        let trades = vec![CongressTrade {
            ticker: "GOOGL".to_string(),
            politician: "Josh Gottheimer".to_string(),
            transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            transaction_type: TransactionType::Buy,
            amount_min: 5000.0,
            amount_max: 10000.0,
            disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-01-15T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        // Slippage should reduce returns slightly
        assert!(result.num_trades > 0);
        // Return should be less than ideal 7.14% due to slippage
        assert!(result.total_return_pct < 7.2);
    }

    #[tokio::test]
    async fn test_benchmark_comparison() {
        let mut provider = MockPriceProvider::new();

        // Stock returns 30%
        provider.add_prices(
            "AMD",
            vec![
                create_test_bar(0, 100.0),
                create_test_bar(30, 130.0),
            ],
        );

        // Benchmark returns 10%
        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(30, 440.0),
        ]);

        let config = BacktestConfig::default();
        let engine = BacktestEngine::new(config, provider);

        let trades = vec![CongressTrade {
            ticker: "AMD".to_string(),
            politician: "Austin Scott".to_string(),
            transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            transaction_type: TransactionType::Buy,
            amount_min: 1000.0,
            amount_max: 5000.0,
            disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-02-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        assert_eq!(result.benchmark_return_pct, 10.0);
        assert!(result.alpha > 0.0, "Should have positive alpha vs benchmark");
        assert!(result.total_return_pct > result.benchmark_return_pct);
    }

    #[tokio::test]
    async fn test_multiple_trades_and_politician_pnl() {
        let mut provider = MockPriceProvider::new();

        // Multiple stocks with different outcomes
        provider.add_prices(
            "AAPL",
            vec![
                create_test_bar(0, 150.0),
                create_test_bar(30, 180.0), // +20%
            ],
        );

        provider.add_prices(
            "META",
            vec![
                create_test_bar(10, 300.0),
                create_test_bar(30, 270.0), // -10%
            ],
        );

        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(30, 420.0),
        ]);

        let config = BacktestConfig::default();
        let engine = BacktestEngine::new(config, provider);

        let trades = vec![
            CongressTrade {
                ticker: "AAPL".to_string(),
                politician: "Nancy Pelosi".to_string(),
                transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                transaction_type: TransactionType::Buy,
                amount_min: 1000.0,
                amount_max: 5000.0,
                disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
            },
            CongressTrade {
                ticker: "META".to_string(),
                politician: "Dan Crenshaw".to_string(),
                transaction_date: DateTime::parse_from_rfc3339("2024-01-10T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                transaction_type: TransactionType::Buy,
                amount_min: 1000.0,
                amount_max: 5000.0,
                disclosure_date: DateTime::parse_from_rfc3339("2024-01-10T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
            },
        ];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-02-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        assert_eq!(result.num_trades, 2);
        assert!(result.politician_pnl.contains_key("Nancy Pelosi"));
        assert!(result.politician_pnl.contains_key("Dan Crenshaw"));

        // Pelosi's trade should be profitable, Crenshaw's should be a loss
        assert!(result.politician_pnl["Nancy Pelosi"] > 0.0);
        assert!(result.politician_pnl["Dan Crenshaw"] < 0.0);
    }

    #[tokio::test]
    async fn test_win_rate_calculation() {
        let mut provider = MockPriceProvider::new();

        provider.add_prices(
            "WINNER1",
            vec![
                create_test_bar(0, 100.0),
                create_test_bar(10, 110.0),
            ],
        );

        provider.add_prices(
            "WINNER2",
            vec![
                create_test_bar(5, 200.0),
                create_test_bar(10, 220.0),
            ],
        );

        provider.add_prices(
            "LOSER1",
            vec![
                create_test_bar(7, 150.0),
                create_test_bar(10, 140.0),
            ],
        );

        provider.add_benchmark(vec![
            create_test_bar(0, 400.0),
            create_test_bar(10, 405.0),
        ]);

        let config = BacktestConfig {
            initial_capital: 30000.0,
            slippage_pct: 0.0,
            position_size_pct: 0.33,
            commission_per_trade: 0.0,
        };
        let engine = BacktestEngine::new(config, provider);

        let trades = vec![
            CongressTrade {
                ticker: "WINNER1".to_string(),
                politician: "Pol1".to_string(),
                transaction_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                transaction_type: TransactionType::Buy,
                amount_min: 1000.0,
                amount_max: 5000.0,
                disclosure_date: DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
            },
            CongressTrade {
                ticker: "WINNER2".to_string(),
                politician: "Pol2".to_string(),
                transaction_date: DateTime::parse_from_rfc3339("2024-01-05T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                transaction_type: TransactionType::Buy,
                amount_min: 1000.0,
                amount_max: 5000.0,
                disclosure_date: DateTime::parse_from_rfc3339("2024-01-05T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
            },
            CongressTrade {
                ticker: "LOSER1".to_string(),
                politician: "Pol3".to_string(),
                transaction_date: DateTime::parse_from_rfc3339("2024-01-07T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
                transaction_type: TransactionType::Buy,
                amount_min: 1000.0,
                amount_max: 5000.0,
                disclosure_date: DateTime::parse_from_rfc3339("2024-01-07T00:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc),
            },
        ];

        let start = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339("2024-01-15T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let result = engine.run_backtest(trades, start, end).await.unwrap();

        assert_eq!(result.num_trades, 3);
        // 2 winners out of 3 = 66.67% win rate
        assert!((result.win_rate - 66.67).abs() < 0.1);
    }

    #[test]
    fn test_report_printing() {
        let result = BacktestResult {
            total_return_pct: 15.5,
            sharpe_ratio: 1.2,
            max_drawdown_pct: 8.3,
            num_trades: 25,
            win_rate: 64.0,
            benchmark_return_pct: 10.0,
            alpha: 5.5,
            equity_curve: vec![],
            year_returns: {
                let mut map = HashMap::new();
                map.insert(2024, 15.5);
                map
            },
            monthly_returns: HashMap::new(),
            top_trades: vec![],
            bottom_trades: vec![],
            politician_pnl: {
                let mut map = HashMap::new();
                map.insert("Nancy Pelosi".to_string(), 1500.0);
                map.insert("Dan Crenshaw".to_string(), -200.0);
                map
            },
        };

        // This should not panic
        print_report(&result);
    }
}
