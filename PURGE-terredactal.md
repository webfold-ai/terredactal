# History purge for terredactal (instructions for the owner)

Not legal advice. **Nothing in this file has been applied to the remote.** The rewrite below was run only in a
local mirror clone made on 2026-11-29. Rewriting and force-pushing a remote is an owner action. Review the result
before using it. **Delete this file before the repository is made public**: it lists internal paths.

## What the rewrite removes

Paths removed from all history: `.harness/`; `benchmarks/runners/` (a vendored copy of a third-party Go package, wachd/wachd `internal/sanitiser`, Apache-2.0, plus a 3.2 MB compiled Go binary `wachd-runner`); `benchmarks/results/wachd_h2h.md` (a head-to-head against that third-party product, citing Operately); `models/smollm2-pii/` (fine-tuning checkpoint metadata containing home paths).

Plus text replacements in every historical blob (`replace_common.txt`): `/home/<user>/` becomes `/home/user/`,
`/Users/<name>/` becomes `/Users/user/`, any `*twn.network` hostname becomes `internal.example`, and the literal
username `ctown` becomes `user`. Commit messages and author/committer identities are **not** rewritten (see "Not covered").

## Commands (run by the owner, in an empty directory, never in the working clone)

```sh
cat > replace_common.txt <<'EOT'
regex:/home/[a-z][a-z0-9_-]*/==>/home/user/
regex:/Users/[A-Za-z][A-Za-z0-9_-]*/==>/Users/user/
regex:[A-Za-z0-9.-]*twn\.network==>internal.example
literal:ctown==>user
EOT
git clone --mirror https://github.com/webfold-ai/terredactal.git terredactal.git
cd terredactal.git
git filter-repo --force --replace-text ../replace_common.txt --invert-paths --path .harness --path benchmarks/runners --path benchmarks/results/wachd_h2h.md --path models/smollm2-pii
# verify (all of these must print nothing / 0):
git log --all --name-only --format= | grep -cE '^\.harness/|^benchmarks/runners/|^benchmarks/results/wachd_h2h\.md$|^models/smollm2-pii/'
git rev-list --objects --all | grep -cE '^\.harness/|^benchmarks/runners/|^benchmarks/results/wachd_h2h\.md$|^models/smollm2-pii/'
# publish the rewritten branches and tags (this is the force-push; owner only):
git push --force --prune origin 'refs/heads/*' 'refs/tags/*'
```

`git filter-repo` removes the `origin` remote on purpose; re-add it with `git remote add origin <url>` before the push.
GitHub rejects updates to `refs/pull/*`; they are handled below.

## GitHub-side steps (cannot be done with git)

1. Old commits stay reachable on GitHub **by SHA and through `refs/pull/*`** after a force-push, and cached views can persist.
   Contact GitHub Support (private repository, sensitive-data removal request) and ask them to run garbage collection and
   purge the cached views and the pull-request refs. Give them the old SHAs listed by `git rev-list --all` in the original mirror.
2. Close or delete the pull requests whose heads still contain purged paths (their `refs/pull/N/head` refs keep the blobs reachable).
3. Alternative: publish from a **fresh repository** seeded from the rewritten mirror. That needs an owner exception to the
   no-new-repos rule and loses stars, issues and PR history.
4. Every existing clone, fork and CI cache still holds the old history; ask collaborators to re-clone.
5. Rotate nothing here: the scan found no real credential (see the audit PR). If you know of one, rotate it first.

## Verification run on the local mirror (2026-11-29)

```text
purged-path commits remaining: 0
purged-path objects remaining: 0
exposure rows before/after: 96 -> 79
after, by type:
      1 agent-harness-text;      4 home-path;      9 internal-domain;     35 personal-email;     13 private-ip;     17 private-org-link;
      1 assigned-secret;      2 aws-access-key;      4 github-token;      1 hf-token;      3 jwt;      6 private-key-block;      7 sk-style-api-key;      3 url-with-userpass; <- secret-shape classes (fixtures)
```

## Residual exposure after the rewrite (path and type only; values never printed)

Rows are paths that still match a pattern after the rewrite; replaced home paths still show as `/home/user/` matches.
Personal-email and private-org-link rows are omitted here (author emails and links to non-public repositories also remain; list in the audit PR comment).

- `app/src/main.rs`: private-ip
- `benchmarks/pii_bench/Cargo.toml`: home-path
- `benchmarks/presidio-h2h/corpus/corpus.jsonl`: internal-domain private-ip
- `benchmarks/presidio-h2h/corpus/gold.jsonl`: private-ip
- `benchmarks/presidio-h2h/gen_corpus.py`: internal-domain
- `benchmarks/presidio-h2h/results/public/ai300_presidio_au_errors.txt`: private-ip
- `benchmarks/presidio-h2h/results/public/ai300_terredactal_ner_cues_errors.txt`: private-ip
- `benchmarks/presidio-h2h/results/public/ai300_terredactal_ner_nocues_errors.txt`: private-ip
- `benchmarks/presidio-h2h/results/public/gretel_first100_presidio_au_errors.txt`: private-ip
- `benchmarks/presidio-h2h/results/public/gretel_first100_presidio_transformers_errors.txt`: private-ip
- `benchmarks/presidio-h2h/results/public/gretel_presidio_au_errors.txt`: private-ip
- `benchmarks/presidio-h2h/score_public.sh`: home-path
- `benchmarks/scan_bench.py`: home-path
- `charts/pii-svc/ci/ner-ha-values.yaml`: internal-domain
- `CODE_OF_CONDUCT.md`: internal-domain
- `crates/pii-core/benches/throughput.rs`: internal-domain private-ip
- `crates/pii-core/src/detect.rs`: internal-domain
- `crates/pii-core/src/secrets.rs`: internal-domain
- `deploy/ansible/inventory.ini.example`: private-ip
- `deploy/tofu/terraform.tfvars.example`: private-ip
- `deploy/tofu/variables.tf`: private-ip
- `docs/streaming-media.md`: home-path
- `.env.example`: internal-domain
- `.gitignore`: agent-harness-text
- `SECURITY.md`: internal-domain

## Not covered by this rewrite

- Commit messages and the author/committer names and emails of every commit (a public flip exposes them).
- Internal IPs, hostnames, repository names and Operately ids that appear inside code, test fixtures or datasets
  (the rows above); changing them would change code or corrupt fixtures.
- Whatever is inside forks and clones that already exist.
