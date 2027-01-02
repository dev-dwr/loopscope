# Loopscope

[![Backend](https://github.com/dev-dwr/loopscope/actions/workflows/backend.yml/badge.svg?branch=main)](https://github.com/dev-dwr/loopscope/actions/workflows/backend.yml)
[![Frontend](https://github.com/dev-dwr/loopscope/actions/workflows/frontend.yml/badge.svg?branch=main)](https://github.com/dev-dwr/loopscope/actions/workflows/frontend.yml)

Loopscope finds PT loops and yield-bearing stablecoin loops on Morpho, and shows which ones still make money after swaps, fees, interest and gas, and how risky each one is.

**No wallet needed. It only reads public data.**

In a loop you buy a token with your own money and a loan. The token is the
collateral for that loan. There is one tab for each kind of loop.

**PT loops:** profit, return, days until expiry and drop to liquidation.

![List of PT loops for $1,000 at 6x, with the best profit and filters by risk](docs/pt-ss2.png)

**Yield loops:** what the loan adds, compared with just holding the token.

![List of yield loops for $1,000 at 6x for 60 days, each with the reason for its color](docs/ybs-ss1.png)

## Start with Docker

```sh
docker run --rm -p 127.0.0.1:3000:3000 ghcr.io/dev-dwr/loopscope
```

Or with Docker Compose, from a clone of this repository:

```sh
docker compose up
```

To build the image from your local code instead, run `docker compose up --build`.

Open http://localhost:3000, then enter an amount and a leverage. Yield loops also
need the days. A scan takes about a minute. Results are kept for 5 minutes.

### Settings

| Name | What it does | Default |
| --- | --- | --- |
| `ETH_RPC_URL` | The Ethereum node. Only used to read the gas price. | `https://ethereum-rpc.publicnode.com` |
| `ARCHIVE_RPC_URL` | An Ethereum node with old blocks. Used to read what the yield tokens were worth in the past. | `https://gateway.tenderly.co/public/mainnet` |

To use your own nodes, add `-e ETH_RPC_URL=https://your-node.example` or
`-e ARCHIVE_RPC_URL=https://your-archive-node.example` to `docker run`, before
the image name. With Docker Compose, put them in a `.env` file next to
`compose.yaml`:

```sh
ETH_RPC_URL=https://your-node.example
ARCHIVE_RPC_URL=https://your-archive-node.example
```

## PT loops

A PT is a Pendle token with a fixed payout on a fixed date (the expiry). You
make money if the PT earns more than the loan and the swaps cost you.

Open a loop to see every cost and risk:

![Opened sUSDS loop: a profit of $56.45 after all costs, and $37.40 if the borrow rate doubles](docs/pt-ss3.png)

### How the profit is calculated

```
profit = what you get back at expiry - loan with interest - your money - gas
```

<details>
<summary><strong>Full calculation with an example</strong></summary>

The example uses made-up, round market values: **$1,000 at 5x, 146 days until
expiry**. The loan token is not USDC and is worth $1.

#### 1. Loan

```
loan = amount × (leverage − 1)
     = 1,000 × 4 = $4,000
```

#### 2. Borrow rate after your loan

Your loan makes the market more used, and this raises the rate. Loopscope adds
your loan first, then uses Morpho's rate formula:

```
utilization = (borrowed + loan) / supplied

above 90%:    curve = 1 + 3 × (utilization − 0.9) / 0.1
90% or less:  curve = 1 + 0.75 × (utilization − 0.9) / 0.9

borrow rate = e^(target rate × curve) − 1
```

The target rate is the market's yearly rate at 90% utilization. Morpho moves it
over time.

Example: $1,000,000 supplied, $900,000 borrowed, target rate 5%.

```
utilization = 904,000 / 1,000,000 = 90.4%
curve       = 1 + 3 × 0.004 / 0.1 = 1.12
borrow rate = e^(0.05 × 1.12) − 1 = 5.76%     (5.13% before your loan)
```

#### 3. Buy the PT

Your money starts as USDC. If the loan token is not USDC or USDT, it is swapped
first. Pendle gives real quotes for your size.

```
start swap cost = amount − value after the swap
                = 1,000 − 999 = $1

entry cost = (999 + 4,000) − PT received × PT price
           = 4,999 − 5,200 × 0.96 = $7
```

The entry cost has three parts: token swap $2.50, Pendle fee $3.50 and price
impact $1.00.

#### 4. Payout at expiry

```
payout value = PT received / PT per payout token × payout token price
             = 5,200 / 1 × 1 = $5,200

exit value   = payout swapped into the loan token = $5,196
exit cost    = 5,200 − 5,196 = $4
```

If the payout token is already the loan token, there is no swap.

#### 5. Pay back the loan

```
debt     = loan × (1 + borrow rate)^(days / 365)
         = 4,000 × 1.0576^(146 / 365) = $4,090.61
interest = 4,090.61 − 4,000 = $90.61
```

#### 6. Swap what is left to USDC

This uses the same percent as the start swap:

```
left          = 5,196 − 4,090.61 = $1,105.39
end swap cost = left × start swap cost / amount
              = 1,105.39 × 0.1% = $1.11
```

#### 7. Gas

```
gas cost = gas used × gas price × ETH price
```

Opening uses 1,430,000 gas and closing uses 1,070,000. With gas at 1 gwei and
ETH at $3,000, this is $4.29 + $3.21 = **$7.50**.

#### 8. Profit

```
profit before gas = exit value − debt − amount − end swap cost
profit after gas  = profit before gas − gas
```

The page shows the same result as a list:

| | USD |
| --- | ---: |
| PT gain until expiry (5,200 − 4,992) | 208.00 |
| Start swap | −1.00 |
| Token swap | −2.50 |
| Pendle fee | −3.50 |
| Price impact | −1.00 |
| Swap to exit | −4.00 |
| Borrow interest | −90.61 |
| Swap what is left to USDC | −1.11 |
| **Profit before gas** | **104.28** |
| Gas to open | −4.29 |
| Gas to close | −3.21 |
| **Profit after gas** | **96.78** |

```
return          = 96.78 / 1,000 = 9.7% until expiry
return per year = 9.7% × 365 / 146 = 24.2%, not compounded
```

</details>

The numbers below are from the same example: $1,000 at 5x for 146 days, with a
borrow rate of 5.76% and a profit of $96.78 after gas.

### Drop to liquidation

How far Morpho's oracle price of the PT can fall before you can be liquidated:

```
LTV  = loan / (PT received × oracle price)        both in the loan token
     = 4,000 / (5,200 × 0.96) = 80.1%

drop = 1 − LTV / max LTV
     = 1 − 80.1% / 91.5% = 12.4%
```

This is the drop on the first day. Interest also raises your LTV over time.

### What if the borrow rate changes?

The borrow rate is not fixed, but the profit above assumes that it stays the
same until expiry. These checks calculate the profit again with another rate:

- **Average rate:** the real rate of the last 30 days, or less for a young
  market. It comes from how much one share of the market's debt grew:
  `growth^(365 / days) − 1`. If it grew 0.4% in 30 days, the rate is
  `1.004^(365 / 30) − 1 = 4.98%`, and the profit is **$108.91**.
- **2x rate test:** the borrow rate doubles on the first day and stays there.
  At 11.52%, the profit is about **$9**.
- **Break-even rate:** you lose money above this rate. Here it is **12.1%**.

### Colors

| Color | Meaning |
| --- | --- |
| Green | Still no loss at the 2x rate, and a drop to liquidation of 5% or more |
| Yellow | A profit now, but it fails at least one of these two checks. The row says which. |
| Red | The profit is 0 or less |
| Gray | Some data is missing, so the profit or one of the two checks is unknown |

### Which loops you see

- Only markets that Morpho lists, with more than one day until expiry.
- Loops are hidden if the leverage is too high, the market can't lend you
  enough, or you would be liquidated at once. The page shows how many.
- Loopscope only asks for quotes when the PT yield is above the borrow rate.
  Other loops are gray.

## Yield loops

These loops use a stablecoin that earns a yield, not a PT. There are two
differences: the yield can change at any time, and there is no expiry. So you
enter how many days you want to stay, from 1 to 365.

![Opened sUSDS / USDT loop: a profit of $16.14, but a loss if the borrow rate doubles or the yield halves](docs/ybs-ss2.png)

**Tokens:** sUSDe, sUSDS, syrupUSDC, syrupUSDT, reUSD, strUSD and siUSD. The list
is fixed on purpose: for each token, someone must check by hand how its value is
read and how you get out.

**Markets:** only markets that Morpho lists, with at least $10,000 left to borrow.

**Yield:** Loopscope doesn't use an advertised yield. It reads what the token is
worth now and what it was worth 7, 30 and 90 days ago, and turns the growth into
a yearly yield. The profit uses the lower yield of 7 and 30 days. The value is
counted in the token's base asset, for example USDS for sUSDS. So the yield
doesn't show if the base asset loses its $1 price.

```
profit               = yield - swaps - interest - gas
just holding         = (yield - swaps in and out) / leverage
loan adds            = profit - just holding
days to beat holding = extra costs / extra gain per day
```

<details>
<summary><strong>Full calculation with an example</strong></summary>

Made-up, round values: **$1,000 at 5x for 365 days**. The token yields 5%, and
the borrow rate with your loan is 3%. The loan token is USDC, so your own money
needs no extra swap. Each swap costs $2.

| | USD |
| --- | ---: |
| Yield: (5,000 − 2) × 5% | 249.90 |
| Swaps in and out | −4.00 |
| Borrow interest: 4,000 × 3% | −120.00 |
| **Profit before gas** | **125.90** |
| Gas to open and close | −7.50 |
| **Profit after gas** | **118.40** |
| Just holding: (249.90 − 4.00) / 5 | 49.18 |
| **Loan adds**: 118.40 − 49.18 | **69.22** |

"Just holding" is your own money in the same token without a loan, before gas.
Its swap costs are an estimate: your share of the loop's.

"Days to beat holding" compares what the loop costs and earns on top of holding:

```
extra costs = swaps + gas − your share of the swaps
            = 4.00 + 7.50 − 4.00 / 5 = $10.70

extra gain  = yield on the borrowed part − interest
            = 249.90 × 4/5 − 120.00 = $79.92 in 365 days

days        = 10.70 / 79.92 × 365 = 48.9, shown as 49
```

If the loan token is not USDC or USDT, two more swaps are subtracted: your USDC
into the loan token, and what is left back into USDC.

</details>

### Colors of yield loops

The first rule that fits decides. Each row says why it has its color.

| Color | Meaning |
| --- | --- |
| Red | The loan costs more than the yield, or just holding earns the same or more |
| Gray | Some data is missing |
| Yellow | The yield was not above the borrow rate over 7, 30 or 90 days, or the drop to liquidation is below 5% |
| Green | The loan adds money, and both checks pass |

**Green can still lose money if rates change.** The example above loses about
$1.60 if the borrow rate doubles, and about $6.50 if the yield halves. Open a
loop to see both numbers.

### Check it yourself

On 2 Jan 2027, swapping 10,000 USDT to sUSDS and back on KyberSwap cost $0.12.
Loopscope showed $0.09.

To repeat it, scan $2,000 at 5x for 1 day, and open a sUSDS / USDT loop. Compare
"Swaps in and out" with the same two swaps on KyberSwap. Prices move, so do both
at the same time. Loopscope's quotes also use KyberSwap, through Pendle. So this
checks the calculation, not KyberSwap's prices.

## Known limits

- **The exit is an estimate.** It uses today's prices and quotes, but you exit
  at expiry.
- **Yields change.** The profit of a yield loop assumes that the yield and the
  borrow rate stay the same. The texts about getting out without a swap are
  checked by hand. Each one shows the date of the check.
- **Gas is an estimate.** The gas amounts are medians from a few real reUSD PT
  loops, and yield loops use them too. Closing uses today's gas price. Token
  approvals are not included.
- **Pendle has a rate limit.** Loopscope runs one scan at a time, for both tabs
  together. If another scan just ran, yours can wait up to a minute before it
  starts. If Pendle refuses a request, a loop can be gray or the scan can fail.
  Wait a bit and try again.
- **Ethereum only.**
- **It can't judge if a token is safe.** A high profit can mean a high risk.
  Check the token, the oracle and the market yourself.

This is not financial advice. Use it at your own risk.

## Development

You need stable Rust and Node.js 24.

New to the code? Start with [backend/README.md](backend/README.md) or
[frontend/README.md](frontend/README.md).

Start the server:

```sh
cd backend
cargo run
```

Start the page in a second terminal, then open http://localhost:5173:

```sh
cd frontend
npm ci
npm run dev
```

Run the checks:

```sh
cd backend
cargo fmt --check
cargo clippy --all-targets
cargo test
```

```sh
cd frontend
npm run check
npm test
npm run build
```

## License

[MIT](LICENSE)