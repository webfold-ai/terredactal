"""terredactal as a StreamBench filter: BGR frames in, mask rectangles out.

StreamBench (https://github.com/IgorBlink/StreamBench, no public licence) is
consumed results-only: this file contains none of its code.  It implements the
adapter contract documented in ``docs/setup.md`` of that project::

    class System:
        name                    short filesystem-safe identifier
        __init__(argv)          load the model once
        reset(width, height, fps)
        read(frame)             H x W x 3 BGR uint8 -> [(x, y, w, h), ...]
        close()                 optional

terredactal is a text detector, so the adapter has two stages:

1. OCR the frame into words with pixel boxes (EasyOCR on the local GPU, or a
   pluggable engine -- see ``EasyOcrEngine``).
2. Send one document per OCR pass -- the words joined by newlines -- to
   terredactal's ``POST /redact`` endpoint, map the returned byte spans back to
   the words, and emit the box of every word a finding touches.

The OCR cadence is ``TERREDACTAL_OCR_STRIDE`` reads (default 5): an OCR pass is
expensive relative to terredactal, so boxes are carried forward between passes.
That cadence, the OCR engine, the terredactal endpoint and the detection
configuration are all part of the measured row and are recorded in
``System.metadata``.

Environment:
    TERREDACTAL_URL         default http://127.0.0.1:7780
    TERREDACTAL_TIMEOUT     seconds per request, default 10
    TERREDACTAL_OCR_STRIDE  reads between OCR passes, default 5
    TERREDACTAL_OCR_ENGINE  ``easyocr`` (default) or ``none`` (empty OCR)
"""

import json
import os
import urllib.error
import urllib.request
from dataclasses import dataclass

DEFAULT_URL = "http://127.0.0.1:7780"
DEFAULT_TIMEOUT = 10.0
DEFAULT_STRIDE = 5
MIN_OCR_SCORE = 0.25


@dataclass(frozen=True)
class OcrWord:
    """One OCR token: its text and its axis-aligned pixel box."""

    text: str
    x: int
    y: int
    width: int
    height: int
    score: float = 1.0


def _box(points):
    xs = [float(p[0]) for p in points]
    ys = [float(p[1]) for p in points]
    x, y = int(min(xs)), int(min(ys))
    return x, y, int(max(xs)) - x, int(max(ys)) - y


class EasyOcrEngine:
    """OCR via EasyOCR, loaded lazily so ``--help`` and tests do not pay for it."""

    def __init__(self, gpu=True, min_score=MIN_OCR_SCORE):
        self.gpu = gpu
        self.min_score = min_score
        self._reader = None

    def read(self, frame):
        if self._reader is None:
            import easyocr  # local import: optional dependency

            self._reader = easyocr.Reader(["en"], gpu=self.gpu, verbose=False)
        results = self._reader.readtext(
            frame, canvas_size=1280, mag_ratio=1, paragraph=False
        )
        words = []
        for points, text, score in results:
            if score < self.min_score or not text.strip():
                continue
            x, y, w, h = _box(points)
            if w > 0 and h > 0:
                words.append(OcrWord(text.strip(), x, y, w, h, float(score)))
        return words


class NullOcrEngine:
    """No OCR: the adapter then has nothing to classify (useful as a control)."""

    def read(self, frame):
        return []


class TerredactalClient:
    """Minimal client for terredactal's ``POST /redact``."""

    def __init__(self, url=None, timeout=None):
        self.url = (url or os.environ.get("TERREDACTAL_URL") or DEFAULT_URL).rstrip("/")
        self.timeout = float(
            timeout or os.environ.get("TERREDACTAL_TIMEOUT") or DEFAULT_TIMEOUT
        )
        self.errors = 0

    def redact(self, text):
        body = json.dumps({"text": text}).encode("utf-8")
        request = urllib.request.Request(
            self.url + "/redact",
            data=body,
            headers={"content-type": "application/json"},
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                payload = json.load(response)
        except (urllib.error.URLError, OSError, ValueError):
            # Fail open: a dead detector must not black out the stream.  The
            # error count lands in the run metadata so a broken row is visible.
            self.errors += 1
            return []
        return payload.get("findings", [])

    def health(self):
        try:
            with urllib.request.urlopen(
                self.url + "/healthz", timeout=self.timeout
            ) as response:
                return response.read().decode("utf-8", "replace").strip()
        except (urllib.error.URLError, OSError):
            return None


def _char_offsets(text):
    """Map UTF-8 byte offsets to Python character offsets."""
    out = [0]
    for char in text:
        out.append(out[-1] + len(char.encode("utf-8")))
    return out


def words_to_document(words):
    """Join OCR words into one document and remember each word's span.

    Returns ``(text, spans)`` where ``spans[i] = (char_start, char_end, word)``.
    Each word is its own line so a finding cannot silently run across two
    unrelated screen elements.
    """
    pieces, spans, offset = [], [], 0
    for word in words:
        start = offset
        pieces.append(word.text)
        offset += len(word.text)
        spans.append((start, offset, word))
        pieces.append("\n")
        offset += 1
    return "".join(pieces), spans


def findings_to_rects(findings, spans, text, width, height, pad=3):
    """Turn terredactal byte spans into clipped, padded integer rectangles."""
    if not spans:
        return []
    byte_to_char = _char_offsets(text)
    masked = set()
    for finding in findings:
        start = finding.get("start", 0)
        end = finding.get("end", 0)
        # Byte offset -> character offset (clamp: a finding can end mid-token).
        char_start = _char_at(byte_to_char, start)
        char_end = _char_at(byte_to_char, end)
        for index, (span_start, span_end, _word) in enumerate(spans):
            if span_start < char_end and span_end > char_start:
                masked.add(index)
    rects = []
    for index in sorted(masked):
        word = spans[index][2]
        if word.width <= 0 or word.height <= 0:
            continue
        x0 = max(0, word.x - pad)
        y0 = max(0, word.y - pad)
        x1 = min(width, word.x + word.width + pad)
        y1 = min(height, word.y + word.height + pad)
        if x1 > x0 and y1 > y0:
            rects.append((x0, y0, x1 - x0, y1 - y0))
    return rects


def _char_at(byte_to_char, byte_offset):
    """Largest character index whose byte offset is <= ``byte_offset``."""
    lo, hi = 0, len(byte_to_char) - 1
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if byte_to_char[mid] <= byte_offset:
            lo = mid
        else:
            hi = mid - 1
    return lo


class System:
    """StreamBench adapter for terredactal."""

    name = "terredactal"

    # Overridable in tests (no GPU or HTTP server needed there).
    ocr_factory = staticmethod(lambda: EasyOcrEngine())
    client_factory = staticmethod(lambda: TerredactalClient())

    def __init__(self, argv):
        stride = os.environ.get("TERREDACTAL_OCR_STRIDE")
        self.stride = max(1, int(stride)) if stride else DEFAULT_STRIDE
        engine = os.environ.get("TERREDACTAL_OCR_ENGINE", "easyocr").lower()
        if engine == "none":
            self.ocr = NullOcrEngine()
        else:
            self.ocr = self.ocr_factory()
        self.client = self.client_factory()
        self.width = 0
        self.height = 0
        self.fps = 0
        self.reads = 0
        self.ocr_passes = 0
        self._words = []
        self._rects = []
        self.metadata = {
            "name": "terredactal",
            "filter": "terredactal pii-svc /redact",
            "endpoint": self.client.url,
            "ocr": engine,
            "ocr_stride": self.stride,
            "ocr_min_score": MIN_OCR_SCORE,
            "detection": "terredactal build/runtime defaults (see pii-svc log)",
        }

    def reset(self, width, height, fps):
        self.width, self.height, self.fps = int(width), int(height), int(fps)
        self.reads = 0
        self.ocr_passes = 0
        self._words = []
        self._rects = []

    def read(self, frame):
        if self.reads % self.stride == 0:
            self._words = self.ocr.read(frame)
            self.ocr_passes += 1
            if self._words:
                text, spans = words_to_document(self._words)
                findings = self.client.redact(text)
                self._rects = findings_to_rects(
                    findings, spans, text, self.width, self.height
                )
            else:
                self._rects = []
        self.reads += 1
        return list(self._rects)

    def close(self):
        self.metadata["reads"] = self.reads
        self.metadata["ocr_passes"] = self.ocr_passes
        self.metadata["terredactal_errors"] = getattr(self.client, "errors", 0)
