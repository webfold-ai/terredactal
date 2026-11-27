# sentryfold

Prompt-injection detection plus deterministic PII and secret detection over LLM request text.

- `scan(text)`: local, deterministic prompt-injection rules. Pure std, no network.
- `scan_with_pii(text)`: the same, plus `pii-core`'s regex, checksum and secrets passes, run
  in-process. Never reads the environment and never loads the NER model, so one text always gets
  one verdict. A leaked `PRIVATE_KEY`, `API_KEY` or `JWT` blocks; any other finding flags.
- `SentryAgent` (feature `agent`): a `relayfold-agents` `Agent`. Block returns 403, Flag sets
  `x-sentryfold-flag` and `x-sentryfold-rule` headers.

Scope is signature and pattern matching, English only. It catches known phrasings and known-shaped
PII; it does not understand intent. The rule tables are in `src/rules.rs`.

Absorbed from the former `sentryfold` repository into terredactal. The old `pii-consult` feature called a
deployed `pii-svc` over HTTP and failed open; it is gone, replaced by a direct `pii-core` call.
