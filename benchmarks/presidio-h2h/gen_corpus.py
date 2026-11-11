#!/usr/bin/env python3
"""Deterministic synthetic corpus for the terredactal vs Presidio head-to-head.

    python3 gen_corpus.py --out corpus            # writes corpus/corpus.jsonl + corpus/gold.jsonl
    python3 gen_corpus.py --self-test             # checksum vectors only

Standard library only, no network, no clock. Randomness comes from a SplitMix64 generator
implemented here, so the output does not depend on the Python version's `random` module: the
same seed gives byte-identical files everywhere.

Everything is synthetic. Names are combinations from the small lists below; e-mail and URL hosts
are under example.com / example.org / example.net (RFC 2606); phone numbers come from the blocks
that are reserved for fiction (AU 0491 57x xxx and (0x) 5550 xxxx, US NXX-555-01xx); IPs are
private or documentation ranges (RFC 1918 / 5737 / 3849 / 4193). Identifier numbers are random
digits with a valid check digit; they are not taken from any person.

Each document carries:
  entities   gold PII spans, code-point offsets [start, end) into the text, with a type
  negatives  hard-negative spans that must NOT be reported as any scored type
"""

import argparse
import hashlib
import json
import os
import re
import sys

SEED = 20261111
N_DOCS = 2000
GENERATOR_VERSION = 1

# ----------------------------------------------------------------------------------------------
# PRNG (SplitMix64) — version-independent
# ----------------------------------------------------------------------------------------------

MASK = (1 << 64) - 1


class Rng:
    def __init__(self, seed):
        self.s = seed & MASK

    def u64(self):
        self.s = (self.s + 0x9E3779B97F4A7C15) & MASK
        z = self.s
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
        return z ^ (z >> 31)

    def below(self, n):
        # rejection sampling: unbiased and independent of float rounding
        limit = MASK - (MASK % n)
        while True:
            v = self.u64()
            if v < limit:
                return v % n

    def rng(self, lo, hi):
        """integer in [lo, hi]"""
        return lo + self.below(hi - lo + 1)

    def pick(self, seq):
        return seq[self.below(len(seq))]

    def chance(self, pct):
        return self.below(100) < pct

    def digits(self, n):
        return "".join(str(self.below(10)) for _ in range(n))

    def hexs(self, n):
        return "".join("0123456789abcdef"[self.below(16)] for _ in range(n))

    def weighted(self, pairs):
        total = sum(w for _, w in pairs)
        r = self.below(total)
        for item, w in pairs:
            if r < w:
                return item
            r -= w
        raise AssertionError("unreachable")


# ----------------------------------------------------------------------------------------------
# Checksums — implemented here independently of both tools, asserted against published vectors
# ----------------------------------------------------------------------------------------------

TFN_W = (1, 4, 3, 7, 5, 8, 6, 9, 10)
ABN_W = (10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19)
ACN_W = (8, 7, 6, 5, 4, 3, 2, 1)
MEDICARE_W = (1, 3, 7, 9, 1, 3, 7, 9)


def tfn_ok(d):
    return len(d) == 9 and d.isdigit() and sum(int(c) * w for c, w in zip(d, TFN_W)) % 11 == 0


def abn_ok(d):
    if len(d) != 11 or not d.isdigit() or d[0] == "0":
        return False
    v = [int(c) for c in d]
    v[0] -= 1
    return sum(c * w for c, w in zip(v, ABN_W)) % 89 == 0


def acn_ok(d):
    if len(d) != 9 or not d.isdigit():
        return False
    s = sum(int(c) * w for c, w in zip(d[:8], ACN_W))
    return (10 - s % 10) % 10 == int(d[8])


def medicare_ok(d):
    if len(d) != 10 or not d.isdigit() or d[0] not in "23456":
        return False
    return sum(int(c) * w for c, w in zip(d[:8], MEDICARE_W)) % 10 == int(d[8])


def luhn_ok(d):
    if not d.isdigit():
        return False
    total = 0
    for i, c in enumerate(reversed(d)):
        n = int(c)
        if i % 2 == 1:
            n *= 2
            if n > 9:
                n -= 9
        total += n
    return total % 10 == 0


def iban_ok(s):
    s = s.replace(" ", "").upper()
    if len(s) < 15 or not s.isalnum():
        return False
    r = s[4:] + s[:4]
    return int("".join(str(int(c, 36)) for c in r)) % 97 == 1


def self_test():
    # ATO / ABR / ASIC / Services Australia worked examples, the ISO 13616 sample IBANs and the
    # well-known card test numbers.
    assert tfn_ok("123456782") and not tfn_ok("123456789")
    assert abn_ok("51824753556") and abn_ok("53004085616") and not abn_ok("51824753557")
    assert acn_ok("004085616") and acn_ok("010499966") and not acn_ok("004085617")
    assert medicare_ok("2123456701") and not medicare_ok("2123456711")
    assert luhn_ok("4111111111111111") and luhn_ok("378282246310005")
    assert not luhn_ok("4111111111111112")
    assert iban_ok("GB82 WEST 1234 5698 7654 32") and iban_ok("DE89370400440532013000")
    assert not iban_ok("GB82 WEST 1234 5698 7654 33")
    # the PRNG itself: SplitMix64 reference outputs for seed 1234567
    r = Rng(1234567)
    assert [r.u64() for _ in range(3)] == [
        6457827717110365317,
        3203168211198807973,
        9817491932198370423,
    ]


# ----------------------------------------------------------------------------------------------
# Value generators. Each returns the surface string.
# ----------------------------------------------------------------------------------------------

FIRST = [
    "Sarah", "James", "Priya", "Liam", "Mei", "Daniel", "Aisha", "Thomas", "Grace", "Hamish",
    "Olivia", "Nikos", "Fatima", "Jack", "Chloe", "Ravi", "Emily", "Lachlan", "Hannah", "Marco",
    "Zoe", "Ethan", "Ngoc", "Isabella", "Samuel", "Leila", "Connor", "Yuki", "Georgia", "Mateo",
    "Amelia", "Kofi", "Ruby", "Dylan", "Anjali", "Oscar", "Sienna", "Tariq", "Lucy", "Henry",
    "Mia", "Callum", "Rosa", "Felix", "Tessa", "Arjun", "Nadia", "Patrick", "Ivy", "Joseph",
    "Renée", "José", "Zoë", "Siobhan", "Declan", "Ingrid", "Omar", "Bronwyn", "Kirra", "Angus",
]
LAST = [
    "Nguyen", "Smith", "Raman", "O'Brien", "Chen", "Walker", "Hassan", "Kowalski", "Papadopoulos",
    "Taylor", "Singh", "Rossi", "Murphy", "Tanaka", "Wilson", "Fernandez", "Campbell", "Ali",
    "Johnson", "Tran", "Robinson", "Costa", "Kelly", "Wang", "Mitchell", "Okafor", "Harris",
    "Petrov", "Bennett", "Sharma", "Clarke", "Lindqvist", "Morgan", "Ibrahim", "Fraser", "Kim",
    "Edwards", "Novak", "Hughes", "Castillo", "Baker", "Zhang", "Ferguson", "Moretti", "Reid",
    "Abdullah", "Watson", "Lefebvre", "Paterson", "Gupta", "McKenzie", "Dubois", "Whitlam",
    "Yamamoto", "Carter", "Schneider", "Douglas", "Mendoza", "Hartley", "Vasquez",
]
CITIES = [
    "Sydney", "Melbourne", "Brisbane", "Perth", "Adelaide", "Hobart", "Darwin", "Canberra",
    "Newcastle", "Geelong", "Launceston", "Cairns", "Townsville", "Wollongong", "Ballarat",
    "Bendigo", "Seattle", "Boston", "Denver", "Austin", "Chicago", "Portland", "Atlanta",
    "Phoenix", "San Diego", "New York", "San Francisco", "Auckland", "Wellington", "Singapore",
    "London", "Toronto",
]
REGIONS = [
    "Tasmania", "Queensland", "New South Wales", "Western Australia", "South Australia",
    "California", "Texas", "Oregon", "Australia", "New Zealand", "Canada",
]
COMPANIES = [
    "Bluegum Logistics", "Northwind Fabrication", "Harbourline Software", "Redgum Electrical",
    "Kestrel Analytics", "Ironbark Plumbing", "Lakeside Dental Group", "Wattle Street Legal",
    "Copperfield Freight", "Saltbush Consulting", "Greyfell Surveying", "Tidewater Marine",
]
PRODUCTS = [
    "the invoicing module", "the mobile app", "the payroll export", "the booking portal",
    "the reporting dashboard", "the label printer", "the nightly backup", "the customer portal",
]
ISSUES = [
    "times out after login", "shows the wrong totals", "drops the last page", "will not sync",
    "returns a blank screen", "sends duplicate notifications", "rejects valid postcodes",
]
WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"]
SUBJECTS = [
    "Onboarding paperwork", "Invoice query", "Re: account access", "Site visit next week",
    "Updated bank details", "Follow-up from our call", "Contract renewal", "Travel booking",
]
MAIL_SUB = ["", "", "mail.", "corp.", "team.", "au.", "accounts.", "hq."]
TLDS = ["com", "org", "net"]
ROLES = ["support", "billing", "accounts.payable", "no-reply", "it-helpdesk", "payroll", "admin"]
URL_SUB = ["www", "docs", "portal", "intranet", "status", "app", "files", "api", "shop"]
URL_PATH = [
    "", "/", "/login", "/pricing", "/guides/setup", "/account/settings", "/reports/2026/q1",
    "/downloads/installer.pkg", "/kb/articles/4821", "/api/v2/items", "/support/tickets/new",
    "/blog/release-notes", "/static/img/logo.png",
]
URL_QUERY = ["", "", "", "?ref=email", "?page=2&sort=desc", "?next=%2Fhome", "?lang=en-AU", "#billing"]
US_AREA = ["212", "415", "617", "312", "206", "512", "303", "404", "305", "702"]
AU_AREA = ["02", "03", "07", "08"]
IBAN_SPECS = {  # country: BBAN pattern (a = letter, n = digit); none has a national check digit
    "DE": "n" * 18,
    "GB": "aaaa" + "n" * 14,
    "NL": "aaaa" + "n" * 10,
    "AT": "n" * 16,
    "CH": "n" * 17,
    "IE": "aaaa" + "n" * 14,
}


def gen_person(r):
    return f"{r.pick(FIRST)} {r.pick(LAST)}"


def gen_email(r):
    first, last = r.pick(FIRST), r.pick(LAST)
    f = first.lower().replace("é", "e").replace("ë", "e")
    l = last.lower().replace("'", "")
    style = r.below(8)
    if style == 0:
        local = f"{f}.{l}"
    elif style == 1:
        local = f"{f[0]}{l}"
    elif style == 2:
        local = f"{f}_{l}"
    elif style == 3:
        local = f"{f}.{l}{r.rng(1, 99)}"
    elif style == 4:
        local = f"{f}+{r.pick(['invoices', 'news', 'jobs', 'travel'])}"
    elif style == 5:
        local = r.pick(ROLES)
    elif style == 6:
        local = f"{f}-{l}"
    else:
        local = f"{f}{r.rng(70, 99)}"
    return f"{local}@{r.pick(MAIL_SUB)}example.{r.pick(TLDS)}"


def gen_phone_au(r):
    if r.chance(55):  # mobile, 0491 57x xxx
        n = "4915" + "7" + r.digits(4)  # national significant number without the leading 0
        style = r.below(4)
        if style == 0:
            return f"0{n[:3]} {n[3:6]} {n[6:]}"
        if style == 1:
            return f"0{n}"
        if style == 2:
            return f"+61 {n[:3]} {n[3:6]} {n[6:]}"
        return f"+61{n}"
    area = r.pick(AU_AREA)
    sub = "5550" + r.digits(4)
    style = r.below(4)
    if style == 0:
        return f"({area}) {sub[:4]} {sub[4:]}"
    if style == 1:
        return f"{area} {sub[:4]} {sub[4:]}"
    if style == 2:
        return f"+61 {area[1]} {sub[:4]} {sub[4:]}"
    return f"{area}{sub}"


def gen_phone_us(r):
    a, x, s = r.pick(US_AREA), "555", "01" + r.digits(2)
    style = r.below(6)
    if style == 0:
        return f"({a}) {x}-{s}"
    if style == 1:
        return f"{a}-{x}-{s}"
    if style == 2:
        return f"{a}.{x}.{s}"
    if style == 3:
        return f"+1 {a} {x} {s}"
    if style == 4:
        return f"+1 ({a}) {x}-{s}"
    return f"1-{a}-{x}-{s}"


def luhn_complete(body):
    for c in "0123456789":
        if luhn_ok(body + c):
            return body + c
    raise AssertionError("no Luhn digit")


def gen_card(r):
    kind = r.below(4)
    if kind == 0:  # Visa
        d = luhn_complete("4" + r.digits(14))
    elif kind == 1:  # Mastercard
        d = luhn_complete(str(r.rng(51, 55)) + r.digits(13))
    elif kind == 2:  # Discover
        d = luhn_complete("6011" + r.digits(11))
    else:  # American Express, 15 digits
        d = luhn_complete(r.pick(["34", "37"]) + r.digits(12))
    style = r.below(3)
    if style == 0:
        return d
    sep = " " if style == 1 else "-"
    if len(d) == 15:
        return sep.join([d[:4], d[4:10], d[10:]])
    return sep.join([d[:4], d[4:8], d[8:12], d[12:]])


def gen_ipv4(r):
    k = r.below(6)
    if k == 0:
        return f"10.{r.rng(0, 255)}.{r.rng(0, 255)}.{r.rng(1, 254)}"
    if k == 1:
        return f"172.{r.rng(16, 31)}.{r.rng(0, 255)}.{r.rng(1, 254)}"
    if k == 2:
        return f"192.168.{r.rng(0, 255)}.{r.rng(1, 254)}"
    if k == 3:
        return f"192.0.2.{r.rng(1, 254)}"
    if k == 4:
        return f"198.51.100.{r.rng(1, 254)}"
    return f"203.0.113.{r.rng(1, 254)}"


def gen_ipv6(r):
    def g():
        return r.hexs(r.rng(1, 4)).lstrip("0") or "0"

    k = r.below(5)
    if k == 0:
        return f"2001:db8:{g()}::{g()}:{g()}:{g()}"
    if k == 1:
        return "2001:0db8:" + ":".join(r.hexs(4) for _ in range(6))
    if k == 2:
        return f"fd{r.hexs(2)}:{g()}:{g()}:{g()}::{g()}"
    if k == 3:
        return f"fe80::{g()}:{g()}:{g()}:{g()}"
    return f"2001:db8::{g()}"


def gen_iban(r):
    cc = r.pick(sorted(IBAN_SPECS))
    bban = "".join(
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ"[r.below(26)] if c == "a" else str(r.below(10))
        for c in IBAN_SPECS[cc]
    )
    num = int("".join(str(int(c, 36)) for c in bban + cc + "00"))
    iban = f"{cc}{98 - num % 97:02d}{bban}"
    assert iban_ok(iban)
    if r.chance(50):
        return " ".join(iban[i : i + 4] for i in range(0, len(iban), 4))
    return iban


def gen_ssn(r):
    while True:
        area, group, serial = r.rng(1, 899), r.rng(1, 99), r.rng(1, 9999)
        if area == 666:
            continue
        s = f"{area:03d}{group:02d}{serial:04d}"
        if s in ("078051120", "219099999", "123456789") or len(set(s)) == 1:
            continue
        sep = "-" if r.chance(80) else " "
        return f"{s[:3]}{sep}{s[3:5]}{sep}{s[5:]}"


def gen_url(r):
    host = f"{r.pick(URL_SUB)}.example.{r.pick(TLDS)}"
    path = r.pick(URL_PATH) + r.pick(URL_QUERY)
    k = r.below(20)
    if k < 3:  # no scheme
        return f"www.example.{r.pick(TLDS)}{path if path != '/' else ''}"
    if k < 6:
        return f"http://{host}:{r.pick(['8080', '8443', '3000'])}{path}"
    return f"https://{host}{path}"


def spaced(d, groups):
    out, i = [], 0
    for g in groups:
        out.append(d[i : i + g])
        i += g
    return " ".join(out)


def gen_tfn(r):
    while True:
        body = str(r.rng(1, 9)) + r.digits(7)
        chk = sum(int(c) * w for c, w in zip(body, TFN_W)) % 11  # weight 10 == -1 (mod 11)
        if chk == 10:
            continue
        d = body + str(chk)
        assert tfn_ok(d)
        if acn_ok(d):  # keep each 9-digit positive valid under exactly one scheme
            continue
        return spaced(d, (3, 3, 3)) if r.chance(60) else d


def gen_acn(r):
    while True:
        body = r.digits(8)
        s = sum(int(c) * w for c, w in zip(body, ACN_W))
        d = body + str((10 - s % 10) % 10)
        assert acn_ok(d)
        if tfn_ok(d):
            continue
        return spaced(d, (3, 3, 3)) if r.chance(60) else d


def gen_abn(r):
    while True:
        d = str(r.rng(1, 9)) + r.digits(10)
        if abn_ok(d):
            return spaced(d, (2, 3, 3, 3)) if r.chance(60) else d


def gen_medicare(r):
    body = str(r.rng(2, 6)) + r.digits(7)
    chk = sum(int(c) * w for c, w in zip(body, MEDICARE_W)) % 10
    d = body + str(chk) + str(r.rng(1, 9))
    assert medicare_ok(d)
    return spaced(d, (4, 5, 1)) if r.chance(60) else d


# --- hard negatives -----------------------------------------------------------------------------


def neg_tfn(r):  # 9 digits, fails both the TFN and the ACN checksum
    while True:
        d = str(r.rng(1, 9)) + r.digits(8)
        if not tfn_ok(d) and not acn_ok(d):
            return spaced(d, (3, 3, 3)) if r.chance(50) else d


def neg_abn(r):  # 11 digits, fails the ABN checksum
    while True:
        d = str(r.rng(1, 9)) + r.digits(10)
        if not abn_ok(d):
            return spaced(d, (2, 3, 3, 3)) if r.chance(50) else d


def neg_card(r):  # 16 digits with a card-like prefix, fails Luhn
    while True:
        d = r.pick(["4", "51", "55", "6011"]) + r.digits(16)
        d = d[:16]
        if not luhn_ok(d):
            if r.chance(50):
                return d
            return (" " if r.chance(60) else "-").join([d[:4], d[4:8], d[8:12], d[12:]])


def neg_medicare(r):  # 10 digits, fails the Medicare checksum
    while True:
        d = str(r.rng(2, 6)) + r.digits(9)
        if not medicare_ok(d):
            return spaced(d, (4, 5, 1)) if r.chance(50) else d


def neg_uuid(r):
    return f"{r.hexs(8)}-{r.hexs(4)}-4{r.hexs(3)}-{r.pick('89ab')}{r.hexs(3)}-{r.hexs(12)}"


def neg_sha(r):
    while True:
        s = r.hexs(r.pick([7, 12, 40, 40]))
        if not s.isdigit():  # an all-digit short SHA would just be a number
            return s


def neg_version(r):
    k = r.below(5)
    if k == 0:
        return f"v{r.rng(0, 9)}.{r.rng(0, 30)}.{r.rng(0, 20)}"
    if k == 1:
        return f"{r.rng(1, 9)}.{r.rng(0, 30)}.{r.rng(0, 20)}-rc.{r.rng(1, 5)}"
    if k == 2:  # four parts, one above 255, so it is not an IPv4 address
        return f"{r.rng(100, 130)}.0.{r.rng(5000, 6999)}.{r.rng(10, 250)}"
    if k == 3:
        return f"{r.rng(1, 30)}.{r.rng(0, 12)}"
    return f"{r.rng(10, 24)}.{r.rng(0, 9)}.{r.rng(19000, 26100)}.{r.rng(1000, 4999)}"


def neg_timestamp(r):
    y, mo, d = r.rng(2023, 2026), r.rng(1, 12), r.rng(1, 28)
    h, mi, s = r.rng(0, 23), r.rng(0, 59), r.rng(0, 59)
    k = r.below(5)
    if k == 0:
        return f"{y}-{mo:02d}-{d:02d}T{h:02d}:{mi:02d}:{s:02d}Z"
    if k == 1:
        return f"{d:02d}/{mo:02d}/{y} {h:02d}:{mi:02d}"
    if k == 2:
        return f"{y}-{mo:02d}-{d:02d} {h:02d}:{mi:02d}:{s:02d}.{r.digits(3)}"
    if k == 3:
        return str(r.rng(1700000000, 1780000000))  # epoch seconds
    return f"{h:02d}:{mi:02d}:{s:02d}"


def neg_order(r):
    k = r.below(5)
    if k == 0:
        return f"ORD-{r.rng(2023, 2026)}-{r.digits(7)}"
    if k == 1:
        return f"INV-{r.digits(6)}"
    if k == 2:
        return f"PO{r.digits(8)}"
    if k == 3:
        return f"#{r.digits(6)}"
    return f"SO-{r.digits(5)}-{r.pick('ABCDEFGH')}"


ENTITY_GEN = {
    "email": ("EMAIL", gen_email),
    "phone_au": ("PHONE", gen_phone_au),
    "phone_us": ("PHONE", gen_phone_us),
    "card": ("CREDIT_CARD", gen_card),
    "ipv4": ("IP_ADDRESS", gen_ipv4),
    "ipv6": ("IP_ADDRESS", gen_ipv6),
    "iban": ("IBAN", gen_iban),
    "ssn": ("US_SSN", gen_ssn),
    "url": ("URL", gen_url),
    "tfn": ("AU_TFN", gen_tfn),
    "abn": ("AU_ABN", gen_abn),
    "acn": ("AU_ACN", gen_acn),
    "medicare": ("AU_MEDICARE", gen_medicare),
    "person": ("PERSON", gen_person),
    "first": ("PERSON", lambda r: r.pick(FIRST)),
    "last": ("PERSON", lambda r: r.pick(LAST)),
    "city": ("LOCATION", lambda r: r.pick(CITIES)),
    "region": ("LOCATION", lambda r: r.pick(REGIONS)),
}
NEGATIVE_GEN = {
    "n_tfn": ("tfn_lookalike_9_digits", neg_tfn),
    "n_abn": ("abn_lookalike_11_digits", neg_abn),
    "n_card": ("card_lookalike_16_digits", neg_card),
    "n_medicare": ("medicare_lookalike_10_digits", neg_medicare),
    "uuid": ("uuid", neg_uuid),
    "sha": ("git_sha", neg_sha),
    "version": ("version_string", neg_version),
    "ts": ("timestamp", neg_timestamp),
    "order": ("order_number", neg_order),
}
FILLER_GEN = {
    "company": lambda r: r.pick(COMPANIES),
    "product": lambda r: r.pick(PRODUCTS),
    "issue": lambda r: r.pick(ISSUES),
    "weekday": lambda r: r.pick(WEEKDAYS),
    "subject": lambda r: r.pick(SUBJECTS),
    "amount": lambda r: f"${r.rng(20, 9800):,}.{r.pick(['00', '50', '95', '20'])}",
    "qty": lambda r: str(r.rng(1, 40)),
    "pct": lambda r: str(r.rng(2, 60)),
    "port": lambda r: r.pick(["22", "443", "5432", "6379", "8080", "9200"]),
    "ms": lambda r: str(r.rng(3, 4800)),
    "host": lambda r: f"{r.pick(['web', 'db', 'cache', 'worker', 'edge'])}-{r.rng(1, 24):02d}",
    "level": lambda r: r.pick(["INFO", "INFO", "WARN", "ERROR", "DEBUG"]),
    "age": lambda r: str(r.rng(19, 88)),
    "dob": lambda r: f"{r.rng(1, 28):02d}/{r.rng(1, 12):02d}/{r.rng(1940, 2005)}",
    "bp": lambda r: f"{r.rng(105, 165)}/{r.rng(62, 98)}",
    "dose": lambda r: f"{r.pick(['5', '10', '20', '40', '250', '500'])} mg",
    "med": lambda r: r.pick(["atorvastatin", "metformin", "amoxicillin", "salbutamol", "sertraline"]),
}

# ----------------------------------------------------------------------------------------------
# Templates. `{tag}` is replaced by a generated value; entity and negative tags are recorded.
# Each genre: openers, sentence pool as (weight, text), closers, how many sentences, joiner.
# ----------------------------------------------------------------------------------------------

EMAIL_GENRE = {
    "open": [
        "From: {person} <{email}>\nTo: {person} <{email}>\nSubject: {subject}\n\nHi {first},\n\n",
        "Subject: {subject}\n\nHi {first},\n\n",
        "Hi {first},\n\n",
        "Dear Ms {last},\n\n",
        "Hello team,\n\n",
        "{first} — quick one before the {weekday} meeting.\n\n",
    ],
    "pool": [
        (5, "You can reach me on {phone_au} after 3pm."),
        (4, "My direct line is {phone_us} if that is easier."),
        (5, "Please send the signed form to {email} by {weekday}."),
        (3, "I have copied in {person} ({email}), who looks after the account."),
        (4, "I have attached the invoice; our ABN is {abn}."),
        (4, "Please charge the deposit to the card {card} and send me the receipt."),
        (4, "For payroll I still need your tax file number; mine is {tfn} if you need it for the joint form."),
        (3, "HR asked me to confirm my TFN, which is {tfn}."),
        (4, "The shared folder is at {url} and you will need the VPN first."),
        (3, "The VPN gateway moved to {ipv4} over the weekend."),
        (5, "Please transfer the balance to IBAN {iban} before the end of the month."),
        (4, "{person} from the {city} office will join the call."),
        (4, "I'll be in {city} next week, so let's meet then."),
        (3, "We are moving the {region} team onto the new roster in March."),
        (4, "Her Medicare number is {medicare}, as requested by the clinic."),
        (4, "For the contract, our company details are {company} Pty Ltd, ACN {acn}."),
        (4, "For the US contractor form they need a social security number; mine is {ssn}."),
        (3, "The new starter guide lives at {url}."),
        (3, "If I am away, call {first} on {phone_au}."),
        (3, "Your order {order} shipped on {ts}."),
        (3, "Reference number {n_tfn} applies to this request."),
        (3, "The consignment number is {n_abn}."),
        (3, "The gift voucher code {n_card} has already been redeemed."),
        (2, "The membership number on the old card was {n_medicare}."),
        (2, "We upgraded to version {version} last night and {product} is noticeably faster."),
        (3, "Thanks for your patience while we sorted this out."),
        (3, "I know {product} {issue}, and the vendor has promised a fix."),
        (3, "Could you let me know by {weekday} whether the quote of {amount} is acceptable?"),
        (2, "It was good to catch up last week — the café near the office was a great choice."),
        (2, "No rush on this; any time before the long weekend is fine."),
    ],
    "close": [
        "\n\nThanks,\n{first}",
        "\n\nKind regards,\n{person}\n{company}\n{phone_au}",
        "\n\nCheers,\n{first}\n{email}",
        "\n\nRegards,\n{person}",
        "\n\nBest,\n{person}\n{company} | {city}",
        "",
    ],
    "n": (2, 5),
    "join": " ",
}

TICKET_GENRE = {
    "open": [
        "Ticket {order} — {product} {issue}\nReported by: {person}\nContact: {email}\n\n",
        "[Support] {product} {issue}\nCustomer: {person} ({city})\n\n",
        "Case {order}\nOpened: {ts}\nRequester: {email}\n\n",
        "Chat transcript, {ts}\n\n",
    ],
    "pool": [
        (5, "Customer called from {phone_au} and asked for a callback."),
        (4, "Callback number on file is {phone_us}."),
        (5, "The reset link was sent to {email} but it never arrived."),
        (4, "Customer says the card {card} was charged twice for the same order."),
        (4, "Logins from {ipv4} are being rejected since the firewall change."),
        (3, "Their office router reports {ipv6} as its address."),
        (4, "They followed the steps at {url} without success."),
        (4, "Verified identity using TFN {tfn} per the tax-agent procedure."),
        (4, "Business account, ABN {abn}, upgraded to the annual plan."),
        (3, "The account is registered to a company with ACN {acn}."),
        (4, "Refund to be paid to IBAN {iban} because the original card has expired."),
        (4, "Customer quoted Medicare card {medicare} for the rebate claim."),
        (3, "US customer supplied SSN {ssn} for the W-9, which we should not be storing here."),
        (4, "Escalated to {person} in the {city} team."),
        (3, "{first} confirmed the fix on a call this morning."),
        (3, "Customer is based in {region} and prefers contact during business hours."),
        (4, "Related to order {order}, placed {ts}."),
        (4, "Internal reference {n_tfn}; not a customer identifier."),
        (3, "Courier consignment {n_abn} shows as delivered."),
        (3, "The loyalty card number {n_card} is printed on the back of the receipt."),
        (2, "Old membership ID {n_medicare} was merged into the new account."),
        (3, "Request ID {uuid} appears in the gateway logs."),
        (3, "The problem started after the update to {version}."),
        (2, "Reproduced on build {sha}."),
        (3, "Customer reports that {product} {issue}."),
        (3, "Asked the customer to clear the cache and try again; no change."),
        (2, "Offered a {pct}% credit on the next invoice, which the customer accepted."),
        (2, "Waiting on the vendor; next update due {weekday}."),
    ],
    "close": [
        "\n\nStatus: open\nAssignee: {person}",
        "\n\nResolution: fixed in {version}. Closed by {first}.",
        "\n\nNext action: call back on {phone_au}.",
        "",
    ],
    "n": (2, 5),
    "join": " ",
}

CLINICAL_GENRE = {
    "open": [
        "PROGRESS NOTE\nPatient: {person}  DOB: {dob}\nMedicare: {medicare}\n\n",
        "Clinic letter — {city} Family Practice\nRe: {person}, aged {age}\n\n",
        "DISCHARGE SUMMARY\nPatient: {person}\nAttending: Dr {last}\n\n",
        "Referral\nTo: Dr {last}, {city}\nFrom: Dr {person}\n\n",
        "Telehealth consult, {ts}\n\n",
    ],
    "pool": [
        (5, "Next of kin is {person}, contactable on {phone_au}."),
        (4, "Patient's mobile is {phone_au}; consent given for SMS reminders."),
        (4, "Results to be emailed to {email} at the patient's request."),
        (5, "Medicare number {medicare} verified at reception."),
        (3, "Patient presented from {city} after a fall at home."),
        (3, "Previously under the care of Dr {last} in {region}."),
        (3, "Seen with {first}, the patient's daughter, who assists with medications."),
        (3, "Employer requires a certificate; payroll quoted TFN {tfn} on the form."),
        (3, "Account for the gap fee to be settled by card {card}."),
        (3, "Overseas visitor; travel insurer asked for IBAN {iban} for the refund."),
        (3, "US visitor, insurer file lists SSN {ssn}."),
        (3, "Pathology provider ABN {abn} appears on the tax invoice."),
        (2, "Patient portal instructions are at {url}."),
        (3, "Specimen barcode {n_tfn} sent to the lab."),
        (3, "Pathology request number {n_abn}."),
        (2, "Device serial {n_card} recorded for the infusion pump."),
        (2, "Episode number {n_medicare} was allocated at triage."),
        (2, "Imaging accession {order}, reported {ts}."),
        (4, "BP {bp}, afebrile, chest clear on auscultation."),
        (4, "Commenced {med} {dose} daily; review in two weeks."),
        (3, "No known drug allergies. Non-smoker. Lives independently."),
        (3, "Reports intermittent dizziness over the past month, worse on standing."),
        (2, "Discussed diet and exercise; patient is motivated to make changes."),
        (2, "Bloods ordered: FBC, UEC, LFT, HbA1c."),
    ],
    "close": [
        "\n\nSigned: Dr {person}",
        "\n\nPlan: review in {qty} days. Dr {last}",
        "\n\ncc: {person}, practice manager ({email})",
        "",
    ],
    "n": (2, 5),
    "join": " ",
}

INVOICE_GENRE = {
    "open": [
        "TAX INVOICE\n{company} Pty Ltd\nABN {abn}\nInvoice {order}\n\nBill to: {person}\n{email}\n\n",
        "INVOICE {order}\nFrom: {company} Pty Ltd (ABN {abn}, ACN {acn})\nTo: {person}, {city}\n\n",
        "Remittance advice\nPayer: {company} Pty Ltd\nACN {acn}\n\n",
        "RECEIPT {order}\nIssued {ts}\nCustomer: {person}\n\n",
        "Statement of account\n{company}\nAccounts contact: {email}\n\n",
    ],
    "pool": [
        (5, "Pay by bank transfer to IBAN {iban}, quoting the invoice number."),
        (4, "Card on file: {card}."),
        (4, "Paid by card {card} on {ts}."),
        (4, "Supplier ABN: {abn}."),
        (4, "Supplier ACN: {acn}."),
        (4, "Queries to {email} or {phone_au}."),
        (3, "US remittances: call {phone_us}."),
        (3, "Sole trader — TFN {tfn} supplied on the withholding declaration."),
        (3, "Contractor SSN {ssn} recorded for the 1099."),
        (3, "Pay online at {url}."),
        (3, "Deliver to {person}, {city}."),
        (2, "Goods shipped from our {region} warehouse."),
        (4, "Purchase order {order}."),
        (4, "Customer reference {n_tfn}."),
        (3, "Consignment note {n_abn}."),
        (3, "Gift card {n_card} applied to this invoice."),
        (2, "Account number {n_medicare} (internal)."),
        (4, "{qty} x labour (hourly) @ {amount}"),
        (4, "{qty} x parts and consumables @ {amount}"),
        (3, "Subtotal {amount}  GST {amount}  Total due {amount}"),
        (3, "Terms: 14 days from the invoice date. Late fees of {pct}% apply."),
        (2, "Thank you for your business."),
    ],
    "close": [
        "\n\nAuthorised by {person}",
        "\n\nE&OE. {company} Pty Ltd, {city}.",
        "\n\nQuestions? {email}",
        "",
    ],
    "n": (3, 6),
    "join": "\n",
}

LOG_GENRE = {
    "open": [""],
    "pool": [
        (6, "{ts} {level} auth: login ok user={email} ip={ipv4} request_id={uuid}"),
        (5, "{ts} {level} auth: failed password for {email} from {ipv4} port {port}"),
        (4, "{ts} {level} net: accepted connection from {ipv6}"),
        (4, '{ipv4} - - [{ts}] "GET /api/v2/items HTTP/1.1" 200 {ms} "{url}" "Mozilla/5.0 Chrome/{version}"'),
        (4, "{ts} {level} payments: card={card} declined order={order}"),
        (3, "{ts} {level} payments: payout to iban={iban} queued"),
        (3, "{ts} {level} crm: updated contact phone={phone_au} by {email}"),
        (3, "{ts} {level} crm: sms sent to {phone_us} template=reminder"),
        (3, "{ts} {level} kyc: verified abn={abn} for tenant {uuid}"),
        (2, "{ts} {level} kyc: tfn={tfn} failed name match"),
        (2, "{ts} {level} kyc: medicare={medicare} check passed"),
        (2, "{ts} {level} kyc: acn={acn} lookup ok"),
        (2, "{ts} {level} hr-sync: ssn={ssn} masked=false (BUG)"),
        (3, "{ts} {level} webhook: POST {url} -> 200 in {ms}ms"),
        (3, "{ts} {level} dns: {host} resolved to {ipv4}"),
        (4, "{ts} {level} deploy: {host} now running {version} ({sha})"),
        (4, "{ts} {level} db: slow query took {ms}ms trace={uuid}"),
        (3, "{ts} {level} jobs: batch {n_tfn} finished, {qty} records"),
        (3, "{ts} {level} jobs: export {n_abn} written"),
        (2, "{ts} {level} inventory: serial {n_card} scanned at dock {qty}"),
        (2, "{ts} {level} inventory: bin {n_medicare} recounted"),
        (3, "{ts} {level} cache: evicted {qty} keys in {ms}ms"),
        (3, "{ts} {level} scheduler: next run in {ms}s"),
    ],
    "close": [""],
    "n": (3, 8),
    "join": "\n",
}

CONFIG_GENRE = {
    "open": [
        "# {product} — production settings\n",
        "# Managed by {company}; do not edit by hand\n",
        "// deployed {ts} from {sha}\n",
        "",
    ],
    "pool": [
        (5, "smtp_from: {email}"),
        (4, "ADMIN_EMAIL={email}"),
        (4, 'alert_recipients: ["{email}", "{email}"]'),
        (5, "allowed_hosts: [{ipv4}, {ipv4}]"),
        (4, "DB_HOST={ipv4}"),
        (4, "listen: [{ipv6}]:{port}"),
        (3, "upstream_v6 = {ipv6}"),
        (5, '"callback_url": "{url}",'),
        (4, "DOCS_URL={url}"),
        (3, "# contact {person} ({phone_us}) before changing anything below"),
        (3, "# on-call: {first}, {phone_au}"),
        (3, 'oncall_sms = "{phone_au}"'),
        (2, "# test card for staging: {card}"),
        (2, 'billing_abn = "{abn}"'),
        (2, 'payout_iban = "{iban}"'),
        (2, "# sample payload: tfn={tfn}, medicare={medicare}"),
        (1, "# fixture row: ssn={ssn}, acn={acn}"),
        (4, "tenant_id: {uuid}"),
        (4, "image: registry.internal/app:{version}"),
        (4, "build_commit = {sha}"),
        (3, "generated_at: {ts}"),
        (3, "batch_id = {n_tfn}"),
        (3, "shipment_ref: {n_abn}"),
        (2, "device_serial: {n_card}"),
        (2, "legacy_account = {n_medicare}"),
        (3, "timeout_ms: {ms}"),
        (3, "max_connections = {qty}"),
        (2, "feature_flags: [dark_mode, bulk_export]"),
    ],
    "close": ["", "", "\n# end"],
    "n": (4, 9),
    "join": "\n",
}

GENRES = [
    ("email", EMAIL_GENRE, 22),
    ("support_ticket", TICKET_GENRE, 20),
    ("clinical_note", CLINICAL_GENRE, 16),
    ("invoice", INVOICE_GENRE, 16),
    ("log", LOG_GENRE, 14),
    ("config", CONFIG_GENRE, 12),
]

TAG = re.compile(r"\{([a-z_0-9]+)\}")


def render(r, template, text, entities, negatives):
    """Append `template` to `text` (a list of chunks), recording spans in code points."""
    pos = sum(len(c) for c in text)
    last = 0
    for m in TAG.finditer(template):
        lit = template[last : m.start()]
        text.append(lit)
        pos += len(lit)
        tag = m.group(1)
        if tag in ENTITY_GEN:
            etype, fn = ENTITY_GEN[tag]
            val = fn(r)
            entities.append({"type": etype, "start": pos, "end": pos + len(val), "text": val})
        elif tag in NEGATIVE_GEN:
            cat, fn = NEGATIVE_GEN[tag]
            val = fn(r)
            negatives.append({"category": cat, "start": pos, "end": pos + len(val), "text": val})
        else:
            val = FILLER_GEN[tag](r)
        text.append(val)
        pos += len(val)
        last = m.end()
    text.append(template[last:])


def make_doc(r, idx):
    name, genre, _ = r.weighted([((n, g, w), w) for n, g, w in GENRES])
    text, entities, negatives = [], [], []
    render(r, r.pick(genre["open"]), text, entities, negatives)
    lo, hi = genre["n"]
    n = r.rng(lo, hi)
    pool = list(genre["pool"])
    lines = []
    for _ in range(n):
        choice = r.weighted([(i, w) for i, (w, _) in enumerate(pool)])
        lines.append(pool.pop(choice)[1])  # without replacement within a document
    for i, line in enumerate(lines):
        if i:
            text.append(genre["join"])
        render(r, line, text, entities, negatives)
    render(r, r.pick(genre["close"]), text, entities, negatives)
    body = "".join(text)
    for e in entities + negatives:
        assert body[e["start"] : e["end"]] == e["text"], (idx, e)
    return {
        "id": f"doc-{idx:04d}",
        "genre": name,
        "text": body,
        "entities": entities,
        "negatives": negatives,
    }


def generate(n_docs=N_DOCS, seed=SEED):
    r = Rng(seed)
    return [make_doc(r, i) for i in range(n_docs)]


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="corpus")
    ap.add_argument("--docs", type=int, default=N_DOCS)
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()

    self_test()
    if args.self_test:
        print("checksum and PRNG vectors ok")
        return

    docs = generate(args.docs, args.seed)
    os.makedirs(args.out, exist_ok=True)
    corpus_path = os.path.join(args.out, "corpus.jsonl")
    gold_path = os.path.join(args.out, "gold.jsonl")
    with open(corpus_path, "w", encoding="utf-8", newline="\n") as fc, open(
        gold_path, "w", encoding="utf-8", newline="\n"
    ) as fg:
        for d in docs:
            fc.write(json.dumps({"id": d["id"], "text": d["text"]}, ensure_ascii=False) + "\n")
            fg.write(
                json.dumps(
                    {
                        "id": d["id"],
                        "genre": d["genre"],
                        "entities": d["entities"],
                        "negatives": d["negatives"],
                    },
                    ensure_ascii=False,
                )
                + "\n"
            )

    ent, neg, genres = {}, {}, {}
    for d in docs:
        genres[d["genre"]] = genres.get(d["genre"], 0) + 1
        for e in d["entities"]:
            ent[e["type"]] = ent.get(e["type"], 0) + 1
        for e in d["negatives"]:
            neg[e["category"]] = neg.get(e["category"], 0) + 1
    manifest = {
        "generator_version": GENERATOR_VERSION,
        "seed": args.seed,
        "docs": len(docs),
        "utf8_bytes": sum(len(d["text"].encode("utf-8")) for d in docs),
        "code_points": sum(len(d["text"]) for d in docs),
        "non_ascii_docs": sum(1 for d in docs if not d["text"].isascii()),
        "genres": dict(sorted(genres.items())),
        "entities": dict(sorted(ent.items())),
        "negatives": dict(sorted(neg.items())),
        "sha256": {
            "corpus.jsonl": sha256_file(corpus_path),
            "gold.jsonl": sha256_file(gold_path),
        },
    }
    with open(os.path.join(args.out, "manifest.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(manifest, f, indent=2, ensure_ascii=False)
        f.write("\n")
    json.dump(manifest, sys.stdout, indent=2, ensure_ascii=False)
    print()


if __name__ == "__main__":
    main()
