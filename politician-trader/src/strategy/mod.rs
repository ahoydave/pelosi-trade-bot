use crate::quiver::QuiverTrade;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub max_position_pct: f64,
    pub min_trade_value: f64,
    pub tracked_politicians: Vec<String>,
    pub min_politician_win_rate: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_position_pct: 0.10,
            min_trade_value: 1000.0,
            tracked_politicians: vec![
                "pelosi".to_string(),
                "crenshaw".to_string(),
                "tuberville".to_string(),
            ],
            min_politician_win_rate: 0.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TradeSignal {
    pub ticker: String,
    pub side: String, // "buy" or "sell"
    pub target_pct: f64,
    pub reason: String,
    pub confidence: f64,
}

#[derive(Debug, Clone)]
pub struct PoliticianPerformance {
    pub name: String,
    pub win_rate: f64,
    pub avg_return: f64,
    pub total_trades: usize,
}

pub struct Strategy {
    config: Config,
    politician_stats: HashMap<String, PoliticianPerformance>,
}

impl Strategy {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            politician_stats: HashMap::new(),
        }
    }

    pub fn update_politician_stats(&mut self, stats: Vec<PoliticianPerformance>) {
        for stat in stats {
            self.politician_stats
                .insert(stat.name.to_lowercase(), stat);
        }
    }

    pub fn filter_trades_by_tracked_politicians(
        &self,
        trades: Vec<QuiverTrade>,
    ) -> Vec<QuiverTrade> {
        let tracked_lower: Vec<String> = self
            .config
            .tracked_politicians
            .iter()
            .map(|p| p.to_lowercase())
            .collect();

        trades
            .into_iter()
            .filter(|t| {
                tracked_lower
                    .iter()
                    .any(|p| t.representative.to_lowercase().contains(p))
            })
            .collect()
    }

    pub fn filter_by_performance(&self, trades: Vec<QuiverTrade>) -> Vec<QuiverTrade> {
        trades
            .into_iter()
            .filter(|t| {
                let politician_key = t.representative.to_lowercase();
                if let Some(stats) = self.politician_stats.get(&politician_key) {
                    stats.win_rate >= self.config.min_politician_win_rate
                } else {
                    // If no stats, allow trade (benefit of doubt for new tracking)
                    true
                }
            })
            .collect()
    }

    pub fn generate_signals(
        &self,
        trades: Vec<QuiverTrade>,
        account_equity: f64,
    ) -> Vec<TradeSignal> {
        let mut signals = Vec::new();

        for trade in trades {
            // Only process buy signals (purchases)
            if trade.transaction.to_lowercase() != "purchase" {
                continue;
            }

            let (min_amount, max_amount) = trade.parse_amount_range();
            let trade_value = max_amount.unwrap_or(min_amount.unwrap_or(0.0));

            // Skip if trade value too small
            if trade_value < self.config.min_trade_value {
                continue;
            }

            // Calculate confidence based on politician performance
            let politician_key = trade.representative.to_lowercase();
            let confidence = if let Some(stats) = self.politician_stats.get(&politician_key) {
                (stats.win_rate * 0.7 + (stats.avg_return.min(0.3) / 0.3) * 0.3).min(1.0)
            } else {
                0.5 // Default confidence
            };

            // Position sizing: scale by confidence and trade size
            let base_pct = self.config.max_position_pct;
            let size_factor = (trade_value / 50000.0).min(1.5); // Bigger trades = more conviction
            let target_pct = (base_pct * confidence * size_factor).min(self.config.max_position_pct);

            // Skip if position would be too small
            if target_pct * account_equity < self.config.min_trade_value {
                continue;
            }

            signals.push(TradeSignal {
                ticker: trade.ticker.clone(),
                side: "buy".to_string(),
                target_pct,
                reason: format!(
                    "{} bought ${:.0}-${:.0}",
                    trade.representative,
                    min_amount.unwrap_or(0.0),
                    max_amount.unwrap_or(0.0)
                ),
                confidence,
            });
        }

        signals
    }

    pub fn consolidate_signals(&self, signals: Vec<TradeSignal>) -> Vec<TradeSignal> {
        let mut ticker_groups: HashMap<String, Vec<TradeSignal>> = HashMap::new();

        for signal in signals {
            ticker_groups
                .entry(signal.ticker.clone())
                .or_insert_with(Vec::new)
                .push(signal);
        }

        let mut consolidated = Vec::new();

        for (ticker, group) in ticker_groups {
            if group.is_empty() {
                continue;
            }

            // Combine multiple signals for same ticker
            let total_confidence: f64 = group.iter().map(|s| s.confidence).sum();
            let avg_confidence = total_confidence / group.len() as f64;
            let combined_pct = group
                .iter()
                .map(|s| s.target_pct)
                .sum::<f64>()
                .min(self.config.max_position_pct);

            let reasons: Vec<String> = group.iter().map(|s| s.reason.clone()).collect();

            consolidated.push(TradeSignal {
                ticker: ticker.clone(),
                side: "buy".to_string(),
                target_pct: combined_pct,
                reason: reasons.join("; "),
                confidence: avg_confidence,
            });
        }

        // Sort by confidence descending
        consolidated.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());

        consolidated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_trade(politician: &str, ticker: &str, amount: &str) -> QuiverTrade {
        QuiverTrade {
            representative: politician.to_string(),
            ticker: ticker.to_string(),
            transaction: "Purchase".to_string(),
            trade_size_usd: Some(amount.to_string()),
            filed: "2024-01-15".to_string(),
            traded: "2024-01-10".to_string(),
        }
    }

    #[test]
    fn test_filter_by_tracked_politicians() {
        let config = Config {
            tracked_politicians: vec!["pelosi".to_string(), "crenshaw".to_string()],
            ..Default::default()
        };

        let strategy = Strategy::new(config);

        let trades = vec![
            create_test_trade("Nancy Pelosi", "AAPL", "15000.0"),
            create_test_trade("Dan Crenshaw", "MSFT", "50000.0"),
            create_test_trade("Tommy Tuberville", "TSLA", "15000.0"),
        ];

        let filtered = strategy.filter_trades_by_tracked_politicians(trades);
        assert_eq!(filtered.len(), 2);
        assert!(filtered.iter().any(|t| t.ticker == "AAPL"));
        assert!(filtered.iter().any(|t| t.ticker == "MSFT"));
        assert!(!filtered.iter().any(|t| t.ticker == "TSLA"));
    }

    #[test]
    fn test_filter_by_performance() {
        let config = Config {
            min_politician_win_rate: 0.6,
            ..Default::default()
        };

        let mut strategy = Strategy::new(config);

        // Add politician stats
        strategy.update_politician_stats(vec![
            PoliticianPerformance {
                name: "Nancy Pelosi".to_string(),
                win_rate: 0.8,
                avg_return: 0.15,
                total_trades: 10,
            },
            PoliticianPerformance {
                name: "Dan Crenshaw".to_string(),
                win_rate: 0.4,
                avg_return: 0.05,
                total_trades: 5,
            },
        ]);

        let trades = vec![
            create_test_trade("Nancy Pelosi", "AAPL", "50000.0"),
            create_test_trade("Dan Crenshaw", "MSFT", "50000.0"),
        ];

        let filtered = strategy.filter_by_performance(trades);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].ticker, "AAPL");
    }

    #[test]
    fn test_generate_signals() {
        let config = Config {
            max_position_pct: 0.10,
            min_trade_value: 500.0, // Lower threshold for testing
            ..Default::default()
        };

        let mut strategy = Strategy::new(config);

        strategy.update_politician_stats(vec![PoliticianPerformance {
            name: "Nancy Pelosi".to_string(),
            win_rate: 0.8,
            avg_return: 0.15,
            total_trades: 10,
        }]);

        let trades = vec![create_test_trade(
            "Nancy Pelosi",
            "AAPL",
            "50000.0",
        )];

        let account_equity = 10000.0;
        let signals = strategy.generate_signals(trades, account_equity);

        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].ticker, "AAPL");
        assert_eq!(signals[0].side, "buy");
        assert!(signals[0].confidence > 0.5);
        assert!(signals[0].target_pct > 0.0);
    }

    #[test]
    fn test_skip_small_trades() {
        let config = Config {
            min_trade_value: 10000.0,
            ..Default::default()
        };

        let strategy = Strategy::new(config);

        let trades = vec![create_test_trade(
            "Nancy Pelosi",
            "AAPL",
            "5000.0", // Below min
        )];

        let signals = strategy.generate_signals(trades, 10000.0);
        assert_eq!(signals.len(), 0);
    }

    #[test]
    fn test_consolidate_signals() {
        let config = Config::default();
        let strategy = Strategy::new(config);

        let signals = vec![
            TradeSignal {
                ticker: "AAPL".to_string(),
                side: "buy".to_string(),
                target_pct: 0.05,
                reason: "Pelosi bought".to_string(),
                confidence: 0.8,
            },
            TradeSignal {
                ticker: "AAPL".to_string(),
                side: "buy".to_string(),
                target_pct: 0.03,
                reason: "Crenshaw bought".to_string(),
                confidence: 0.6,
            },
            TradeSignal {
                ticker: "MSFT".to_string(),
                side: "buy".to_string(),
                target_pct: 0.08,
                reason: "Pelosi bought".to_string(),
                confidence: 0.9,
            },
        ];

        let consolidated = strategy.consolidate_signals(signals);

        assert_eq!(consolidated.len(), 2);

        // Should be sorted by confidence
        assert_eq!(consolidated[0].ticker, "MSFT"); // confidence 0.9
        assert_eq!(consolidated[1].ticker, "AAPL"); // avg confidence 0.7

        // AAPL should have combined position
        let aapl_signal = consolidated.iter().find(|s| s.ticker == "AAPL").unwrap();
        assert_eq!(aapl_signal.target_pct, 0.08); // 0.05 + 0.03
        assert!(aapl_signal.reason.contains("Pelosi"));
        assert!(aapl_signal.reason.contains("Crenshaw"));
    }

    #[test]
    fn test_position_sizing_scales_with_confidence() {
        let config = Config {
            max_position_pct: 0.10,
            min_trade_value: 500.0, // Lower threshold
            ..Default::default()
        };

        let mut strategy = Strategy::new(config);

        // High performer
        strategy.update_politician_stats(vec![PoliticianPerformance {
            name: "High Performer".to_string(),
            win_rate: 0.9,
            avg_return: 0.25,
            total_trades: 20,
        }]);

        let high_perf_trade = create_test_trade("High Performer", "AAPL", "100000.0");
        let signals_high = strategy.generate_signals(vec![high_perf_trade], 20000.0); // Higher equity

        // Low performer
        strategy.politician_stats.clear();
        strategy.update_politician_stats(vec![PoliticianPerformance {
            name: "Low Performer".to_string(),
            win_rate: 0.5,
            avg_return: 0.05,
            total_trades: 5,
        }]);

        let low_perf_trade = create_test_trade("Low Performer", "MSFT", "100000.0");
        let signals_low = strategy.generate_signals(vec![low_perf_trade], 20000.0); // Higher equity

        // Both should generate signals
        assert!(!signals_high.is_empty());
        assert!(!signals_low.is_empty());

        // High performer should get larger position
        assert!(signals_high[0].target_pct > signals_low[0].target_pct);
    }
}
