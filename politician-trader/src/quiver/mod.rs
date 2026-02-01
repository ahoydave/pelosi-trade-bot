use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuiverTrade {
    #[serde(rename = "Name")]
    pub representative: String,
    #[serde(rename = "Ticker")]
    pub ticker: String,
    #[serde(rename = "Transaction")]
    pub transaction: String,
    #[serde(rename = "Trade_Size_USD")]
    pub trade_size_usd: Option<String>,
    #[serde(rename = "Filed")]
    pub filed: String,
    #[serde(rename = "Traded")]
    pub traded: String,
}

impl QuiverTrade {
    pub fn parse_amount_range(&self) -> (Option<f64>, Option<f64>) {
        if let Some(size_str) = &self.trade_size_usd {
            // Parse value like "1001.0" or "15000.0"
            if let Ok(value) = size_str.parse::<f64>() {
                // Return as both min and max since we only have one value
                return (Some(value), Some(value));
            }
        }
        (None, None)
    }
}

pub struct QuiverClient {
    client: Client,
    api_key: String,
    base_url: String,
}

impl QuiverClient {
    pub fn new(api_key: String) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(120)) // 2 minutes for bulk endpoint
            .build()
            .unwrap();

        Self {
            client,
            api_key,
            base_url: "https://api.quiverquant.com".to_string(),
        }
    }

    pub async fn get_congress_trades(&self) -> Result<Vec<QuiverTrade>> {
        let url = format!("{}/beta/bulk/congresstrading", self.base_url);

        let response = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Quiver API error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        let trades: Vec<QuiverTrade> = response.json().await?;
        Ok(trades)
    }

    pub async fn get_congress_trades_for_ticker(&self, ticker: &str) -> Result<Vec<QuiverTrade>> {
        let url = format!(
            "{}/beta/historical/congresstrading/{}",
            self.base_url, ticker
        );

        let response = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Quiver API error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        let trades: Vec<QuiverTrade> = response.json().await?;
        Ok(trades)
    }

    pub fn filter_by_date(&self, trades: Vec<QuiverTrade>, since: &str) -> Vec<QuiverTrade> {
        trades
            .into_iter()
            .filter(|t| t.filed >= since.to_string())
            .collect()
    }

    pub fn filter_by_politicians(
        &self,
        trades: Vec<QuiverTrade>,
        politicians: &[String],
    ) -> Vec<QuiverTrade> {
        let politicians_lower: Vec<String> =
            politicians.iter().map(|p| p.to_lowercase()).collect();

        trades
            .into_iter()
            .filter(|t| {
                politicians_lower
                    .iter()
                    .any(|p| t.representative.to_lowercase().contains(p))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_amount_range() {
        let trade = QuiverTrade {
            representative: "Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            transaction: "Purchase".to_string(),
            trade_size_usd: Some("15000.0".to_string()),
            filed: "2024-01-15".to_string(),
            traded: "2024-01-10".to_string(),
        };

        let (min, max) = trade.parse_amount_range();
        assert_eq!(min, Some(15000.0));
        assert_eq!(max, Some(15000.0));
    }

    #[test]
    fn test_parse_amount_range_large() {
        let trade = QuiverTrade {
            representative: "Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            transaction: "Purchase".to_string(),
            trade_size_usd: Some("100000.0".to_string()),
            filed: "2024-01-15".to_string(),
            traded: "2024-01-10".to_string(),
        };

        let (min, max) = trade.parse_amount_range();
        assert_eq!(min, Some(100000.0));
        assert_eq!(max, Some(100000.0));
    }

    #[test]
    fn test_filter_by_date() {
        let client = QuiverClient::new("test_key".to_string());

        let trades = vec![
            QuiverTrade {
                representative: "Pelosi".to_string(),
                ticker: "AAPL".to_string(),
                transaction: "Purchase".to_string(),
                trade_size_usd: Some("15000.0".to_string()),
                filed: "2024-01-15".to_string(),
                traded: "2024-01-10".to_string(),
            },
            QuiverTrade {
                representative: "Crenshaw".to_string(),
                ticker: "MSFT".to_string(),
                transaction: "Sale".to_string(),
                trade_size_usd: Some("50000.0".to_string()),
                filed: "2024-02-20".to_string(),
                traded: "2024-02-15".to_string(),
            },
        ];

        let filtered = client.filter_by_date(trades, "2024-02-01");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].representative, "Crenshaw");
    }

    #[test]
    fn test_filter_by_politicians() {
        let client = QuiverClient::new("test_key".to_string());

        let trades = vec![
            QuiverTrade {
                representative: "Nancy Pelosi".to_string(),
                ticker: "AAPL".to_string(),
                transaction: "Purchase".to_string(),
                trade_size_usd: Some("15000.0".to_string()),
                filed: "2024-01-15".to_string(),
                traded: "2024-01-10".to_string(),
            },
            QuiverTrade {
                representative: "Dan Crenshaw".to_string(),
                ticker: "MSFT".to_string(),
                transaction: "Sale".to_string(),
                trade_size_usd: Some("50000.0".to_string()),
                filed: "2024-02-20".to_string(),
                traded: "2024-02-15".to_string(),
            },
            QuiverTrade {
                representative: "Tommy Tuberville".to_string(),
                ticker: "TSLA".to_string(),
                transaction: "Purchase".to_string(),
                trade_size_usd: Some("50000.0".to_string()),
                filed: "2024-03-01".to_string(),
                traded: "2024-02-25".to_string(),
            },
        ];

        let tracked = vec!["pelosi".to_string(), "crenshaw".to_string()];
        let filtered = client.filter_by_politicians(trades, &tracked);

        assert_eq!(filtered.len(), 2);
        assert!(filtered
            .iter()
            .any(|t| t.representative.contains("Pelosi")));
        assert!(filtered
            .iter()
            .any(|t| t.representative.contains("Crenshaw")));
        assert!(!filtered
            .iter()
            .any(|t| t.representative.contains("Tuberville")));
    }

    #[test]
    fn test_transaction_type_parsing() {
        let buy_trade = QuiverTrade {
            representative: "Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            transaction: "Purchase".to_string(),
            trade_size_usd: Some("15000.0".to_string()),
            filed: "2024-01-15".to_string(),
            traded: "2024-01-10".to_string(),
        };

        assert_eq!(buy_trade.transaction, "Purchase");

        let sell_trade = QuiverTrade {
            representative: "Pelosi".to_string(),
            ticker: "AAPL".to_string(),
            transaction: "Sale".to_string(),
            trade_size_usd: Some("15000.0".to_string()),
            filed: "2024-01-15".to_string(),
            traded: "2024-01-10".to_string(),
        };

        assert_eq!(sell_trade.transaction, "Sale");
    }
}
