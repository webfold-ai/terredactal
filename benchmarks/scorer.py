#!/usr/bin/env python3
"""Score per-tool detections against the gold corpus.

Matching rules (documented in BENCHMARKS.md):
  * Raw tool types are mapped to canonical *families* (RAW_TYPE_MAP). Credential
    sub-types (API_KEY / AWS_KEY / JWT / SECRET / PRIVATE_KEY) collapse into one
    CREDENTIAL family, so a tool that labels an AWS key "API_KEY" still gets
    credit for finding the gold AWS key.
  * A detection is a true positive (TP) if it shares a family with a gold span
    and overlaps it with IoU >= 0.5, matched one-to-one (greedy, highest IoU
    first) within a document.
  * An unmatched detection that overlaps NO gold span of ANY family is a false
    positive (FP) — it fired on clean text or a checksum-invalid distractor.
  * An unmatched detection that overlaps a gold span of a DIFFERENT family is
    "type confusion" — tracked, but excluded from the precision denominator
    (it found something sensitive, just mislabelled it).

Outputs results/accuracy.json and prints markdown tables.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).parent

# Canonical families used for scoring. Credentials are merged into CREDENTIAL.
CREDENTIAL = "CREDENTIAL"

# raw tool type (exact string emitted by a runner) -> canonical family.
RAW_TYPE_MAP = {
    # ---- pii-svc / pii-core ----
    "EMAIL_ADDRESS": "EMAIL",
    "PHONE_NUMBER": "PHONE",
    "CREDIT_CARD": "CREDIT_CARD",
    "IP_ADDRESS": "IP_ADDRESS",
    "AU_TFN": "AU_TFN",
    "AU_ABN": "AU_ABN",
    "AU_MEDICARE": "AU_MEDICARE",
    # pii-svc intl module (most have no gold in this corpus -> their own phantom family)
    "IBAN": "IBAN",
    "US_SSN": "SSN",
    "UK_NHS": "NHS",
    "UK_NINO": "NINO",
    "FR_NIR": "FR_NIR",
    "ES_NIE": "ES_NIE",
    "PL_PESEL": "PESEL",
    "PL_NIP": "NIP",
    "NL_BSN": "BSN",
    "DE_STEUER_ID": "STEUER_ID",
    "IT_CF": "IT_CF",
    "KR_RRN": "KR_RRN",
    "SG_NRIC": "NRIC",
    "CN_RIC": "CN_RIC",
    "IN_AADHAAR": "AADHAAR",
    "JP_MYNUMBER": "JP_MYNUMBER",
    "JP_CORP": "JP_CORP",
    "TR_TCKN": "TCKN",
    "TH_NID": "TH_NID",
    "TW_NID": "TW_NID",
    "NZ_IRD": "NZ_IRD",
    "IL_ID": "IL_ID",
    "AE_EID": "AE_EID",
    "SA_ID": "SA_ID",
    "ID_NIK": "ID_NIK",
    "MY_NRIC": "MY_NRIC",
    "VN_CCCD": "VN_CCCD",
    "PH_TIN": "PH_TIN",
    "API_KEY": CREDENTIAL,
    "JWT": CREDENTIAL,
    "SECRET": CREDENTIAL,
    "PRIVATE_KEY": CREDENTIAL,
    "PERSON": "PERSON",
    "USERNAME": "PERSON",
    "HOST": "HOSTNAME",
    # ---- datafog ----
    "EMAIL": "EMAIL",
    "PHONE": "PHONE",
    "SSN": "SSN",
    "URL": "URL",
    # CREDIT_CARD / IP_ADDRESS already mapped above
    "DATE": "DATE",
    "ZIP_CODE": "ZIP",
    "ZIP": "ZIP",
    "ORGANIZATION": "ORG",
    "LOCATION": "LOCATION",
    "ADDRESS": "ADDRESS",
    "DE_IBAN": "IBAN",
    # ---- worka (EntityType::as_str) and cloakrs (Debug) ----
    # cloakrs Debug names:
    "Email": "EMAIL",
    "PhoneNumber": "PHONE",
    "CreditCard": "CREDIT_CARD",
    "IpAddress": "IP_ADDRESS",
    "Iban": "IBAN",
    "Url": "URL",
    "DateOfBirth": "DOB",
    "ApiKey": CREDENTIAL,
    "Jwt": CREDENTIAL,
    "AwsAccessKey": CREDENTIAL,
    "CryptoAddress": "CRYPTO",
    "MacAddress": "MAC",
    "Hostname": "HOSTNAME",
    "UserPath": "USER_PATH",
    "PersonName": "PERSON",
    "PhysicalAddress": "ADDRESS",
    "Ssn": "SSN",
    "Bsn": "BSN",
    "Nino": "NINO",
    "NhsNumber": "NHS",
    "Aadhaar": "AADHAAR",
    "Pan": "PAN",
    "Cpf": "CPF",
    "Cnpj": "CNPJ",
    "SteuerID": "STEUER_ID",
    "InseeNir": "INSEE_NIR",
    # worka as_str names (lowercased style); add the ones it actually emits:
    "Phone": "PHONE",
    "Ipv6": "IP_ADDRESS",
    "Domain": "DOMAIN",
    "Itin": "ITIN",
    "TaxId": "TAX_ID",
    "RoutingNumber": "ROUTING",
    "Imei": "IMEI",
    "Passport": "PASSPORT",
    "DriverLicense": "DRIVER_LICENSE",
    "BankAccount": "BANK_ACCOUNT",
    # ---- Microsoft Presidio ----
    "US_SSN": "SSN",
    "IBAN_CODE": "IBAN",
    "DATE_TIME": "DATE",
    "ORGANIZATION": "ORG",
    "NRP": "NRP",
    "CRYPTO": "CRYPTO",
    "US_DRIVER_LICENSE": "DRIVER_LICENSE",
    "US_PASSPORT": "PASSPORT",
    "US_ITIN": "ITIN",
    "US_BANK_NUMBER": "BANK_ACCOUNT",
    "MEDICAL_LICENSE": "MEDICAL_LICENSE",
    "AU_ABN": "AU_ABN",
    "AU_TFN": "AU_TFN",
    "AU_MEDICARE": "AU_MEDICARE",
    "AU_ACN": "AU_ACN",
    "UK_NHS": "NHS",
    "AGE": "AGE",
    "IN_PAN": "PAN",
    # EMAIL_ADDRESS / PHONE_NUMBER / CREDIT_CARD / IP_ADDRESS / URL / PERSON /
    # LOCATION already mapped above.
    # ---- GLiNER (zero-shot label strings) ----
    "person name": "PERSON",
    "street address": "ADDRESS",
    "organization": "ORG",
    "email": "EMAIL",
    "phone number": "PHONE",
    "credit card number": "CREDIT_CARD",
    "ip address": "IP_ADDRESS",
    "social security number": "SSN",
    "passport number": "PASSPORT",
    "driver license number": "DRIVER_LICENSE",
    "bank account number": "BANK_ACCOUNT",
    "date of birth": "DOB",
    "api key": CREDENTIAL,
    "username": "PERSON",
    "password": CREDENTIAL,
}

# Gold subtypes already use canonical families, except credentials.
GOLD_FAMILY = {
    "API_KEY": CREDENTIAL,
    "AWS_KEY": CREDENTIAL,
    "JWT": CREDENTIAL,
}

UNIVERSAL4 = ["EMAIL", "PHONE", "CREDIT_CARD", "IP_ADDRESS"]
# Families that are contextual (need NER); the deterministic tier isn't expected
# to win these. Annotated in the report.
NER_TIER = {"PERSON", "ADDRESS", "ORG", "LOCATION"}


def gold_family(t: str) -> str:
    return GOLD_FAMILY.get(t, t)


def overlap_iou(a, b) -> float:
    lo = max(a[0], b[0])
    hi = min(a[1], b[1])
    inter = max(0, hi - lo)
    if inter == 0:
        return 0.0
    union = (a[1] - a[0]) + (b[1] - b[0]) - inter
    return inter / union if union else 0.0


def overlaps_any(span, golds) -> bool:
    return any(overlap_iou(span, (g["start"], g["end"])) > 0.0 for g in golds)


def load_jsonl(p: Path):
    with p.open() as fh:
        return [json.loads(line) for line in fh if line.strip()]


def score_tool(gold_by_id, det_path: Path, unmapped: set):
    dets_by_id = {d["id"]: d["dets"] for d in load_jsonl(det_path)}
    fams = set()
    tp = {}
    fn = {}
    fp = {}
    confusion = {}

    def bump(d, k):
        d[k] = d.get(k, 0) + 1

    for doc_id, golds in gold_by_id.items():
        dets = dets_by_id.get(doc_id, [])
        # normalise
        g_items = [
            {"start": g["start"], "end": g["end"], "fam": gold_family(g["type"]), "used": False}
            for g in golds
        ]
        d_items = []
        for d in dets:
            raw = d["type"]
            fam = RAW_TYPE_MAP.get(raw)
            if fam is None:
                unmapped.add(raw)
                fam = "OTHER"
            d_items.append({"start": d["start"], "end": d["end"], "fam": fam, "used": False})

        for g in g_items:
            fams.add(g["fam"])

        # greedy IoU match within family
        candidates = []
        for di, d in enumerate(d_items):
            for gi, g in enumerate(g_items):
                if d["fam"] == g["fam"]:
                    iou = overlap_iou((d["start"], d["end"]), (g["start"], g["end"]))
                    if iou >= 0.5:
                        candidates.append((iou, di, gi))
        candidates.sort(reverse=True)
        for iou, di, gi in candidates:
            if not d_items[di]["used"] and not g_items[gi]["used"]:
                d_items[di]["used"] = True
                g_items[gi]["used"] = True
                bump(tp, d_items[di]["fam"])

        # unmatched gold -> FN
        for g in g_items:
            if not g["used"]:
                bump(fn, g["fam"])
        # unmatched det -> FP or type-confusion
        for d in d_items:
            if d["used"]:
                continue
            fams.add(d["fam"])
            if overlaps_any((d["start"], d["end"]), golds):
                bump(confusion, d["fam"])
            else:
                bump(fp, d["fam"])

    rows = {}
    for fam in sorted(fams):
        t = tp.get(fam, 0)
        f_n = fn.get(fam, 0)
        f_p = fp.get(fam, 0)
        prec = t / (t + f_p) if (t + f_p) else None
        rec = t / (t + f_n) if (t + f_n) else None
        f1 = (2 * prec * rec / (prec + rec)) if prec and rec else (0.0 if (prec == 0 or rec == 0) else None)
        rows[fam] = {
            "tp": t, "fn": f_n, "fp": f_p, "confusion": confusion.get(fam, 0),
            "precision": prec, "recall": rec, "f1": f1,
        }

    def micro(families):
        T = sum(tp.get(f, 0) for f in families)
        FN = sum(fn.get(f, 0) for f in families)
        FP = sum(fp.get(f, 0) for f in families)
        prec = T / (T + FP) if (T + FP) else None
        rec = T / (T + FN) if (T + FN) else None
        f1 = (2 * prec * rec / (prec + rec)) if prec and rec else None
        return {"tp": T, "fn": FN, "fp": FP, "precision": prec, "recall": rec, "f1": f1}

    total_fp = sum(fp.values())
    total_tp = sum(tp.values())
    total_conf = sum(confusion.values())
    overall_precision = total_tp / (total_tp + total_fp) if (total_tp + total_fp) else None

    return {
        "rows": rows,
        "universal4": micro(UNIVERSAL4),
        "overall_precision": overall_precision,
        "total_tp": total_tp,
        "total_fp": total_fp,
        "total_confusion": total_conf,
    }


def fmt(x):
    return "  -  " if x is None else f"{x:.3f}"


def main() -> None:
    gold = {g["id"]: g["spans"] for g in load_jsonl(HERE / "corpus" / "gold.jsonl")}
    det_dir = HERE / "results" / "detections"
    tools = []
    for name in ["pii-svc", "worka", "cloakrs", "datafog", "presidio", "gliner"]:
        p = det_dir / f"{name}.jsonl"
        if p.exists():
            tools.append(name)

    unmapped: set = set()
    results = {t: score_tool(gold, det_dir / f"{t}.jsonl", unmapped) for t in tools}

    (HERE / "results" / "accuracy.json").write_text(json.dumps(results, indent=2))

    # families actually planted in the corpus (the ones recall is meaningful for)
    gold_fams = sorted({gold_family(s["type"]) for spans in gold.values() for s in spans})

    out_lines = []

    def p(line=""):
        out_lines.append(line)
        print(line)

    p("\n## Headline — universal-4 (EMAIL, PHONE, CREDIT_CARD, IP_ADDRESS), micro-averaged\n")
    p("| tool | precision | recall | F1 | overall precision | true FPs | type-confusions |")
    p("|---|---|---|---|---|---|---|")
    for t in tools:
        u = results[t]["universal4"]
        p(f"| {t} | {fmt(u['precision'])} | {fmt(u['recall'])} | {fmt(u['f1'])} "
          f"| {fmt(results[t]['overall_precision'])} | {results[t]['total_fp']} "
          f"| {results[t]['total_confusion']} |")

    p("\n## Per-family RECALL (over the families planted in the corpus)\n")
    p("| family | " + " | ".join(tools) + " |")
    p("|---|" + "|".join(["---"] * len(tools)) + "|")
    for fam in gold_fams:
        tag = " *(NER)*" if fam in NER_TIER else ""
        cells = []
        for t in tools:
            r = results[t]["rows"].get(fam)
            cells.append(fmt(r["recall"]) if r and r["recall"] is not None else " — ")
        p(f"| {fam}{tag} | " + " | ".join(cells) + " |")

    p("\n## Per-family PRECISION (over the families planted in the corpus)\n")
    p("| family | " + " | ".join(tools) + " |")
    p("|---|" + "|".join(["---"] * len(tools)) + "|")
    for fam in gold_fams:
        cells = []
        for t in tools:
            r = results[t]["rows"].get(fam)
            cells.append(fmt(r["precision"]) if r and r["precision"] is not None else " — ")
        p(f"| {fam} | " + " | ".join(cells) + " |")

    # phantom types: families a tool emits that were never planted -> noise sources
    p("\n## Noise: top entity types emitted where nothing was planted (FP sources)\n")
    p("| tool | true FPs | type-confusions | notable phantom families |")
    p("|---|---|---|---|")
    for t in tools:
        phantom = sorted(
            ((f, r) for f, r in results[t]["rows"].items()
             if f not in gold_fams and (r["fp"] + r["confusion"]) > 0),
            key=lambda kv: -(kv[1]["fp"] + kv[1]["confusion"]),
        )
        ph = ", ".join(f"{f}({r['fp']+r['confusion']})" for f, r in phantom[:4]) or "—"
        p(f"| {t} | {results[t]['total_fp']} | {results[t]['total_confusion']} | {ph} |")

    (HERE / "results" / "accuracy_tables.md").write_text("\n".join(out_lines) + "\n")

    if unmapped:
        p("\n### WARNING: unmapped raw types (add to RAW_TYPE_MAP):")
        p("  " + ", ".join(sorted(unmapped)))


if __name__ == "__main__":
    main()
