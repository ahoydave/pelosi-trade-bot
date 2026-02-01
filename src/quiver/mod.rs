use chrono::{DateTime, Utc};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::future::Future;
use std::time::Duration;
use thiserror::Error;

/// Trade type enumeration
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TradeType {
    Purchase,
    Sale,
    #[serde(rename = "purchase_partial")]
    PurchasePartial,
    #[serde(rename = "sale_partial")]
    SalePartial,
    #[serde(rename = "sale_full")]
    SaleFull,
    #[serde(rename = "exchange")]
    Exchange,
}

/// Represents a single congressional trade
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CongressTrade {
    #[serde(rename = "Representative")]
    pub politician: String,

    #[serde(rename = "Ticker")]
    pub ticker: String,

    #[serde(rename = "Transaction")]
    pub transaction_type: TradeType,

    #[serde(rename = "Range")]
    pub amount: Option<String>,

    #[serde(rename = "ReportDate")]
    pub filed_date: DateTime<Utc>,

    #[serde(rename = "TransactionDate")]
    pub transaction_date: DateTime<Utc>,
}

impl CongressTrade {
    /// Parse the amount range string to get the lower bound as f64
    pub fn amount_lower_bound(&self) -> Option<f64> {
        self.amount.as_ref().and_then(|range| {
            // Parse ranges like "$1,001 - $15,000" or "$1,001-$15,000"
            range
                .split('-')
                .next()
                .and_then(|s| {
                    s.trim()
                        .replace("$", "")
                        .replace(",", "")
                        .parse::<f64>()
                        .ok()
                })
        })
    }

    /// Parse the amount range string to get the upper bound as f64
    pub fn amount_upper_bound(&self) -> Option<f64> {
        self.amount.as_ref().and_then(|range| {
            range
                .split('-')
                .nth(1)
                .and_then(|s| {
                    s.trim()
                        .replace("$", "")
                        .replace(",", "")
                        .parse::<f64>()
                        .ok()
                })
        })
    }
}

/// Custom errors for the Quiver API client
#[derive(Error, Debug)]
pub enum QuiverError {
    #[error("HTTP request failed: {0}")]
    RequestFailed(#[from] reqwest::Error),

    #[error("Rate limit exceeded. Retry after {0} seconds")]
    RateLimitExceeded(u64),

    #[error("Invalid API key")]
    Unauthorized,

    #[error("Failed to parse JSON response: {0}")]
    JsonParseError(#[from] serde_json::Error),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("API error: {0}")]
    ApiError(String),
}

/// Configuration for retry behavior
#[derive(Debug, Clone)]
pub struct RetryConfig {
    pub max_retries: u32,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_backoff_ms: 1000,
            max_backoff_ms: 30000,
        }
    }
}

/// Quiver API client for congressional trading data
pub struct QuiverClient {
    api_key: String,
    client: Client,
    retry_config: RetryConfig,
    base_url: String,
}

impl QuiverClient {
    /// Create a new Quiver API client
    pub fn new(api_key: String) -> Self {
        Self::with_config(api_key, RetryConfig::default())
    }

    /// Create a new client with custom retry configuration
    pub fn with_config(api_key: String, retry_config: RetryConfig) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to build HTTP client");

        Self {
            api_key,
            client,
            retry_config,
            base_url: "https://api.quiverquant.com/beta/live/congresstrading".to_string(),
        }
    }

    /// For testing: create a client with a custom base URL
    #[cfg(test)]
    fn with_base_url(api_key: String, base_url: String) -> Self {
        let mut client = Self::new(api_key);
        client.base_url = base_url;
        client
    }

    /// Get congressional trades since a specific date
    pub async fn get_congress_trades(
        &self,
        since: DateTime<Utc>,
    ) -> Result<Vec<CongressTrade>, QuiverError> {
        self.get_congress_trades_internal(since, 0).await
    }

    /// Internal implementation with retry logic
    fn get_congress_trades_internal<'a>(
        &'a self,
        since: DateTime<Utc>,
        retry_count: u32,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<CongressTrade>, QuiverError>> + Send + 'a>> {
        Box::pin(async move {
            // Make the API request
            let response = self.client
                .get(&self.base_url)
                .header("accept", "application/json")
                .header("Authorization", format!("Token {}", self.api_key))
                .send()
                .await;

            match response {
                Ok(resp) => {
                    match resp.status() {
                        StatusCode::OK => {
                            let trades: Vec<CongressTrade> = resp.json().await?;

                            // Filter trades by date
                            let filtered: Vec<CongressTrade> = trades
                                .into_iter()
                                .filter(|trade| trade.filed_date >= since)
                                .collect();

                            Ok(filtered)
                        }
                        StatusCode::TOO_MANY_REQUESTS => {
                            // Check for Retry-After header
                            let retry_after = resp
                                .headers()
                                .get("Retry-After")
                                .and_then(|h| h.to_str().ok())
                                .and_then(|s| s.parse::<u64>().ok())
                                .unwrap_or(60);

                            Err(QuiverError::RateLimitExceeded(retry_after))
                        }
                        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                            Err(QuiverError::Unauthorized)
                        }
                        status => {
                            let error_msg = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
                            Err(QuiverError::ApiError(format!("Status {}: {}", status, error_msg)))
                        }
                    }
                }
                Err(_e) if retry_count < self.retry_config.max_retries => {
                    // Calculate exponential backoff
                    let backoff_ms = std::cmp::min(
                        self.retry_config.initial_backoff_ms * 2u64.pow(retry_count),
                        self.retry_config.max_backoff_ms,
                    );

                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;

                    // Retry the request
                    self.get_congress_trades_internal(since, retry_count + 1).await
                }
                Err(e) => Err(QuiverError::RequestFailed(e)),
            }
        })
    }

    /// Get trades for a specific ticker symbol
    pub async fn get_congress_trades_by_ticker(
        &self,
        ticker: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<CongressTrade>, QuiverError> {
        let url = format!("{}/{}", self.base_url, ticker);
        let trades = self.fetch_trades_from_url(&url).await?;

        // Filter by date
        let filtered: Vec<CongressTrade> = trades
            .into_iter()
            .filter(|trade| trade.filed_date >= since)
            .collect();

        Ok(filtered)
    }

    /// Get trades by a specific politician
    pub async fn get_congress_trades_by_politician(
        &self,
        politician: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<CongressTrade>, QuiverError> {
        let encoded_name = politician.replace(" ", "%20");
        let url = format!("{}?representative={}", self.base_url, encoded_name);
        let trades = self.fetch_trades_from_url(&url).await?;

        // Filter by date
        let filtered: Vec<CongressTrade> = trades
            .into_iter()
            .filter(|trade| trade.filed_date >= since)
            .collect();

        Ok(filtered)
    }

    /// Helper method to fetch trades from a URL
    async fn fetch_trades_from_url(&self, url: &str) -> Result<Vec<CongressTrade>, QuiverError> {
        let response = self.client
            .get(url)
            .header("accept", "application/json")
            .header("Authorization", format!("Token {}", self.api_key))
            .send()
            .await?;

        match response.status() {
            StatusCode::OK => {
                let trades: Vec<CongressTrade> = response.json().await?;
                Ok(trades)
            }
            StatusCode::TOO_MANY_REQUESTS => {
                let retry_after = response
                    .headers()
                    .get("Retry-After")
                    .and_then(|h| h.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(60);

                Err(QuiverError::RateLimitExceeded(retry_after))
            }
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                Err(QuiverError::Unauthorized)
            }
            status => {
                let error_msg = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
                Err(QuiverError::ApiError(format!("Status {}: {}", status, error_msg)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    // Helper function to create a mock trade
    fn create_mock_trade(
        politician: &str,
        ticker: &str,
        transaction_type: TradeType,
        amount: Option<&str>,
        filed_date: DateTime<Utc>,
        transaction_date: DateTime<Utc>,
    ) -> CongressTrade {
        CongressTrade {
            politician: politician.to_string(),
            ticker: ticker.to_string(),
            transaction_type,
            amount: amount.map(|s| s.to_string()),
            filed_date,
            transaction_date,
        }
    }

    #[test]
    fn test_trade_type_deserialization() {
        // Test Purchase
        let json = r#""purchase""#;
        let trade_type: TradeType = serde_json::from_str(json).unwrap();
        assert_eq!(trade_type, TradeType::Purchase);

        // Test Sale
        let json = r#""sale""#;
        let trade_type: TradeType = serde_json::from_str(json).unwrap();
        assert_eq!(trade_type, TradeType::Sale);

        // Test Purchase Partial
        let json = r#""purchase_partial""#;
        let trade_type: TradeType = serde_json::from_str(json).unwrap();
        assert_eq!(trade_type, TradeType::PurchasePartial);

        // Test Sale Partial
        let json = r#""sale_partial""#;
        let trade_type: TradeType = serde_json::from_str(json).unwrap();
        assert_eq!(trade_type, TradeType::SalePartial);
    }

    #[test]
    fn test_congress_trade_deserialization() {
        let json = json!({
            "Representative": "Nancy Pelosi",
            "Ticker": "AAPL",
            "Transaction": "purchase",
            "Range": "$1,001 - $15,000",
            "ReportDate": "2024-01-15T00:00:00Z",
            "TransactionDate": "2024-01-10T00:00:00Z"
        });

        let trade: CongressTrade = serde_json::from_value(json).unwrap();

        assert_eq!(trade.politician, "Nancy Pelosi");
        assert_eq!(trade.ticker, "AAPL");
        assert_eq!(trade.transaction_type, TradeType::Purchase);
        assert_eq!(trade.amount, Some("$1,001 - $15,000".to_string()));
        assert_eq!(
            trade.filed_date,
            Utc.with_ymd_and_hms(2024, 1, 15, 0, 0, 0).unwrap()
        );
        assert_eq!(
            trade.transaction_date,
            Utc.with_ymd_and_hms(2024, 1, 10, 0, 0, 0).unwrap()
        );
    }

    #[test]
    fn test_congress_trade_amount_parsing() {
        let trade = create_mock_trade(
            "Test Person",
            "TSLA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            Utc::now(),
            Utc::now(),
        );

        assert_eq!(trade.amount_lower_bound(), Some(1001.0));
        assert_eq!(trade.amount_upper_bound(), Some(15000.0));
    }

    #[test]
    fn test_congress_trade_amount_parsing_various_formats() {
        // Test with spaces
        let trade1 = create_mock_trade(
            "Test",
            "AAPL",
            TradeType::Sale,
            Some("$15,001 - $50,000"),
            Utc::now(),
            Utc::now(),
        );
        assert_eq!(trade1.amount_lower_bound(), Some(15001.0));
        assert_eq!(trade1.amount_upper_bound(), Some(50000.0));

        // Test without spaces
        let trade2 = create_mock_trade(
            "Test",
            "AAPL",
            TradeType::Sale,
            Some("$50,001-$100,000"),
            Utc::now(),
            Utc::now(),
        );
        assert_eq!(trade2.amount_lower_bound(), Some(50001.0));
        assert_eq!(trade2.amount_upper_bound(), Some(100000.0));

        // Test with None
        let trade3 = create_mock_trade(
            "Test",
            "AAPL",
            TradeType::Sale,
            None,
            Utc::now(),
            Utc::now(),
        );
        assert_eq!(trade3.amount_lower_bound(), None);
        assert_eq!(trade3.amount_upper_bound(), None);
    }

    #[test]
    fn test_invalid_json_parsing() {
        let invalid_json = r#"{"invalid": "data"}"#;
        let result: Result<CongressTrade, _> = serde_json::from_str(invalid_json);
        assert!(result.is_err());
    }

    #[test]
    fn test_trade_equality() {
        let date = Utc::now();
        let trade1 = create_mock_trade(
            "Person A",
            "NVDA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            date,
            date,
        );

        let trade2 = create_mock_trade(
            "Person A",
            "NVDA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            date,
            date,
        );

        assert_eq!(trade1, trade2);
    }

    #[test]
    fn test_trade_inequality() {
        let date = Utc::now();
        let trade1 = create_mock_trade(
            "Person A",
            "NVDA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            date,
            date,
        );

        let trade2 = create_mock_trade(
            "Person B",
            "NVDA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            date,
            date,
        );

        assert_ne!(trade1, trade2);
    }

    #[test]
    fn test_client_creation() {
        let client = QuiverClient::new("test_api_key".to_string());
        assert_eq!(client.api_key, "test_api_key");
        assert_eq!(client.base_url, "https://api.quiverquant.com/beta/live/congresstrading");
    }

    #[test]
    fn test_client_with_custom_config() {
        let config = RetryConfig {
            max_retries: 5,
            initial_backoff_ms: 2000,
            max_backoff_ms: 60000,
        };

        let client = QuiverClient::with_config("test_key".to_string(), config.clone());
        assert_eq!(client.retry_config.max_retries, 5);
        assert_eq!(client.retry_config.initial_backoff_ms, 2000);
        assert_eq!(client.retry_config.max_backoff_ms, 60000);
    }

    #[test]
    fn test_default_retry_config() {
        let config = RetryConfig::default();
        assert_eq!(config.max_retries, 3);
        assert_eq!(config.initial_backoff_ms, 1000);
        assert_eq!(config.max_backoff_ms, 30000);
    }

    // Integration tests with mock server
    #[cfg(test)]
    mod integration_tests {
        use super::*;
        use tokio;

        #[tokio::test]
        async fn test_date_filtering() {
            // This test demonstrates the date filtering logic
            // In a real scenario, you would use a mock server (like wiremock)
            let cutoff_date = Utc.with_ymd_and_hms(2024, 1, 10, 0, 0, 0).unwrap();

            let trade_before = create_mock_trade(
                "Person A",
                "AAPL",
                TradeType::Purchase,
                Some("$1,001 - $15,000"),
                Utc.with_ymd_and_hms(2024, 1, 5, 0, 0, 0).unwrap(),
                Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap(),
            );

            let trade_after = create_mock_trade(
                "Person B",
                "TSLA",
                TradeType::Sale,
                Some("$15,001 - $50,000"),
                Utc.with_ymd_and_hms(2024, 1, 15, 0, 0, 0).unwrap(),
                Utc.with_ymd_and_hms(2024, 1, 12, 0, 0, 0).unwrap(),
            );

            let trades = vec![trade_before.clone(), trade_after.clone()];

            let filtered: Vec<CongressTrade> = trades
                .into_iter()
                .filter(|t| t.filed_date >= cutoff_date)
                .collect();

            assert_eq!(filtered.len(), 1);
            assert_eq!(filtered[0].politician, "Person B");
        }

        #[tokio::test]
        async fn test_multiple_trades_deserialization() {
            let json = json!([
                {
                    "Representative": "Nancy Pelosi",
                    "Ticker": "AAPL",
                    "Transaction": "purchase",
                    "Range": "$1,001 - $15,000",
                    "ReportDate": "2024-01-15T00:00:00Z",
                    "TransactionDate": "2024-01-10T00:00:00Z"
                },
                {
                    "Representative": "Richard Burr",
                    "Ticker": "TSLA",
                    "Transaction": "sale",
                    "Range": "$15,001 - $50,000",
                    "ReportDate": "2024-01-20T00:00:00Z",
                    "TransactionDate": "2024-01-18T00:00:00Z"
                }
            ]);

            let trades: Vec<CongressTrade> = serde_json::from_value(json).unwrap();

            assert_eq!(trades.len(), 2);
            assert_eq!(trades[0].politician, "Nancy Pelosi");
            assert_eq!(trades[0].ticker, "AAPL");
            assert_eq!(trades[1].politician, "Richard Burr");
            assert_eq!(trades[1].ticker, "TSLA");
        }

        #[test]
        fn test_error_display() {
            let error = QuiverError::RateLimitExceeded(60);
            assert_eq!(error.to_string(), "Rate limit exceeded. Retry after 60 seconds");

            let error = QuiverError::Unauthorized;
            assert_eq!(error.to_string(), "Invalid API key");

            let error = QuiverError::ApiError("Server error".to_string());
            assert_eq!(error.to_string(), "API error: Server error");
        }

        #[test]
        fn test_trade_type_serialization() {
            let trade_type = TradeType::Purchase;
            let serialized = serde_json::to_string(&trade_type).unwrap();
            assert_eq!(serialized, r#""purchase""#);

            let trade_type = TradeType::SalePartial;
            let serialized = serde_json::to_string(&trade_type).unwrap();
            assert_eq!(serialized, r#""sale_partial""#);
        }

        #[tokio::test]
        async fn test_exponential_backoff_calculation() {
            let config = RetryConfig {
                max_retries: 3,
                initial_backoff_ms: 1000,
                max_backoff_ms: 10000,
            };

            // Test exponential backoff calculation
            let backoff_0 = std::cmp::min(
                config.initial_backoff_ms * 2u64.pow(0),
                config.max_backoff_ms,
            );
            assert_eq!(backoff_0, 1000);

            let backoff_1 = std::cmp::min(
                config.initial_backoff_ms * 2u64.pow(1),
                config.max_backoff_ms,
            );
            assert_eq!(backoff_1, 2000);

            let backoff_2 = std::cmp::min(
                config.initial_backoff_ms * 2u64.pow(2),
                config.max_backoff_ms,
            );
            assert_eq!(backoff_2, 4000);

            // Test max cap
            let backoff_10 = std::cmp::min(
                config.initial_backoff_ms * 2u64.pow(10),
                config.max_backoff_ms,
            );
            assert_eq!(backoff_10, 10000); // Capped at max_backoff_ms
        }
    }

    #[test]
    fn test_trade_clone() {
        let trade = create_mock_trade(
            "Person A",
            "NVDA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            Utc::now(),
            Utc::now(),
        );

        let cloned = trade.clone();
        assert_eq!(trade, cloned);
    }

    #[test]
    fn test_trade_debug_format() {
        let trade = create_mock_trade(
            "Person A",
            "NVDA",
            TradeType::Purchase,
            Some("$1,001 - $15,000"),
            Utc.with_ymd_and_hms(2024, 1, 15, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2024, 1, 10, 0, 0, 0).unwrap(),
        );

        let debug_str = format!("{:?}", trade);
        assert!(debug_str.contains("Person A"));
        assert!(debug_str.contains("NVDA"));
        assert!(debug_str.contains("Purchase"));
    }
}
