# Quiver Quantitative API Client

A Rust client for the Quiver Quantitative API, focusing on Congressional trading data. Built using Test-Driven Development (TDD) principles.

## Features

- Fetch congressional trades from Quiver API
- Filter trades by date, politician, and ticker
- Automatic retry logic with exponential backoff
- Rate limit handling
- Comprehensive error handling
- Full serde serialization/deserialization support

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
reqwest = { version = "0.11", features = ["json"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
tokio = { version = "1", features = ["full"] }
thiserror = "1"
```

## Usage

### Basic Usage

```rust
use politician_trading_bot::quiver::{QuiverClient, QuiverError};
use chrono::Utc;

#[tokio::main]
async fn main() -> Result<(), QuiverError> {
    // Create a client with your API key
    let client = QuiverClient::new("your_api_key".to_string());

    // Get trades from the last 30 days
    let since = Utc::now() - chrono::Duration::days(30);
    let trades = client.get_congress_trades(since).await?;

    for trade in trades {
        println!(
            "{} {} {} on {} (filed: {})",
            trade.politician,
            match trade.transaction_type {
                TradeType::Purchase => "purchased",
                TradeType::Sale => "sold",
                _ => "traded",
            },
            trade.ticker,
            trade.transaction_date,
            trade.filed_date
        );

        if let Some(lower) = trade.amount_lower_bound() {
            println!("  Amount range: ${} - ${}",
                lower,
                trade.amount_upper_bound().unwrap_or(0.0)
            );
        }
    }

    Ok(())
}
```

### Filter by Ticker

```rust
use politician_trading_bot::quiver::QuiverClient;
use chrono::Utc;

#[tokio::main]
async fn main() {
    let client = QuiverClient::new("your_api_key".to_string());
    let since = Utc::now() - chrono::Duration::days(90);

    // Get all TSLA trades by Congress members
    let tsla_trades = client
        .get_congress_trades_by_ticker("TSLA", since)
        .await
        .unwrap();

    println!("Found {} TSLA trades", tsla_trades.len());
}
```

### Filter by Politician

```rust
use politician_trading_bot::quiver::QuiverClient;
use chrono::Utc;

#[tokio::main]
async fn main() {
    let client = QuiverClient::new("your_api_key".to_string());
    let since = Utc::now() - chrono::Duration::days(365);

    // Get all trades by a specific politician
    let trades = client
        .get_congress_trades_by_politician("Nancy Pelosi", since)
        .await
        .unwrap();

    println!("Found {} trades by Nancy Pelosi", trades.len());
}
```

### Custom Retry Configuration

```rust
use politician_trading_bot::quiver::{QuiverClient, RetryConfig};

#[tokio::main]
async fn main() {
    let retry_config = RetryConfig {
        max_retries: 5,
        initial_backoff_ms: 2000,
        max_backoff_ms: 60000,
    };

    let client = QuiverClient::with_config(
        "your_api_key".to_string(),
        retry_config
    );

    // Client will now retry up to 5 times with custom backoff
}
```

## Data Model

### CongressTrade

Represents a single congressional trade:

```rust
pub struct CongressTrade {
    pub politician: String,           // Name of the politician
    pub ticker: String,                // Stock ticker symbol
    pub transaction_type: TradeType,   // Buy, Sale, etc.
    pub amount: Option<String>,        // Amount range as string
    pub filed_date: DateTime<Utc>,     // When trade was disclosed
    pub transaction_date: DateTime<Utc>, // When trade occurred
}
```

Helper methods:
- `amount_lower_bound()` - Parse lower bound of amount range
- `amount_upper_bound()` - Parse upper bound of amount range

### TradeType

Enum representing the type of transaction:

```rust
pub enum TradeType {
    Purchase,
    Sale,
    PurchasePartial,
    SalePartial,
    SaleFull,
    Exchange,
}
```

## Error Handling

The client uses a custom `QuiverError` enum:

```rust
pub enum QuiverError {
    RequestFailed(reqwest::Error),
    RateLimitExceeded(u64),         // Contains retry-after seconds
    Unauthorized,
    JsonParseError(serde_json::Error),
    NetworkError(String),
    ApiError(String),
}
```

Example error handling:

```rust
use politician_trading_bot::quiver::{QuiverClient, QuiverError};

match client.get_congress_trades(since).await {
    Ok(trades) => {
        // Process trades
    },
    Err(QuiverError::RateLimitExceeded(retry_after)) => {
        println!("Rate limited. Retry after {} seconds", retry_after);
    },
    Err(QuiverError::Unauthorized) => {
        println!("Invalid API key");
    },
    Err(e) => {
        println!("Error: {}", e);
    }
}
```

## API Endpoints

The client uses the following Quiver API endpoints:

- Base: `https://api.quiverquant.com/beta/live/congresstrading`
- By ticker: `https://api.quiverquant.com/beta/live/congresstrading/{ticker}`
- By politician: `https://api.quiverquant.com/beta/live/congresstrading?representative={name}`

## Rate Limiting

The client automatically handles rate limits by:

1. Detecting 429 (Too Many Requests) responses
2. Reading the `Retry-After` header
3. Returning a `RateLimitExceeded` error with retry time

For automatic retries on network failures, the client implements exponential backoff:

- Default max retries: 3
- Initial backoff: 1000ms
- Max backoff: 30000ms
- Backoff formula: `initial_backoff * 2^retry_count`

## Testing

The module includes comprehensive tests following TDD principles:

```bash
# Run all tests
cargo test --lib quiver

# Run specific test
cargo test --lib quiver::tests::test_congress_trade_deserialization
```

Test categories:

- **Unit Tests**: Data model serialization/deserialization
- **Parsing Tests**: Amount range parsing, date filtering
- **Client Tests**: Configuration, error handling
- **Integration Tests**: Date filtering, exponential backoff calculation

## Examples

### Tracking High-Value Trades

```rust
use politician_trading_bot::quiver::QuiverClient;
use chrono::Utc;

#[tokio::main]
async fn main() {
    let client = QuiverClient::new("your_api_key".to_string());
    let since = Utc::now() - chrono::Duration::days(7);

    let trades = client.get_congress_trades(since).await.unwrap();

    // Filter for high-value trades (>$100k lower bound)
    let high_value: Vec<_> = trades
        .iter()
        .filter(|t| {
            t.amount_lower_bound()
                .map(|amt| amt > 100_000.0)
                .unwrap_or(false)
        })
        .collect();

    println!("Found {} high-value trades:", high_value.len());
    for trade in high_value {
        println!("  {} - {} {}",
            trade.politician,
            trade.ticker,
            trade.amount.as_ref().unwrap()
        );
    }
}
```

### Building a Trade Database

```rust
use politician_trading_bot::quiver::QuiverClient;
use chrono::Utc;
use std::collections::HashMap;

#[tokio::main]
async fn main() {
    let client = QuiverClient::new("your_api_key".to_string());
    let since = Utc::now() - chrono::Duration::days(30);

    let trades = client.get_congress_trades(since).await.unwrap();

    // Group trades by politician
    let mut by_politician: HashMap<String, Vec<_>> = HashMap::new();
    for trade in trades {
        by_politician
            .entry(trade.politician.clone())
            .or_default()
            .push(trade);
    }

    // Print summary
    for (politician, trades) in by_politician.iter() {
        println!("{}: {} trades", politician, trades.len());
    }
}
```

## API Documentation

For detailed API documentation, visit:
- Official Quiver API docs: https://api.quiverquant.com/docs/
- Python client reference: https://github.com/Quiver-Quantitative/python-api

## Getting an API Key

1. Visit https://api.quiverquant.com/
2. Sign up for an account
3. Navigate to your dashboard
4. Copy your API token

## License

This client is part of the politician-trading-bot project.
