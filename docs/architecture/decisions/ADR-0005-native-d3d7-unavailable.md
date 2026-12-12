# Graphics initialization without Direct3D 7

The original initialization sequence can encounter a missing Direct3D 7 interface. The November experiment separated surface and clipper preparation from frame presentation. Validate pixel formats, depth and presentation independently. Preparing a surface alone cannot establish rendering compatibility.

[Full historical record in the private archive](https://github.com/D4rkFl4sh/RBO-Native/blob/820509c73d3522c7b4dfa772b8b2d831d3031a99/docs/architecture/decisions/ADR-0005-native-d3d7-unavailable.md)
