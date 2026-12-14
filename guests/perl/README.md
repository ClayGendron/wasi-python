# perl (Perl 5.42.3 + core XS + CPAN + Host::Door)

Reproducibly built for `wasm32-wasip1` from pinned upstream Perl 5.42.3 with zero upstream source patches, core XS extensions, `Cpanel::JSON::XS`, `Text::CSV_XS`, pure-Perl CPAN (`JSON::MaybeXS`, `Text::CSV`, `Algorithm::Diff`), and the canonical `Host::Door::call($bytes)` bridge over `wasiverse_host::call` and exported `host_alloc`.

## Artefacts

- `perl.wasm` (`command` execution model)
- `perl-reactor.wasm` (`reactor` execution model)
- `perl-lib.zip` (deterministic pure-Perl standard library + CPAN + `Host/Door.pm` + `/dev/null`)
- `perl-notices.zip` (elects `Artistic-1.0-Perl`, zero GPL)

## Sandbox refusals

`fork`, `wait`, `waitpid`, `alarm`, `pipe`, `getppid`, `exec`, `system`, backticks, piped `open`, and `%SIG` handlers fail cleanly with a catchable error naming the sandbox instead of trapping WebAssembly linear memory.
