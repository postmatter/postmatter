Browsers: chromium Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/161.0.8219.4 Safari/537.36, firefox Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:162.0) Gecko/20100101 Firefox/162.0, webkit Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15, ios-safari Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1

| Feature | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| overflow_anchor | True | True | True | True |
| content_visibility | True | True | True | True |
| contain_intrinsic_size_auto | True | True | True | True |

## Prepend 50 older, reading mid-list: drift px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 0 | 0 | 0 |
| js-height | 0 | 0 | 0 | 0 |
| js-anchor | 0 | 0 | 0 | 0 |
| reverse | 0 | 0 | 0 | 0 |

## Prepend 50 older at scrollTop 0: drift px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 5343 | 5448 | 5343 | 5343 |
| js-height | 0 | 0 | 0 | 0 |
| js-anchor | 0 | 0 | 0 | 0 |
| reverse | 0 | 0 | 0 | 0 |

## New message while at bottom: gap from bottom px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 0 | 0 | 0 |
| js-height | 0 | 0 | 0 | 0 |
| js-anchor | 0 | 0 | 0 | 0 |
| reverse | 0 | 0 | 0 | 0 |

## New message while scrolled up: drift px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 0 | 0 | 0 |
| js-height | 0 | 0 | 0 | 0 |
| js-anchor | 0 | 0 | 0 | 0 |
| reverse | 0 | 0 | 0 | 0 |

## Row above grows 150 px: drift px, same task

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 0 | 0 | 0 |
| js-height | 150 | 150 | 150 | 150 |
| js-anchor | 150 | 150 | 150 | 150 |
| reverse | 0 | 0 | 0 | 0 |

## Row above grows 150 px: drift px, after 2 frames

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 0 | 0 | 0 |
| js-height | 150 | 150 | 150 | 150 |
| js-anchor | 0 | 0 | 0 | 0 |
| reverse | 0 | 0 | 0 | 0 |

## Scroll up 25 × 300 px (200 rows): worst jump px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 0 | 0 | 0 |
| js-height | 0 | 0 | 0 | 0 |
| js-anchor | 0 | 0 | 0 | 0 |
| reverse | 0 | 0 | 0 | 0 |

## Same, 1,000 rows with content-visibility: worst jump px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 429 | 387 | 387 |
| js-height | 450 | 450 | 387 | 387 |
| js-anchor | 0 | 206 | 347 | 347 |
| reverse | 798 | 0 | 0 | 0 |

## Same, 1,000 rows with content-visibility: summed jumps px

| Strategy | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| native | 0 | 7725 | 7054 | 7054 |
| js-height | 7780 | 7824 | 7155 | 7155 |
| js-anchor | 0 | 559 | 6583 | 6583 |
| reverse | 11676 | 0 | 0 | 0 |

## Render 2,000 rows (native): layout ms / first frame ms / append one ms

| List | chromium | firefox | webkit | ios-safari |
|---|---|---|---|---|
| plain | 36.9 (34.2–46.3) / 40.1 (37.3–49.8) / 1.4 (1.3–1.4) | 26 (23–35) / 26 (23–35) / 10 (8–15) | 65 (63–78) / 66 (64–79) / 3 | 81 (79–84) / 86 (80–112) / 164 (81–1215) |
| content-visibility | 2.7 (2.6–2.8) / 21.7 (17–35.2) / 17.4 (7.6–18.1) | 4 (4–5) / 19 (16–21) / 16 (12–16) | 28 (28–30) / 36 (35–38) / 7 (7–8) | 31 (29–35) / 44 (37–60) / 22 (21–29) |
