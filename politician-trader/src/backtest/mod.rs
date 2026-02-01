use crate::quiver::QuiverTrade;
use crate::strategy::{Config, Strategy};
use chrono::{Duration, NaiveDate};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct BacktestTrade {
    pub ticker: String,
    pub entry_date: String,
    pub exit_date: String,
    pub entry_price: f64,
    pub exit_price: f64,
    pub shares: f64,
    pub pnl: f64,
    pub return_pct: f64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BacktestResult {
    pub total_return_pct: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown_pct: f64,
    pub num_trades: usize,
    pub win_rate: f64,
    pub benchmark_return_pct: f64,
    pub alpha: f64,
    pub avg_return_per_trade: f64,
    pub final_equity: f64,
    pub equity_curve: Vec<(String, f64)>,
    pub trades: Vec<BacktestTrade>,
}

pub struct Backtester {
    initial_capital: f64,
    holding_period_days: i64,
    slippage_pct: f64,
    strategy: Strategy,
}

impl Backtester {
    pub fn new(initial_capital: f64, config: Config) -> Self {
        Self {
            initial_capital,
            holding_period_days: 30, // Default: hold for 30 days
            slippage_pct: 0.001,      // 0.1% slippage
            strategy: Strategy::new(config),
        }
    }

    pub fn set_holding_period(&mut self, days: i64) {
        self.holding_period_days = days;
    }

    /// Simulate historical price by adding random noise (for testing)
    /// In production, this would call Alpaca API for real historical data
    pub fn get_historical_price(&self, ticker: &str, date: &str) -> f64 {
        // Simple hash-based pseudo-random price for testing
        let hash: u64 = ticker
            .chars()
            .chain(date.chars())
            .map(|c| c as u64)
            .sum();
        let base_price = 50.0 + (hash % 200) as f64;
        base_price
    }

    pub fn simulate_price_change(&self, entry_price: f64, days_held: i64) -> f64 {
        // Simulate random walk with slight positive bias
        let random_factor = ((days_held * 7) % 100) as f64 / 100.0;
        let change_pct = (random_factor - 0.45) * 0.20; // -10% to +10% roughly
        entry_price * (1.0 + change_pct)
    }

    pub fn run_backtest(&mut self, congress_trades: Vec<QuiverTrade>) -> BacktestResult {
        let mut equity = self.initial_capital;
        let mut equity_curve = vec![("start".to_string(), equity)];
        let mut backtest_trades = Vec::new();

        // Group trades by filing date
        let mut trades_by_date: HashMap<String, Vec<QuiverTrade>> = HashMap::new();
        for trade in congress_trades {
            trades_by_date
                .entry(trade.filed.clone())
                .or_insert_with(Vec::new)
                .push(trade);
        }

        // Sort dates
        let mut dates: Vec<String> = trades_by_date.keys().cloned().collect();
        dates.sort();

        for date in dates {
            let day_trades = trades_by_date.get(&date).unwrap().clone();

            // Filter trades
            let filtered = self.strategy.filter_trades_by_tracked_politicians(day_trades);
            let filtered = self.strategy.filter_by_performance(filtered);

            // Generate signals
            let signals = self.strategy.generate_signals(filtered, equity);
            let consolidated = self.strategy.consolidate_signals(signals);

            // Execute trades
            for signal in consolidated {
                let entry_price = self.get_historical_price(&signal.ticker, &date);
                let entry_price_with_slippage = entry_price * (1.0 + self.slippage_pct);

                let position_value = equity * signal.target_pct;
                let shares = position_value / entry_price_with_slippage;

                // Calculate exit date
                let exit_date = self.add_days_to_date(&date, self.holding_period_days);

                // Simulate exit price
                let exit_price = self.simulate_price_change(entry_price, self.holding_period_days);
                let exit_price_with_slippage = exit_price * (1.0 - self.slippage_pct);

                let entry_value = shares * entry_price_with_slippage;
                let exit_value = shares * exit_price_with_slippage;
                let pnl = exit_value - entry_value;
                let return_pct = (pnl / entry_value) * 100.0;

                equity += pnl;

                backtest_trades.push(BacktestTrade {
                    ticker: signal.ticker.clone(),
                    entry_date: date.clone(),
                    exit_date: exit_date.clone(),
                    entry_price: entry_price_with_slippage,
                    exit_price: exit_price_with_slippage,
                    shares,
                    pnl,
                    return_pct,
                    reason: signal.reason.clone(),
                });

                equity_curve.push((exit_date, equity));
            }
        }

        self.calculate_results(backtest_trades, equity_curve, equity)
    }

    fn add_days_to_date(&self, date: &str, days: i64) -> String {
        if let Ok(naive_date) = NaiveDate::parse_from_str(date, "%Y-%m-%d") {
            let new_date = naive_date + Duration::days(days);
            new_date.format("%Y-%m-%d").to_string()
        } else {
            date.to_string()
        }
    }

    fn calculate_results(
        &self,
        trades: Vec<BacktestTrade>,
        equity_curve: Vec<(String, f64)>,
        final_equity: f64,
    ) -> BacktestResult {
        let total_return_pct = ((final_equity - self.initial_capital) / self.initial_capital) * 100.0;

        let num_trades = trades.len();
        let winning_trades = trades.iter().filter(|t| t.pnl > 0.0).count();
        let win_rate = if num_trades > 0 {
            winning_trades as f64 / num_trades as f64
        } else {
            0.0
        };

        let avg_return_per_trade = if num_trades > 0 {
            trades.iter().map(|t| t.return_pct).sum::<f64>() / num_trades as f64
        } else {
            0.0
        };

        // Calculate max drawdown
        let mut max_equity = self.initial_capital;
        let mut max_drawdown = 0.0;

        for (_date, equity) in &equity_curve {
            if *equity > max_equity {
                max_equity = *equity;
            }
            let drawdown = ((max_equity - equity) / max_equity) * 100.0;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
        }

        // Simplified Sharpe ratio calculation
        let returns: Vec<f64> = trades.iter().map(|t| t.return_pct / 100.0).collect();
        let sharpe_ratio = if !returns.is_empty() {
            let mean_return = returns.iter().sum::<f64>() / returns.len() as f64;
            let variance = returns
                .iter()
                .map(|r| (r - mean_return).powi(2))
                .sum::<f64>()
                / returns.len() as f64;
            let std_dev = variance.sqrt();

            if std_dev > 0.0 {
                (mean_return / std_dev) * (252.0_f64).sqrt() // Annualize
            } else {
                0.0
            }
        } else {
            0.0
        };

        // Benchmark: assume S&P 500 ~10% annual return
        let benchmark_return_pct = 10.0; // Simplified
        let alpha = total_return_pct - benchmark_return_pct;

        BacktestResult {
            total_return_pct,
            sharpe_ratio,
            max_drawdown_pct: max_drawdown,
            num_trades,
            win_rate,
            benchmark_return_pct,
            alpha,
            avg_return_per_trade,
            final_equity,
            equity_curve,
            trades,
        }
    }

    pub fn print_results(&self, result: &BacktestResult) {
        println!("\n========== BACKTEST RESULTS ==========");
        println!("Initial Capital: ${:.2}", self.initial_capital);
        println!("Final Equity: ${:.2}", result.final_equity);
        println!("Total Return: {:.2}%", result.total_return_pct);
        println!("Benchmark (S&P 500): {:.2}%", result.benchmark_return_pct);
        println!("Alpha (Excess Return): {:.2}%", result.alpha);
        println!();
        println!("Number of Trades: {}", result.num_trades);
        println!("Win Rate: {:.1}%", result.win_rate * 100.0);
        println!("Avg Return per Trade: {:.2}%", result.avg_return_per_trade);
        println!("Sharpe Ratio: {:.2}", result.sharpe_ratio);
        println!("Max Drawdown: {:.2}%", result.max_drawdown_pct);
        println!("======================================\n");

        if !result.trades.is_empty() {
            println!("Top 5 Winning Trades:");
            let mut sorted_trades = result.trades.clone();
            sorted_trades.sort_by(|a, b| b.pnl.partial_cmp(&a.pnl).unwrap());

            for (i, trade) in sorted_trades.iter().take(5).enumerate() {
                println!(
                    "{}. {} | ${:.2} → ${:.2} | +{:.2}% | {}",
                    i + 1,
                    trade.ticker,
                    trade.entry_price,
                    trade.exit_price,
                    trade.return_pct,
                    trade.reason
                );
            }

            println!("\nTop 5 Losing Trades:");
            sorted_trades.reverse();
            for (i, trade) in sorted_trades.iter().take(5).enumerate() {
                println!(
                    "{}. {} | ${:.2} → ${:.2} | {:.2}% | {}",
                    i + 1,
                    trade.ticker,
                    trade.entry_price,
                    trade.exit_price,
                    trade.return_pct,
                    trade.reason
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_trade(politician: &str, ticker: &str, filed_date: &str) -> QuiverTrade {
        QuiverTrade {
            representative: politician.to_string(),
            ticker: ticker.to_string(),
            transaction: "Purchase".to_string(),
            trade_size_usd: Some("50000.0".to_string()),
            filed: filed_date.to_string(),
            traded: filed_date.to_string(),
        }
    }

    #[test]
    fn test_backtest_initialization() {
        let config = Config::default();
        let backtester = Backtester::new(10000.0, config);

        assert_eq!(backtester.initial_capital, 10000.0);
        assert_eq!(backtester.holding_period_days, 30);
    }

    #[test]
    fn test_add_days_to_date() {
        let config = Config::default();
        let backtester = Backtester::new(10000.0, config);

        let result = backtester.add_days_to_date("2024-01-15", 10);
        assert_eq!(result, "2024-01-25");

        let result = backtester.add_days_to_date("2024-01-25", 30);
        assert_eq!(result, "2024-02-24");
    }

    #[test]
    fn test_run_backtest_with_sample_trades() {
        let config = Config {
            tracked_politicians: vec!["pelosi".to_string()],
            max_position_pct: 0.10,
            min_trade_value: 100.0, // Lower threshold for testing
            min_politician_win_rate: 0.0,
        };

        let mut backtester = Backtester::new(10000.0, config);
        backtester.set_holding_period(30);

        let trades = vec![
            create_test_trade("Nancy Pelosi", "AAPL", "2024-01-15"),
            create_test_trade("Nancy Pelosi", "MSFT", "2024-02-01"),
        ];

        let result = backtester.run_backtest(trades);

        assert_eq!(result.num_trades, 2);
        assert!(result.final_equity > 0.0);
        assert!(!result.equity_curve.is_empty());
    }

    #[test]
    fn test_calculate_win_rate() {
        let trades = vec![
            BacktestTrade {
                ticker: "AAPL".to_string(),
                entry_date: "2024-01-15".to_string(),
                exit_date: "2024-02-15".to_string(),
                entry_price: 150.0,
                exit_price: 160.0,
                shares: 10.0,
                pnl: 100.0,
                return_pct: 6.67,
                reason: "Pelosi".to_string(),
            },
            BacktestTrade {
                ticker: "MSFT".to_string(),
                entry_date: "2024-01-15".to_string(),
                exit_date: "2024-02-15".to_string(),
                entry_price: 300.0,
                exit_price: 290.0,
                shares: 5.0,
                pnl: -50.0,
                return_pct: -3.33,
                reason: "Pelosi".to_string(),
            },
        ];

        let config = Config::default();
        let backtester = Backtester::new(10000.0, config);

        let equity_curve = vec![
            ("2024-01-01".to_string(), 10000.0),
            ("2024-02-15".to_string(), 10050.0),
        ];

        let result = backtester.calculate_results(trades, equity_curve, 10050.0);

        assert_eq!(result.num_trades, 2);
        assert_eq!(result.win_rate, 0.5); // 1 win, 1 loss
    }

    #[test]
    fn test_max_drawdown_calculation() {
        let config = Config::default();
        let backtester = Backtester::new(10000.0, config);

        let equity_curve = vec![
            ("2024-01-01".to_string(), 10000.0),
            ("2024-01-15".to_string(), 12000.0), // Peak
            ("2024-02-01".to_string(), 9000.0),  // Drawdown
            ("2024-02-15".to_string(), 11000.0),
        ];

        let result = backtester.calculate_results(vec![], equity_curve, 11000.0);

        // Max drawdown should be (12000 - 9000) / 12000 = 25%
        assert!((result.max_drawdown_pct - 25.0).abs() < 0.1);
    }

    #[test]
    fn test_total_return_calculation() {
        let config = Config::default();
        let backtester = Backtester::new(10000.0, config);

        let equity_curve = vec![("end".to_string(), 15000.0)];

        let result = backtester.calculate_results(vec![], equity_curve, 15000.0);

        // (15000 - 10000) / 10000 = 50%
        assert_eq!(result.total_return_pct, 50.0);
    }
}
