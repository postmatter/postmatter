## Size (first render: all JS and CSS)

| App | JS brotli, KB | CSS brotli, KB | Total brotli, KB | JS gzip, KB | JS raw, KB | Inline script in HTML |
|---|---|---|---|---|---|---|
| No framework | 3.4 | 0.4 | 3.9 | 3.9 | 8.8 | no |
| Preact 11 + signals | 10.6 | 0.4 | 11.1 | 11.7 | 29.5 | no |
| Solid 2 | 16.5 | 0.4 | 16.9 | 18.0 | 44.5 | no |
| Svelte 5 | 18.3 | 0.4 | 18.7 | 20.2 | 51.0 | no |

## Content-Security-Policy and Trusted Types

| App | strict / Chromium | strict / Firefox | strict / WebKit | named / Chromium | named / Firefox | named / WebKit |
|---|---|---|---|---|---|---|
| No framework | renders | renders | renders | renders | renders | renders |
| Preact 11 + signals | renders | renders | renders | renders | renders | renders |
| Solid 2 | blocked (require-trusted-types-for, trusted-types) | blocked (require-trusted-types-for, trusted-types) | blocked (require-trusted-types-for, trusted-types) | renders | renders | renders |
| Svelte 5 | blocked (trusted-types) | blocked (trusted-types) | blocked (trusted-types) | renders | renders | renders |

## Start-up: page start to message list on screen, ms (median)

| App | chromium cold | chromium warm | chromium-4x cold | chromium-4x warm | firefox cold | firefox warm | webkit cold | webkit warm |
|---|---|---|---|---|---|---|---|---|
| No framework | 87 | 16 | 131 | 52 | 214 | 20 | 245 | 21 |
| Preact 11 + signals | 82 | 15 | 144 | 55 | 222 | 24 | 246 | 23 |
| Solid 2 | 92 | 21 | 138 | 54 | 231 | 27 | 262 | 25 |
| Svelte 5 | 86 | 15 | 136 | 55 | 230 | 26 | 244 | 24 |

## Chromium, 4x CPU slowdown, 9 Mbit/s and 150 ms RTT: ms (median)

| App | Cold | Warm |
|---|---|---|
| No framework | 611 | 212 |
| Preact 11 + signals | 638 | 211 |
| Solid 2 | 661 | 214 |
| Svelte 5 | 695 | 210 |

## Interaction, chromium: update ms median / p95; frame ms p95

| Action | No framework | Preact 11 + signals | Solid 2 | Svelte 5 |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 1.28 / 2.34; 21.7 | 1.89 / 3.95; 22.4 | 1.46 / 3.21; 22.1 | 1.49 / 3.38; 21.8 |
| Switch, in memory | 0.31 / 0.80; 22.8 | 0.80 / 1.52; 23.4 | 0.46 / 0.98; 22.2 | 0.56 / 1.40; 23.7 |
| Keystroke | 0.07 / 0.09; 22.4 | 0.15 / 0.24; 22.1 | 0.16 / 0.20; 22.2 | 0.17 / 0.23; 22.1 |
| Live message, open channel | 0.09 / 0.12; 23.2 | 0.54 / 0.78; 21.8 | 0.23 / 0.30; 23.4 | 0.28 / 0.45; 22.3 |
| Live message, other channel | 0.05 / 0.08; 22.7 | 0.35 / 0.42; 21.3 | 0.12 / 0.19; 22.7 | 0.16 / 0.23; 22.1 |
| Optimistic send | 0.15 / 0.25; 23.5 | 0.62 / 0.88; 23.3 | 0.30 / 0.41; 23.2 | 0.33 / 0.43; 22.8 |

## Interaction, chromium-4x: update ms median / p95; frame ms p95

| Action | No framework | Preact 11 + signals | Solid 2 | Svelte 5 |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 4.43 / 7.23; 28.8 | 6.49 / 11.18; 29.2 | 5.07 / 9.59; 32.0 | 5.49 / 9.34; 30.2 |
| Switch, in memory | 1.19 / 1.74; 21.8 | 2.78 / 3.94; 26.2 | 1.85 / 2.78; 26.6 | 2.32 / 3.16; 23.3 |
| Keystroke | 0.03 / 0.80; 20.8 | 0.06 / 0.89; 21.4 | 0.06 / 0.91; 20.8 | 0.08 / 0.95; 21.1 |
| Live message, open channel | 0.05 / 0.88; 21.2 | 0.85 / 1.46; 21.5 | 0.12 / 1.08; 22.1 | 0.45 / 1.11; 21.9 |
| Live message, other channel | 0.02 / 0.56; 21.0 | 0.13 / 1.04; 21.1 | 0.06 / 0.88; 21.4 | 0.07 / 0.96; 21.1 |
| Optimistic send | 0.08 / 0.97; 22.5 | 0.98 / 1.58; 22.3 | 0.71 / 1.18; 23.1 | 0.81 / 1.26; 22.8 |

## Interaction, firefox: update ms median / p95; frame ms p95

| Action | No framework | Preact 11 + signals | Solid 2 | Svelte 5 |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 2.89 / 3.58; 25.0 | 3.02 / 5.09; 24.5 | 3.06 / 3.83; 23.9 | 2.91 / 4.11; 23.6 |
| Switch, in memory | 1.82 / 2.30; 24.4 | 2.85 / 3.51; 23.5 | 2.24 / 2.99; 24.2 | 2.56 / 3.43; 24.1 |
| Keystroke | 0.13 / 0.19; 24.0 | 0.28 / 0.40; 23.6 | 0.28 / 0.38; 23.9 | 0.32 / 0.43; 23.0 |
| Live message, open channel | 0.22 / 0.31; 23.9 | 1.30 / 1.70; 23.3 | 0.52 / 0.77; 23.6 | 0.56 / 0.74; 22.9 |
| Live message, other channel | 0.12 / 0.16; 23.9 | 0.61 / 0.85; 23.2 | 0.34 / 0.47; 23.5 | 0.36 / 0.50; 22.9 |
| Optimistic send | 0.32 / 0.42; 24.1 | 1.57 / 2.26; 24.1 | 0.75 / 1.28; 24.1 | 0.78 / 1.17; 23.6 |

## Interaction, webkit: update ms median / p95; frame ms p95

| Action | No framework | Preact 11 + signals | Solid 2 | Svelte 5 |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 5.02 / 5.83; 17.8 | 5.85 / 7.79; 17.8 | 5.54 / 7.49; 17.7 | 5.97 / 8.21; 17.8 |
| Switch, in memory | 0.88 / 1.92; 18.6 | 1.29 / 3.07; 18.6 | 1.03 / 2.21; 18.5 | 1.25 / 2.52; 18.8 |
| Keystroke | 0.16 / 0.21; 18.1 | 0.28 / 0.34; 18.1 | 0.28 / 0.36; 18.1 | 0.37 / 0.48; 18.2 |
| Live message, open channel | 0.26 / 0.33; 18.1 | 1.09 / 1.28; 18.1 | 0.48 / 0.59; 18.1 | 0.56 / 0.69; 17.9 |
| Live message, other channel | 0.12 / 0.18; 18.0 | 0.46 / 0.57; 17.9 | 0.23 / 0.34; 17.9 | 0.28 / 0.46; 18.0 |
| Optimistic send | 0.39 / 0.47; 18.2 | 1.28 / 1.48; 18.2 | 0.62 / 0.77; 18.3 | 0.70 / 0.81; 18.1 |

## Memory after the full run (Chromium, forced GC)

| App | JS heap, MiB | DOM elements |
|---|---|---|
| No framework | 2.65 | 719 |
| Preact 11 + signals | 3.40 | 719 |
| Solid 2 | 3.37 | 719 |
| Svelte 5 | 3.60 | 719 |
