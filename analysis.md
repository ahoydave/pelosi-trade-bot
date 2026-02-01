# Cost & ROI Analysis: Politician Trade Bot

## Monthly Operating Costs

| Service | Tier | Cost (USD) | Notes |
|---------|------|------------|-------|
| Quiver Quantitative API | Hobbyist | $10/mo | Congress trading data only |
| Quiver Quantitative API | Trader | $75/mo | Full dataset access |
| Alpaca Market Data | Free | $0 | IEX exchange only (limited) |
| Alpaca Market Data | Algo Trader Plus | $99/mo | Full SIP feed, all exchanges |

### Recommended Stack Costs

| Configuration | Monthly | Annual |
|---------------|---------|--------|
| **Minimum Viable** (Quiver Hobbyist + Alpaca Free) | $10 | $120 |
| **Recommended** (Quiver Trader + Alpaca Algo Trader Plus) | $174 | $2,088 |

### Additional Costs (One-time/Variable)

- Currency conversion (EUR → USD): ~0.5-1.5% (varies by payment method)
- International wire withdrawal: $50/withdrawal
- Rapyd deposit: Free (recommended for EU)

---

## Historical Congress Trading Performance

| Metric | Value | Source |
|--------|-------|--------|
| Congress avg return 2024 | 26-31% | Unusual Whales |
| S&P 500 2024 | 23.3% | - |
| Congress alpha (excess return) | ~3-8% | - |
| Top performers (Pelosi, etc.) | 40-65%+ | Various |
| Academic estimate (pre-STOCK Act) | 6-12% annual alpha | Ziobrowski et al. |
| Leadership vs rank-and-file edge | Up to 47%/year | NBER Working Paper |

**Conservative estimate for bot**: 5-10% alpha over market (following top traders with filtering)

---

## ROI Scenarios: 1K EUR vs 5K EUR

### Assumptions
- EUR/USD rate: 1.08 (1K EUR ≈ $1,080, 5K EUR ≈ $5,400)
- Using **Minimum Viable** config ($10/mo = $120/yr)
- Market baseline return: 10% annually
- Bot alpha (conservative): 5% additional
- Bot alpha (optimistic): 10% additional

### 1,000 EUR Investment (~$1,080)

| Scenario | Gross Return | Annual Costs | Net Profit | ROI |
|----------|--------------|--------------|------------|-----|
| Market only (10%) | $108 | $120 | **-$12** | -1.1% |
| Conservative (+5% alpha) | $162 | $120 | **$42** | 3.9% |
| Optimistic (+10% alpha) | $216 | $120 | **$96** | 8.9% |

**Break-even alpha needed**: ~11.1% to cover $120 costs

### 5,000 EUR Investment (~$5,400)

| Scenario | Gross Return | Annual Costs | Net Profit | ROI |
|----------|--------------|--------------|------------|-----|
| Market only (10%) | $540 | $120 | **$420** | 7.8% |
| Conservative (+5% alpha) | $810 | $120 | **$690** | 12.8% |
| Optimistic (+10% alpha) | $1,080 | $120 | **$960** | 17.8% |

**Break-even alpha needed**: ~2.2% to cover $120 costs

---

## Upgraded Stack Comparison (Recommended Config - $174/mo)

### 1,000 EUR Investment

| Scenario | Gross Return | Annual Costs | Net Profit | ROI |
|----------|--------------|--------------|------------|-----|
| Conservative (+5% alpha) | $162 | $2,088 | **-$1,926** | -178% |

**Not viable at this investment level.**

### 5,000 EUR Investment

| Scenario | Gross Return | Annual Costs | Net Profit | ROI |
|----------|--------------|--------------|------------|-----|
| Conservative (+5% alpha) | $810 | $2,088 | **-$1,278** | -23.7% |
| Optimistic (+10% alpha) | $1,080 | $2,088 | **-$1,008** | -18.7% |

**Break-even requires**: ~$13,920 investment at 15% total return

---

## Recommendations

### For 1K EUR:
- **Use minimum viable stack** ($10/mo Quiver only)
- Skip Alpaca paid data initially (use free IEX feed)
- Focus on swing trades (hold 1-5 days) to reduce need for real-time data
- **Expected net**: $42-96/year profit (3.9-8.9% ROI)
- **Risk**: Costs eat most of the alpha; one bad trade wipes gains

### For 5K EUR:
- **Use minimum viable stack** initially
- Upgrade to Algo Trader Plus after proving strategy (6+ months)
- **Expected net**: $690-960/year profit (12.8-17.8% ROI)
- More margin for error; sustainable

### Minimum Viable Investment for Full Stack:
To justify $174/mo ($2,088/yr) costs with 15% expected return:
- **Minimum investment: ~$14,000 USD (~13,000 EUR)**

---

## Key Risks

1. **Disclosure lag**: 45-day filing window means trades are delayed
2. **Slippage**: Popular trades get front-run by other copiers
3. **Selection bias**: Need to filter which politicians to follow
4. **Regulatory risk**: STOCK Act enforcement could change
5. **Small sample**: Not enough trades to be statistically significant at small scale
