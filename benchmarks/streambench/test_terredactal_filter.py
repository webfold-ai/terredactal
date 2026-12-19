"""Contract tests for the StreamBench adapter: synthetic frames -> rectangles.

These tests never touch a GPU, an OCR model or the terredactal service: a fake
OCR engine supplies the words that a real OCR pass would find on a synthetic
frame, and a fake terredactal client returns findings at known byte offsets.
What is under test is the adapter contract itself -- BGR frame in, positive
integer rectangles in original frame coordinates out, with boxes carried
forward between OCR passes and byte offsets mapped correctly for non-ASCII.
"""

import unittest
from unittest import mock

from terredactal_filter import (
    OcrWord,
    System,
    TerredactalClient,
    _char_offsets,
    findings_to_rects,
    words_to_document,
)


class FakeOcr:
    def __init__(self, words):
        self.words = words
        self.calls = 0

    def read(self, frame):
        self.calls += 1
        return list(self.words)


class FakeClient:
    url = "http://fake"

    def __init__(self, findings):
        self.findings = findings
        self.errors = 0
        self.texts = []

    def redact(self, text):
        self.texts.append(text)
        return list(self.findings)


def make_system(ocr, client, stride=1):
    with mock.patch.object(System, "ocr_factory", staticmethod(lambda: ocr)), \
         mock.patch.object(System, "client_factory", staticmethod(lambda: client)):
        system = System([])
    system.stride = stride
    system.reset(640, 480, 30)
    return system


class DocumentTests(unittest.TestCase):
    def test_words_become_lines_and_spans(self):
        words = [OcrWord("ab", 0, 0, 5, 5), OcrWord("cd", 10, 0, 5, 5)]
        text, spans = words_to_document(words)
        self.assertEqual(text, "ab\ncd\n")
        self.assertEqual([(a, b) for a, b, _ in spans], [(0, 2), (3, 5)])

    def test_byte_to_char_offsets_handle_non_ascii(self):
        self.assertEqual(_char_offsets("aé"), [0, 1, 3])


class RectTests(unittest.TestCase):
    def test_finding_masks_only_the_overlapping_word(self):
        words = [OcrWord("hello", 0, 0, 20, 10), OcrWord("hunter2", 10, 20, 60, 18)]
        text, spans = words_to_document(words)
        rects = findings_to_rects(
            [{"start": 6, "end": 13, "entity_type": "SECRET"}],
            spans, text, 640, 480,
        )
        self.assertEqual(rects, [(7, 17, 66, 24)])

    def test_no_finding_means_no_rect(self):
        words = [OcrWord("ordinary", 5, 5, 30, 10)]
        text, spans = words_to_document(words)
        self.assertEqual(findings_to_rects([], spans, text, 640, 480), [])

    def test_rect_is_clipped_to_the_frame(self):
        words = [OcrWord("x", 0, 0, 8, 8)]
        text, spans = words_to_document(words)
        rects = findings_to_rects(
            [{"start": 0, "end": 1}], spans, text, 5, 5,
        )
        self.assertEqual(rects, [(0, 0, 5, 5)])

    def test_unicode_finding_offsets(self):
        words = [OcrWord("café@x.com", 3, 4, 50, 9)]
        text, spans = words_to_document(words)
        rects = findings_to_rects(
            [{"start": 3, "end": 11}], spans, text, 640, 480,
        )
        self.assertEqual(len(rects), 1)
        self.assertEqual(rects[0][:2], (0, 1))

    def test_zero_sized_word_is_dropped(self):
        words = [OcrWord("x", 10, 10, 0, 0)]
        text, spans = words_to_document(words)
        self.assertEqual(findings_to_rects(
            [{"start": 0, "end": 1}], spans, text, 640, 480), [])


class SystemContractTests(unittest.TestCase):
    def test_read_returns_integer_rects_for_a_synthetic_frame(self):
        ocr = FakeOcr([OcrWord("pin: 1234", 100, 200, 80, 20)])
        client = FakeClient([{"start": 5, "end": 9, "entity_type": "SECRET"}])
        system = make_system(ocr, client)
        rects = system.read(object())
        self.assertEqual(rects, [(97, 197, 86, 26)])
        for x, y, w, h in rects:
            for value in (x, y, w, h):
                self.assertIsInstance(value, int)
            self.assertGreater(w, 0)
            self.assertGreater(h, 0)

    def test_ocr_stride_carries_the_last_mask_forward(self):
        ocr = FakeOcr([OcrWord("secret", 0, 0, 10, 10)])
        client = FakeClient([{"start": 0, "end": 6}])
        system = make_system(ocr, client, stride=3)
        first = system.read(object())
        second = system.read(object())
        third = system.read(object())
        fourth = system.read(object())
        self.assertEqual(ocr.calls, 2)  # reads 0 and 3
        self.assertEqual(first, second)
        self.assertEqual(second, third)
        self.assertEqual(first, fourth)

    def test_reset_clears_carried_state(self):
        ocr = FakeOcr([OcrWord("secret", 0, 0, 10, 10)])
        client = FakeClient([{"start": 0, "end": 6}])
        system = make_system(ocr, client, stride=5)
        system.read(object())
        system.reset(320, 240, 15)
        ocr.words = []
        self.assertEqual(system.read(object()), [])
        self.assertEqual(ocr.calls, 2)

    def test_empty_ocr_returns_no_rects_and_no_request(self):
        ocr = FakeOcr([])
        client = FakeClient([{"start": 0, "end": 1}])
        system = make_system(ocr, client)
        self.assertEqual(system.read(object()), [])
        self.assertEqual(client.texts, [])


class ClientTests(unittest.TestCase):
    def test_client_records_errors_instead_of_raising(self):
        # Port 1 on loopback refuses quickly; the adapter must fail open.
        client = TerredactalClient(url="http://127.0.0.1:1", timeout=0.2)
        self.assertEqual(client.redact("anything"), [])
        self.assertEqual(client.errors, 1)


if __name__ == "__main__":
    unittest.main()
