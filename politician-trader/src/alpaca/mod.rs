use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub buying_power: String,
    pub equity: String,
    pub cash: String,
}

impl Account {
    pub fn buying_power_f64(&self) -> f64 {
        self.buying_power.parse().unwrap_or(0.0)
    }

    pub fn equity_f64(&self) -> f64 {
        self.equity.parse().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub symbol: String,
    pub qty: String,
    pub avg_entry_price: String,
    pub current_price: String,
    pub market_value: String,
    pub unrealized_pl: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: String,
    pub symbol: String,
    pub qty: String,
    pub side: String, // "buy" or "sell"
    pub r#type: String, // "market", "limit", etc.
    pub status: String, // "new", "filled", "rejected", etc.
    pub filled_avg_price: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderRequest {
    pub symbol: String,
    pub qty: f64,
    pub side: String,
    pub r#type: String,
    pub time_in_force: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bar {
    pub t: String, // timestamp
    pub o: f64,    // open
    pub h: f64,    // high
    pub l: f64,    // low
    pub c: f64,    // close
    pub v: f64,    // volume
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BarsResponse {
    pub bars: std::collections::HashMap<String, Vec<Bar>>,
}

pub struct AlpacaClient {
    client: Client,
    api_key: String,
    secret_key: String,
    base_url: String,
    data_url: String,
}

impl AlpacaClient {
    pub fn new(api_key: String, secret_key: String, base_url: String) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap();

        let data_url = if base_url.contains("paper") {
            "https://data.alpaca.markets".to_string()
        } else {
            "https://data.alpaca.markets".to_string()
        };

        Self {
            client,
            api_key,
            secret_key,
            base_url,
            data_url,
        }
    }

    pub async fn get_account(&self) -> Result<Account> {
        let url = format!("{}/v2/account", self.base_url);

        let response = self
            .client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.secret_key)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Alpaca API error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        Ok(response.json().await?)
    }

    pub async fn get_positions(&self) -> Result<Vec<Position>> {
        let url = format!("{}/v2/positions", self.base_url);

        let response = self
            .client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.secret_key)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Alpaca API error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        Ok(response.json().await?)
    }

    pub async fn submit_market_order(
        &self,
        symbol: &str,
        qty: f64,
        side: &str,
    ) -> Result<Order> {
        let url = format!("{}/v2/orders", self.base_url);

        let order_req = OrderRequest {
            symbol: symbol.to_string(),
            qty,
            side: side.to_string(),
            r#type: "market".to_string(),
            time_in_force: "day".to_string(),
        };

        let response = self
            .client
            .post(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.secret_key)
            .json(&order_req)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Alpaca order error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        Ok(response.json().await?)
    }

    pub async fn get_order(&self, order_id: &str) -> Result<Order> {
        let url = format!("{}/v2/orders/{}", self.base_url, order_id);

        let response = self
            .client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.secret_key)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Alpaca API error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        Ok(response.json().await?)
    }

    /// Get historical price bars for backtesting
    /// Note: For free tier, this uses IEX data
    pub async fn get_bars(
        &self,
        symbol: &str,
        start: &str,
        end: &str,
        timeframe: &str, // "1Day", "1Hour", etc.
    ) -> Result<Vec<Bar>> {
        let url = format!("{}/v2/stocks/{}/bars", self.data_url, symbol);

        let response = self
            .client
            .get(&url)
            .header("APCA-API-KEY-ID", &self.api_key)
            .header("APCA-API-SECRET-KEY", &self.secret_key)
            .query(&[("start", start), ("end", end), ("timeframe", timeframe)])
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Alpaca data API error: {} - {}",
                response.status(),
                response.text().await?
            ));
        }

        let bars_response: BarsResponse = response.json().await?;
        Ok(bars_response.bars.get(symbol).cloned().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_account_parsing() {
        let account = Account {
            buying_power: "10000.50".to_string(),
            equity: "15000.75".to_string(),
            cash: "5000.25".to_string(),
        };

        assert_eq!(account.buying_power_f64(), 10000.50);
        assert_eq!(account.equity_f64(), 15000.75);
    }

    #[test]
    fn test_order_request_serialization() {
        let order_req = OrderRequest {
            symbol: "AAPL".to_string(),
            qty: 10.0,
            side: "buy".to_string(),
            r#type: "market".to_string(),
            time_in_force: "day".to_string(),
        };

        let json = serde_json::to_string(&order_req).unwrap();
        assert!(json.contains("AAPL"));
        assert!(json.contains("buy"));
        assert!(json.contains("market"));
    }

    #[test]
    fn test_position_parsing() {
        let json = r#"{
            "symbol": "TSLA",
            "qty": "10",
            "avg_entry_price": "250.00",
            "current_price": "255.00",
            "market_value": "2550.00",
            "unrealized_pl": "50.00"
        }"#;

        let position: Position = serde_json::from_str(json).unwrap();
        assert_eq!(position.symbol, "TSLA");
        assert_eq!(position.qty, "10");
    }

    #[test]
    fn test_order_status_parsing() {
        let json = r#"{
            "id": "abc123",
            "symbol": "AAPL",
            "qty": "5",
            "side": "buy",
            "type": "market",
            "status": "filled",
            "filled_avg_price": "150.50"
        }"#;

        let order: Order = serde_json::from_str(json).unwrap();
        assert_eq!(order.status, "filled");
        assert_eq!(order.filled_avg_price, Some("150.50".to_string()));
    }

    #[test]
    fn test_bar_parsing() {
        let json = r#"{
            "t": "2024-01-15T09:30:00Z",
            "o": 150.0,
            "h": 152.0,
            "l": 149.0,
            "c": 151.0,
            "v": 1000000.0
        }"#;

        let bar: Bar = serde_json::from_str(json).unwrap();
        assert_eq!(bar.o, 150.0);
        assert_eq!(bar.c, 151.0);
    }
}
