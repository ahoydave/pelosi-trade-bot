use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Represents a congressional trade from Quiver API (separate from db::CongressTrade)
/// This is the runtime model used for signal generation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CongressTrade {
    pub politician: String,
    pub ticker: String,
    pub transaction_type: String, // "Purchase" or "Sale"
    pub amount: f64,
    pub traded_at: DateTime<Utc>,
    pub disclosed_at: DateTime<Utc>,
}

/// Side of the trade order
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrderSide {
    Buy,
    Sell,
}

/// Generated trading signal based on congressional trades
#[derive(Debug, Clone, PartialEq)]
pub struct TradeSignal {
    pub ticker: String,
    pub side: OrderSide,
    pub target_pct: f64, // % of portfolio
    pub reason: String,
    pub confidence: f64, // 0-1 based on politician performance
}

/// Configuration for signal generation
#[derive(Debug, Clone)]
pub struct Config {
    pub max_position_pct: f64,
    pub min_trade_value: f64,
    pub tracked_politicians: Vec<String>,
    pub min_win_rate: f64,
    pub max_sector_exposure_pct: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_position_pct: 0.10, // 10% max per position
            min_trade_value: 50000.0, // $50k minimum trade value
            tracked_politicians: vec![],
            min_win_rate: 0.60, // 60% minimum win rate
            max_sector_exposure_pct: 0.30, // 30% max sector exposure
        }
    }
}

/// Politician performance metrics
#[derive(Debug, Clone)]
pub struct PoliticianPerformance {
    pub name: String,
    pub win_rate: f64,
    pub total_trades: i32,
    pub avg_return: f64,
}

/// Sector information for a ticker
#[derive(Debug, Clone)]
pub struct SectorInfo {
    pub ticker: String,
    pub sector: String,
}

/// Filter politicians based on their performance
/// Returns list of politician names who meet the minimum win rate threshold
pub fn filter_politicians(
    performances: Vec<PoliticianPerformance>,
    min_win_rate: f64,
) -> Vec<String> {
    performances
        .into_iter()
        .filter(|p| p.win_rate >= min_win_rate)
        .map(|p| p.name)
        .collect()
}

/// Calculate position size based on account equity and conviction
pub fn calculate_position_size(
    account_equity: f64,
    confidence: f64,
    max_position_pct: f64,
) -> f64 {
    // Scale position size by confidence, but cap at max_position_pct
    let target_pct = confidence * max_position_pct;
    target_pct.min(max_position_pct)
}

/// Filter out duplicate trades (same politician, same ticker, within time window)
pub fn filter_duplicates(trades: Vec<CongressTrade>, window_days: i64) -> Vec<CongressTrade> {
    let mut seen: HashMap<(String, String), DateTime<Utc>> = HashMap::new();
    let mut unique_trades = Vec::new();

    for trade in trades {
        let key = (trade.politician.clone(), trade.ticker.clone());

        if let Some(last_seen) = seen.get(&key) {
            let days_diff = (trade.disclosed_at - *last_seen).num_days();
            if days_diff.abs() < window_days {
                continue; // Skip duplicate
            }
        }

        seen.insert(key, trade.disclosed_at);
        unique_trades.push(trade);
    }

    unique_trades
}

/// Calculate current sector exposure from existing signals
pub fn calculate_sector_exposure(
    signals: &[TradeSignal],
    sector_map: &HashMap<String, String>,
) -> HashMap<String, f64> {
    let mut sector_exposure: HashMap<String, f64> = HashMap::new();

    for signal in signals {
        if let Some(sector) = sector_map.get(&signal.ticker) {
            *sector_exposure.entry(sector.clone()).or_insert(0.0) += signal.target_pct;
        }
    }

    sector_exposure
}

/// Check if adding a new signal would violate sector exposure limits
pub fn check_sector_limit(
    existing_signals: &[TradeSignal],
    new_signal: &TradeSignal,
    sector_map: &HashMap<String, String>,
    max_sector_pct: f64,
) -> bool {
    let mut exposure = calculate_sector_exposure(existing_signals, sector_map);

    if let Some(sector) = sector_map.get(&new_signal.ticker) {
        let new_exposure = exposure.entry(sector.clone()).or_insert(0.0);
        *new_exposure += new_signal.target_pct;

        return *new_exposure <= max_sector_pct;
    }

    true // If sector unknown, allow the trade
}

/// Generate trading signals from congressional trades
pub fn generate_signals(
    new_trades: Vec<CongressTrade>,
    performances: Vec<PoliticianPerformance>,
    config: Config,
    _account_equity: f64,
    sector_map: HashMap<String, String>,
) -> Vec<TradeSignal> {
    // Step 1: Filter for top-performing politicians
    let top_politicians: HashSet<String> = filter_politicians(performances.clone(), config.min_win_rate)
        .into_iter()
        .collect();

    // Step 2: Build performance lookup
    let performance_map: HashMap<String, PoliticianPerformance> = performances
        .into_iter()
        .map(|p| (p.name.clone(), p))
        .collect();

    // Step 3: Filter duplicates
    let unique_trades = filter_duplicates(new_trades, 30); // 30-day window

    // Step 4: Generate signals
    let mut signals = Vec::new();

    for trade in unique_trades {
        // Only track top performers
        if !top_politicians.contains(&trade.politician) {
            continue;
        }

        // Check minimum trade value
        if trade.amount < config.min_trade_value {
            continue;
        }

        // Only track configured politicians if specified
        if !config.tracked_politicians.is_empty()
            && !config.tracked_politicians.contains(&trade.politician)
        {
            continue;
        }

        // Get politician performance for confidence scoring
        let performance = performance_map.get(&trade.politician);
        let confidence = performance
            .map(|p| p.win_rate)
            .unwrap_or(config.min_win_rate);

        // Determine order side
        let side = match trade.transaction_type.as_str() {
            "Purchase" => OrderSide::Buy,
            "Sale" => OrderSide::Sell,
            _ => continue, // Skip unknown transaction types
        };

        // Calculate position size
        let target_pct = calculate_position_size(
            _account_equity,
            confidence,
            config.max_position_pct,
        );

        let signal = TradeSignal {
            ticker: trade.ticker.clone(),
            side,
            target_pct,
            reason: format!(
                "{} {} ${:.0}k",
                trade.politician,
                trade.transaction_type.to_lowercase(),
                trade.amount / 1000.0
            ),
            confidence,
        };

        // Check sector exposure limits
        if !check_sector_limit(&signals, &signal, &sector_map, config.max_sector_exposure_pct) {
            continue; // Skip if would violate sector limits
        }

        signals.push(signal);
    }

    signals
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_trade(
        politician: &str,
        ticker: &str,
        transaction_type: &str,
        amount: f64,
        days_ago: i64,
    ) -> CongressTrade {
        let traded_at = Utc::now() - chrono::Duration::days(days_ago);
        CongressTrade {
            politician: politician.to_string(),
            ticker: ticker.to_string(),
            transaction_type: transaction_type.to_string(),
            amount,
            traded_at,
            disclosed_at: traded_at + chrono::Duration::days(1),
        }
    }

    fn mock_performance(name: &str, win_rate: f64, total_trades: i32) -> PoliticianPerformance {
        PoliticianPerformance {
            name: name.to_string(),
            win_rate,
            total_trades,
            avg_return: win_rate * 0.15, // Simplified
        }
    }

    #[test]
    fn test_filter_politicians_by_win_rate() {
        let performances = vec![
            mock_performance("Nancy Pelosi", 0.85, 50),
            mock_performance("Paul Pelosi", 0.72, 30),
            mock_performance("John Doe", 0.45, 10),
            mock_performance("Jane Smith", 0.68, 25),
        ];

        let filtered = filter_politicians(performances, 0.70);

        assert_eq!(filtered.len(), 2);
        assert!(filtered.contains(&"Nancy Pelosi".to_string()));
        assert!(filtered.contains(&"Paul Pelosi".to_string()));
        assert!(!filtered.contains(&"John Doe".to_string()));
    }

    #[test]
    fn test_filter_politicians_no_matches() {
        let performances = vec![
            mock_performance("Trader A", 0.55, 20),
            mock_performance("Trader B", 0.48, 15),
        ];

        let filtered = filter_politicians(performances, 0.60);
        assert_eq!(filtered.len(), 0);
    }

    #[test]
    fn test_filter_politicians_all_match() {
        let performances = vec![
            mock_performance("Star Trader", 0.90, 100),
            mock_performance("Pro Trader", 0.85, 80),
        ];

        let filtered = filter_politicians(performances, 0.50);
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_generate_signals_from_purchases() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1),
            mock_trade("Nancy Pelosi", "MSFT", "Purchase", 150000.0, 2),
        ];

        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 2);
        assert_eq!(signals[0].side, OrderSide::Buy);
        assert_eq!(signals[1].side, OrderSide::Buy);
        assert_eq!(signals[0].ticker, "NVDA");
        assert_eq!(signals[1].ticker, "MSFT");
    }

    #[test]
    fn test_generate_signals_from_sales() {
        let trades = vec![mock_trade("Paul Pelosi", "TSLA", "Sale", 200000.0, 1)];

        let performances = vec![mock_performance("Paul Pelosi", 0.75, 40)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].side, OrderSide::Sell);
        assert_eq!(signals[0].ticker, "TSLA");
    }

    #[test]
    fn test_position_sizing_scales_by_confidence() {
        let high_conf = calculate_position_size(1000000.0, 0.90, 0.10);
        let med_conf = calculate_position_size(1000000.0, 0.70, 0.10);
        let low_conf = calculate_position_size(1000000.0, 0.50, 0.10);

        assert!(high_conf > med_conf);
        assert!(med_conf > low_conf);
        assert!(high_conf <= 0.10); // Never exceed max
    }

    #[test]
    fn test_position_sizing_respects_max() {
        // Even with 100% confidence, should cap at max_position_pct
        let size = calculate_position_size(1000000.0, 1.0, 0.10);
        assert_eq!(size, 0.10);

        // With lower confidence, should be proportionally smaller
        let size = calculate_position_size(1000000.0, 0.05, 0.10);
        assert_eq!(size, 0.05);
    }

    #[test]
    fn test_duplicate_filtering_removes_same_politician_ticker() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 5),
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 150000.0, 3), // Duplicate
            mock_trade("Nancy Pelosi", "MSFT", "Purchase", 100000.0, 2), // Different ticker
            mock_trade("Paul Pelosi", "NVDA", "Purchase", 100000.0, 1),  // Different politician
        ];

        let unique = filter_duplicates(trades, 30);

        assert_eq!(unique.len(), 3); // One duplicate removed

        // Check that we kept one NVDA trade for Nancy
        let nancy_nvda_count = unique
            .iter()
            .filter(|t| t.politician == "Nancy Pelosi" && t.ticker == "NVDA")
            .count();
        assert_eq!(nancy_nvda_count, 1);
    }

    #[test]
    fn test_duplicate_filtering_allows_trades_outside_window() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 100), // Old
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 150000.0, 1),   // Recent
        ];

        let unique = filter_duplicates(trades, 30);

        // Both should be kept as they're >30 days apart
        assert_eq!(unique.len(), 2);
    }

    #[test]
    fn test_generate_signals_filters_low_performers() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1),
            mock_trade("Bad Trader", "TSLA", "Purchase", 100000.0, 1),
        ];

        let performances = vec![
            mock_performance("Nancy Pelosi", 0.85, 50),
            mock_performance("Bad Trader", 0.40, 10),
        ];

        let config = Config {
            min_win_rate: 0.60,
            ..Default::default()
        };

        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        // Only Nancy's trade should generate a signal
        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].ticker, "NVDA");
    }

    #[test]
    fn test_generate_signals_respects_min_trade_value() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1), // Above min
            mock_trade("Nancy Pelosi", "AAPL", "Purchase", 10000.0, 1),  // Below min
        ];

        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config {
            min_trade_value: 50000.0,
            ..Default::default()
        };

        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        // Only the large trade should generate a signal
        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].ticker, "NVDA");
    }

    #[test]
    fn test_generate_signals_includes_reason() {
        let trades = vec![mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1)];

        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 1);
        assert!(signals[0].reason.contains("Nancy Pelosi"));
        assert!(signals[0].reason.contains("purchase"));
        assert!(signals[0].reason.contains("100")); // $100k
    }

    #[test]
    fn test_generate_signals_sets_confidence() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1),
            mock_trade("Paul Pelosi", "MSFT", "Purchase", 100000.0, 1),
        ];

        let performances = vec![
            mock_performance("Nancy Pelosi", 0.85, 50),
            mock_performance("Paul Pelosi", 0.70, 30),
        ];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 2);

        let nancy_signal = signals.iter().find(|s| s.ticker == "NVDA").unwrap();
        let paul_signal = signals.iter().find(|s| s.ticker == "MSFT").unwrap();

        assert_eq!(nancy_signal.confidence, 0.85);
        assert_eq!(paul_signal.confidence, 0.70);
    }

    #[test]
    fn test_sector_exposure_calculation() {
        let signals = vec![
            TradeSignal {
                ticker: "AAPL".to_string(),
                side: OrderSide::Buy,
                target_pct: 0.10,
                reason: "Test".to_string(),
                confidence: 0.80,
            },
            TradeSignal {
                ticker: "MSFT".to_string(),
                side: OrderSide::Buy,
                target_pct: 0.08,
                reason: "Test".to_string(),
                confidence: 0.80,
            },
            TradeSignal {
                ticker: "JPM".to_string(),
                side: OrderSide::Buy,
                target_pct: 0.05,
                reason: "Test".to_string(),
                confidence: 0.80,
            },
        ];

        let mut sector_map = HashMap::new();
        sector_map.insert("AAPL".to_string(), "Technology".to_string());
        sector_map.insert("MSFT".to_string(), "Technology".to_string());
        sector_map.insert("JPM".to_string(), "Financial".to_string());

        let exposure = calculate_sector_exposure(&signals, &sector_map);

        assert_eq!(exposure.get("Technology"), Some(&0.18));
        assert_eq!(exposure.get("Financial"), Some(&0.05));
    }

    #[test]
    fn test_check_sector_limit_allows_within_limit() {
        let existing = vec![TradeSignal {
            ticker: "AAPL".to_string(),
            side: OrderSide::Buy,
            target_pct: 0.15,
            reason: "Test".to_string(),
            confidence: 0.80,
        }];

        let new_signal = TradeSignal {
            ticker: "MSFT".to_string(),
            side: OrderSide::Buy,
            target_pct: 0.10,
            reason: "Test".to_string(),
            confidence: 0.80,
        };

        let mut sector_map = HashMap::new();
        sector_map.insert("AAPL".to_string(), "Technology".to_string());
        sector_map.insert("MSFT".to_string(), "Technology".to_string());

        // Total would be 25%, under 30% limit
        let allowed = check_sector_limit(&existing, &new_signal, &sector_map, 0.30);
        assert!(allowed);
    }

    #[test]
    fn test_check_sector_limit_blocks_over_limit() {
        let existing = vec![TradeSignal {
            ticker: "AAPL".to_string(),
            side: OrderSide::Buy,
            target_pct: 0.25,
            reason: "Test".to_string(),
            confidence: 0.80,
        }];

        let new_signal = TradeSignal {
            ticker: "MSFT".to_string(),
            side: OrderSide::Buy,
            target_pct: 0.10,
            reason: "Test".to_string(),
            confidence: 0.80,
        };

        let mut sector_map = HashMap::new();
        sector_map.insert("AAPL".to_string(), "Technology".to_string());
        sector_map.insert("MSFT".to_string(), "Technology".to_string());

        // Total would be 35%, over 30% limit
        let allowed = check_sector_limit(&existing, &new_signal, &sector_map, 0.30);
        assert!(!allowed);
    }

    #[test]
    fn test_generate_signals_respects_sector_limits() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "AAPL", "Purchase", 100000.0, 1),
            mock_trade("Nancy Pelosi", "MSFT", "Purchase", 100000.0, 1),
            mock_trade("Nancy Pelosi", "GOOGL", "Purchase", 100000.0, 1),
        ];

        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let mut sector_map = HashMap::new();
        sector_map.insert("AAPL".to_string(), "Technology".to_string());
        sector_map.insert("MSFT".to_string(), "Technology".to_string());
        sector_map.insert("GOOGL".to_string(), "Technology".to_string());

        let config = Config {
            max_sector_exposure_pct: 0.20, // Only allow 20% in tech
            ..Default::default()
        };

        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            sector_map,
        );

        // Should only get 2 signals since 3 * 8.5% > 20%
        assert!(signals.len() < 3);

        // Total tech exposure should be under limit
        let total_exposure: f64 = signals.iter().map(|s| s.target_pct).sum();
        assert!(total_exposure <= 0.20);
    }

    #[test]
    fn test_generate_signals_filters_duplicates() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 5),
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 150000.0, 3), // Duplicate
        ];

        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        // Should only get one signal due to duplicate filtering
        assert_eq!(signals.len(), 1);
    }

    #[test]
    fn test_generate_signals_respects_tracked_politicians() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1),
            mock_trade("Paul Pelosi", "MSFT", "Purchase", 100000.0, 1),
            mock_trade("Other Person", "AAPL", "Purchase", 100000.0, 1),
        ];

        let performances = vec![
            mock_performance("Nancy Pelosi", 0.85, 50),
            mock_performance("Paul Pelosi", 0.75, 40),
            mock_performance("Other Person", 0.80, 30),
        ];

        let config = Config {
            tracked_politicians: vec!["Nancy Pelosi".to_string(), "Paul Pelosi".to_string()],
            ..Default::default()
        };

        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        // Should only get signals from tracked politicians
        assert_eq!(signals.len(), 2);
        assert!(signals.iter().any(|s| s.ticker == "NVDA"));
        assert!(signals.iter().any(|s| s.ticker == "MSFT"));
        assert!(!signals.iter().any(|s| s.ticker == "AAPL"));
    }

    #[test]
    fn test_generate_signals_buy_vs_sell_logic() {
        let trades = vec![
            mock_trade("Nancy Pelosi", "NVDA", "Purchase", 100000.0, 1),
            mock_trade("Nancy Pelosi", "TSLA", "Sale", 200000.0, 1),
        ];

        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 2);

        let nvda_signal = signals.iter().find(|s| s.ticker == "NVDA").unwrap();
        let tsla_signal = signals.iter().find(|s| s.ticker == "TSLA").unwrap();

        assert_eq!(nvda_signal.side, OrderSide::Buy);
        assert_eq!(tsla_signal.side, OrderSide::Sell);
    }

    #[test]
    fn test_empty_trades_returns_empty_signals() {
        let trades = vec![];
        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 0);
    }

    #[test]
    fn test_unknown_transaction_type_ignored() {
        let mut trade = mock_trade("Nancy Pelosi", "NVDA", "Unknown", 100000.0, 1);
        trade.transaction_type = "Exchange".to_string(); // Not Purchase or Sale

        let trades = vec![trade];
        let performances = vec![mock_performance("Nancy Pelosi", 0.85, 50)];

        let config = Config::default();
        let signals = generate_signals(
            trades,
            performances,
            config,
            1000000.0,
            HashMap::new(),
        );

        assert_eq!(signals.len(), 0);
    }
}
