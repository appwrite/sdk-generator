# twig-rs

The source of [twig-rs](https://github.com/renickbuettner/twig-rs) 0.2.1, the Twig engine of the generator. It is kept here because the crate is new and has one maintainer, and generation cannot depend on it staying available.

`src`, `LICENSE-MIT` and `THIRD_PARTY_NOTICES.md` are the files of the published crate, byte for byte. Its `derive`, `embed` and `serde` features are left out of `Cargo.toml`, because they need dependencies the generator does not use.

To check the copy, or to update it:

```bash
version=0.2.1
curl -sL "https://static.crates.io/crates/twig-rs/twig-rs-$version.crate" | tar -xz -C /tmp
diff -r "/tmp/twig-rs-$version/src" crates/twig-rs/src
```

Put a fix upstream first. If one has to land here before a release holds it, list it in this file.
