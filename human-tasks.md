# Human Tasks - Async

## API Keys & Credentials Needed

### 1. Quiver Quantitative API Key
- [ ] Sign up at https://api.quiverquant.com/
- [ ] Choose "Hobbyist" tier ($10/mo)
- [ ] Get API key
- [ ] Add to `.env` as `QUIVER_API_KEY=xxx`

### 2. Alpaca API Keys
- [ ] Sign up at https://alpaca.markets/
- [ ] Create account (no minimum deposit)
- [ ] Get API key & secret for PAPER trading first
- [ ] Add to `.env`:
  ```
  ALPACA_API_KEY=xxx
  ALPACA_SECRET_KEY=xxx
  ALPACA_BASE_URL=https://paper-api.alpaca.markets
  ```

### 3. Initial Capital Transfer
- [ ] Use Rapyd to deposit EUR → USD (no fees)
- [ ] Convert 5K EUR to USD (~$5,400)
- [ ] Wait for settlement (1-3 days)

## Decision Points (Can decide later)

### Politicians to Track
Current suggestion: `pelosi,crenshaw,tuberville,dan_crenshaw`

Review after backtesting shows who actually performs best.

### Risk Parameters
Current defaults in plan:
- Max position size: 10% per trade
- Min trade value: $1,000
- Stop loss: TBD after backtesting

---

## Status
- [ ] Quiver API key obtained
- [ ] Alpaca paper account created
- [ ] .env file configured
- [ ] Ready to run backtests
- [ ] Ready to go live (after backtest review)
