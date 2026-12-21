# Spike: Safari scroll behaviour for the message list

Date: 2026-12-20 · Status: **provisional** (iOS Safari in the simulator and
Playwright's WebKit on macOS; desktop Safari itself not yet run; scrolling
is programmatic, not touch) · Code and raw data:
[`spikes/safari-scroll/`](../../spikes/safari-scroll/)

## Question

PROCESS §9 asks for "history prepend without scroll jump in stable
Safari". The prior-art report says stable Safari lacks CSS scroll anchoring
(`overflow-anchor`, from caniuse, snippet-level) and that prepend anchoring
therefore needs a small JavaScript fallback. This spike checks that claim and
compares ways of keeping the message list still when older history is
prepended, when a new message arrives, and when a row above the reader
changes height (an image or a preview loading).

## Answer

- **The report's claim is out of date.** Safari 27.2 (iOS, in the
  simulator) and WebKit 27.2 support `overflow-anchor` and anchor exactly as
  Chromium 161 and Firefox 162 do: prepending 50 older messages while
  reading mid-list moved the visible row by 0 px in every engine.
- **No engine anchors at the very top.** Scroll anchoring does not apply when
  the list is scrolled to `scrollTop` 0, which is exactly where "load older"
  usually fires. Prepending there pushed the visible row down by 5,343 px
  (all 50 rows) in every engine, Safari included. So a fallback is needed
  anyway, for every browser, not because of Safari.
- **Three approaches handle every case in every engine** (0 px in all the
  basic scenarios): restoring `scrollTop` by the height added (`js-height`),
  keeping a visible row's offset with a `ResizeObserver` (`js-anchor`), and a
  `flex-direction: column-reverse` list in which the newest message comes
  first in the DOM (`reverse`). `js-height` alone does not cover a row above
  growing (150 px jump); `js-anchor` corrects it before the next frame;
  `reverse` and native anchoring never move.
- **`content-visibility: auto` on rows makes scrolling jump**, by 200 to
  800 px at a time. No approach was free of jumps in all engines: only
  `native` and `js-anchor` in Chromium and `reverse` in Firefox, WebKit
  and iOS Safari stayed still. It made
  the first layout of 2,000 rows 2 to 14 times faster, but a bounded window
  (the web spike's 100 rows) does not need it. Leave it out.
- **Rendering 2,000 rows** took 26 to 81 ms to first layout without
  `content-visibility`; iOS Safari in the simulator was slowest, and one of
  its runs took 1.2 s to append one row at the bottom of the 2,000. With a
  bounded window this does not arise.

## The decision this feeds (not made here)

ADR 8 (web client) and the message list in the walking skeleton. Leaning,
for the ADR to confirm or reject:

- a bounded window of messages, as the web spike measured, without
  virtualisation and without `content-visibility`;
- native `overflow-anchor` left on, plus a `scrollTop` correction when
  older messages are prepended at the top (the `js-height` code is six
  lines), plus a `ResizeObserver` correction for rows that change height
  above the reader if native anchoring turns out not to cover them on real
  devices;
- `column-reverse` as the fallback if touch testing shows problems: it
  needed no script in any scenario, but it inverts the DOM order, which
  screen readers and keyboard navigation follow, so it needs an
  accessibility check before it is chosen.

## Recommendations

1. **Correct the report's statement** in the ADR that cites it: Safari has
   scroll anchoring now; the fallback is needed for the top-of-list case in
   all engines.
2. **Run desktop Safari** with this harness (`node run.mjs --targets
   safari`); it needs "Allow remote automation" in Safari's Developer
   settings, which was not enabled on this machine.
3. **Test on a real iPhone with touch scrolling** before M3: momentum
   scrolling while a prepend lands is the case that has historically
   jumped on iOS, and programmatic scrolling does not exercise it.
4. **Keep the scenarios as a CI test** for the message list in all three
   engines (Playwright), with 0 px as the pass mark.

## Method

- **Page:** one scroll container, 340 × 480 px, of chat rows (author and
  one to four lines of text, about 44 px), served from a local server under
  a strict Content-Security-Policy.
- **Strategies:** `native` (`overflow-anchor: auto`, no script);
  `js-height` (anchoring off; after a prepend, add the change in
  `scrollHeight` to `scrollTop`); `js-anchor` (anchoring off; remember the
  row in the middle of the view and its offset on every scroll, restore
  that offset after a prepend and from a `ResizeObserver` on every row);
  `reverse` (`flex-direction: column-reverse`, newest row first in the DOM,
  so the bottom is `scrollTop` 0).
- **Scenarios**, 200 rows unless noted. The drift is how far the row in the
  middle of the view moved on screen, read in the same task and again
  after two animation frames:
  - prepend 50 older rows while scrolled to the middle;
  - prepend 50 older rows while scrolled to the top;
  - five new messages while at the bottom (pass: still at the bottom);
  - one new message while scrolled to the middle;
  - a row ten rows above the middle grows by 150 px;
  - scroll up from the bottom in 25 steps of 300 px, checking that every
    step moves the content by exactly 300 px; with and without
    `content-visibility: auto` and `contain-intrinsic-size: auto 44px` on
    rows (1,000 rows in that case);
  - time to lay out 2,000 rows and scroll to the bottom, then to append one
    more.
- **Runs:** three repetitions of everything per browser. Every basic
  scenario gave the same result in all three; timing ranges are given
  where they differ.
- **Browsers:** Playwright 1.66.1 with Chromium 161.0.8219.4, Firefox
  162.0.1 and WebKit 27.2 (headless, 420 × 700 viewport); Safari 27.2 on
  iOS 27.2 in a dedicated iPhone 17 simulator created and deleted by the run
  (402 × 714 viewport, 3x pixel ratio). Apple M4, macOS 27.2.1.

## Results

All four engines report support for `overflow-anchor`,
`content-visibility` and `contain-intrinsic-size: auto`.

Drift of the visible row, px (0 is correct), identical in every repetition:

| Scenario | Strategy | Chromium | Firefox | WebKit | iOS Safari |
|---|---|---|---|---|---|
| Prepend 50, mid-list | all four | 0 | 0 | 0 | 0 |
| Prepend 50, at top | native | 5,343 | 5,448 | 5,343 | 5,343 |
| Prepend 50, at top | js-height, js-anchor, reverse | 0 | 0 | 0 | 0 |
| New messages, at bottom: distance from bottom | all four | 0 | 0 | 0 | 0 |
| New message, scrolled up | all four | 0 | 0 | 0 | 0 |
| Row above grows 150 px, same task | native, reverse | 0 | 0 | 0 | 0 |
| Row above grows 150 px, same task | js-height, js-anchor | 150 | 150 | 150 | 150 |
| Row above grows 150 px, after 2 frames | native, js-anchor, reverse | 0 | 0 | 0 | 0 |
| Row above grows 150 px, after 2 frames | js-height | 150 | 150 | 150 | 150 |
| Scroll up 25 × 300 px: worst error | all four | 0 | 0 | 0 | 0 |

`js-anchor`'s correction runs in the `ResizeObserver` callback, which
browsers run before painting, so the 150 px in the same task is not shown.

Scrolling up with `content-visibility: auto` on 1,000 rows, worst error in
one 300 px step, px (sum over 25 steps in brackets):

| Strategy | Chromium | Firefox | WebKit | iOS Safari |
|---|---|---|---|---|
| native | 0 (0) | 429 (7,725) | 387 (7,054) | 387 (7,054) |
| js-height | 450 (7,780) | 450 (7,824) | 387 (7,155) | 387 (7,155) |
| js-anchor | 0 (0) | 206 (559) | 347 (6,583) | 347 (6,583) |
| reverse | 798 (11,676) | 0 (0) | 0 (0) | 0 (0) |

Rendering 2,000 rows, native strategy, ms (median of three; range in
brackets):

| List | Measure | Chromium | Firefox | WebKit | iOS Safari |
|---|---|---|---|---|---|
| plain | first layout | 37 (34–46) | 26 (23–35) | 65 (63–78) | 81 (79–84) |
| plain | first frame | 40 (37–50) | 26 (23–35) | 66 (64–79) | 86 (80–112) |
| plain | append one, to next frame | 1.4 (1.3–1.4) | 10 (8–15) | 3 | 164 (81–1,215) |
| content-visibility | first layout | 2.7 (2.6–2.8) | 4 (4–5) | 28 (28–30) | 31 (29–35) |
| content-visibility | first frame | 22 (17–35) | 19 (16–21) | 36 (35–38) | 44 (37–60) |
| content-visibility | append one, to next frame | 17 (7.6–18) | 16 (12–16) | 7 (7–8) | 22 (21–29) |

The iOS simulator runs WebKit on the Mac's CPU, so its timings say nothing
about a phone; only its behaviour (the drift results) carries over.

## Not covered

- Desktop Safari (blocked on a Safari setting, see above).
- A real iPhone; touch and momentum scrolling; rubber-banding at the top
  while a prepend lands.
- Images and link previews loading above the reader (approximated by the
  150 px growth).
- Screen readers and keyboard order with `column-reverse`.
- P-ALL-3 (no dropped frames while scrolling): frame timing during real
  scrolling was not measured.
