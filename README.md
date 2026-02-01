# Pelosi Trade Bot

An automated trading system that tracks and replicates politician stock trades, with a focus on high-profile traders like Nancy Pelosi.

## Overview

This bot monitors politician stock disclosures via the Quiver API and automatically replicates their trades using Alpaca's trading API. The system includes backtesting capabilities to evaluate strategy performance before deploying with real capital.

## Features

- **Real-time Trade Monitoring**: Fetches politician trades from Quiver Quantitative API
- **Automated Trade Execution**: Replicates trades through Alpaca's brokerage API
- **SQLite Database**: Stores trade history and transaction records
- **Backtesting Engine**: Evaluate strategy performance on historical data
- **Position Management**: Configurable position sizing and risk controls
- **Multi-Politician Support**: Track and trade based on multiple politicians

## Project Structure

```
.
├── src/
│   ├── alpaca/         # Alpaca API integration
│   ├── backtest/       # Backtesting engine
│   ├── db/             # Database operations
│   ├── quiver/         # Quiver API integration
│   └── strategy/       # Trading strategy logic
├── migrations/         # Database migrations
├── tests/              # Integration tests
└── docs/              # Planning and design documents
```

## Setup

1. **Clone the repository**
   ```bash
   git clone git@github.com:ahoydave/pelosi-trade-bot.git
   cd pelosi-trade-bot
   ```

2. **Configure environment variables**
   ```bash
   cp .env.example .env
   # Edit .env with your API keys
   ```

3. **Set up the database**
   ```bash
   cargo run --bin setup-db
   ```

4. **Run the bot**
   ```bash
   cargo run
   ```

## Configuration

Edit `.env` to configure:

- `QUIVER_API_KEY`: Your Quiver Quantitative API key
- `ALPACA_API_KEY` / `ALPACA_SECRET_KEY`: Alpaca trading credentials
- `ALPACA_BASE_URL`: Use paper trading URL for testing
- `MAX_POSITION_PCT`: Maximum portfolio allocation per position (default: 10%)
- `MIN_TRADE_VALUE`: Minimum trade value threshold
- `POLITICIANS`: Comma-separated list of politicians to track

## Documentation

- [Analysis](./analysis.md) - System design and architecture
- [Plan](./plan.md) - Implementation roadmap
- [Alpaca Module](./ALPACA_MODULE.md) - Alpaca integration details
- [Alpaca TDD Summary](./ALPACA_TDD_SUMMARY.md) - Test-driven development approach
- [Human Tasks](./human-tasks.md) - Manual tasks and checklist

## Testing

Run the test suite:
```bash
cargo test
```

Run backtests:
```bash
cargo run --bin backtest
```

## Disclaimer

This software is for educational and research purposes only. Trading stocks involves risk, and past performance (including politician trades) does not guarantee future results. Always do your own research and consider consulting with a financial advisor.

## License

MIT License - See LICENSE file for details
