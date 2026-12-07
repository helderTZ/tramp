# tramp

Simple mocking library that works by installing a trampoline at function address into the mocking function. At the moment only works for free functions (up to 10 arguments) and methods that only receive `self`.

Supported architectures:
- x86_64
- aarch64

Run the tests with:
```sh
cargo test -- --no-capture --test-threads=1
```

Cross-compile and run tests for aarch64 under x86_64 (will use qemu):
```sh
cargo test --target aarch64-unknown-linux-gnu -- --no-capture --test-threads=1
```
