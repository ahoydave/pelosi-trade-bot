# Politician Trade Bot - Project Plan

## Overview
Automated trading bot that mirrors US Congress members' stock trades using Quiver Quantitative data and executes via Alpaca's API. Built in Rust for performance and reliability.

## Tech Stack
- **Language**: Rust
- **Data Source**: Quiver Quantitative API (Congress trading data)
- **Broker**: Alpaca (commission-free, API-first)
- **Database**: SQLite (local) or PostgreSQL (if scaling)

---

## Architecture

```
┌─────────────────┐     ┌──────────────────┐     ┌─────────────┐
│  Quiver API     │────▶│  Trade Engine    │────▶│  Alpaca API │
│  (Data Feed)    │     │  (Rust Core)     │     │  (Execution)│
└─────────────────┘     └──────────────────┘     └─────────────┘
                               │
                               ▼
                        ┌──────────────┐
                        │  Database    │
                        │  (History)   │
                        └──────────────┘
```

---

## Phase 1: Core Infrastructure (Week 1)

### 1.1 Project Setup
- [ ] Initialize Rust project with Cargo
- [ ] Set up dependencies:
  - `reqwest` - HTTP client
  - `tokio` - Async runtime
  - `serde` / `serde_json` - JSON parsing
  - `sqlx` - Database
  - `chrono` - Date/time handling
  - `tracing` - Logging

### 1.2 Quiver API Integration
- [ ] Implement API client for Quiver endpoints
- [ ] Parse congress trading data
- [ ] Store trades in local database
- [ ] Set up polling schedule (check every 15-30 min)

### 1.3 Alpaca API Integration
- [ ] Implement Alpaca REST client
- [ ] Account info / buying power queries
- [ ] Market order execution
- [ ] Position tracking

---

## Phase 2: Trading Logic (Week 2)

### 2.1 Politician Filtering
- [ ] Track historical performance by politician
- [ ] Filter to top performers (Pelosi, etc.)
- [ ] Exclude politicians with poor track records
- [ ] Weight by position (leadership > backbench)

### 2.2 Trade Signal Generation
- [ ] Detect new filings from tracked politicians
- [ ] Parse trade type (BUY/SELL)
- [ ] Calculate position size based on:
  - Account size
  - Conviction (filing amount / politician's portfolio %)
  - Number of politicians in same trade

### 2.3 Risk Management
- [ ] Max position size (e.g., 10% of portfolio per trade)
- [ ] Max total exposure per sector
- [ ] Stop-loss implementation (optional)
- [ ] Daily loss limit

---

## Phase 3: Backtesting (Week 2-3)

### 3.1 Historical Data
- [ ] Pull historical congress trades (2020-present)
- [ ] Get historical price data from Alpaca
- [ ] Build backtesting engine

### 3.2 Strategy Validation
- [ ] Test different politician filters
- [ ] Test different position sizing
- [ ] Measure Sharpe ratio, max drawdown
- [ ] Compare to S&P 500 benchmark

---

## Phase 4: Go Live (Week 3)

### 4.1 Paper Trading (Brief)
- [ ] Run on Alpaca paper account for 3-5 days
- [ ] Verify order execution
- [ ] Check for bugs in signal generation
- [ ] Monitor slippage

### 4.2 Live Deployment
- [ ] Switch to live Alpaca account
- [ ] Start with 50% intended capital
- [ ] Set up alerts (Telegram/Discord/email)
- [ ] Monitor first 5 trades manually

### 4.3 Monitoring
- [ ] Daily P&L reporting
- [ ] Trade log with entry/exit prices
- [ ] Performance vs benchmark tracking

---

## Rust Crate Dependencies

```toml
[dependencies]
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.11", features = ["json"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sqlx = { version = "0.7", features = ["runtime-tokio", "sqlite"] }
chrono = { version = "0.4", features = ["serde"] }
tracing = "0.1"
tracing-subscriber = "0.3"
dotenv = "0.15"
anyhow = "1"
thiserror = "1"
```

---

## API Endpoints Needed

### Quiver Quantitative
- `GET /beta/bulk/congresstrading` - All recent trades
- `GET /beta/historical/congresstrading/{ticker}` - Historical by ticker
- `GET /beta/live/congresstrading` - Real-time feed (if available)

### Alpaca
- `GET /v2/account` - Account info
- `GET /v2/positions` - Current positions
- `POST /v2/orders` - Submit order
- `GET /v2/orders` - Order status
- `GET /v2/bars/{symbol}` - Price data

---

## Configuration

```env
# .env file
QUIVER_API_KEY=xxx
ALPACA_API_KEY=xxx
ALPACA_SECRET_KEY=xxx
ALPACA_BASE_URL=https://api.alpaca.markets  # or paper-api for testing

# Strategy params
MAX_POSITION_PCT=0.10
MIN_TRADE_VALUE=1000
POLITICIANS=pelosi,crenshaw,tuberville
```

---

## Timeline

| Week | Focus | Deliverable |
|------|-------|-------------|
| 1 | Infrastructure | API clients, database, basic polling |
| 2 | Trading logic + backtest | Signal generation, risk mgmt, backtest results |
| 3 | Go live | Paper test → Live with real capital |

---

## Success Metrics

- [ ] Beat S&P 500 by 5%+ annually
- [ ] Max drawdown < 15%
- [ ] Sharpe ratio > 1.0
- [ ] < 5% slippage on average trade

---

## Known Limitations

1. **45-day disclosure lag** - Trades are reported up to 45 days late
2. **Front-running risk** - Others copy same trades
3. **Small sample size** - ~20-50 new trades per month across all tracked politicians
4. **No options support initially** - Many politicians trade options
