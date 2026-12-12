# FOB context lifetime

On the GetVersion path a script released its own module and 72-byte context. A later fetch at 0x428AEC read freed memory. The approved check at 0x428D2C stops the destroyed context before the next fetch. Keep the original result and retain general memory checks on every other path.

[Full historical record in the private archive](https://github.com/D4rkFl4sh/RBO-Native/blob/820509c73d3522c7b4dfa772b8b2d831d3031a99/docs/architecture/decisions/ADR-0004-fob-context-lifetime.md)
