# Contributing

Bug reports and pull requests are welcome.

Before you open a pull request, these three must pass:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Keep a change small and give new behaviour one test. For a larger idea, open an issue first.
