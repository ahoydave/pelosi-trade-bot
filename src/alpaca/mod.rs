use anyhow::Result;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Alpaca API client for trading operations
pub struct AlpacaClient {
    api_key: String,
    api_secret: String,
    base_url: String,
    client: Client,
}

/// Account information
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub buying_power: f64,
    pub equity: f64,
    pub cash: f64,
    pub portfolio_value: f64,
}

/// Position in a security
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub symbol: String,
    pub qty: f64,
    pub avg_entry_price: f64,
    pub current_price: f64,
    pub market_value: f64,
    pub unrealized_pl: f64,
}

/// Order side (buy or sell)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OrderSide {
    Buy,
    Sell,
}

impl fmt::Display for OrderSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrderSide::Buy => write!(f, "buy"),
            OrderSide::Sell => write!(f, "sell"),
        }
    }
}

/// Order status
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OrderStatus {
    Pending,
    Filled,
    Rejected,
    Canceled,
    #[serde(rename = "new")]
    New,
    #[serde(rename = "partially_filled")]
    PartiallyFilled,
    #[serde(rename = "accepted")]
    Accepted,
}

/// Order information
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Order {
    pub id: String,
    pub symbol: String,
    pub qty: f64,
    pub side: OrderSide,
    pub status: OrderStatus,
    pub filled_qty: Option<f64>,
    pub filled_avg_price: Option<f64>,
}

/// OHLCV bar data for backtesting
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bar {
    pub timestamp: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

/// API error types
#[derive(Debug, thiserror::Error)]
pub enum AlpacaError {
    #[error("Insufficient funds to complete order")]
    InsufficientFunds,

    #[error("Invalid ticker symbol: {0}")]
    InvalidTicker(String),

    #[error("Market is closed")]
    MarketClosed,

    #[error("Authentication failed")]
    AuthenticationFailed,

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("API error: {0}")]
    ApiError(String),
}

impl AlpacaClient {
    /// Create a new Alpaca client
    pub fn new(api_key: String, api_secret: String) -> Self {
        Self::with_base_url(api_key, api_secret, "https://paper-api.alpaca.markets".to_string())
    }

    /// Create a new Alpaca client with custom base URL
    pub fn with_base_url(api_key: String, api_secret: String, base_url: String) -> Self {
        Self {
            api_key,
            api_secret,
            base_url,
            client: Client::new(),
        }
    }

    /// Get account information
    pub async fn get_account(&self) -> Result<Account, AlpacaError> {
        let url = format!("{}/v2/account", self.base_url);

        let response = self.client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.api_secret)
            .send()
            .await
            .map_err(|e| AlpacaError::NetworkError(e.to_string()))?;

        if response.status() == 401 {
            return Err(AlpacaError::AuthenticationFailed);
        }

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(AlpacaError::ApiError(error_text));
        }

        let account: Account = response.json().await
            .map_err(|e| AlpacaError::ApiError(e.to_string()))?;

        Ok(account)
    }

    /// Get all open positions
    pub async fn get_positions(&self) -> Result<Vec<Position>, AlpacaError> {
        let url = format!("{}/v2/positions", self.base_url);

        let response = self.client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.api_secret)
            .send()
            .await
            .map_err(|e| AlpacaError::NetworkError(e.to_string()))?;

        if response.status() == 401 {
            return Err(AlpacaError::AuthenticationFailed);
        }

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(AlpacaError::ApiError(error_text));
        }

        let positions: Vec<Position> = response.json().await
            .map_err(|e| AlpacaError::ApiError(e.to_string()))?;

        Ok(positions)
    }

    /// Submit a market order
    pub async fn submit_market_order(
        &self,
        ticker: &str,
        qty: f64,
        side: OrderSide,
    ) -> Result<Order, AlpacaError> {
        let url = format!("{}/v2/orders", self.base_url);

        let order_request = serde_json::json!({
            "symbol": ticker,
            "qty": qty,
            "side": side.to_string(),
            "type": "market",
            "time_in_force": "day"
        });

        let response = self.client
            .post(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.api_secret)
            .header("Content-Type", "application/json")
            .json(&order_request)
            .send()
            .await
            .map_err(|e| AlpacaError::NetworkError(e.to_string()))?;

        if response.status() == 401 {
            return Err(AlpacaError::AuthenticationFailed);
        }

        if response.status() == 403 {
            let error_text = response.text().await.unwrap_or_default();
            if error_text.contains("insufficient") || error_text.contains("buying power") {
                return Err(AlpacaError::InsufficientFunds);
            }
            if error_text.contains("market") && error_text.contains("closed") {
                return Err(AlpacaError::MarketClosed);
            }
            return Err(AlpacaError::ApiError(error_text));
        }

        if response.status() == 422 {
            let error_text = response.text().await.unwrap_or_default();
            if error_text.contains("symbol") || error_text.contains("invalid") {
                return Err(AlpacaError::InvalidTicker(ticker.to_string()));
            }
            return Err(AlpacaError::ApiError(error_text));
        }

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(AlpacaError::ApiError(error_text));
        }

        let order: Order = response.json().await
            .map_err(|e| AlpacaError::ApiError(e.to_string()))?;

        Ok(order)
    }

    /// Get order by ID
    pub async fn get_order(&self, order_id: &str) -> Result<Order, AlpacaError> {
        let url = format!("{}/v2/orders/{}", self.base_url, order_id);

        let response = self.client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.api_secret)
            .send()
            .await
            .map_err(|e| AlpacaError::NetworkError(e.to_string()))?;

        if response.status() == 401 {
            return Err(AlpacaError::AuthenticationFailed);
        }

        if response.status() == 404 {
            return Err(AlpacaError::ApiError(format!("Order {} not found", order_id)));
        }

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(AlpacaError::ApiError(error_text));
        }

        let order: Order = response.json().await
            .map_err(|e| AlpacaError::ApiError(e.to_string()))?;

        Ok(order)
    }

    /// Get historical bar data for backtesting
    pub async fn get_bars(
        &self,
        ticker: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<Bar>, AlpacaError> {
        let url = format!("{}/v2/stocks/{}/bars", self.base_url, ticker);

        let response = self.client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.api_secret)
            .query(&[
                ("start", start.to_rfc3339()),
                ("end", end.to_rfc3339()),
                ("timeframe", "1Day".to_string()),
            ])
            .send()
            .await
            .map_err(|e| AlpacaError::NetworkError(e.to_string()))?;

        if response.status() == 401 {
            return Err(AlpacaError::AuthenticationFailed);
        }

        if response.status() == 422 {
            return Err(AlpacaError::InvalidTicker(ticker.to_string()));
        }

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(AlpacaError::ApiError(error_text));
        }

        // Alpaca returns bars in a wrapper object
        let response_json: serde_json::Value = response.json().await
            .map_err(|e| AlpacaError::ApiError(e.to_string()))?;

        let bars = if let Some(bars_array) = response_json.get("bars") {
            serde_json::from_value(bars_array.clone())
                .map_err(|e| AlpacaError::ApiError(e.to_string()))?
        } else {
            Vec::new()
        };

        Ok(bars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// Helper to create a test client with mock server
    fn create_test_client(base_url: String) -> AlpacaClient {
        AlpacaClient::with_base_url(
            "test_key".to_string(),
            "test_secret".to_string(),
            base_url,
        )
    }

    #[tokio::test]
    async fn test_get_account_success() {
        // Start a mock server
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/account")
                .header("APCA-API-KEY-ID", "test_key")
                .header("APCA-API-SECRET-KEY", "test_secret");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "buying_power": "50000.00",
                    "equity": "100000.00",
                    "cash": "50000.00",
                    "portfolio_value": "100000.00"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let account = client.get_account().await.unwrap();

        assert_eq!(account.buying_power, 50000.00);
        assert_eq!(account.equity, 100000.00);
        assert_eq!(account.cash, 50000.00);
        assert_eq!(account.portfolio_value, 100000.00);

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_account_authentication_failed() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/account");
            then.status(401)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "message": "Unauthorized"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let result = client.get_account().await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AlpacaError::AuthenticationFailed => {},
            _ => panic!("Expected AuthenticationFailed error"),
        }

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_positions_success() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/positions")
                .header("APCA-API-KEY-ID", "test_key")
                .header("APCA-API-SECRET-KEY", "test_secret");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!([
                    {
                        "symbol": "AAPL",
                        "qty": "10.0",
                        "avg_entry_price": "150.00",
                        "current_price": "155.00",
                        "market_value": "1550.00",
                        "unrealized_pl": "50.00"
                    },
                    {
                        "symbol": "TSLA",
                        "qty": "5.0",
                        "avg_entry_price": "200.00",
                        "current_price": "210.00",
                        "market_value": "1050.00",
                        "unrealized_pl": "50.00"
                    }
                ]));
        });

        let client = create_test_client(mock_server.base_url());
        let positions = client.get_positions().await.unwrap();

        assert_eq!(positions.len(), 2);
        assert_eq!(positions[0].symbol, "AAPL");
        assert_eq!(positions[0].qty, 10.0);
        assert_eq!(positions[0].avg_entry_price, 150.00);
        assert_eq!(positions[1].symbol, "TSLA");

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_positions_empty() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/positions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!([]));
        });

        let client = create_test_client(mock_server.base_url());
        let positions = client.get_positions().await.unwrap();

        assert_eq!(positions.len(), 0);

        mock.assert();
    }

    #[tokio::test]
    async fn test_submit_market_order_buy_success() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::POST)
                .path("/v2/orders")
                .header("APCA-API-KEY-ID", "test_key")
                .header("APCA-API-SECRET-KEY", "test_secret")
                .header("Content-Type", "application/json")
                .json_body(serde_json::json!({
                    "symbol": "AAPL",
                    "qty": 10.0,
                    "side": "buy",
                    "type": "market",
                    "time_in_force": "day"
                }));
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "id": "order-123",
                    "symbol": "AAPL",
                    "qty": "10.0",
                    "side": "buy",
                    "status": "new",
                    "filled_qty": null,
                    "filled_avg_price": null
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let order = client.submit_market_order("AAPL", 10.0, OrderSide::Buy).await.unwrap();

        assert_eq!(order.id, "order-123");
        assert_eq!(order.symbol, "AAPL");
        assert_eq!(order.qty, 10.0);
        assert_eq!(order.side, OrderSide::Buy);
        assert_eq!(order.status, OrderStatus::New);

        mock.assert();
    }

    #[tokio::test]
    async fn test_submit_market_order_sell_success() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::POST)
                .path("/v2/orders")
                .json_body(serde_json::json!({
                    "symbol": "TSLA",
                    "qty": 5.0,
                    "side": "sell",
                    "type": "market",
                    "time_in_force": "day"
                }));
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "id": "order-456",
                    "symbol": "TSLA",
                    "qty": "5.0",
                    "side": "sell",
                    "status": "filled",
                    "filled_qty": "5.0",
                    "filled_avg_price": "210.50"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let order = client.submit_market_order("TSLA", 5.0, OrderSide::Sell).await.unwrap();

        assert_eq!(order.id, "order-456");
        assert_eq!(order.symbol, "TSLA");
        assert_eq!(order.side, OrderSide::Sell);
        assert_eq!(order.status, OrderStatus::Filled);
        assert_eq!(order.filled_qty, Some(5.0));

        mock.assert();
    }

    #[tokio::test]
    async fn test_submit_market_order_insufficient_funds() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::POST)
                .path("/v2/orders");
            then.status(403)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "message": "insufficient buying power"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let result = client.submit_market_order("AAPL", 1000.0, OrderSide::Buy).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AlpacaError::InsufficientFunds => {},
            _ => panic!("Expected InsufficientFunds error"),
        }

        mock.assert();
    }

    #[tokio::test]
    async fn test_submit_market_order_invalid_ticker() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::POST)
                .path("/v2/orders");
            then.status(422)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "message": "invalid symbol"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let result = client.submit_market_order("INVALID", 10.0, OrderSide::Buy).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AlpacaError::InvalidTicker(ticker) => assert_eq!(ticker, "INVALID"),
            _ => panic!("Expected InvalidTicker error"),
        }

        mock.assert();
    }

    #[tokio::test]
    async fn test_submit_market_order_market_closed() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::POST)
                .path("/v2/orders");
            then.status(403)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "message": "market is closed"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let result = client.submit_market_order("AAPL", 10.0, OrderSide::Buy).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AlpacaError::MarketClosed => {},
            _ => panic!("Expected MarketClosed error"),
        }

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_order_success() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/orders/order-123")
                .header("APCA-API-KEY-ID", "test_key")
                .header("APCA-API-SECRET-KEY", "test_secret");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "id": "order-123",
                    "symbol": "AAPL",
                    "qty": "10.0",
                    "side": "buy",
                    "status": "filled",
                    "filled_qty": "10.0",
                    "filled_avg_price": "152.50"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let order = client.get_order("order-123").await.unwrap();

        assert_eq!(order.id, "order-123");
        assert_eq!(order.symbol, "AAPL");
        assert_eq!(order.status, OrderStatus::Filled);
        assert_eq!(order.filled_qty, Some(10.0));
        assert_eq!(order.filled_avg_price, Some(152.50));

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_order_not_found() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/orders/invalid-order");
            then.status(404)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "message": "order not found"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let result = client.get_order("invalid-order").await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AlpacaError::ApiError(msg) => assert!(msg.contains("not found")),
            _ => panic!("Expected ApiError"),
        }

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_order_pending_status() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/orders/order-pending");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "id": "order-pending",
                    "symbol": "NVDA",
                    "qty": "3.0",
                    "side": "buy",
                    "status": "pending",
                    "filled_qty": null,
                    "filled_avg_price": null
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let order = client.get_order("order-pending").await.unwrap();

        assert_eq!(order.status, OrderStatus::Pending);
        assert_eq!(order.filled_qty, None);

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_bars_success() {
        let mock_server = httpmock::MockServer::start();

        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 3, 0, 0, 0).unwrap();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/stocks/AAPL/bars")
                .header("APCA-API-KEY-ID", "test_key")
                .header("APCA-API-SECRET-KEY", "test_secret")
                .query_param("start", start.to_rfc3339())
                .query_param("end", end.to_rfc3339())
                .query_param("timeframe", "1Day");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "bars": [
                        {
                            "timestamp": "2024-01-01T00:00:00Z",
                            "open": 150.0,
                            "high": 155.0,
                            "low": 149.0,
                            "close": 154.0,
                            "volume": 1000000
                        },
                        {
                            "timestamp": "2024-01-02T00:00:00Z",
                            "open": 154.0,
                            "high": 158.0,
                            "low": 153.0,
                            "close": 157.0,
                            "volume": 1200000
                        }
                    ]
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let bars = client.get_bars("AAPL", start, end).await.unwrap();

        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].open, 150.0);
        assert_eq!(bars[0].high, 155.0);
        assert_eq!(bars[0].close, 154.0);
        assert_eq!(bars[0].volume, 1000000);
        assert_eq!(bars[1].close, 157.0);

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_bars_invalid_ticker() {
        let mock_server = httpmock::MockServer::start();

        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 3, 0, 0, 0).unwrap();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/stocks/INVALID/bars");
            then.status(422)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "message": "invalid symbol"
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let result = client.get_bars("INVALID", start, end).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AlpacaError::InvalidTicker(ticker) => assert_eq!(ticker, "INVALID"),
            _ => panic!("Expected InvalidTicker error"),
        }

        mock.assert();
    }

    #[tokio::test]
    async fn test_get_bars_empty_result() {
        let mock_server = httpmock::MockServer::start();

        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 2, 0, 0, 0).unwrap();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/stocks/AAPL/bars");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "bars": []
                }));
        });

        let client = create_test_client(mock_server.base_url());
        let bars = client.get_bars("AAPL", start, end).await.unwrap();

        assert_eq!(bars.len(), 0);

        mock.assert();
    }

    #[tokio::test]
    async fn test_authentication_headers() {
        let mock_server = httpmock::MockServer::start();

        let mock = mock_server.mock(|when, then| {
            when.method(httpmock::Method::GET)
                .path("/v2/account")
                .header("APCA-API-KEY-ID", "my_api_key")
                .header("APCA-API-SECRET-KEY", "my_api_secret");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(serde_json::json!({
                    "buying_power": "10000.00",
                    "equity": "10000.00",
                    "cash": "10000.00",
                    "portfolio_value": "10000.00"
                }));
        });

        let client = AlpacaClient::with_base_url(
            "my_api_key".to_string(),
            "my_api_secret".to_string(),
            mock_server.base_url(),
        );

        let result = client.get_account().await;
        assert!(result.is_ok());

        mock.assert();
    }

    #[test]
    fn test_order_side_display() {
        assert_eq!(OrderSide::Buy.to_string(), "buy");
        assert_eq!(OrderSide::Sell.to_string(), "sell");
    }

    #[test]
    fn test_order_side_serialization() {
        let buy_json = serde_json::to_string(&OrderSide::Buy).unwrap();
        assert_eq!(buy_json, "\"buy\"");

        let sell_json = serde_json::to_string(&OrderSide::Sell).unwrap();
        assert_eq!(sell_json, "\"sell\"");
    }

    #[test]
    fn test_order_status_serialization() {
        let pending = serde_json::to_string(&OrderStatus::Pending).unwrap();
        assert_eq!(pending, "\"pending\"");

        let filled = serde_json::to_string(&OrderStatus::Filled).unwrap();
        assert_eq!(filled, "\"filled\"");

        let rejected = serde_json::to_string(&OrderStatus::Rejected).unwrap();
        assert_eq!(rejected, "\"rejected\"");
    }
}
