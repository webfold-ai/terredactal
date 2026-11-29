# Third-party dependency licences

Inventory from `cargo metadata --locked --all-features --format-version 1` for both
the main workspace and `worker/Cargo.toml`. Each row records the package licence
declaration and the graphs that include it. `cargo deny` checks licences and sources
for each graph using the repository policy; alternatives in an SPDX expression are
preserved. Runtime model assets and copied source are recorded in `ATTRIBUTION.md`.

Lockfile SHA256:

- Main: `cba43b09b1ba9fdb57d9fec5131b541891b073ba418625e2f0dae4fd39b53c0c`
- Worker: `f58782c2bd1c73ff1964329d09a4d584755358d03b878c0a39b6e4b6cb697587`

The local dirs-sys copy retains both upstream licence texts and documents the
single dependency removal in `vendor/dirs-sys/WEBFOLD-CHANGES.md`.

| Crate | Version | Licence declaration | Source | Graphs |
|---|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | crates.io | main |
| ahash | 0.8.12 | MIT OR Apache-2.0 | crates.io | main |
| aho-corasick | 1.1.4 | Unlicense OR MIT | crates.io | main |
| alloca | 0.4.0 | MIT | crates.io | main |
| anes | 0.1.6 | MIT OR Apache-2.0 | crates.io | main |
| anstream | 1.0.0 | MIT OR Apache-2.0 | crates.io | main |
| anstyle | 1.0.14 | MIT OR Apache-2.0 | crates.io | main |
| anstyle-parse | 1.0.0 | MIT OR Apache-2.0 | crates.io | main |
| anstyle-query | 1.1.5 | MIT OR Apache-2.0 | crates.io | main |
| anstyle-wincon | 3.0.11 | MIT OR Apache-2.0 | crates.io | main |
| anyhow | 1.0.104 | MIT OR Apache-2.0 | crates.io | main, worker |
| apeiron | 0.1.0 | Apache-2.0 | git+https://github.com/webfold-ai/apeiron?rev=1c3d4a1da565cde409f6f3cb343086aa6853eb9c#1c3d4a1da565cde409f6f3cb343086aa6853eb9c | main |
| assert-json-diff | 2.0.2 | MIT | crates.io | main |
| async-trait | 0.1.89 | MIT OR Apache-2.0 | crates.io | main, worker |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | crates.io | main |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | crates.io | main, worker |
| axum | 0.8.9 | MIT | crates.io | main |
| axum-core | 0.5.6 | MIT | crates.io | main |
| base64 | 0.13.1 | MIT/Apache-2.0 | crates.io | main |
| base64 | 0.22.1 | MIT OR Apache-2.0 | crates.io | main |
| bitflags | 2.13.0 | MIT OR Apache-2.0 | crates.io | main |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 | crates.io | main |
| bumpalo | 3.20.3 | MIT OR Apache-2.0 | crates.io | main, worker |
| byteorder | 1.5.0 | Unlicense OR MIT | crates.io | main |
| bytes | 1.11.1 | MIT | crates.io | main, worker |
| cast | 0.3.0 | MIT OR Apache-2.0 | crates.io | main |
| castaway | 0.2.4 | MIT | crates.io | main |
| cc | 1.4.0 | MIT OR Apache-2.0 | crates.io | main |
| cfg-if | 1.0.4 | MIT OR Apache-2.0 | crates.io | main, worker |
| cfg_aliases | 0.2.1 | MIT | crates.io | main |
| chacha20 | 0.10.2 | MIT OR Apache-2.0 | crates.io | main |
| chrono | 0.4.45 | MIT OR Apache-2.0 | crates.io | worker |
| ciborium | 0.2.2 | Apache-2.0 | crates.io | main |
| ciborium-io | 0.2.2 | Apache-2.0 | crates.io | main |
| ciborium-ll | 0.2.2 | Apache-2.0 | crates.io | main |
| clap | 4.6.1 | MIT OR Apache-2.0 | crates.io | main |
| clap_builder | 4.6.0 | MIT OR Apache-2.0 | crates.io | main |
| clap_derive | 4.6.1 | MIT OR Apache-2.0 | crates.io | main |
| clap_lex | 1.1.0 | MIT OR Apache-2.0 | crates.io | main |
| colorchoice | 1.0.5 | MIT OR Apache-2.0 | crates.io | main |
| compact_str | 0.9.1 | MIT | crates.io | main |
| composable | 1.0.0 | Apache-2.0 | crates.io | main |
| console | 0.15.11 | MIT | crates.io | main |
| console | 0.16.3 | MIT | crates.io | main |
| console_error_panic_hook | 0.1.7 | Apache-2.0/MIT | crates.io | worker |
| cookie | 0.18.1 | MIT OR Apache-2.0 | crates.io | main |
| cookie_store | 0.22.1 | MIT OR Apache-2.0 | crates.io | main |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 | crates.io | main |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | crates.io | main |
| crc32fast | 1.5.0 | MIT OR Apache-2.0 | crates.io | main |
| criterion | 0.8.2 | Apache-2.0 OR MIT | crates.io | main |
| criterion-plot | 0.8.2 | Apache-2.0 OR MIT | crates.io | main |
| crossbeam-deque | 0.8.6 | MIT OR Apache-2.0 | crates.io | main |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 | crates.io | main |
| crossbeam-utils | 0.8.21 | MIT OR Apache-2.0 | crates.io | main |
| crunchy | 0.2.4 | MIT | crates.io | main |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 | crates.io | main |
| csv | 1.4.0 | Unlicense/MIT | crates.io | main |
| csv-core | 0.1.13 | Unlicense/MIT | crates.io | main |
| daachorse | 1.0.1 | MIT OR Apache-2.0 | crates.io | main |
| darling | 0.20.11 | MIT | crates.io | main |
| darling_core | 0.20.11 | MIT | crates.io | main |
| darling_macro | 0.20.11 | MIT | crates.io | main |
| dary_heap | 0.3.9 | MIT OR Apache-2.0 | crates.io | main |
| deadpool | 0.12.3 | MIT OR Apache-2.0 | crates.io | main |
| deadpool-runtime | 0.1.4 | MIT OR Apache-2.0 | crates.io | main |
| deranged | 0.5.8 | MIT OR Apache-2.0 | crates.io | main |
| derive_builder | 0.20.2 | MIT OR Apache-2.0 | crates.io | main |
| derive_builder_core | 0.20.2 | MIT OR Apache-2.0 | crates.io | main |
| derive_builder_macro | 0.20.2 | MIT OR Apache-2.0 | crates.io | main |
| digest | 0.10.7 | MIT OR Apache-2.0 | crates.io | main |
| dirs | 6.0.0 | MIT OR Apache-2.0 | crates.io | main |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 | vendored dirs-dev/dirs-sys-rs at 8bcd4aa2c35990d57a2cff2953793525fc42709c | main |
| displaydoc | 0.2.6 | MIT OR Apache-2.0 | crates.io | main, worker |
| document-features | 0.2.12 | MIT OR Apache-2.0 | crates.io | main |
| either | 1.16.0 | MIT OR Apache-2.0 | crates.io | main |
| encode_unicode | 1.0.0 | Apache-2.0 OR MIT | crates.io | main |
| equivalent | 1.0.2 | Apache-2.0 OR MIT | crates.io | main |
| errno | 0.3.14 | MIT OR Apache-2.0 | crates.io | main |
| esaxx-rs | 0.1.10 | Apache-2.0 | crates.io | main |
| filetime | 0.2.29 | MIT/Apache-2.0 | crates.io | main |
| find-msvc-tools | 0.1.9 | MIT OR Apache-2.0 | crates.io | main |
| flate2 | 1.1.9 | MIT OR Apache-2.0 | crates.io | main |
| fnv | 1.0.7 | Apache-2.0 / MIT | crates.io | main |
| form_urlencoded | 1.2.3 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures | 0.3.32 | MIT OR Apache-2.0 | crates.io | main |
| futures-channel | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures-core | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures-executor | 0.3.32 | MIT OR Apache-2.0 | crates.io | main |
| futures-io | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures-macro | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures-sink | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures-task | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| futures-util | 0.3.32 | MIT OR Apache-2.0 | crates.io | main, worker |
| generic-array | 0.14.7 | MIT | crates.io | main |
| getrandom | 0.2.17 | MIT OR Apache-2.0 | crates.io | main |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | crates.io | main |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | crates.io | main |
| gline-rs | 1.1.0 | Apache-2.0 | crates.io | main |
| h2 | 0.4.20 | MIT | crates.io | main |
| half | 2.7.1 | MIT OR Apache-2.0 | crates.io | main |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | crates.io | main |
| heck | 0.5.0 | MIT OR Apache-2.0 | crates.io | main, worker |
| hermit-abi | 0.5.2 | MIT OR Apache-2.0 | crates.io | main |
| hf-hub | 0.4.3 | Apache-2.0 | crates.io | main |
| hf-hub | 0.5.0 | Apache-2.0 | crates.io | main |
| http | 1.4.2 | MIT OR Apache-2.0 | crates.io | main, worker |
| http-body | 1.0.1 | MIT | crates.io | main, worker |
| http-body-util | 0.1.3 | MIT | crates.io | main |
| httparse | 1.10.1 | MIT OR Apache-2.0 | crates.io | main |
| httpdate | 1.0.3 | MIT OR Apache-2.0 | crates.io | main |
| hyper | 1.10.1 | MIT | crates.io | main |
| hyper-rustls | 0.27.9 | Apache-2.0 OR ISC OR MIT | crates.io | main |
| hyper-util | 0.1.20 | MIT | crates.io | main |
| icu_collections | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| icu_locale_core | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| icu_normalizer | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| icu_normalizer_data | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| icu_properties | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| icu_properties_data | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| icu_provider | 2.2.0 | Unicode-3.0 | crates.io | main, worker |
| ident_case | 1.0.1 | MIT/Apache-2.0 | crates.io | main |
| idna | 1.1.0 | MIT OR Apache-2.0 | crates.io | main, worker |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT | crates.io | main, worker |
| indexmap | 2.14.0 | Apache-2.0 OR MIT | crates.io | main |
| indicatif | 0.17.11 | MIT | crates.io | main |
| indicatif | 0.18.4 | MIT | crates.io | main |
| ipnet | 2.12.0 | MIT OR Apache-2.0 | crates.io | main |
| is_terminal_polyfill | 1.70.2 | MIT OR Apache-2.0 | crates.io | main |
| itertools | 0.13.0 | MIT OR Apache-2.0 | crates.io | main |
| itertools | 0.14.0 | MIT OR Apache-2.0 | crates.io | main |
| itoa | 1.0.18 | MIT OR Apache-2.0 | crates.io | main, worker |
| jobserver | 0.1.34 | MIT OR Apache-2.0 | crates.io | main |
| js-sys | 0.3.102 | MIT OR Apache-2.0 | crates.io | main, worker |
| lazy_static | 1.5.0 | MIT OR Apache-2.0 | crates.io | main |
| libc | 0.2.186 | MIT OR Apache-2.0 | crates.io | main |
| libredox | 0.1.17 | MIT | crates.io | main |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | crates.io | main |
| litemap | 0.8.2 | Unicode-3.0 | crates.io | main, worker |
| litrs | 1.0.0 | MIT OR Apache-2.0 | crates.io | main |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | crates.io | main |
| log | 0.4.32 | MIT OR Apache-2.0 | crates.io | main |
| lru-slab | 0.1.2 | MIT OR Apache-2.0 OR Zlib | crates.io | main |
| macro_rules_attribute | 0.2.2 | Apache-2.0 OR MIT OR Zlib | crates.io | main |
| macro_rules_attribute-proc_macro | 0.2.2 | Apache-2.0 OR MIT OR Zlib | crates.io | main |
| matchers | 0.2.0 | MIT | crates.io | main |
| matchit | 0.7.3 | MIT AND BSD-3-Clause | crates.io | worker |
| matchit | 0.8.4 | MIT AND BSD-3-Clause | crates.io | main |
| matrixmultiply | 0.3.10 | MIT/Apache-2.0 | crates.io | main |
| memchr | 2.8.2 | Unlicense OR MIT | crates.io | main, worker |
| mime | 0.3.17 | MIT OR Apache-2.0 | crates.io | main |
| minimal-lexical | 0.2.1 | MIT/Apache-2.0 | crates.io | main |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | crates.io | main |
| mio | 1.2.1 | MIT | crates.io | main |
| monostate | 0.1.18 | MIT OR Apache-2.0 | crates.io | main |
| monostate-impl | 0.1.18 | MIT OR Apache-2.0 | crates.io | main |
| ndarray | 0.16.1 | MIT OR Apache-2.0 | crates.io | main |
| nom | 7.1.3 | MIT | crates.io | main |
| nu-ansi-term | 0.50.3 | MIT | crates.io | main |
| num-complex | 0.4.6 | MIT OR Apache-2.0 | crates.io | main |
| num-conv | 0.2.2 | MIT OR Apache-2.0 | crates.io | main |
| num-integer | 0.1.46 | MIT OR Apache-2.0 | crates.io | main |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | crates.io | main, worker |
| num_cpus | 1.17.0 | MIT OR Apache-2.0 | crates.io | main |
| number_prefix | 0.4.0 | MIT | crates.io | main |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | crates.io | main, worker |
| once_cell_polyfill | 1.70.2 | MIT OR Apache-2.0 | crates.io | main |
| onig | 6.5.3 | MIT | crates.io | main |
| onig_sys | 69.9.3 | MIT | crates.io | main |
| oorandom | 11.1.5 | MIT | crates.io | main |
| opentelemetry | 0.33.0 | Apache-2.0 | crates.io | main |
| opentelemetry-http | 0.33.0 | Apache-2.0 | crates.io | main |
| opentelemetry-otlp | 0.33.0 | Apache-2.0 | crates.io | main |
| opentelemetry-proto | 0.33.0 | Apache-2.0 | crates.io | main |
| opentelemetry_sdk | 0.33.0 | Apache-2.0 | crates.io | main |
| orp | 1.0.0 | Apache-2.0 | crates.io | main |
| ort | 2.0.0-rc.9 | MIT OR Apache-2.0 | crates.io | main |
| ort-sys | 2.0.0-rc.9 | MIT OR Apache-2.0 | crates.io | main |
| page_size | 0.6.0 | MIT/Apache-2.0 | crates.io | main |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | crates.io | main |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | crates.io | main |
| paste | 1.0.15 | MIT OR Apache-2.0 | crates.io | main |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | crates.io | main, worker |
| pin-project | 1.1.13 | Apache-2.0 OR MIT | crates.io | worker |
| pin-project-internal | 1.1.13 | Apache-2.0 OR MIT | crates.io | worker |
| pin-project-lite | 0.2.17 | Apache-2.0 OR MIT | crates.io | main, worker |
| pkg-config | 0.3.33 | MIT OR Apache-2.0 | crates.io | main |
| plotters | 0.3.7 | MIT | crates.io | main |
| plotters-backend | 0.3.7 | MIT | crates.io | main |
| plotters-svg | 0.3.7 | MIT | crates.io | main |
| portable-atomic | 1.13.1 | Apache-2.0 OR MIT | crates.io | main |
| portable-atomic-util | 0.2.7 | Apache-2.0 OR MIT | crates.io | main |
| potential_utf | 0.1.5 | Unicode-3.0 | crates.io | main, worker |
| powerfmt | 0.2.0 | MIT OR Apache-2.0 | crates.io | main |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 | crates.io | main |
| proc-macro2 | 1.0.106 | MIT OR Apache-2.0 | crates.io | main, worker |
| prost | 0.14.4 | Apache-2.0 | crates.io | main |
| prost-derive | 0.14.4 | Apache-2.0 | crates.io | main |
| quinn | 0.11.9 | MIT OR Apache-2.0 | crates.io | main |
| quinn-proto | 0.11.19 | MIT OR Apache-2.0 | crates.io | main |
| quinn-udp | 0.5.16 | MIT OR Apache-2.0 | crates.io | main |
| quote | 1.0.45 | MIT OR Apache-2.0 | crates.io | main, worker |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | crates.io | main |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | crates.io | main |
| rand | 0.10.3 | MIT OR Apache-2.0 | crates.io | main |
| rand | 0.9.4 | MIT OR Apache-2.0 | crates.io | main |
| rand_chacha | 0.9.0 | MIT OR Apache-2.0 | crates.io | main |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | crates.io | main |
| rand_core | 0.9.5 | MIT OR Apache-2.0 | crates.io | main |
| rand_pcg | 0.10.2 | MIT OR Apache-2.0 | crates.io | main |
| rawpointer | 0.2.1 | MIT/Apache-2.0 | crates.io | main |
| rayon | 1.12.0 | MIT OR Apache-2.0 | crates.io | main |
| rayon-cond | 0.4.0 | Apache-2.0/MIT | crates.io | main |
| rayon-core | 1.13.0 | MIT OR Apache-2.0 | crates.io | main |
| redox_syscall | 0.5.18 | MIT | crates.io | main |
| redox_users | 0.5.2 | MIT | crates.io | main |
| regex | 1.12.4 | MIT OR Apache-2.0 | crates.io | main |
| regex-automata | 0.4.14 | MIT OR Apache-2.0 | crates.io | main |
| regex-syntax | 0.8.11 | MIT OR Apache-2.0 | crates.io | main |
| relayfold-agents | 0.1.0 | Apache-2.0 | git+https://github.com/webfold-ai/relayfold?rev=afed0355a5b51777b085473a29720d35ecdf671d#afed0355a5b51777b085473a29720d35ecdf671d | main |
| reqwest | 0.12.28 | MIT OR Apache-2.0 | crates.io | main |
| reqwest | 0.13.4 | MIT OR Apache-2.0 | crates.io | main |
| ring | 0.17.14 | Apache-2.0 AND ISC | crates.io | main |
| rustc-hash | 2.1.2 | Apache-2.0 OR MIT | crates.io | main |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | crates.io | main |
| rustls | 0.23.46 | Apache-2.0 OR ISC OR MIT | crates.io | main |
| rustls-pki-types | 1.14.1 | MIT OR Apache-2.0 | crates.io | main |
| rustls-webpki | 0.103.17 | ISC | crates.io | main |
| rustversion | 1.0.22 | MIT OR Apache-2.0 | crates.io | main, worker |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | crates.io | main, worker |
| same-file | 1.0.6 | Unlicense/MIT | crates.io | main |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | crates.io | main |
| serde | 1.0.228 | MIT OR Apache-2.0 | crates.io | worker |
| serde | 1.0.229 | MIT OR Apache-2.0 | crates.io | main |
| serde-wasm-bindgen | 0.6.5 | MIT | crates.io | worker |
| serde_core | 1.0.228 | MIT OR Apache-2.0 | crates.io | worker |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | crates.io | main |
| serde_derive | 1.0.228 | MIT OR Apache-2.0 | crates.io | worker |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | crates.io | main |
| serde_json | 1.0.150 | MIT OR Apache-2.0 | crates.io | worker |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | crates.io | main |
| serde_path_to_error | 0.1.20 | MIT OR Apache-2.0 | crates.io | main |
| serde_urlencoded | 0.7.1 | MIT/Apache-2.0 | crates.io | main, worker |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | crates.io | main |
| sharded-slab | 0.1.7 | MIT | crates.io | main |
| shlex | 2.0.1 | MIT OR Apache-2.0 | crates.io | main |
| signal-hook-registry | 1.4.8 | MIT OR Apache-2.0 | crates.io | main |
| simd-adler32 | 0.3.9 | MIT | crates.io | main |
| slab | 0.4.12 | MIT | crates.io | main, worker |
| smallvec | 1.15.2 | MIT OR Apache-2.0 | crates.io | main, worker |
| socket2 | 0.6.4 | MIT OR Apache-2.0 | crates.io | main |
| socks | 0.3.4 | MIT/Apache-2.0 | crates.io | main |
| spm_precompiled | 0.1.4 | Apache-2.0 | crates.io | main |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | crates.io | main, worker |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | crates.io | main |
| strsim | 0.11.1 | MIT | crates.io | main |
| strum | 0.27.2 | MIT | crates.io | worker |
| strum_macros | 0.27.2 | MIT | crates.io | worker |
| subtle | 2.6.1 | BSD-3-Clause | crates.io | main |
| syn | 2.0.117 | MIT OR Apache-2.0 | crates.io | main |
| syn | 2.0.118 | MIT OR Apache-2.0 | crates.io | worker |
| syn | 3.0.6 | MIT OR Apache-2.0 | crates.io | main |
| sync_wrapper | 1.0.2 | Apache-2.0 | crates.io | main |
| synstructure | 0.13.2 | MIT | crates.io | main, worker |
| tar | 0.4.46 | MIT OR Apache-2.0 | crates.io | main |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | crates.io | main |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | crates.io | main |
| thread_local | 1.1.9 | MIT OR Apache-2.0 | crates.io | main |
| time | 0.3.51 | MIT OR Apache-2.0 | crates.io | main |
| time-core | 0.1.9 | MIT OR Apache-2.0 | crates.io | main |
| time-macros | 0.2.30 | MIT OR Apache-2.0 | crates.io | main |
| tinystr | 0.8.3 | Unicode-3.0 | crates.io | main, worker |
| tinytemplate | 1.2.1 | Apache-2.0 OR MIT | crates.io | main |
| tinyvec | 1.11.0 | Zlib OR Apache-2.0 OR MIT | crates.io | main |
| tinyvec_macros | 0.1.1 | MIT OR Apache-2.0 OR Zlib | crates.io | main |
| tokenizers | 0.21.4 | Apache-2.0 | crates.io | main |
| tokenizers | 0.23.1 | Apache-2.0 | crates.io | main |
| tokio | 1.54.1 | MIT | crates.io | main, worker |
| tokio-macros | 2.7.0 | MIT | crates.io | main |
| tokio-rustls | 0.26.4 | MIT OR Apache-2.0 | crates.io | main |
| tokio-stream | 0.1.18 | MIT | crates.io | main |
| tokio-util | 0.7.18 | MIT | crates.io | main |
| tower | 0.5.3 | MIT | crates.io | main |
| tower-http | 0.6.11 | MIT | crates.io | main |
| tower-layer | 0.3.3 | MIT | crates.io | main |
| tower-service | 0.3.3 | MIT | crates.io | main |
| tracing | 0.1.44 | MIT | crates.io | main, worker |
| tracing-attributes | 0.1.31 | MIT | crates.io | main, worker |
| tracing-core | 0.1.36 | MIT | crates.io | main, worker |
| tracing-log | 0.2.0 | MIT | crates.io | main |
| tracing-opentelemetry | 0.34.0 | MIT | crates.io | main |
| tracing-subscriber | 0.3.23 | MIT | crates.io | main |
| try-lock | 0.2.5 | MIT | crates.io | main |
| typenum | 1.20.1 | MIT OR Apache-2.0 | crates.io | main |
| unicode-ident | 1.0.24 | (MIT OR Apache-2.0) AND Unicode-3.0 | crates.io | main, worker |
| unicode-normalization-alignments | 0.1.12 | MIT/Apache-2.0 | crates.io | main |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | crates.io | main |
| unicode-width | 0.2.2 | MIT OR Apache-2.0 | crates.io | main |
| unicode_categories | 0.1.1 | MIT OR Apache-2.0 | crates.io | main |
| unit-prefix | 0.5.2 | MIT | crates.io | main |
| untrusted | 0.9.0 | ISC | crates.io | main |
| ureq | 2.12.1 | MIT OR Apache-2.0 | crates.io | main |
| ureq | 3.3.0 | MIT OR Apache-2.0 | crates.io | main |
| ureq-proto | 0.6.0 | MIT OR Apache-2.0 | crates.io | main |
| url | 2.5.9 | MIT OR Apache-2.0 | crates.io | main, worker |
| utf8-zero | 0.8.1 | MIT OR Apache-2.0 | crates.io | main |
| utf8_iter | 1.0.4 | Apache-2.0 OR MIT | crates.io | main, worker |
| utf8parse | 0.2.2 | Apache-2.0 OR MIT | crates.io | main |
| valuable | 0.1.1 | MIT | crates.io | main |
| version_check | 0.9.5 | MIT/Apache-2.0 | crates.io | main |
| walkdir | 2.5.0 | Unlicense/MIT | crates.io | main |
| want | 0.3.1 | MIT | crates.io | main |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | crates.io | main |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | crates.io | main |
| wasm-bindgen | 0.2.125 | MIT OR Apache-2.0 | crates.io | main, worker |
| wasm-bindgen-futures | 0.4.75 | MIT OR Apache-2.0 | crates.io | main, worker |
| wasm-bindgen-macro | 0.2.125 | MIT OR Apache-2.0 | crates.io | main, worker |
| wasm-bindgen-macro-support | 0.2.125 | MIT OR Apache-2.0 | crates.io | main, worker |
| wasm-bindgen-shared | 0.2.125 | MIT OR Apache-2.0 | crates.io | main, worker |
| wasm-streams | 0.6.0 | MIT OR Apache-2.0 | crates.io | worker |
| web-sys | 0.3.102 | MIT OR Apache-2.0 | crates.io | main, worker |
| web-time | 1.1.0 | MIT OR Apache-2.0 | crates.io | main |
| webpki-roots | 0.26.11 | CDLA-Permissive-2.0 | crates.io | main |
| webpki-roots | 1.0.12 | CDLA-Permissive-2.0 | crates.io | main |
| winapi | 0.3.9 | MIT/Apache-2.0 | crates.io | main |
| winapi-i686-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 | crates.io | main |
| winapi-util | 0.1.11 | Unlicense OR MIT | crates.io | main |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 | crates.io | main |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | crates.io | main |
| windows-sys | 0.52.0 | MIT OR Apache-2.0 | crates.io | main |
| windows-sys | 0.59.0 | MIT OR Apache-2.0 | crates.io | main |
| windows-sys | 0.60.2 | MIT OR Apache-2.0 | crates.io | main |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | crates.io | main |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows-targets | 0.53.5 | MIT OR Apache-2.0 | crates.io | main |
| windows_aarch64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_aarch64_gnullvm | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_aarch64_msvc | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_aarch64_msvc | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_i686_gnu | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_i686_gnu | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_i686_gnullvm | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_i686_gnullvm | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_i686_msvc | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_i686_msvc | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_x86_64_gnu | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_x86_64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_x86_64_gnullvm | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 | crates.io | main |
| windows_x86_64_msvc | 0.53.1 | MIT OR Apache-2.0 | crates.io | main |
| wirefold | 0.1.0 | Apache-2.0 | git+https://github.com/webfold-ai/wirefold?rev=98df8bfb8051fb24ca43ce3ddc446641684ef8f9#98df8bfb8051fb24ca43ce3ddc446641684ef8f9 | main |
| wiremock | 0.6.5 | MIT/Apache-2.0 | crates.io | main |
| wit-bindgen | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | crates.io | main |
| worker | 0.8.5 | Apache-2.0 | crates.io | worker |
| worker-macros | 0.8.5 | Apache-2.0 | crates.io | worker |
| worker-sys | 0.8.5 | Apache-2.0 | crates.io | worker |
| writeable | 0.6.3 | Unicode-3.0 | crates.io | main, worker |
| xattr | 1.6.1 | MIT OR Apache-2.0 | crates.io | main |
| yoke | 0.8.3 | Unicode-3.0 | crates.io | main, worker |
| yoke-derive | 0.8.2 | Unicode-3.0 | crates.io | main, worker |
| zerocopy | 0.8.52 | BSD-2-Clause OR Apache-2.0 OR MIT | crates.io | main |
| zerocopy-derive | 0.8.52 | BSD-2-Clause OR Apache-2.0 OR MIT | crates.io | main |
| zerofrom | 0.1.8 | Unicode-3.0 | crates.io | main, worker |
| zerofrom-derive | 0.1.7 | Unicode-3.0 | crates.io | main, worker |
| zeroize | 1.9.0 | Apache-2.0 OR MIT | crates.io | main |
| zerotrie | 0.2.4 | Unicode-3.0 | crates.io | main, worker |
| zerovec | 0.11.6 | Unicode-3.0 | crates.io | main, worker |
| zerovec-derive | 0.11.3 | Unicode-3.0 | crates.io | main, worker |
| zmij | 1.0.21 | MIT | crates.io | main, worker |
