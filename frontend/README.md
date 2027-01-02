# Loopscope frontend

One page. You enter an amount and a leverage, and it shows the loops that the backend found, with their
profit, costs and risk. It is plain Svelte 5 with Vite and TypeScript. There is no SvelteKit, because there is
only one page, and no UI library.

## Components

An arrow means "uses".

```mermaid
flowchart TD
    main[main.ts] --> App
    App --> ScanForm
    App --> LoadingRows
    App --> Highlights
    App --> Filters
    App --> LoopTable
    LoopTable --> LoopDetails
    App --> api[lib/api.ts]
    api -->|/api/loops| backend([Backend])
```

Left out to keep it small: `App` and all components except `LoadingRows` also use the plain functions in
`lib/`. There, `color.ts` uses `costs.ts`, and `costs.ts` uses `format.ts`.

## What happens when you press Scan

1. **Check.** The browser wants a number in both fields. `ScanForm` checks nothing else. The backend refuses
   an amount of 0 or less, or a leverage below 1.
2. **Reset.** `ScanForm` calls `onscan`, which is `scan()` in `App.svelte`. It removes the old result and
   error, and sets the filter back to "All".
3. **Loading.** The button is disabled. The page shows a seconds counter and gray placeholder rows.
4. **API call.** `loadLoops` in `lib/api.ts` calls `GET /api/loops?amount=1000&leverage=5`. It has no timeout
   and no cancel.
5. **Result.** `App` stores the JSON and shows the highlights, the filters and the table. The order of the
   loops comes from the backend.
6. **Error.** Without a result, the page shows one message. Nothing is retried.

| What fails | Message |
| --- | --- |
| No answer, or the answer is not JSON | "Can't reach the server. Check that the backend is running." |
| The backend sends an error text | That text, with a capital first letter |
| The backend sends an error without a text | "The scan failed. Please try again." |

## Where the state lives

| State | Owner | How others get it |
| --- | --- | --- |
| Scan: `result`, `error`, `startedAt` | `App` | Props. `ScanForm` starts a scan with `onscan`. |
| `filter` | `App` | `Filters` gets `selected` and calls `onselect`. `LoopTable` gets only the filtered loops. |
| Open row: `openId` | `LoopTable` | Nobody else needs it. Only one row can be open. |
| Typed amount and leverage | `ScanForm` | Sent with `onscan`. Results use `result.amount` and `result.leverage`, because the fields can change later. |

Data goes down as props and comes back through callbacks. There are no stores. The open row is forgotten when
the table disappears: on a new scan, or when a filter has no loops.

## Files

| File | Job |
| --- | --- |
| `index.html` | The empty page that loads `main.ts` |
| `src/main.ts` | Starts `App` and loads `app.css` |
| `src/App.svelte` | Owns the scan and the filter, and puts the page together |
| `src/app.css` | Color variables, base styles, the status dots |
| `src/components/ScanForm.svelte` | The two fields, the button, and a preview of the loan and the PT |
| `src/components/LoadingRows.svelte` | Placeholder rows during a scan |
| `src/components/Highlights.svelte` | Best profit, best return, and how many loops pass. Ignores the filter. |
| `src/components/Filters.svelte` | Filter buttons with counts, and what the chosen status means |
| `src/components/LoopTable.svelte` | The table, why a loop is risky, and the open row |
| `src/components/LoopDetails.svelte` | Costs, rates and risk of the open loop |
| `src/lib/api.ts` | The types of the JSON, the API call, the link to Morpho |
| `src/lib/color.ts` | The status rules, the reason for "risky", and the filter |
| `src/lib/costs.ts` | Which profit to show, the return, the list of costs, and the note when there is no gas |
| `src/lib/format.ts` | Turns numbers, dates and names into text |
| `public/favicon.svg` | The icon in the browser tab and the header |
| `tests/` | One test file each for `color.ts`, `costs.ts` and `format.ts` |
| `vite.config.ts` | Svelte plugin, the `/api` proxy, Vite devtools in development |
| `svelte.config.js` | Empty, the defaults are enough |
| `tsconfig*.json` | TypeScript settings: one file for the page and tests, one for `vite.config.ts` |

## Concepts

The formulas are in the [main README](../README.md#how-the-profit-is-calculated).

- **Status:** the code uses color names, the page uses words.
  - **Passes** (`green`): no loss if the borrow rate doubles, and a drop to liquidation of 5% or more.
  - **Risky** (`yellow`): a profit now, but it fails at least one of these two checks. The row says which.
  - **Loses** (`red`): the profit is 0 or less, even if a check is unknown.
  - **Unknown** (`gray`): the profit is `null`, or there is a profit but one of the two checks is `null`.
- **Profit before and after gas:** `profit` is before gas, `profit_after_gas` is after. The page shows the one
  after gas. If the gas is unknown, it shows the one before gas and says so.
- **Missing values:** `null` in the JSON means that there is no value. At 1x this is normal for the gas and the
  break-even rate, because there is no loan. The page then says that there is no loop and no gas estimate.

## Rules

- **The backend is the only source of the profit.** Two places with the same formula could disagree. The page
  does only small math: the return (profit / amount), minus signs for costs, and the preview in `ScanForm`.
- **`null` is shown as "-", never as 0.** A 0 would look like a real value.
- **An unknown check never passes.** Green must mean that both checks were really made.
- **Formatting and status rules are plain functions in `lib/`.** So they can be tested without a browser.
- **Old results disappear when a new scan starts.** Otherwise they could be mistaken for the new inputs.
- **Colors are CSS variables in `app.css`.** So you change a color in one place. Exception: `favicon.svg`.
- **Color should not be the only sign of a status.** Not everyone can see the difference. Filters have words,
  risky rows show the reason, and every row has a hidden text for screen readers.
  Exception: a gray row with a known profit does not say which check is missing. The current backend should
  never send one.

## Development

You need Node.js 24 and a running backend, see the [main README](../README.md#development).

```sh
npm ci
npm run dev   # http://localhost:5173
```

The page always calls `/api` on its own address. In development, Vite passes these calls to the backend at
`http://127.0.0.1:3000`. In Docker there is no Vite server: the image has the built files, and the backend
serves them next to the API.

## Tests and checks

```sh
npm run check                      # types, also in the tests
npm test                           # all tests
npm test -- tests/color.test.ts    # one file
npm run build                      # writes dist/
```

GitHub runs the check, the tests and the build. Tested: the status rules, the filter, the list of costs and
the formatting. Not tested: the components, `scan()` and everything in `api.ts`. Check changes there in the
browser, also at phone width.