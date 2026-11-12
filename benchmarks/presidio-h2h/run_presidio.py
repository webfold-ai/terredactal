#!/usr/bin/env python3
"""Presidio runner for the head-to-head.

    python run_presidio.py --corpus corpus/corpus.jsonl --arm au --out findings.jsonl.gz
    python run_presidio.py --corpus corpus/corpus.jsonl --arm au --first-only

Arms (each is labelled in the results exactly as configured here):

  default   `AnalyzerEngine()` with no arguments: Presidio's shipped configuration. spaCy
            en_core_web_lg for NER, the default recognizer set. The Australian recognizers are
            disabled in that configuration and the phone recognizer does not include the AU region.
  au        `default` plus the four Australian recognizers Presidio ships but leaves disabled
            (AU_ABN, AU_ACN, AU_TFN, AU_MEDICARE) and the phone recognizer's region list extended
            with "AU". This is the strongest stock configuration for this corpus and the primary
            Presidio arm.
  transformers  `au` with Presidio's own shipped transformers configuration (presidio_analyzer/conf/transformers.yaml):
            StanfordAIMI/stanford-deidentifier-base for NER (PER/LOC/ORG/... mapped by that file), run through
            TransformersNlpEngine on CPU torch. The spaCy half of that config names en_core_web_sm, which is not on
            PyPI here, so en_core_web_lg (already installed for the other arms) provides the tokenizer. The model
            must already be in the Hugging Face cache (HF_HOME) and the run is offline (HF_HUB_OFFLINE=1).
  patterns  The `au` recognizer set with the spaCy NER recognizer removed and a blank spaCy
            tokenizer as the NLP engine: pattern recognizers only, no NER model, no lemmatizer
            (so no context-word score boosts). This is the speed-comparable arm.

The analyzer is constructed once. Only `analyzer.analyze(text=..., language="en")` is timed.

Findings are written as Presidio's own redaction step would see them: the analyzer results are
filtered at a score threshold, then passed through the same conflict resolution and adjacent-entity
merge that `AnonymizerEngine.anonymize()` applies before it replaces text. One resolved list is
written per threshold in THRESHOLDS; 0.0 is Presidio's default (no threshold).

No network: tldextract (used by Presidio's e-mail recognizer) is pinned to its bundled suffix
list, and any attempt to open a non-loopback socket is refused and counted.
"""

import argparse
import gzip
import inspect
import json
import os
import socket
import sys
import time

T_PROCESS = time.perf_counter()

THRESHOLDS = [0.0, 0.35, 0.5, 0.85]

# --- no network ---------------------------------------------------------------------------------
NETWORK_ATTEMPTS = []
_real_connect = socket.socket.connect


def _guarded_connect(self, address, *a, **kw):
    host = address[0] if isinstance(address, tuple) else str(address)
    if host not in ("127.0.0.1", "::1", "localhost") and self.family != socket.AF_UNIX:
        NETWORK_ATTEMPTS.append(repr(address))
        raise OSError("network access is disabled in the benchmark")
    return _real_connect(self, address, *a, **kw)


socket.socket.connect = _guarded_connect

import tldextract  # noqa: E402
import tldextract.tldextract as _tld  # noqa: E402

_tld.TLD_EXTRACTOR = tldextract.TLDExtract(suffix_list_urls=(), cache_dir=None)

import spacy  # noqa: E402
from presidio_analyzer import AnalyzerEngine, RecognizerRegistry  # noqa: E402
from presidio_analyzer.nlp_engine import SpacyNlpEngine  # noqa: E402
from presidio_analyzer.predefined_recognizers import (  # noqa: E402
    AuAbnRecognizer,
    AuAcnRecognizer,
    AuMedicareRecognizer,
    AuTfnRecognizer,
    PhoneRecognizer,
)
from presidio_anonymizer import AnonymizerEngine  # noqa: E402
from presidio_anonymizer.entities import RecognizerResult as AnonResult  # noqa: E402

ARM_LABELS = {
    "default": "Presidio, shipped defaults: AnalyzerEngine() (spaCy en_core_web_lg NER + default recognizers)",
    "au": "Presidio, defaults + AU recognizers (AU_ABN, AU_ACN, AU_TFN, AU_MEDICARE) + AU phone region; spaCy en_core_web_lg NER",
    "transformers": "Presidio, defaults + AU recognizers; NER by StanfordAIMI/stanford-deidentifier-base via TransformersNlpEngine (Presidio's transformers.yaml; spaCy en_core_web_lg tokenizer)",
    "patterns": "Presidio pattern recognizers only, no NER model (AU recognizers + AU phone region; blank spaCy tokenizer, SpacyRecognizer removed)",
}


class BlankSpacyNlpEngine(SpacyNlpEngine):
    """A tokenizer-only NLP engine: no tagger, no lemmatizer, no NER."""

    def load(self):
        self.nlp = {"en": spacy.blank("en")}


def add_au(analyzer):
    reg = analyzer.registry
    for rec in (AuAbnRecognizer(), AuAcnRecognizer(), AuTfnRecognizer(), AuMedicareRecognizer()):
        reg.add_recognizer(rec)
    reg.remove_recognizer("PhoneRecognizer")
    reg.add_recognizer(
        PhoneRecognizer(supported_regions=tuple(PhoneRecognizer.DEFAULT_SUPPORTED_REGIONS) + ("AU",))
    )


def build(arm):
    if arm == "default":
        return AnalyzerEngine()
    if arm == "au":
        analyzer = AnalyzerEngine()
        add_au(analyzer)
        return analyzer
    if arm == "transformers":
        import yaml
        from presidio_analyzer.nlp_engine import NlpEngineProvider

        import presidio_analyzer

        conf = os.path.join(os.path.dirname(presidio_analyzer.__file__), "conf", "transformers.yaml")
        with open(conf, encoding="utf-8") as f:
            cfg = yaml.safe_load(f)
        cfg["models"][0]["model_name"]["spacy"] = "en_core_web_lg"
        nlp = NlpEngineProvider(nlp_configuration=cfg).create_engine()
        analyzer = AnalyzerEngine(nlp_engine=nlp, supported_languages=["en"])
        add_au(analyzer)
        return analyzer
    if arm == "patterns":
        nlp = BlankSpacyNlpEngine(models=[{"lang_code": "en", "model_name": "blank"}])
        nlp.load()
        registry = RecognizerRegistry(supported_languages=["en"])
        registry.load_predefined_recognizers(nlp_engine=nlp, languages=["en"])
        registry.remove_recognizer("SpacyRecognizer")
        analyzer = AnalyzerEngine(registry=registry, nlp_engine=nlp, supported_languages=["en"])
        add_au(analyzer)
        return analyzer
    raise SystemExit(f"unknown arm {arm!r}")


def load_corpus(path, limit=None):
    docs = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.strip():
                d = json.loads(line)
                docs.append((d["id"], d["text"]))
                if limit and len(docs) >= limit:
                    break
    return docs


class Resolver:
    """Presidio's own pre-redaction processing, exactly as `AnonymizerEngine.anonymize()` runs it."""

    def __init__(self):
        self.engine = AnonymizerEngine()
        sig = inspect.signature(AnonymizerEngine.anonymize).parameters
        self.strategy = sig["conflict_resolution"].default
        self.merge_spaces = sig["merge_entities_with_spaces"].default

    def __call__(self, text, results, threshold):
        items = [
            AnonResult(entity_type=r.entity_type, start=r.start, end=r.end, score=r.score)
            for r in results
            if r.score >= threshold
        ]
        items.sort(key=lambda x: (x.start, x.end))
        items = self.engine._remove_conflicts_and_get_text_manipulation_data(items, self.strategy)
        if self.merge_spaces:
            items = self.engine._merge_entities_with_spaces_between(text, items)
        items = sorted(items, key=lambda x: (x.start, x.end))
        return [[x.entity_type, x.start, x.end, round(float(x.score), 4)] for x in items]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--arm", required=True, choices=sorted(ARM_LABELS))
    ap.add_argument("--out")
    ap.add_argument("--sweeps", type=int, default=1)
    ap.add_argument("--warmup-docs", type=int, default=50)
    ap.add_argument("--first-only", action="store_true")
    args = ap.parse_args()

    if args.first_only:
        docs = load_corpus(args.corpus, limit=1)
        analyzer = build(args.arm)
        n = len(analyzer.analyze(text=docs[0][1], language="en"))
        print(f"FIRST_RESULT {n}", flush=True)
        return

    docs = load_corpus(args.corpus)
    nbytes = sum(len(t.encode("utf-8")) for _, t in docs)

    t0 = time.perf_counter()
    analyzer = build(args.arm)
    init_s = time.perf_counter() - t0

    for _, text in docs[: args.warmup_docs]:  # untimed warm-up
        analyzer.analyze(text=text, language="en")

    sweep_s = []
    sweep_cpu_s = []
    load_before = os.getloadavg()[0]
    last = None
    for _ in range(args.sweeps):
        results = []
        c = time.process_time()
        t = time.perf_counter()
        for _, text in docs:
            results.append(analyzer.analyze(text=text, language="en"))
        sweep_s.append(time.perf_counter() - t)
        sweep_cpu_s.append(time.process_time() - c)
        last = results

    resolver_info = {}
    if args.out and last is not None:
        resolve = Resolver()
        resolver_info = {
            "conflict_resolution": str(resolve.strategy),
            "merge_entities_with_spaces": bool(resolve.merge_spaces),
        }
        with gzip.GzipFile(args.out, "wb", mtime=0) as gz:
            for (doc_id, text), res in zip(docs, last):
                line = {
                    "id": doc_id,
                    "resolved": {str(t): resolve(text, res, t) for t in THRESHOLDS},
                }
                gz.write((json.dumps(line, separators=(",", ":")) + "\n").encode("utf-8"))

    recognizers = sorted(
        {type(r).__name__ for r in analyzer.registry.get_recognizers(language="en", all_fields=True)}
    )
    nlp = analyzer.nlp_engine.nlp["en"]
    stats = {
        "arm": args.arm,
        "label": ARM_LABELS[args.arm],
        "docs": len(docs),
        "bytes": nbytes,
        "init_s": init_s,
        "import_and_init_s": time.perf_counter() - T_PROCESS - sum(sweep_s),
        "sweep_s": sweep_s,
        "sweep_cpu_s": sweep_cpu_s,
        "loadavg_before": load_before,
        "loadavg_after": os.getloadavg()[0],
        "warmup_docs": args.warmup_docs,
        "thresholds": THRESHOLDS,
        "recognizers": recognizers,
        "spacy_pipeline": nlp.meta.get("name", "blank") if nlp.pipe_names else "blank",
        "spacy_pipeline_version": nlp.meta.get("version", "") if nlp.pipe_names else "",
        "spacy_components": list(nlp.pipe_names),
        "network_attempts": len(NETWORK_ATTEMPTS),
        **resolver_info,
    }
    print("STATS " + json.dumps(stats), flush=True)
    if NETWORK_ATTEMPTS:
        print(f"network attempts refused: {NETWORK_ATTEMPTS}", file=sys.stderr)


if __name__ == "__main__":
    main()
