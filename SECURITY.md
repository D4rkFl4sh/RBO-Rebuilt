# Security Policy

## Scope

Security reports are welcome for vulnerabilities in RBO Native code, build scripts, parsers, and supported tooling.

## Reporting

Before the repository becomes public, maintainers must configure a private GitHub security reporting channel or publish a monitored security contact address here.

Do not report vulnerabilities by attaching proprietary game files, user data, credentials, or full memory dumps.

## Parser security

Game files are untrusted input. Report issues involving out-of-bounds access, integer overflow, excessive allocation, decompression bombs, path traversal, code execution, or denial of service.

## Supported versions

The project is pre-alpha. A formal supported-version policy will be published when tagged releases exist.

## Signed update packages

Use a trusted public key installed through a separately approved channel.
Keep a production private key outside the source repository, package, and
launcher. The Windows staging harness verifies the signature and each
payload before making it available for inspection. Production activation
requires a separate verification and recovery path. See the
[update design](docs/development/UPDATES.md).
