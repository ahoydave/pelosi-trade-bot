// Module declarations
pub mod backtest;
pub mod db;
pub mod quiver;

// Re-export database types (with alias to avoid conflict with backtest::CongressTrade)
pub use db::{
    CongressTrade as DbCongressTrade,
    Database,
    ExecutedTrade,
    PoliticianPerformance
};

// Re-export Quiver API client types
pub use quiver::{QuiverClient, QuiverError, TradeType};

// Re-export backtest types
pub use backtest::{
    BacktestConfig,
    BacktestResult,
    CongressTrade as BacktestCongressTrade,
    TransactionType,
};
