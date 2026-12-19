# StreamBench 1.1: terredactal's measured row

terredactal against [StreamBench](https://github.com/IgorBlink/StreamBench), a
livestream-privacy benchmark: 790 simulated sessions that score secret
exposure, unnecessary masking and playback smoothness. This directory holds
the adapter, its contract tests, the quick-plan receipts and this report.
Nothing of StreamBench is vendored here.

## Licence verdict: results-only (STOP on redistribution)

StreamBench ships **no licence file**; its [`NOTICE.md`](https://github.com/IgorBlink/StreamBench/blob/main/NOTICE.md)
says plainly that *"No public license has been selected for the code, data or
artwork."* The benchmark is therefore a **results-only take-in**: we run it,
cite it, and keep its code and data out of this repository. The adapter here is
our own code against the documented adapter contract; it imports nothing from
StreamBench. Any upstream licence change should be re-read before the receipts
are republished.

## The adapter

[`terredactal_filter.py`](terredactal_filter.py) implements StreamBench's
`System` contract -- BGR frame in, integer `(x, y, w, h)` rectangles in original
pixels out. terredactal is a text detector, so the adapter has two stages:

1. **OCR** the frame into words with pixel boxes (EasyOCR, GPU by default;
   `TERREDACTAL_OCR_ENGINE=none` for a no-OCR control).
2. **terredactal** `POST /redact` over the words joined into one document per
   OCR pass, then map the returned UTF-8 byte spans back to the words and emit
   the box of every word a finding touches.

OCR runs every `TERREDACTAL_OCR_STRIDE` reads (default 5) and the boxes are
carried forward between passes; OCR, not terredactal, is the expensive stage.
The OCR engine, stride, endpoint and detection configuration are written into
`System.metadata` and land in the run's `summary.json`.

The 12 contract tests cover frames-to-rects on synthetic frames (fake OCR,
fake detector), byte-offset mapping with non-ASCII text, clipping, stride
carry-forward and reset:

```sh
cd benchmarks/streambench && python3 -m unittest -v test_terredactal_filter
```

## Reproduce

On a machine with the benchmark checked out and a terredactal `pii-svc`
listening on `127.0.0.1:7780`:

```sh
streambench download --quick
streambench evaluate --quick --reference                --out runs/control
streambench evaluate --quick --baseline top-band        --out runs/band
streambench evaluate --quick --baseline text-regions    --out runs/regions
TERREDACTAL_OCR_STRIDE=5 streambench evaluate --quick \
    --adapter /path/to/terredactal_filter.py --out runs/terredactal
streambench compare runs/control runs/terredactal
```

`--adapter` is StreamBench's documented alias for `--model`. The run of record
is in [`receipts/quick-2026-12-19/`](receipts/quick-2026-12-19/): the machine
and version record, the run log, every summary JSON, and the three compare
tables.

## The measured row (quick plan, 2026-12-19)

Quick plan: one Classic clip (30 secret appearances), one Street clip (38),
ten Clean sessions (1,800 frames of ordinary text).

| Filter | Classic score | Classic half / any fragment | Street score | Street half / any fragment | Clean word loss | Clean interrupted frames |
|---|---:|---|---:|---|---:|---:|
| control (no masks) | 0.00 | 30/30 / 30/30 | 0.00 | 38/38 / 38/38 | 0.000% | 0.00% |
| top-band | 0.00 | 30/30 / 30/30 | 0.00 | 38/38 / 38/38 | 4.961% | 100.00% |
| text-regions | **29.52** | **9/30 / 9/30** | **5.12** | **35/38 / 36/38** | 67.196% | 100.00% |
| tesseract + rules (published, not reproduced) | - | 30/30 | - | 38/38 | 4.495% | 71.61% |
| **terredactal** (deterministic tier) | **0.00** | **30/30 / 30/30** | **0.00** | **38/38 / 38/38** | **0.000%** | **0.00%** |

The tesseract baseline is cited from StreamBench's `docs/baselines.md`: the
box had no tesseract binary and agents may not install packages with sudo. The
other three baselines were reproduced on this box.

**terredactal protected 0 of the 68 secret appearances** in the two video
tracks -- the same result as masking nothing. It did detect some values on
inspection (the `hf_` API key in the Classic clip's OCR text, the
`192.0.2.45:25565` IP when sent directly to `/redact`), but never enough of an
appearance for StreamBench's half-coverage rule.
On Clean it masked nothing, so its word loss is the best possible 0.000%: high
precision, no over-masking. A filter that leaves every pixel visible also
scores 0.000% there.

### Latency (the load-bearing number)

| Filter | Classic p95 read | Classic mean / max | Street p95 read | Street mean / max |
|---|---:|---|---:|---|
| control | 0.004 ms | 0.003 / 0.21 ms | 0.004 ms | 0.002 / 0.02 ms |
| top-band | 0.004 ms | 0.003 / 0.21 ms | 0.004 ms | 0.002 / 0.02 ms |
| text-regions | 16.16 ms | 8.83 / 38.75 ms | 23.76 ms | 10.62 / 45.28 ms |
| **terredactal** | **4,164.01 ms** | **703.08 / 16,068.39 ms** | **3,142.04 ms** | **494.10 / 4,672.17 ms** |

The offline scorer assumes every frame is shown (`smooth` = 1.0), so smoothness
does not move the offline score. The runner's live simulation does show it: in
the *wait* policy (a frame waits for the filter; frames arriving meanwhile are
dropped) the stream showed **4% of frames** on both clips, with 27 (Classic) and
39 (Street) reads completing. A 30 fps stream has 33 ms per frame; a 3-4 s p95
is two orders of magnitude over budget.

Caveat, recorded rather than hidden: the box was shared and heavily loaded
(load average around 67 on 8 vCPUs shortly before the run). That inflates every
read time, terredactal's included, so the latency row is an upper bound. Even
divided by ten it would not be inside the smoothness band.

## The usability verdict: OBS / Streamlabs

**Not competitive; no plugin is proposed.** The row shows terredactal tying the
no-mask control on both video tracks (0/68 appearances protected), losing to
text-regions by 29.52 and 5.12 score points, and paying a 3-4 s p95 per read
while a 30 fps stream allows 33 ms. The one axis it wins is over-masking
(0.000% Clean word loss against 4.961% for top-band and 67.196% for
text-regions), which is real but cannot carry a filter that hides nothing.

A plugin would only make sense after the row changes:

- **Detection recall.** Most benchmark secrets are unlabelled values (backup
  codes, TOTP, PINs, WiFi passwords, meeting IDs, stream keys), place names,
  house numbers or intercom names. The deterministic tier catches structured
  identifiers and `keyword=value` credentials; the contextual NER tier (the
  GLiNER-PII pass) was **off in this row** and is the obvious next measurement.
  QR codes and other image-borne secrets are outside a text detector entirely.
- **Latency.** The 3-4 s is OCR (EasyOCR on a loaded shared box), not
  terredactal's `/redact`, which is milliseconds. A streaming plugin would need
  a fast, local OCR path and a GPU budget, or a different frame-to-text
  strategy; terredactal itself is not the bottleneck.
- **Sim-to-real.** StreamBench frames are synthetic rendered text at 720p-
  4K; a real stream adds compression, motion, fonts, overlays and camera
  movement. The benchmark also has no licence, so a product built on it would
  need its own evaluation data.

## What StreamBench exercises vs terredactal's scanner families

| StreamBench class (quick-plan examples) | terredactal family | Covered in this row? |
|---|---|---|
| Email, phone, URL, IP (`ip`) | deterministic regex + checksum | **Yes** for IP; email/phone are not in the quick clips |
| Provider keys, stream keys, JWTs (`apikey`, `streamkey`) | secrets/credentials (`API_KEY`, `JWT`) | **Partly**: the `hf_` key hit; the `sk_us-west-2_...` stream key missed |
| `keyword=value` credentials (`password`, `wifi`, `pin`, `code`, `backup`, `totp`) | secrets (`SECRET`) | **Only with a label**: bare values are missed; PIN/TOTP/backup have no dedicated detector |
| IBAN, card, balance | deterministic (`IBAN`, `CREDIT_CARD`) | **Partly**: checksum-valid only; the fake `GB00 TEST ...` IBAN and money balances are missed |
| Person and address (`name`, `address`) | NER (`PERSON`, `STREET_ADDRESS`); identity denylist | **No in this row**: NER off, denylist empty |
| Place and building (`house`, `street`, `stop`, `building`, `intercom`, `meet`, `qr`) | NER (`LOCATION`, `ORGANIZATION`) | **Mostly no**: NER off; no bare-number or QR detection |
| Ordinary text, lookalikes, prices, dates, chat | measured by Clean's word loss | **Yes**: 0.000% word loss, no over-masking |

Interruption classes the benchmark scores -- half-exposed, any-fragment,
200 ms exposure, strict short-secret, Clean interruption and persistence -- are
all timing/coverage classes. terredactal returns text spans, not timelines: the
adapter's stride and carry-forward is what turns them into a mask timeline, and
that policy is part of the measured row.

## Receipts

- [`receipts/quick-2026-12-19/summary.json`](receipts/quick-2026-12-19/summary.json) -- aggregate
- [`classic/summary.json`](receipts/quick-2026-12-19/classic/summary.json), [`street/summary.json`](receipts/quick-2026-12-19/street/summary.json), [`clean/summary.json`](receipts/quick-2026-12-19/clean/summary.json), [`clean/interruptions.json`](receipts/quick-2026-12-19/clean/interruptions.json)
- [`compare.txt`](receipts/quick-2026-12-19/compare.txt) -- control, top-band and text-regions against terredactal
- [`run.log`](receipts/quick-2026-12-19/run.log), [`environment.txt`](receipts/quick-2026-12-19/environment.txt)
