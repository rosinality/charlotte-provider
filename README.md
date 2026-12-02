# charlotte-provider

The provider protocol of Charlotte, a macOS launcher panel: it lets an app
add its own rows to Charlotte's panel over a local Unix socket. Typing the
app's keyword and a space ("pw github") searches only that app, and the app
carries out the row's actions itself (copying a password, opening its
window). No secrets cross the socket.

This crate does the parts both sides share:

- the manifest an app installs, so Charlotte finds it (`Manifest`);
- the socket server an app runs, answering through one trait (`Server`,
  `Handler`);
- Charlotte's client side (`Client`);
- the line protocol (`protocol`);
- the code-signature check of the other side on every connection (`Trust`):
  same team, or, in debug builds only, the same user.

The guide is [docs/providers.md](docs/providers.md). It covers the rules,
the messages, signing, and a step-by-step for a new provider.
`examples/mock.rs` is a provider to try. `examples/probe.rs` connects as
Charlotte would.

Used by [Lisette](https://github.com/rosinality/lisette), a Bitwarden client
for macOS.

## Using it

```toml
[dependencies]
charlotte-provider = { git = "https://github.com/rosinality/charlotte-provider" }
```

macOS only. The trust check uses the Security framework.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE)
or the [MIT license](LICENSE-MIT), at your option.
