# Third-Party Notices

The Rust tool experiment uses the versions fixed in `Cargo.lock`. These crates
are build/runtime dependencies of the local inspection/generation tool, not proof
that they provide a complete game recompiler. No game-derived executable or source
is distributed. No release package has been produced.

Direct dependencies: iced-x86 (decoder), object (PE reader), sha2 (source identity),
serde and serde_json (structured reports/manifests). Cargo.lock also includes
transitive, build-time and target-specific crates; not every listed crate is linked
into the Windows binary. Dependency code is not copied into the source tree.

License texts are retained under `third_party/licenses/<crate>-<version>/`.
Expressions below are the package metadata as supplied by upstream. Preserve the
relevant notices when distributing any future tool binary. The project's MIT
intention does not relicense dependencies or game-derived material.

| Crate | Version | Upstream license expression | Upstream |
|---|---|---|---|
| block-buffer | 0.10.4 | `MIT OR Apache-2.0` | [source](https://github.com/RustCrypto/utils) |
| cfg-if | 1.0.5 | `MIT OR Apache-2.0` | [source](https://github.com/rust-lang/cfg-if) |
| cpufeatures | 0.2.17 | `MIT OR Apache-2.0` | [source](https://github.com/RustCrypto/utils) |
| crypto-common | 0.1.7 | `MIT OR Apache-2.0` | [source](https://github.com/RustCrypto/traits) |
| digest | 0.10.7 | `MIT OR Apache-2.0` | [source](https://github.com/RustCrypto/traits) |
| generic-array | 0.14.7 | `MIT` | [source](https://github.com/fizyk20/generic-array.git) |
| iced-x86 | 1.21.0 | `MIT` | [source](https://github.com/icedland/iced) |
| itoa | 1.0.19 | `MIT OR Apache-2.0` | [source](https://github.com/dtolnay/itoa) |
| lazy_static | 1.5.1 | `MIT OR Apache-2.0` | [source](https://github.com/rust-lang-nursery/lazy-static.rs) |
| libc | 0.2.191 | `MIT OR Apache-2.0` | [source](https://github.com/rust-lang/libc) |
| memchr | 2.8.3 | `Unlicense OR MIT` | [source](https://github.com/BurntSushi/memchr) |
| object | 0.36.7 | `Apache-2.0 OR MIT` | [source](https://github.com/gimli-rs/object) |
| proc-macro2 | 1.0.107 | `MIT OR Apache-2.0` | [source](https://github.com/dtolnay/proc-macro2) |
| quote | 1.0.47 | `MIT OR Apache-2.0` | [source](https://github.com/dtolnay/quote) |
| ryu | 1.0.23 | `Apache-2.0 OR BSL-1.0` | [source](https://github.com/dtolnay/ryu) |
| serde | 1.0.228 | `MIT OR Apache-2.0` | [source](https://github.com/serde-rs/serde) |
| serde_core | 1.0.228 | `MIT OR Apache-2.0` | [source](https://github.com/serde-rs/serde) |
| serde_derive | 1.0.228 | `MIT OR Apache-2.0` | [source](https://github.com/serde-rs/serde) |
| serde_json | 1.0.145 | `MIT OR Apache-2.0` | [source](https://github.com/serde-rs/json) |
| sha2 | 0.10.9 | `MIT OR Apache-2.0` | [source](https://github.com/RustCrypto/hashes) |
| syn | 2.0.119 | `MIT OR Apache-2.0` | [source](https://github.com/dtolnay/syn) |
| typenum | 1.20.1 | `MIT OR Apache-2.0` | [source](https://github.com/paholg/typenum) |
| unicode-ident | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` | [source](https://github.com/dtolnay/unicode-ident) |
| version_check | 0.9.5 | `MIT/Apache-2.0` | [source](https://github.com/SergioBenitez/version_check) |

iced-x86's crate archive does not include its full license text; the retained text
was obtained from its matching upstream tag:
https://raw.githubusercontent.com/icedland/iced/v1.21.0/LICENSE.txt

The local development toolchain is Rust/Cargo 1.100.0, installed from the official
Rust distribution, now stored in `C:\Decompiler\Projects\tools\rbo-native\rust`; it is not bundled with project source
or releases. LLVM objdump from an existing local installation was used for read-only
research and is not incorporated or distributed. No source from earlier Recomp
inspectors or Ghidra pseudocode was incorporated.

SDL3 remains a candidate, not an adopted dependency. New dependencies require
version, purpose, license, distribution method, and retained notices to be recorded.

External translator evaluation tools, pinned versions, origins and local adaptations
are recorded in [TOOLS.md](docs/development/TOOLS.md). These tools and their
generated synthetic binaries are not bundled or adopted as product dependencies.

## Experimental software x87 dependency

The private `rbo-x87-experiment` crate evaluates conversion with `rustc_apfloat`
0.2.3+llvm-462a31f5a5ab (Apache-2.0 WITH LLVM-exception), from
https://github.com/rust-lang/rustc_apfloat. New transitive packages are bitflags
2.13.2 and smallvec 1.16.5 (each MIT OR Apache-2.0). Notices are retained under
`third_party/licenses/<package-version>/`; versions/checksums are fixed in Cargo.lock.
Downloaded sources remain under the external tools/rbo-native/rust/cargo directory.
This experimental numeric component is not a complete x87 or selected game runtime.
These licenses do not apply to user-owned game material.

F3 additionally uses the same pinned rustc_apfloat package directly in `rbo-runtime`
for the bounded timer binary32 store conversion. Its rational integer division
and precision selection are project code. Existing license texts and fixed
dependency versions remain applicable; no complete x87 compatibility is claimed.

The Windows native ABI proof additionally uses windows-sys 0.61.2 and windows-link
0.2.1 from https://github.com/microsoft/windows-rs (MIT OR Apache-2.0). Matching
license texts are retained under their package-version directories in
third_party/licenses. These are private experimental example dependencies, not
evidence that all RBO Windows/COM interfaces are implemented. F3's `rbo-host-win32`
also uses these packages for typed native services and bounded callback integration.

The Windows update staging tool uses the existing serde, serde_json, and
sha2 packages and the Windows system CNG provider through windows-sys
0.61.2. It does not bundle a cryptographic DLL. The MSVC runtime found
locally in the Portable and any redistributable installers are separate
distribution decisions. Audit the matching vendor redistribution terms
and whether each binary actually needs the component before packaging.

## Experimental GGRS rollback adapter

GGRS 0.11.1 is an optional Rust runtime dependency enabled by the
`online-experiment` feature. The Windows host opts into that feature for
the title's isolated direct-IP connection test. bincode and getrandom
are used by its bounded message transport and session token creation.
It is resolved through Cargo with pinned versions and checksums in Cargo.lock.
No dependency source is distributed by this change. The notices below and the
upstream package license files are retained for future distribution review.
The varinteger package identifies MIT in its README and metadata but provides
no full license text; its original README is retained.

| Crate | Version | Upstream license expression | Upstream |
|---|---|---|---|
| anyhow | 1.0.105 | `MIT OR Apache-2.0` | [source](https://github.com/dtolnay/anyhow) |
| bincode | 1.3.3 | `MIT` | [source](https://github.com/servo/bincode) |
| bitfield-rle | 0.2.1 | `MIT OR Apache-2.0` | [source](https://github.com/datrs/bitfield-rle) |
| getrandom | 0.2.17 | `MIT OR Apache-2.0` | [source](https://github.com/rust-random/getrandom) |
| ggrs | 0.11.1 | `MIT OR Apache-2.0` | [source](https://github.com/gschup/ggrs) |
| instant | 0.1.13 | `BSD-3-Clause` | [source](https://github.com/sebcrozet/instant) |
| ppv-lite86 | 0.2.21 | `MIT OR Apache-2.0` | [source](https://github.com/cryptocorrosion/cryptocorrosion) |
| rand | 0.8.8 | `MIT OR Apache-2.0` | [source](https://github.com/rust-random/rand) |
| rand_chacha | 0.3.1 | `MIT OR Apache-2.0` | [source](https://github.com/rust-random/rand) |
| rand_core | 0.6.4 | `MIT OR Apache-2.0` | [source](https://github.com/rust-random/rand) |
| tracing | 0.1.45 | `MIT` | [source](https://github.com/tokio-rs/tracing) |
| tracing-attributes | 0.1.32 | `MIT` | [source](https://github.com/tokio-rs/tracing) |
| tracing-core | 0.1.37 | `MIT` | [source](https://github.com/tokio-rs/tracing) |
| varinteger | 1.0.6 | `MIT` | [source](https://github.com/mafintosh/varinteger-rs) |
| wasi | 0.11.1+wasi-snapshot-preview1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [source](https://github.com/bytecodealliance/wasi) |
| zerocopy | 0.8.66 | `BSD-2-Clause OR Apache-2.0 OR MIT` | [source](https://github.com/google/zerocopy) |
| zerocopy-derive | 0.8.66 | `BSD-2-Clause OR Apache-2.0 OR MIT` | [source](https://github.com/google/zerocopy) |
