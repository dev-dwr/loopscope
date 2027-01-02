# Loopscope backend

A small Rust web server. It loads public data from Morpho, Pendle and Ethereum nodes, and returns the costs,
profit and risk of each loop as JSON. `/api/loops` finds Pendle PTs that you can use as collateral on Morpho.
`/api/yield-loops` does the same for a fixed list of yield-bearing stablecoins. It has no database and never
signs or sends a transaction.

## Modules

An arrow means "uses".

```mermaid
flowchart TD
    browser([Browser]) -->|/api/loops| server
    main --> server
    server --> cache
    server -->|passes the scan to the cache| scanner
    scanner --> clients
    scanner --> matcher
    scanner --> domain
    scanner --> calc
    matcher --> domain
    clients --> domain
    domain --> calc
    browser -->|/api/yield-loops| yield_server
    server -->|adds its route, shares the lock| yield_server
    yield_server --> yield_cache
    yield_server --> loan_value
    yield_server -->|passes the scan to the cache| yield_loops
    yield_cache -->|uses the same lock| cache
    yield_loops --> yield_tokens
    yield_loops --> yields
    yield_loops --> clients
    yield_loops -->|scan_markets| scanner
    clients --> apis([Morpho, Pendle, Ethereum node])
```

Left out to keep it small: `server` also uses `domain` and `calc` to build the JSON, and `main` creates the
HTTP client.

## One request, step by step

`GET /api/loops?amount=1000&leverage=5`

1. **Check.** `server.rs` reads both numbers. Bad input returns 400.
2. **Cache.** `cache.rs` looks for a result with the same amount and leverage. Results are kept for 5 minutes.
   If the same scan is already running, the request waits for it and shares its result.
3. **Lock.** Without a result, the request waits for the "one scan at a time" lock. Scans with other inputs
   and yield scans wait here too. Then it may wait for a new minute, see
   [The shared lock](#the-shared-lock). Cached results skip both.
4. **Market lists.** `scanner.rs` loads the Morpho and Pendle lists in parallel. The pages of the Pendle list
   load one after another.
5. **Match.** `matcher.rs` joins the lists by PT address and keeps markets with more than one day left.
6. **Basic data.** These groups run one after another:
   - tokens (symbol and decimals), 5 at a time. Pendle's token list fills gaps.
   - loan token prices, 5 at a time
   - gas price and ETH price, in parallel. Skipped at 1x, where there is no loan.
   - market states, 5 at a time. Each market now becomes an `Offer`.
7. **First filter.** Hides offers where the leverage is too high or the market can't lend enough.
8. **Swaps.** Only for offers where the PT yield is above the borrow rate:
   - Pendle prices, 20 tokens per request, all requests in parallel
   - oracle prices, 5 at a time
   - Pendle quotes, strictly one at a time. An offer needs up to three: USDC to loan token (once per loan
     token), loan token to PT, payout to loan token.
9. **Second filter.** Hides offers that would be liquidated at once, using the quote and the oracle price.
10. **Last data.** Names of tokens first seen in a quote, then the debt history for the average rate, both 5
    at a time.
11. **Answer.** Sorts by profit, saves the scan in the cache, and `server.rs` turns it into JSON.

## Yield loops, step by step

`GET /api/yield-loops?amount=1000&leverage=5&days=90`

1. **Check.** `yield_server.rs` reads the three inputs. The days must be a whole number from 1 to 365. Bad
   input returns 400.
2. **Cache and lock.** `yield_cache.rs` has its own results, also kept for 5 minutes. The days are part of the
   key. It shares the lock with the PT scans.
3. **Market list and blocks.** `yield_loops.rs` loads the Morpho markets, then the newest block, then the
   blocks from about 7, 30 and 90 days ago.
4. **Yields.** For each token in `yield_tokens.rs`, it reads the value at these four blocks, one call at a
   time, because the free node refuses too many at once. `yields.rs` turns the growth into yearly yields,
   using the real time between the blocks.
5. **Markets of the token.** Loaded 5 at a time. Markets with less than $10,000 to borrow, or where this is
   unknown, are left out. They are not in the `hidden` counts. The others get their average borrow rates of 7,
   30 and 90 days from Morpho.
6. **Describe as a PT.** Each market becomes a `MatchedMarket`, see below. Its yield is the lower one of 7 and
   30 days.
7. **Scan.** `scan_markets` in `scanner.rs` does steps 6 to 10 of `/api/loops`.
8. **Answer.** `loan_value.rs` compares each loop with just holding the token. `yield_server.rs` sorts by
   `loan_adds` and returns the JSON.

### Why a stablecoin is a `MatchedMarket`

The scanner only knows PTs. So `as_matched_market` describes the stablecoin as a PT that pays out itself:

- The expiry is now plus the entered days.
- The payout token is the token itself.
- The payout rate is `1 / growth`, with `growth = (1 + yield)^(days / 365)`. So one token today pays out
  `growth` tokens at the end.

This way both tabs use the same code for quotes, costs, profit and liquidation. That is why names like
`pt_gain` also appear in the code for yield loops.

### The shared lock

Pendle's limit starts again with every full minute, and one scan can need almost all of it. So `ScanLock` in
`cache.rs` does two things, for both kinds of scans together:

- Only one scan runs at a time.
- If the last scan ended in the current minute, the next one waits for the new minute, plus 1 second in case
  Pendle's clock is behind. Failed and cancelled scans count too.

## Files

| File | Job |
| --- | --- |
| `src/main.rs` | Reads the environment variables, sets up logs, starts the server |
| `src/lib.rs` | Lists the modules |
| `src/server.rs` | Routes, input errors, the JSON types, and the built page if `STATIC_DIR` is set |
| `src/cache.rs` | Keeps PT results, and has the lock for all scans |
| `src/scanner.rs` | Runs the whole scan in order |
| `src/matcher.rs` | Joins, filters and sorts. No network. |
| `src/domain.rs` | Our own types, and the numbers of an `Offer` such as its profit |
| `src/clients/mod.rs` | HTTP helpers, the 20-second timeout, `ApiError`, and skipping of bad markets |
| `src/clients/morpho.rs` | Morpho: markets, tokens, prices, oracle prices, states, debt history |
| `src/clients/pendle.rs` | Pendle: markets, tokens, prices, quotes |
| `src/clients/rpc.rs` | Ethereum node: gas price |
| `src/calc/mod.rs` | Lists what `calc` offers to other modules |
| `src/calc/borrow_rate.rs` | Utilization and Morpho's borrow rate |
| `src/calc/entry.rs` | Swap amounts, and the entry cost with its parts |
| `src/calc/gas.rs` | Gas cost in USD |
| `src/calc/position.rs` | Loan size, LTV, drop to liquidation |
| `src/calc/profit.rs` | Debt at expiry, profit, end swap |
| `src/calc/stress.rs` | Break-even borrow rate |
| `src/yield_server.rs` | The route, the input check for the days, and the JSON types of `/api/yield-loops` |
| `src/yield_cache.rs` | Keeps yield results, uses the lock from `cache.rs` |
| `src/yield_loops.rs` | Loads yields and markets, describes them as PTs, and calls the scanner |
| `src/yield_tokens.rs` | The fixed list of tokens |
| `src/yields.rs` | Yield from growth, and the gap to the borrow rate. No network. |
| `src/loan_value.rs` | Just holding, loan adds, half the yield, and days to beat holding. No network. |
| `src/clients/archive.rs` | Ethereum node with old blocks: blocks and token values |
| `src/clients/morpho_averages.rs` | Morpho: average borrow rates of 7, 30 and 90 days |

`main.rs` reads `ETH_RPC_URL`, `LISTEN_ADDR` (default `127.0.0.1:3000`), `STATIC_DIR` and `RUST_LOG`.
`yield_server.rs` reads `ARCHIVE_RPC_URL`.

## Concepts

The formulas are in the [main README](../README.md#how-the-profit-is-calculated).

- **PT:** a Pendle token with a fixed payout on a fixed date, the expiry.
- **Loop:** you buy PT with your own money and a loan. The PT is the collateral.
- **Offer:** one matched market with its numbers for your amount and leverage. In the JSON it is called a
  loop.
- **LTV:** the loan divided by the value of the collateral. Above the market's maximum, you can be liquidated.
- **Oracle price:** what Morpho thinks one PT is worth in the loan token. It decides the liquidation, and can
  differ from the market price.
- **Payout token:** the token you get for the PT at expiry. It may need a swap into the loan token to pay back
  the loan.
- **WAD:** a whole number where 10^18 means 1, or 100%. So `915000000000000000` is 91.5%. Raw oracle prices
  use another scale, see `oracle_price`.

## Rules

- **`calc` has only math.** No network and no clock, so it is easy to test.
- **Parsing is separate from loading.** `parse_*` takes text and `load_*` calls the network. So tests need no
  internet.
- **Missing data is `None`, never 0.** A 0 would look like a real value. It is `null` in the JSON. Exception:
  if the gas is unknown, `profit_per_year`, `break_even_apy` and the profits at other rates are before gas.
- **No profit from incomplete data.** `Offer::profit` is `None` if the drop to liquidation or the entry cost
  is missing, even though it doesn't use them.
- **Unknown offers are kept.** A filter hides only what it knows is bad.
- **One broken market never stops the scan.** The other loops are still useful. A market that can't be read is
  skipped. Exception: if no market in a list can be read, the scan stops, because then the API has probably
  changed.
- **Pendle quotes run one at a time, and so do scans.** Pendle has a rate limit.
- **Addresses are normalized when parsed.** Lowercase, without Pendle's `1-` prefix. Otherwise the same token
  would not match.
- **Node errors hide the URL.** It can have an API key in it.

## Errors

| What fails | Result |
| --- | --- |
| Bad amount or leverage | 400 with a clear message, no scan |
| A whole market list: HTTP error, unexpected JSON, incomplete, or no readable market | Scan stops, 502. Not cached, so the next request tries again. |
| One market in a list | Warning with its ID. The loop is missing from the JSON. |
| One token, price, state, oracle price, quote or debt history | Warning. The values that need it are `null`. |
| The gas price or the ETH price | Warning. `gas` is `null`. |
| One request for Pendle prices (up to 20 tokens) | Warning. Only values that need those prices are `null`. |
| The USDC swap into a loan token | Warning. No loop with that loan token has a profit. |
| Yield loops: the Morpho list or the newest block | Scan stops, 502. Not cached. |
| Yield loops: an old block, a token value or the average rates | Warning. Only the yields, rates and gaps that need it are `null`. Without the yield of 7 or 30 days, the loop has no profit. |
| Yield loops: the state, loan token or price of a market, while checking how much it can lend | Warning. The market is left out. |

Nothing is retried. Warnings go only to the log (stderr), not to the JSON.

## Tests

Tests are in `tests/`, one file per topic, with sample API answers in `tests/fixtures/`. Each test has the
parts Arrange, Act, Assert. Arrange is left out if there is nothing to prepare. HTTP tests use a small local
server. `scanner.rs` and the loading in `yield_loops.rs` have no tests, so check a change there with a real
scan.

```sh
cargo test                # all tests
cargo test --test costs   # only tests/costs.rs
```

## How to change things

**A new column**
1. Put new math in `calc`, and call it from a method on `Offer` in `domain.rs`.
2. If it needs new data, add an `Option` field to `Offer` and fill it in `scanner.rs`.
3. Add the field to `LoopJson` in `server.rs`, and to `tests/server.rs`.
4. Add it to `frontend/src/lib/api.ts`, then show it in `LoopTable.svelte` or `LoopDetails.svelte`.

**A new API call**
1. In `clients/`, add a `Raw...` type, a `parse_*` and a `load_*` function.
2. Test the parsing in `tests/clients.rs`, also with missing and bad values.
3. Call it in `scanner.rs`. Use `load_all` for many requests. On an error, log a warning and keep `None`.

**A new stress test**
1. For another borrow rate, copy `profit_at_double_rate` in `domain.rs`. It uses `profit_at_rate`. For
   anything else, put the math in `calc/stress.rs`.
2. Test it in `tests/costs.rs`, then add the column from step 3 above.

**How to add a token**
1. Check on-chain that the address has the right `symbol()`.
2. If the contract has `convertToAssets`, use the token's own address and `CONVERT_TO_ASSETS`. The base asset
   is the symbol of the token in `asset()`.
3. If not, use the oracle of one of its Morpho markets and `ORACLE_PRICE`. Check what the oracle counts in,
   and that it already existed 90 days ago.
4. Check how long it takes to get out without a swap, on-chain and in the issuer's docs. End `exit_wait` with
   `(checked YYYY-MM-DD)`. A test needs this.
5. Add it to `YIELD_TOKENS` in `yield_tokens.rs`, with the base asset as a comment and all addresses in lower
   case. Also change the array length.
6. If it uses an oracle, also change the test `only_reusd_is_read_from_an_oracle`.
7. Run `cargo test` and a real scan, then add the token to the list in the main README.
