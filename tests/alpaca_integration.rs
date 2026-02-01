// Integration test for alpaca module only
use politician_trading_bot::alpaca::{AlpacaClient, OrderSide};

#[tokio::test]
async fn test_alpaca_client_creation() {
    let client = AlpacaClient::new("test_key".to_string(), "test_secret".to_string());
    // Just verify the client can be created
    assert!(true);
}
