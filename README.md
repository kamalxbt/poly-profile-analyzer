# PolyLens

Visit [PolyLens](https://kamalxbt.github.io/poly-profile-analyzer/) or open index.html directly in a modern browser. Search by public Polymarket proxy wallet address, profile URL or username. Press / to focus search. Select an exact match or choose from the suggestions. Use Refresh for current public API data. No wallet connection, credentials, server or runtime package installation is required.

## Build

Install Rust stable via rustup, Python 3 and the standalone Tailwind CSS v3.4.17 CLI as tailwindcss on PATH. The TAILWIND environment variable can point to the executable instead. Then run

```sh
rustup target add wasm32-unknown-unknown
cargo test --lib
python3 build.py
```

Edit src/index.html for frontend changes. The source template contains all JS and CSS. The build script compiles src/lib.rs to WebAssembly and inlines the binary, Tailwind utilities and research into both index.html and dist/index.html. Commit both generated files after each build. GitHub Pages serves the root index.html from main. Serve that generated file on a static host or open it in Brave. A host with restrictive CSP must allow the inline app and WASM, plus HTTPS connections to gamma-api.polymarket.com and data-api.polymarket.com.

## Data and methods

The page starts with an empty search field. The PolyLens logo resets the dashboard. Search suggestions and the selected profile show public trader photos, with an initial when the photo is missing or unavailable. Live results are kept in memory. API access, pagination availability, browser memory and rate limits constrain very large histories. The status bar counts records across overlapping feeds. These counts cannot be summed to get unique trades.

- Gamma public-search resolves names. Data API v2 user-stats, user-pnl, activity, positions and trades use public reads. The activity feed supplies the fills. Taker matches use transaction hash, token and side. The standalone trade feed is exported separately. Active, closed and redeemable views are deduplicated by token. The regular trade analysis excludes separate combo feeds.
- Profile rows are [UTC seconds, action, market index, outcome index, shares, price, USDC, taker flag]. Markets are [title, event slug, outcomes, condition ID, event ID]. Positions are [market index, outcome index, status, average price, current size, mark, current value, total P&L, realized P&L, unrealized P&L]. A market index of -1 indicates a wallet action. Analytics matches are [buy row index, sell row index, shares, gross return percent, net cash gain]. Band win and loss arrays contain count, mean and median. Event buckets contain winning, losing, flat and open counts. Ranges include the lower price bound.
- Rust uses FIFO per market and outcome. Partial sales can match multiple purchases. Merges credit the earlier purchase with the net result of the pair. Splits create two lots at half cost. Remaining inventory uses reported value or zero when missing. All attribution is estimated. Results may differ from wallet P&L due to fees, overlapping snapshots, transfers, unresolved balances, feed coverage and update timing.
- Streaks use complete UTC daily changes rounded to cents. Event profits use the precision of position balances and include sub-cent wins. Event grouping uses first purchase, even if multiple fills share that timestamp. Marks and individual fills are different observations.
- news.json contains 31 previously reviewed sources linked to event groups. Click the article date to read the source or use the date-specific external news searches. Those searches send the question and date to Google. Absence of a source is not evidence of no news.
