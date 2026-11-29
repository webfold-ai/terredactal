# Local changes to dirs-sys 0.5.0

Source: <https://crates.io/crates/dirs-sys/0.5.0>, upstream commit
`8bcd4aa2c35990d57a2cff2953793525fc42709c` in
<https://github.com/dirs-dev/dirs-sys-rs>.

Published crate SHA256:
`e01a3366d27ee9890022452ee61b2b63a67e6f13f58900b651ff5665f0bb1fab`.

The source is offered under MIT OR Apache-2.0; both original licence files and
the upstream authorship metadata are retained. The manifest starts from the
published `Cargo.toml.orig`.

Changes by Webfold AI:

- Remove the option-ext dependency and its two imports.
- Replace `user_dir.contains(&key)` with `user_dir == Some(key)` in the XDG
  directory parser. Both compare the optional requested directory with the
  parsed key. The public API, directory lookup paths and existing tests remain.

No option-ext source is included in this copy.
