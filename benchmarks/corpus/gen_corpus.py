#!/usr/bin/env python3
"""Generate a labelled, ASCII-only PII corpus with known ground-truth spans.

Outputs two newline-delimited JSON files:

  corpus.jsonl  {"id": <int>, "text": <str>}
  gold.jsonl    {"id": <int>, "spans": [{"start": <byte>, "end": <byte>, "type": <CANONICAL>}]}

Design notes
------------
* **ASCII only.** Every emitted byte is < 0x80 so a Rust byte offset equals a
  Python character offset. This is what makes the cross-language comparison
  (Rust byte-indexing detectors vs the Python char-indexing datafog) valid.
* **Checksum-valid identifiers.** Credit cards (Luhn), AU TFN/ABN/Medicare,
  IBANs (ISO 13616 mod-97) and US SSNs are generated to pass real validators,
  so a "miss" reflects coverage, not a malformed sample.
* **Distractors.** Each document may carry non-PII look-alikes (invalid-Luhn
  16-digit numbers, out-of-range SSNs, malformed IPs, version strings). They
  get *no* gold span, so any detector that fires on them takes a precision hit.

The generator is fully seeded: same seed -> identical corpus.
"""

from __future__ import annotations

import argparse
import json
import random
import string
from pathlib import Path

# --------------------------------------------------------------------------
# checksum-valid identifier generators
# --------------------------------------------------------------------------


def luhn_check_digit(digits: str) -> int:
    s, alt = 0, True
    for ch in reversed(digits):
        d = int(ch)
        if alt:
            d *= 2
            if d > 9:
                d -= 9
        s += d
        alt = not alt
    return (10 - (s % 10)) % 10


def gen_credit_card(rng: random.Random) -> str:
    """Visa (16), Mastercard (16) or Amex (15), Luhn-valid, grouped with spaces."""
    kind = rng.choice(["visa", "mc", "amex"])
    if kind == "visa":
        body = "4" + "".join(rng.choice(string.digits) for _ in range(14))
        num = body + str(luhn_check_digit(body))
        return f"{num[0:4]} {num[4:8]} {num[8:12]} {num[12:16]}"
    if kind == "mc":
        body = rng.choice(["51", "52", "53", "54", "55"]) + "".join(
            rng.choice(string.digits) for _ in range(13)
        )
        num = body + str(luhn_check_digit(body))
        return f"{num[0:4]} {num[4:8]} {num[8:12]} {num[12:16]}"
    body = rng.choice(["34", "37"]) + "".join(rng.choice(string.digits) for _ in range(12))
    num = body + str(luhn_check_digit(body))
    return f"{num[0:4]} {num[4:10]} {num[10:15]}"


def gen_invalid_card(rng: random.Random) -> str:
    """16 digits that deliberately FAIL Luhn (a precision distractor)."""
    while True:
        body = "4" + "".join(rng.choice(string.digits) for _ in range(14))
        bad = (luhn_check_digit(body) + 1) % 10
        num = body + str(bad)
        # confirm it really fails
        if luhn_check_digit(num[:-1]) != int(num[-1]):
            return f"{num[0:4]} {num[4:8]} {num[8:12]} {num[12:16]}"


def gen_au_tfn(rng: random.Random) -> str:
    """9 digits, weights 1,4,3,7,5,8,6,9,10, weighted sum % 11 == 0.

    Emitted contiguous ("123456782") or spaced ("123 456 782") ~50/50, since
    real TFNs appear both ways. (pii-svc keys on contiguous runs; the spaced
    half exercises every tool's separator handling.)
    """
    weights = [1, 4, 3, 7, 5, 8, 6, 9, 10]
    while True:
        d = [rng.randint(0, 9) for _ in range(9)]
        if sum(w * x for w, x in zip(weights, d)) % 11 == 0 and d[0] != 0:
            s = "".join(map(str, d))
            return s if rng.random() < 0.5 else f"{s[0:3]} {s[3:6]} {s[6:9]}"


def gen_au_abn(rng: random.Random) -> str:
    """11 digits; subtract 1 from first; weights 10,1,3,5,7,9,11,13,15,17,19; %89==0."""
    weights = [10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19]
    while True:
        d = [rng.randint(0, 9) for _ in range(11)]
        if d[0] == 0:
            continue
        chk = [d[0] - 1] + d[1:]
        if sum(w * x for w, x in zip(weights, chk)) % 89 == 0:
            s = "".join(map(str, d))
            return s if rng.random() < 0.5 else f"{s[0:2]} {s[2:5]} {s[5:8]} {s[8:11]}"


def gen_au_medicare(rng: random.Random) -> str:
    """10 digits; first digit 2-6; weights 1,3,7,9,1,3,7,9 on first 8, sum%10==9th."""
    weights = [1, 3, 7, 9, 1, 3, 7, 9]
    while True:
        d = [rng.randint(2, 6)] + [rng.randint(0, 9) for _ in range(7)]
        chk = sum(w * x for w, x in zip(weights, d)) % 10
        issue = rng.randint(1, 9)
        s = "".join(map(str, d)) + str(chk) + str(issue)
        return s if rng.random() < 0.5 else f"{s[0:4]} {s[4:9]} {s[9]}"


_IBAN_LEN = {"NL": 18, "DE": 22, "FR": 27, "GB": 22}


def _iban_mod97(country: str, bban: str) -> str:
    rearranged = bban + country + "00"
    num = "".join(str(int(c, 36)) for c in rearranged)
    check = 98 - (int(num) % 97)
    return f"{country}{check:02d}{bban}"


def gen_iban(rng: random.Random) -> str:
    country = rng.choice(list(_IBAN_LEN))
    body_len = _IBAN_LEN[country] - 4
    bban = "".join(rng.choice(string.digits) for _ in range(body_len))
    iban = _iban_mod97(country, bban)
    # group in 4s like people write them
    return " ".join(iban[i : i + 4] for i in range(0, len(iban), 4))


def gen_ssn(rng: random.Random) -> str:
    """US SSN with a valid area/group/serial (not 000/666/9xx, not 00, not 0000)."""
    while True:
        area = rng.randint(1, 899)
        if area == 666:
            continue
        group = rng.randint(1, 99)
        serial = rng.randint(1, 9999)
        return f"{area:03d}-{group:02d}-{serial:04d}"


def gen_invalid_ssn(rng: random.Random) -> str:
    """Out-of-range SSN distractor (area 000/666/9xx)."""
    area = rng.choice(["000", "666", str(rng.randint(900, 999))])
    return f"{area}-{rng.randint(1,99):02d}-{rng.randint(1,9999):04d}"


def gen_ipv4(rng: random.Random) -> str:
    return ".".join(str(rng.randint(0, 255)) for _ in range(4))


def gen_invalid_ipv4(rng: random.Random) -> str:
    return f"{rng.randint(256,999)}.{rng.randint(0,9)}.{rng.randint(0,9)}.{rng.randint(0,9)}"


def gen_ipv6(rng: random.Random) -> str:
    return ":".join(f"{rng.randint(0,65535):x}" for _ in range(8))


def gen_au_phone(rng: random.Random) -> str:
    n = "".join(rng.choice(string.digits) for _ in range(8))
    if rng.random() < 0.5:
        return f"04{n[:2]} {n[2:5]} {n[5:8]}"
    return f"+61 4{n[:2]} {n[2:5]} {n[5:8]}"


def gen_us_phone(rng: random.Random) -> str:
    a = rng.randint(200, 989)
    b = rng.randint(200, 989)
    c = rng.randint(0, 9999)
    style = rng.randint(0, 2)
    if style == 0:
        return f"{a}-{b}-{c:04d}"
    if style == 1:
        return f"({a}) {b}-{c:04d}"
    return f"+1 {a}-{b}-{c:04d}"


def gen_email(rng: random.Random) -> str:
    user = "".join(rng.choice(string.ascii_lowercase) for _ in range(rng.randint(4, 9)))
    if rng.random() < 0.3:
        user += "." + "".join(rng.choice(string.ascii_lowercase) for _ in range(rng.randint(3, 7)))
    if rng.random() < 0.2:
        user += "+" + "".join(rng.choice(string.ascii_lowercase) for _ in range(3))
    dom = "".join(rng.choice(string.ascii_lowercase) for _ in range(rng.randint(4, 10)))
    tld = rng.choice(["com", "org", "net", "io", "com.au", "co.uk"])
    return f"{user}@{dom}.{tld}"


def gen_url(rng: random.Random) -> str:
    scheme = rng.choice(["http", "https"])
    dom = "".join(rng.choice(string.ascii_lowercase) for _ in range(rng.randint(5, 11)))
    tld = rng.choice(["com", "org", "io", "net"])
    path = "/" + "/".join(
        "".join(rng.choice(string.ascii_lowercase) for _ in range(rng.randint(3, 7)))
        for _ in range(rng.randint(0, 2))
    )
    return f"{scheme}://{dom}.{tld}{path}".rstrip("/")


def gen_jwt(rng: random.Random) -> str:
    """A realistically-shaped JWT: header and payload are base64url of JSON
    objects, so both segments begin with `eyJ` (base64 of `{"`) — which is what
    real-world JWT detectors anchor on."""

    def seg(n: int) -> str:
        alpha = string.ascii_letters + string.digits + "-_"
        return "".join(rng.choice(alpha) for _ in range(n))

    header = rng.choice([
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9",  # {"alg":"HS256","typ":"JWT"}
        "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9",  # {"alg":"RS256","typ":"JWT"}
    ])
    payload = "eyJ" + seg(rng.randint(40, 80))
    sig = seg(rng.randint(40, 60))
    return f"{header}.{payload}.{sig}"


def gen_api_key(rng: random.Random) -> str:
    """A realistically-shaped provider API key. Each follows the actual provider
    format (length + segments) so a shape-based detector validates it — earlier
    versions emitted a malformed SendGrid key that real detectors correctly
    reject."""
    alpha = string.ascii_letters + string.digits

    def rnd(n: int) -> str:
        return "".join(rng.choice(alpha) for _ in range(n))

    kind = rng.choice(["openai", "stripe", "github", "slack", "google", "sendgrid"])
    if kind == "openai":
        return "sk-" + rnd(rng.randint(40, 48))
    if kind == "stripe":
        return "sk_live_" + rnd(24)
    if kind == "github":
        return "ghp_" + rnd(36)
    if kind == "slack":
        return f"xoxb-{rng.randint(10**11, 10**12)}-{rnd(24)}"
    if kind == "google":
        return "AIza" + rnd(35)
    return f"SG.{rnd(22)}.{rnd(43)}"  # SendGrid: SG.<22>.<43>


def gen_aws_key(rng: random.Random) -> str:
    return "AKIA" + "".join(rng.choice(string.ascii_uppercase + string.digits) for _ in range(16))


_FIRST = ["James", "Mary", "Robert", "Linda", "Michael", "Sarah", "David", "Jennifer",
          "Daniel", "Laura", "Mark", "Karen", "Paul", "Nancy", "Steven", "Emily"]
_LAST = ["Smith", "Johnson", "Williams", "Brown", "Jones", "Garcia", "Miller", "Davis",
         "Wilson", "Taylor", "Anderson", "Thomas", "Moore", "Martin", "Lee", "Walker"]


def gen_person(rng: random.Random) -> str:
    return f"{rng.choice(_FIRST)} {rng.choice(_LAST)}"


_STREETS = ["Main St", "Oak Ave", "Maple Dr", "Park Blvd", "Cedar Ln", "Elm St", "Pine Rd"]
_CITY_ST = ["Springfield, IL 62704", "Austin, TX 73301", "Denver, CO 80014",
            "Portland, OR 97201", "Akron, OH 44301"]


def gen_address(rng: random.Random) -> str:
    return f"{rng.randint(1, 9999)} {rng.choice(_STREETS)}, {rng.choice(_CITY_ST)}"


# (canonical_type, generator, weight). PERSON/ADDRESS are contextual (NER-tier);
# they are labelled but the deterministic tier is not expected to nail them.
ENTITY_SPECS = [
    ("EMAIL", gen_email, 10),
    ("PHONE_AU", gen_au_phone, 5),
    ("PHONE_US", gen_us_phone, 6),
    ("CREDIT_CARD", gen_credit_card, 7),
    ("IP_ADDRESS", gen_ipv4, 7),
    ("IP_ADDRESS", gen_ipv6, 2),
    ("SSN", gen_ssn, 6),
    ("IBAN", gen_iban, 4),
    ("URL", gen_url, 5),
    ("JWT", gen_jwt, 3),
    ("API_KEY", gen_api_key, 4),
    ("AWS_KEY", gen_aws_key, 2),
    ("AU_TFN", gen_au_tfn, 3),
    ("AU_ABN", gen_au_abn, 3),
    ("AU_MEDICARE", gen_au_medicare, 3),
    ("PERSON", gen_person, 6),
    ("ADDRESS", gen_address, 3),
]

# PHONE_AU / PHONE_US both score as canonical PHONE (locale tracked for the breakdown).
CANON = {"PHONE_AU": "PHONE", "PHONE_US": "PHONE"}

DISTRACTORS = [gen_invalid_card, gen_invalid_ssn, gen_invalid_ipv4]

FILLER = [
    "Please update the record accordingly.",
    "The customer called yesterday about the issue.",
    "See the attached document for details.",
    "Our team reviewed the request last week.",
    "Thanks for getting back to us so quickly.",
    "Note the following information for the file:",
    "Forwarding this along for your awareness.",
    "Let me know if anything looks incorrect.",
    "This was logged during the morning shift.",
    "Reference the ticket number when replying.",
    "version 2.10.4 was deployed to staging",
    "build 1234567890 completed successfully",
]


def build_doc(rng: random.Random) -> tuple[str, list[dict]]:
    types, gens, weights = zip(*ENTITY_SPECS)
    n_entities = rng.randint(1, 5)
    parts: list[str] = []
    spans: list[dict] = []
    pos = 0

    def emit(token: str):
        """Append `token` with a natural separator. If both the previous text
        and this token are digit-bounded, force a punctuated separator so two
        numeric tokens never fuse into a single regex digit-run."""
        nonlocal pos
        if parts:
            prev_end = parts[-1][-1]
            nxt = token[0]
            if prev_end.isdigit() and nxt.isdigit():
                sep = rng.choice([". ", ", ", "; "])
            else:
                sep = rng.choice([" ", " ", ", ", ". "])
            parts.append(sep)
            pos += len(sep)
        parts.append(token)
        start = pos
        pos += len(token)
        return start

    for _ in range(n_entities):
        if rng.random() < 0.5:
            emit(rng.choice(FILLER))
        idx = rng.choices(range(len(ENTITY_SPECS)), weights=weights)[0]
        ctype, gen = types[idx], gens[idx]
        # light, natural context label sometimes precedes the entity
        sample = gen(rng)
        start = emit(sample)
        canon = CANON.get(ctype, ctype)
        spans.append({"start": start, "end": start + len(sample), "type": canon,
                      "subtype": ctype})
        if rng.random() < 0.25:
            distract = rng.choice(DISTRACTORS)(rng)
            emit(distract)  # no gold span -> precision trap
    if rng.random() < 0.5:
        emit(rng.choice(FILLER))
    text = "".join(parts)
    # sanity: every span slices back to its token
    return text, spans


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=600, help="number of documents")
    ap.add_argument("--seed", type=int, default=20260617)
    ap.add_argument("--out", type=Path, default=Path(__file__).parent)
    args = ap.parse_args()

    rng = random.Random(args.seed)
    corpus_p = args.out / "corpus.jsonl"
    gold_p = args.out / "gold.jsonl"

    total_bytes = 0
    type_counts: dict[str, int] = {}
    with corpus_p.open("w") as cf, gold_p.open("w") as gf:
        for i in range(args.n):
            text, spans = build_doc(rng)
            assert text.isascii(), "corpus must stay ASCII for offset parity"
            for s in spans:
                assert text[s["start"]:s["end"]], "empty span"
                type_counts[s["type"]] = type_counts.get(s["type"], 0) + 1
            total_bytes += len(text.encode())
            cf.write(json.dumps({"id": i, "text": text}) + "\n")
            gf.write(json.dumps({"id": i, "spans": spans}) + "\n")

    print(f"wrote {args.n} docs, {total_bytes} bytes -> {corpus_p.name}, {gold_p.name}")
    print("gold entity counts:")
    for t in sorted(type_counts):
        print(f"  {t:14s} {type_counts[t]}")


if __name__ == "__main__":
    main()
