# Bounded guest heap reuse

The original monotonic arena exhausted 64 MiB with about 6.8 MB of live requests after 58.4 MB had been released. Track each live allocation by address and size. Use aligned first-fit allocation, split unused space and merge adjacent free spans. Reject released accesses until the address is allocated again. These figures describe the original experiment.

[Full historical record in the private archive](https://github.com/D4rkFl4sh/RBO-Native/blob/820509c73d3522c7b4dfa772b8b2d831d3031a99/docs/architecture/decisions/ADR-0006-bounded-heap-reuse.md)
